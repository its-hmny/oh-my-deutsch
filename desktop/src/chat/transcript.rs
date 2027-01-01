//! One chat's messages, typed or spoken, and the bookkeeping around them: the
//! engine, the rows saved in the `Store`, and what each [`ChatEvent`] changes.
//!
//! Both chat views own a [`Transcript`], render its messages and pass it the
//! engine's events. What only one view has (help answers, playback, the turn's
//! phase) stays in that view. No GPUI.

use std::rc::Rc;

use async_channel::Receiver;

use super::{
    Backend, ChatConfig, ChatError, ChatEvent, Conversation, Feedback, Help, Located, Mode, Role, Speaker, Status,
    TurnId, Usage,
};
use crate::content::Level;
use crate::store::{self, ChatIssue, ConversationSummary, Store, Tokens};

pub enum Reply {
    /// Still coming. The text chat shows it as it streams in; Voice waits for all of it.
    Pending,
    Done,
    Failed(ChatError),
}

pub enum FeedbackState {
    Pending,
    /// Corrected, with `left` changes still being explained.
    Explaining {
        located: Rc<Located>,
        left: usize,
    },
    Ready(Rc<Located>),
    Failed(ChatError),
}

pub enum Kind {
    /// `interrupted`: the learner talked over the reply, so it wasn't spoken (Voice).
    Partner {
        reply: Reply,
        interrupted: bool,
    },
    Learner(FeedbackState),
}

pub struct ChatMessage {
    /// Element identity within the view.
    pub key: u64,
    /// Row in `chat_turns`.
    pub stored: Option<i64>,
    /// The engine turn this message waits on, if any.
    pub turn: Option<TurnId>,
    pub text: String,
    pub kind: Kind,
}

impl ChatMessage {
    pub fn is_partner(&self) -> bool {
        matches!(self.kind, Kind::Partner { .. })
    }
}

/// What changed in [`Transcript::messages`], for the view's scroller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// This many messages were added at the end.
    Added(usize),
    Changed(usize),
    Removed(usize),
}

pub struct Transcript {
    /// Row in `conversations`.
    pub id: Option<i64>,
    pub title: String,
    pub level: Level,
    pub goal: Option<&'static str>,
    pub conversation: Option<Conversation>,
    /// Why the engine couldn't start.
    pub start_error: Option<ChatError>,
    pub messages: Vec<ChatMessage>,
    next_key: u64,
    pub status: Status,
    /// A problem that affects the whole chat, e.g. the model wouldn't load.
    pub banner: Option<ChatError>,
    pub store_error: Option<String>,
    /// Tokens the chat used on cloud models, over every time it was open.
    pub tokens: Tokens,
}

impl Transcript {
    /// An empty chat with no engine.
    pub fn new(title: &str, level: Level, mode: Mode) -> Self {
        Self {
            id: None,
            title: title.to_string(),
            level,
            goal: mode.goal(),
            conversation: None,
            start_error: None,
            messages: Vec::new(),
            next_key: 0,
            status: Status::Ok,
            banner: None,
            store_error: None,
            tokens: Tokens::default(),
        }
    }

    /// Starts a new chat on `backend`: the engine, its row in the store,
    /// and the Partner's opening line. Returns the engine's events, or `None` with
    /// [`Self::start_error`] set.
    pub fn start_new(
        store: &mut Store,
        backend: &Backend,
        config: &ChatConfig,
        of_the_day: bool,
    ) -> (Self, Option<Receiver<ChatEvent>>) {
        let mut this = Self::new(config.mode.title(), config.level, config.mode);
        let Some(events) = this.start_engine(backend, config) else { return (this, None) };
        let created = store.create_conversation(
            &this.title,
            stored_mode(config.mode, of_the_day),
            config.mode.key(),
            config.level.as_str(),
            config.spoken,
        );
        this.id = this.saved(created);
        let turn = this.conversation.as_mut().map(Conversation::open);
        this.push_partner(store, turn);
        (this, Some(events))
    }

    /// Reopens a saved chat, with the Partner reading its messages so far. Also returns
    /// its help answers, newest first.
    pub fn resume(
        store: &Store,
        backend: &Backend,
        summary: &ConversationSummary,
        spoken: bool,
    ) -> (Self, Vec<(String, Help)>, Option<Receiver<ChatEvent>>) {
        let (mut this, config, helps) = Self::restore(store, summary, spoken);
        let events = this.start_engine(backend, &config);
        (this, helps, events)
    }

    /// The saved messages, and the config that resumes the engine with them.
    fn restore(store: &Store, summary: &ConversationSummary, spoken: bool) -> (Self, ChatConfig, Vec<(String, Help)>) {
        let level = Level::parse(&summary.level).unwrap_or(Level::A1);
        let mode = summary.topic.as_deref().and_then(Mode::from_key).unwrap_or(Mode::Free);
        let mut this = Self { id: Some(summary.id), tokens: summary.tokens, ..Self::new(&summary.title, level, mode) };

        let turns = store.chat_turns(summary.id);
        let turns = this.saved(turns).unwrap_or_default();
        let mut history = Vec::new();
        let mut helps = Vec::new();
        let mut question: Option<String> = None;
        for turn in turns {
            let kind = match turn.role.as_str() {
                "partner" if !turn.text.is_empty() => {
                    history.push((Speaker::Partner, turn.text.clone()));
                    Kind::Partner { reply: Reply::Done, interrupted: false }
                }
                "learner" => {
                    history.push((Speaker::Learner, turn.text.clone()));
                    Kind::Learner(match turn.feedback.as_deref().and_then(Feedback::from_json) {
                        Some(feedback) => FeedbackState::Ready(Rc::new(Located::new(&turn.text, feedback))),
                        None => FeedbackState::Failed(ChatError::Failed("not checked".into())),
                    })
                }
                "help_question" => {
                    question = Some(turn.text);
                    continue;
                }
                "help_answer" => {
                    if let Some(question) = question.take() {
                        helps.insert(0, (question, help_from_stored(&turn.text)));
                    }
                    continue;
                }
                _ => continue,
            };
            let key = this.next_key();
            this.messages.push(ChatMessage { key, stored: Some(turn.id), turn: None, text: turn.text, kind });
        }

        let config = ChatConfig { spoken, history, ..ChatConfig::new(level, mode) };
        (this, config, helps)
    }

    fn start_engine(&mut self, backend: &Backend, config: &ChatConfig) -> Option<Receiver<ChatEvent>> {
        match Conversation::start(backend, config) {
            Ok((conversation, events)) => {
                self.conversation = Some(conversation);
                Some(events)
            }
            Err(error) => {
                self.start_error = Some(error);
                None
            }
        }
    }

    fn next_key(&mut self) -> u64 {
        self.next_key += 1;
        self.next_key
    }

    /// Keeps a store result, or remembers its error to show.
    fn saved<T>(&mut self, result: store::Result<T>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(err) => {
                self.store_error = Some(format!("Couldn't save the chat: {err}"));
                None
            }
        }
    }

    /// Adds a message, saved first when the chat is, so the order on disk matches the order on screen.
    fn push(&mut self, store: &mut Store, role: &str, text: String, turn: Option<TurnId>, kind: Kind) {
        let stored = self.id.map(|id| store.append_chat_turn(id, role, &text));
        let stored = stored.and_then(|result| self.saved(result));
        let key = self.next_key();
        self.messages.push(ChatMessage { key, stored, turn, text, kind });
    }

    /// Adds an empty Partner message that the reply for `turn` fills in.
    fn push_partner(&mut self, store: &mut Store, turn: Option<TurnId>) {
        let reply = if turn.is_some() { Reply::Pending } else { Reply::Failed(ChatError::Stopped) };
        self.push(store, "partner", String::new(), turn, Kind::Partner { reply, interrupted: false });
    }

    /// Adds a learner message waiting for feedback on `turn`, and the Partner's reply to it.
    fn push_learner(&mut self, store: &mut Store, text: String, turn: TurnId) -> Change {
        self.push(store, "learner", text, Some(turn), Kind::Learner(FeedbackState::Pending));
        self.push_partner(store, Some(turn));
        Change::Added(2)
    }

    /// Adds a finished, unsaved message, for `helpers/screenshots`.
    #[cfg(feature = "screenshots")]
    pub fn push_demo(&mut self, text: &str, kind: Kind) {
        let key = self.next_key();
        self.messages.push(ChatMessage { key, stored: None, turn: None, text: text.to_string(), kind });
    }

    pub fn position(&self, key: u64) -> Option<usize> {
        self.messages.iter().position(|message| message.key == key)
    }

    /// The message waiting on `turn`: the Partner's reply or the learner's message.
    fn find(&self, turn: TurnId, partner: bool) -> Option<usize> {
        self.messages.iter().position(|message| message.turn == Some(turn) && message.is_partner() == partner)
    }

    /// Whether `index` is the newest Partner message, the one the learner waits for.
    pub fn is_latest_partner(&self, index: usize) -> bool {
        self.messages.iter().rposition(ChatMessage::is_partner) == Some(index)
    }

    /// The text of the last finished Partner message before `index`.
    pub fn partner_said(&self, index: usize) -> Option<String> {
        self.messages[..index]
            .iter()
            .rev()
            .find(|message| matches!(message.kind, Kind::Partner { reply: Reply::Done, .. }))
            .map(|message| message.text.clone())
    }

    /// The learner message a Partner reply at `index` answers; `None` for the opening line.
    fn prompt_before(&self, index: usize) -> Option<String> {
        self.messages[..index].iter().rev().find(|message| !message.is_partner()).map(|message| message.text.clone())
    }

    /// Sends a learner message to both roles. `None` without an engine.
    pub fn send(&mut self, store: &mut Store, text: String) -> Option<Change> {
        let partner_said = self.partner_said(self.messages.len());
        let turn = self.conversation.as_mut()?.send(partner_said.as_deref(), &text);
        Some(self.push_learner(store, text, turn))
    }

    /// Asks the Partner again for the failed reply `key`. Returns its index.
    pub fn retry_reply(&mut self, key: u64) -> Option<usize> {
        let index = self.position(key)?;
        let prompt = self.prompt_before(index);
        let conversation = self.conversation.as_mut()?;
        let turn = match prompt {
            Some(text) => conversation.reply(&text),
            None => conversation.open(),
        };
        let message = &mut self.messages[index];
        message.turn = Some(turn);
        message.text.clear();
        message.kind = Kind::Partner { reply: Reply::Pending, interrupted: false };
        Some(index)
    }

    /// Asks the Tutor again to check learner message `key`. Returns its index.
    pub fn retry_feedback(&mut self, key: u64) -> Option<usize> {
        let index = self.position(key)?;
        let partner_said = self.partner_said(index);
        let conversation = self.conversation.as_mut()?;
        let message = &mut self.messages[index];
        message.turn = Some(conversation.check(partner_said.as_deref(), &message.text));
        message.kind = Kind::Learner(FeedbackState::Pending);
        Some(index)
    }

    /// Asks the Tutor how to say `question` in German, and saves the question.
    pub fn ask_help(&mut self, store: &mut Store, question: &str) -> Option<TurnId> {
        let turn = self.conversation.as_mut()?.ask_help(question);
        if let Some(id) = self.id {
            let result = store.append_chat_turn(id, "help_question", question);
            self.saved(result);
        }
        Some(turn)
    }

    /// Saves the answer to a help question.
    pub fn save_help(&mut self, store: &mut Store, help: &Help) {
        if let Some(id) = self.id {
            let result = store.append_chat_turn(id, "help_answer", &help_to_stored(help));
            self.saved(result);
        }
    }

    /// Stops the Partner's reply in progress.
    pub fn interrupt(&self) {
        if let Some(conversation) = &self.conversation {
            conversation.interrupt();
        }
    }

    // ── Events ───────────────────────────────────────────────────────────

    /// [`ChatEvent::ReplyDelta`]: appends to the reply. Returns its index.
    pub fn reply_delta(&mut self, turn: TurnId, text: &str) -> Option<usize> {
        let index = self.find(turn, true)?;
        self.messages[index].text.push_str(text);
        Some(index)
    }

    /// [`ChatEvent::ReplyDone`]: finishes the reply and saves it, or removes it when it's
    /// empty. `talked_over` marks the newest reply interrupted. Also returns whether it
    /// was the newest.
    pub fn reply_done(
        &mut self,
        store: &mut Store,
        turn: TurnId,
        text: &str,
        talked_over: bool,
    ) -> Option<(Change, bool)> {
        let index = self.find(turn, true)?;
        let latest = self.is_latest_partner(index);
        let text = text.trim();
        let change = if text.is_empty() {
            // Stopped before it said anything.
            self.messages.remove(index);
            Change::Removed(index)
        } else {
            let message = &mut self.messages[index];
            message.text = text.to_string();
            message.kind = Kind::Partner { reply: Reply::Done, interrupted: talked_over && latest };
            message.turn = None;
            if let Some(stored) = message.stored {
                let result = store.set_chat_turn_text(stored, text);
                self.saved(result);
            }
            Change::Changed(index)
        };
        self.banner = None;
        Some((change, latest))
    }

    /// [`ChatEvent::Feedback`]: shows the Tutor's feedback, and saves it once it's complete
    /// (`left` 0). Returns the message's index.
    pub fn feedback(&mut self, store: &mut Store, turn: TurnId, feedback: Feedback, left: usize) -> Option<usize> {
        let index = self.find(turn, false)?;
        let message = &mut self.messages[index];
        if left > 0 {
            let located = Rc::new(Located::new(&message.text, feedback));
            message.kind = Kind::Learner(FeedbackState::Explaining { located, left });
            return Some(index);
        }
        let issues = stored_issues(&feedback);
        let json = feedback.to_json();
        message.kind = Kind::Learner(FeedbackState::Ready(Rc::new(Located::new(&message.text, feedback))));
        message.turn = None;
        if let Some(stored) = message.stored {
            let result = store.set_chat_feedback(stored, &json, &issues);
            self.saved(result);
        }
        Some(index)
    }

    /// [`ChatEvent::TurnFailed`]: marks the reply or the feedback failed, and notes a problem
    /// with the whole chat. Returns the message's index; `None` for a turn with no message,
    /// e.g. a help question.
    pub fn turn_failed(&mut self, turn: TurnId, role: Role, error: ChatError) -> Option<usize> {
        // What stops every turn, not just this one, until it's fixed.
        if matches!(error, ChatError::ModelMissing | ChatError::LoadFailed(_) | ChatError::OutOfCredit { .. })
            || error.needs_settings()
        {
            self.banner = Some(error.clone());
        }
        let index = self.find(turn, role == Role::Partner)?;
        let message = &mut self.messages[index];
        message.kind = match role {
            Role::Partner => Kind::Partner { reply: Reply::Failed(error), interrupted: false },
            Role::Tutor => Kind::Learner(FeedbackState::Failed(error)),
        };
        message.turn = None;
        Some(index)
    }

    /// [`ChatEvent::Usage`]: adds a cloud model's tokens to the chat's count, and saves it.
    pub fn used(&mut self, store: &mut Store, usage: Usage) {
        let tokens = Tokens { input: usage.input, output: usage.output };
        self.tokens = Tokens { input: self.tokens.input + tokens.input, output: self.tokens.output + tokens.output };
        if let Some(id) = self.id {
            let result = store.add_chat_tokens(id, tokens);
            self.saved(result);
        }
    }

    /// [`ChatEvent::Status`]. Returns whether it changed.
    pub fn set_status(&mut self, status: Status) -> bool {
        let changed = status != self.status;
        self.status = status;
        changed
    }
}

/// The `mode` column of `conversations`.
fn stored_mode(mode: Mode, of_the_day: bool) -> &'static str {
    match mode {
        _ if of_the_day => "of_the_day",
        Mode::Free => "free",
        Mode::Topic(_) => "topic",
        Mode::RolePlay(_) => "role_play",
    }
}

/// The feedback's issues as `chat_issues` rows.
fn stored_issues(feedback: &Feedback) -> Vec<ChatIssue> {
    feedback
        .issues
        .iter()
        .map(|issue| ChatIssue {
            original: issue.original.clone(),
            suggestion: issue.suggestion.clone(),
            category: issue.category.as_str().to_string(),
            severity: issue.severity.as_str().to_string(),
            explanation_de: issue.explanation_de.clone(),
            explanation_en: issue.explanation_en.clone(),
            lemma: issue.lemma.clone(),
        })
        .collect()
}

/// Help answers are stored as JSON: `german`, `note_en` (and `note_de` in older chats).
fn help_to_stored(help: &Help) -> String {
    serde_json::json!({ "german": help.german, "note_en": help.note_en }).to_string()
}

fn help_from_stored(text: &str) -> Help {
    let value: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    let field = |name: &str| value.get(name).and_then(|v| v.as_str()).map(str::to_string);
    Help { german: field("german").unwrap_or_else(|| text.to_string()), note_en: field("note_en") }
}

#[cfg(test)]
#[path = "transcript_tests.rs"]
mod tests;
