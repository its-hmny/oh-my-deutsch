//! The conversation engine: a German chat partner plus a tutor that corrects
//! the learner, both written by a chat model that runs on this computer. No GPUI
//! and no SQL, so the voice feature can reuse it as is. See `docs/design/chat.md`.
//!
//! Each [`Conversation`] asks the model for two kinds of reply:
//!
//! - the **Partner** converses and streams its reply as plain text;
//! - the **Tutor** returns [`Feedback`] on every learner message, held to a JSON
//!   schema, and answers "Wie sagt man…?" questions.
//!
//! The model is loaded once, on the [`engine`]'s thread, and answers every open
//! conversation's requests in order. Results arrive as [`ChatEvent`]s on the
//! channel returned by [`Conversation::start`].

mod diff;
mod engine;
pub mod feedback;
mod history;
pub mod llama;
pub mod prompts;
pub mod transcript;

use std::collections::VecDeque;
use std::fmt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};

use async_channel::{Receiver, Sender};

use crate::content::{self, Level, Scenario, Topic};
use engine::{Author, Engine, Job, Request};
pub use feedback::{Category, Feedback, Help, Issue, Located, Severity, Verdict};
use feedback::{TutorOutput, parse_explanations, parse_tutor_output, tidy_lemmas};
use history::History;

/// Identifies a turn within one [`Conversation`]: a learner message (both
/// roles answer it), the Partner's opening line, or a help question.
pub type TurnId = u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Partner,
    Tutor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speaker {
    Partner,
    Learner,
}

/// What the conversation is about.
#[derive(Clone, Copy, Debug)]
pub enum Mode {
    Free,
    Topic(&'static Topic),
    RolePlay(&'static Scenario),
}

impl Mode {
    /// The topic or scenario key, as stored with the conversation.
    pub fn key(self) -> Option<&'static str> {
        match self {
            Mode::Free => None,
            Mode::Topic(topic) => Some(&topic.key),
            Mode::RolePlay(scenario) => Some(&scenario.key),
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Mode::Free => "Freies Gespräch",
            Mode::Topic(topic) => &topic.title,
            Mode::RolePlay(scenario) => &scenario.title,
        }
    }

    /// What the learner sets out to do, for a role-play.
    pub fn goal(self) -> Option<&'static str> {
        match self {
            Mode::RolePlay(scenario) => Some(&scenario.learner_goal),
            _ => None,
        }
    }

    /// The topic or scenario with this key.
    pub fn from_key(key: &str) -> Option<Mode> {
        let content = content::get();
        content.topic(key).map(Mode::Topic).or_else(|| content.scenario(key).map(Mode::RolePlay))
    }
}

/// The topic or scenario of the day at `level`: the same all day, no storage needed.
/// `day` is days since the Unix epoch.
pub fn topic_of_the_day(level: Level, day: i64) -> Option<Mode> {
    let content = content::get();
    let mut pool: Vec<Mode> = content
        .topics
        .iter()
        .filter(|topic| topic.level <= level)
        .map(Mode::Topic)
        .chain(content.scenarios.iter().filter(|scenario| scenario.level <= level).map(Mode::RolePlay))
        .collect();
    pool.sort_by_key(|mode| mode.key());
    let index = day.rem_euclid(i64::try_from(pool.len()).ok().filter(|&len| len > 0)?);
    pool.get(index as usize).copied()
}

#[derive(Clone, Debug)]
pub struct ChatConfig {
    pub level: Level,
    pub mode: Mode,
    /// Error categories the Partner should steer the conversation towards.
    pub focus: Vec<Category>,
    /// The voice feature: spoken replies, transcribed input.
    pub spoken: bool,
    /// The conversation so far, when a saved chat is reopened.
    pub history: Vec<(Speaker, String)>,
}

impl ChatConfig {
    pub fn new(level: Level, mode: Mode) -> Self {
        Self { level, mode, focus: Vec::new(), spoken: false, history: Vec::new() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ChatError {
    /// The chat model isn't downloaded.
    ModelMissing,
    /// The chat model wouldn't load, e.g. too little memory.
    LoadFailed(String),
    /// The model's thread stopped.
    Stopped,
    Failed(String),
}

impl fmt::Display for ChatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChatError::ModelMissing => write!(f, "The chat model isn't downloaded yet."),
            ChatError::LoadFailed(reason) => write!(f, "Couldn't load the chat model ({reason})."),
            ChatError::Stopped => write!(f, "The chat model stopped unexpectedly."),
            ChatError::Failed(reason) => write!(f, "Something went wrong ({reason})."),
        }
    }
}

/// Engine state worth showing, separate from any one turn.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Ok,
    /// The model is loading, before the first reply.
    Loading,
}

#[derive(Clone, Debug)]
pub enum ChatEvent {
    /// The next piece of the Partner's reply.
    ReplyDelta {
        turn: TurnId,
        text: String,
    },
    /// The Partner's complete reply. Also sent, with the partial text, when the reply was interrupted.
    ReplyDone {
        turn: TurnId,
        text: String,
    },
    /// The Tutor's feedback. While `left` changes are still being explained, it holds the
    /// corrected message and the issues explained so far; the last one has `left` 0.
    Feedback {
        turn: TurnId,
        feedback: Feedback,
        left: usize,
    },
    Help {
        turn: TurnId,
        help: Help,
    },
    TurnFailed {
        turn: TurnId,
        role: Role,
        error: ChatError,
    },
    Status(Status),
}

/// The longest Partner reply, in tokens; it's asked for one to three sentences.
const REPLY_TOKENS: usize = 300;
/// The longest Tutor answers, in tokens: the corrected message, and then the
/// explanations, per change.
const CHECK_TOKENS: usize = 600;
const EXPLAIN_TOKENS: usize = 40;
const EXPLAIN_TOKENS_PER_CHANGE: usize = 160;
const HELP_TOKENS: usize = 200;

/// One running conversation. Dropping it drops its replies still to come.
pub struct Conversation {
    engine: Arc<Engine>,
    shared: Arc<Shared>,
    next_turn: TurnId,
    /// The Tutor's prompt was read ahead, after the opening.
    warmed: bool,
}

/// What the conversation's jobs need while they wait on the engine's thread.
struct Shared {
    partner_prompt: String,
    tutor_prompt: String,
    /// The messages are transcribed speech.
    spoken: bool,
    events: Sender<ChatEvent>,
    state: Mutex<State>,
}

struct State {
    history: History,
    /// Partner replies asked for and not finished, oldest first, with their stop flags.
    replies: VecDeque<(TurnId, Arc<AtomicBool>)>,
    /// [`Status::Loading`] was sent, and [`Status::Ok`] is still due.
    loading: bool,
}

impl State {
    /// Asks again for a reply to `text`, leaving alone the messages still waiting for one.
    fn retry(&mut self, turn: TurnId, text: &str) {
        let pending: Vec<TurnId> = self.replies.iter().map(|(turn, _)| *turn).collect();
        self.history.retry(turn, text, &pending);
    }
}

impl Shared {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn emit(&self, event: ChatEvent) {
        // Unbounded, and a closed channel just means nobody listens any more.
        let _ = self.events.try_send(event);
    }

    /// Notes that the model answered, so it has loaded.
    fn answered(&self) {
        let mut state = self.lock();
        if std::mem::take(&mut state.loading) {
            drop(state);
            self.emit(ChatEvent::Status(Status::Ok));
        }
    }
}

impl Conversation {
    /// Starts a conversation on the chat model at `model`, a GGUF file. The model
    /// loads in the background; the first replies wait for it.
    pub fn start(model: &Path, config: &ChatConfig) -> Result<(Self, Receiver<ChatEvent>), ChatError> {
        if !model.is_file() {
            return Err(ChatError::ModelMissing);
        }
        let engine = Engine::shared(model, || llama::loader(model.to_path_buf()));
        Ok(Self::start_with(engine, config))
    }

    fn start_with(engine: Arc<Engine>, config: &ChatConfig) -> (Self, Receiver<ChatEvent>) {
        let (events, receiver) = async_channel::unbounded();
        let loading = !engine.is_loaded();
        let shared = Arc::new(Shared {
            partner_prompt: prompts::partner(config),
            tutor_prompt: prompts::tutor(config),
            spoken: config.spoken,
            events,
            state: Mutex::new(State { history: History::new(&config.history), replies: VecDeque::new(), loading }),
        });
        if loading {
            shared.emit(ChatEvent::Status(Status::Loading));
        }
        (Self { engine, shared, next_turn: 1, warmed: false }, receiver)
    }

    fn next_turn(&mut self) -> TurnId {
        self.next_turn += 1;
        self.next_turn - 1
    }

    /// Asks the Partner for the reply to `turn`, whose message is in the history.
    fn ask_partner(&self, turn: TurnId) {
        let stop = Arc::new(AtomicBool::new(false));
        self.shared.lock().replies.push_back((turn, stop.clone()));
        let job = PartnerJob { shared: Arc::downgrade(&self.shared), turn, stop, reply: String::new(), done: false };
        self.engine.submit(Box::new(job));
    }

    /// Asks the Tutor `user`: a check of `check`, which answers `partner_said`, or a help question.
    fn ask_tutor(&self, turn: TurnId, user: String, check: Option<&str>, partner_said: Option<&str>) {
        let grammar = match check {
            Some(_) => prompts::check_grammar(),
            None => prompts::help_grammar(),
        };
        let grammar = match grammar {
            Ok(grammar) => grammar,
            Err(reason) => {
                self.shared.emit(ChatEvent::TurnFailed { turn, role: Role::Tutor, error: ChatError::Failed(reason) });
                return;
            }
        };
        let turns = vec![(Author::System, self.shared.tutor_prompt.clone()), (Author::User, user)];
        let request = Request {
            role: Role::Tutor,
            turns: turns.clone(),
            grammar: Some(grammar),
            max_tokens: if check.is_some() { CHECK_TOKENS } else { HELP_TOKENS },
        };
        let job = TutorJob {
            shared: Arc::downgrade(&self.shared),
            turn,
            request: Some(request),
            turns,
            learner_wrote: check.map(str::to_string),
            partner_said: partner_said.map(str::to_string),
            spoken: self.shared.spoken,
            stage: Stage::Asked,
            done: false,
        };
        self.engine.submit(Box::new(job));
    }

    /// Asks the Partner for the opening line of a new chat, or again after it failed.
    pub fn open(&mut self) -> TurnId {
        let turn = self.next_turn();
        self.shared.lock().retry(turn, prompts::OPENING);
        self.ask_partner(turn);
        if !std::mem::replace(&mut self.warmed, true) {
            self.engine.submit(Box::new(WarmJob { shared: Arc::downgrade(&self.shared) }));
        }
        turn
    }

    /// Sends a learner message to both roles under one turn id. `partner_said`
    /// is the Partner's previous line, which gives the Tutor context.
    pub fn send(&mut self, partner_said: Option<&str>, text: &str) -> TurnId {
        let turn = self.next_turn();
        self.shared.lock().history.push(turn, text);
        self.ask_partner(turn);
        self.ask_tutor(turn, prompts::check_request(partner_said, text), Some(text), partner_said);
        turn
    }

    /// Asks the Partner alone to reply to `text`, e.g. to retry a failed reply.
    pub fn reply(&mut self, text: &str) -> TurnId {
        let turn = self.next_turn();
        self.shared.lock().retry(turn, text);
        self.ask_partner(turn);
        turn
    }

    /// Asks the Tutor alone to check a learner message, e.g. to retry failed feedback.
    pub fn check(&mut self, partner_said: Option<&str>, text: &str) -> TurnId {
        let turn = self.next_turn();
        self.ask_tutor(turn, prompts::check_request(partner_said, text), Some(text), partner_said);
        turn
    }

    /// Asks the Tutor how to say `english` in German.
    pub fn ask_help(&mut self, english: &str) -> TurnId {
        let turn = self.next_turn();
        self.ask_tutor(turn, prompts::help_request(english), None, None);
        turn
    }

    /// Stops the Partner's reply in progress. It ends with [`ChatEvent::ReplyDone`] and the partial text.
    pub fn interrupt(&self) {
        if let Some((_, stop)) = self.shared.lock().replies.front() {
            stop.store(true, Ordering::Relaxed);
        }
    }

    /// Whether the Partner has replies still to come.
    pub fn is_replying(&self) -> bool {
        !self.shared.lock().replies.is_empty()
    }
}

/// A Partner reply.
struct PartnerJob {
    shared: Weak<Shared>,
    turn: TurnId,
    stop: Arc<AtomicBool>,
    reply: String,
    done: bool,
}

impl PartnerJob {
    /// Ends the reply with `event`, unless the conversation closed.
    fn end(&mut self, text: Option<&str>, event: ChatEvent) {
        self.done = true;
        let Some(shared) = self.shared.upgrade() else { return };
        let mut state = shared.lock();
        state.replies.retain(|(turn, _)| *turn != self.turn);
        if let Some(text) = text {
            state.history.answer(self.turn, text);
        }
        drop(state);
        shared.emit(event);
    }
}

impl Job for PartnerJob {
    fn request(&mut self) -> Option<Request> {
        let shared = self.shared.upgrade()?;
        let turns = shared.lock().history.request(&shared.partner_prompt, self.turn)?;
        Some(Request { role: Role::Partner, turns, grammar: None, max_tokens: REPLY_TOKENS })
    }

    fn keep_going(&self) -> bool {
        self.shared.strong_count() > 0 && !self.stop.load(Ordering::Relaxed)
    }

    fn piece(&mut self, text: &str) {
        let Some(shared) = self.shared.upgrade() else { return };
        shared.answered();
        self.reply.push_str(text);
        shared.emit(ChatEvent::ReplyDelta { turn: self.turn, text: text.to_string() });
    }

    fn finish(mut self: Box<Self>, result: Result<String, ChatError>) {
        if let Some(shared) = self.shared.upgrade() {
            shared.answered();
        }
        let turn = self.turn;
        match result {
            // Stopped early, it's the partial reply; the learner saw it, so the Partner remembers it too.
            Ok(text) => self.end(Some(&text), ChatEvent::ReplyDone { turn, text: text.clone() }),
            Err(error) => self.end(None, ChatEvent::TurnFailed { turn, role: Role::Partner, error }),
        }
    }
}

impl Drop for PartnerJob {
    fn drop(&mut self) {
        if !self.done {
            let error = ChatEvent::TurnFailed { turn: self.turn, role: Role::Partner, error: ChatError::Stopped };
            self.end(None, error);
        }
    }
}

/// Reads the Tutor's prompt ahead, while the learner reads the opening, so the
/// first check doesn't wait for it: on a laptop's CPU that's most of a minute.
/// It writes nothing, and nobody hears of it.
struct WarmJob {
    shared: Weak<Shared>,
}

impl Job for WarmJob {
    fn request(&mut self) -> Option<Request> {
        let shared = self.shared.upgrade()?;
        // A check starts like this; what follows differs per message.
        let check = prompts::check_request(None, "");
        let start = check.find("null").unwrap_or(check.len());
        Some(Request {
            role: Role::Tutor,
            turns: vec![(Author::System, shared.tutor_prompt.clone()), (Author::User, check[..start].to_string())],
            grammar: None,
            max_tokens: 0,
        })
    }

    fn keep_going(&self) -> bool {
        self.shared.strong_count() > 0
    }

    fn piece(&mut self, _: &str) {}

    fn finish(self: Box<Self>, _: Result<String, ChatError>) {}
}

/// A Tutor check or help answer. A check asks for the corrected message, then
/// for explanations of the changes in it, if there are any.
struct TutorJob {
    shared: Weak<Shared>,
    turn: TurnId,
    request: Option<Request>,
    /// The first request's turns, which the explanations follow on from.
    turns: Vec<(Author, String)>,
    /// The message checked; `None` for a help question.
    learner_wrote: Option<String>,
    /// The Partner's line it answers.
    partner_said: Option<String>,
    spoken: bool,
    stage: Stage,
    done: bool,
}

/// How far a check has got.
enum Stage {
    /// Waiting for the corrected message.
    Asked,
    /// Corrected, with nothing changed to explain.
    Corrected(Feedback),
    /// Corrected, and the changes are being explained: `text` is the answer so far,
    /// `shown` how many of its issues were sent on.
    Explaining { feedback: Feedback, changes: usize, text: String, shown: usize },
    /// The corrected message couldn't be read.
    Failed(String),
}

impl TutorJob {
    fn event(&mut self, result: Result<String, ChatError>) -> ChatEvent {
        let failed = |error| ChatEvent::TurnFailed { turn: self.turn, role: Role::Tutor, error };
        let text = match result {
            Ok(text) => text,
            Err(error) => return failed(error),
        };
        let Some(wrote) = &self.learner_wrote else {
            return match read(&text).and_then(parse_tutor_output) {
                Ok(TutorOutput::Help(help)) => ChatEvent::Help { turn: self.turn, help },
                Ok(_) => failed(ChatError::Failed("the answer is of the wrong kind".into())),
                Err(reason) => failed(ChatError::Failed(reason)),
            };
        };
        let feedback = match std::mem::replace(&mut self.stage, Stage::Asked) {
            Stage::Asked => read_feedback(&text),
            Stage::Corrected(feedback) => Ok(feedback),
            Stage::Explaining { feedback, .. } => {
                read(&text).and_then(parse_explanations).map(|issues| Feedback { issues, ..feedback })
            }
            Stage::Failed(reason) => Err(reason),
        };
        match feedback {
            Ok(feedback) => ChatEvent::Feedback { turn: self.turn, feedback: feedback.tidy(wrote), left: 0 },
            Err(reason) => failed(ChatError::Failed(reason)),
        }
    }

    /// After the corrected message: the request to explain what it changed.
    fn explain(&mut self, reply: &str) -> Result<Option<Request>, String> {
        let Some(wrote) = &self.learner_wrote else { return Ok(None) };
        let feedback = read_feedback(reply)?;
        let corrected = feedback.corrected.trim();
        // „Halo!“ corrected to the partner's „Hallo!“ is fine; a different sentence isn't.
        if self.partner_said.as_deref().is_some_and(|said| said.trim() == corrected) && far_apart(wrote, corrected) {
            return Err("the model repeated the partner's line instead of correcting".into());
        }
        let changes = diff::changes(wrote, &feedback.corrected, self.spoken);
        if changes.is_empty() {
            self.stage = Stage::Corrected(feedback);
            return Ok(None);
        }
        let grammar = prompts::explain_grammar(&changes)?;
        let mut turns = self.turns.clone();
        turns.push((Author::Model, reply.to_string()));
        turns.push((Author::User, prompts::explain_request(&changes)));
        // The corrected message shows while its changes are explained.
        if let Some(shared) = self.shared.upgrade() {
            let feedback = feedback.clone().tidy(wrote);
            shared.emit(ChatEvent::Feedback { turn: self.turn, feedback, left: changes.len() });
        }
        self.stage = Stage::Explaining { feedback, changes: changes.len(), text: String::new(), shown: 0 };
        Ok(Some(Request {
            role: Role::Tutor,
            turns,
            grammar: Some(grammar),
            max_tokens: EXPLAIN_TOKENS + EXPLAIN_TOKENS_PER_CHANGE * changes.len(),
        }))
    }
}

/// Whether more than half of the longer text would have to change to turn one into the other.
fn far_apart(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.trim().chars().collect(), b.trim().chars().collect());
    // Edit distance, one row at a time.
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = if x == y { diagonal } else { 1 + diagonal.min(above).min(row[j]) };
            diagonal = above;
        }
    }
    row[b.len()] * 2 > a.len().max(b.len())
}

/// The issues an explanations answer still being written has finished, as JSON
/// objects: the complete `{…}` items of its `issues` array so far.
fn finished_issues(text: &str) -> Vec<&str> {
    let Some(array) = text.find("\"issues\"").and_then(|at| text[at..].find('[').map(|open| at + open + 1)) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    let (mut depth, mut start, mut in_string, mut escaped) = (0usize, 0usize, false, false);
    for (offset, c) in text[array..].char_indices() {
        let at = array + offset;
        if in_string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '{' => {
                if depth == 0 {
                    start = at;
                }
                depth += 1;
            }
            '}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    items.push(&text[start..=at]);
                }
            }
            ']' if depth == 0 => break,
            _ => {}
        }
    }
    items
}

fn read(text: &str) -> Result<serde_json::Value, String> {
    serde_json::from_str(text).map_err(|err| err.to_string())
}

/// The Tutor's corrected message, without issues yet.
fn read_feedback(text: &str) -> Result<Feedback, String> {
    match read(text).and_then(parse_tutor_output)? {
        TutorOutput::Feedback(feedback) => Ok(feedback),
        TutorOutput::Help(_) => Err("the answer is of the wrong kind".into()),
    }
}

impl Job for TutorJob {
    fn request(&mut self) -> Option<Request> {
        self.shared.upgrade()?;
        self.request.take()
    }

    fn keep_going(&self) -> bool {
        self.shared.strong_count() > 0
    }

    /// While the changes are explained, sends on each explanation as it's finished.
    fn piece(&mut self, piece: &str) {
        let Stage::Explaining { feedback, changes, text, shown } = &mut self.stage else { return };
        text.push_str(piece);
        let finished = finished_issues(text);
        // The last one comes with the whole answer, a moment later.
        if finished.len() <= *shown || finished.len() >= *changes {
            return;
        }
        let Ok(issues) = finished.iter().map(|item| serde_json::from_str::<Issue>(item)).collect() else { return };
        let (Some(wrote), Some(shared)) = (&self.learner_wrote, self.shared.upgrade()) else { return };
        *shown = finished.len();
        let feedback = Feedback { issues: tidy_lemmas(issues), ..feedback.clone() }.tidy(wrote);
        shared.emit(ChatEvent::Feedback { turn: self.turn, feedback, left: *changes - *shown });
    }

    fn follow_up(&mut self, reply: &str) -> Option<Request> {
        if !matches!(self.stage, Stage::Asked) {
            return None;
        }
        self.explain(reply).unwrap_or_else(|reason| {
            self.stage = Stage::Failed(reason);
            None
        })
    }

    fn finish(mut self: Box<Self>, result: Result<String, ChatError>) {
        self.done = true;
        let Some(shared) = self.shared.upgrade() else { return };
        shared.answered();
        shared.emit(self.event(result));
    }
}

impl Drop for TutorJob {
    fn drop(&mut self) {
        if !self.done
            && let Some(shared) = self.shared.upgrade()
        {
            shared.emit(ChatEvent::TurnFailed { turn: self.turn, role: Role::Tutor, error: ChatError::Stopped });
        }
    }
}

#[cfg(test)]
mod tests;
