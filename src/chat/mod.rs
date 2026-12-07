//! The conversation engine: a German chat partner plus a tutor that corrects
//! the learner, both driven through a coding-agent CLI (a [`provider`]). No GPUI
//! and no SQL, so the voice feature can reuse it as is. See `docs/design/chat.md`.
//!
//! Each [`Conversation`] runs two long-lived CLI processes:
//!
//! - the **Partner** converses and streams its reply as plain text;
//! - the **Tutor** returns schema-validated [`Feedback`] on every learner message,
//!   and answers "Wie sagt man…?" questions.
//!
//! Results arrive as [`ChatEvent`]s on the channel returned by [`Conversation::start`].
//! Each process has a FIFO of pending turns; the CLI answers them in order.

pub mod feedback;
mod process;
pub mod prompts;
pub mod provider;
pub mod transcript;

use std::collections::VecDeque;
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_channel::{Receiver, Sender};

use crate::content::{self, Level, Scenario, Topic};
pub use feedback::{Category, Feedback, Help, Issue, Located, Severity, Verdict};
use feedback::{TutorOutput, parse_tutor_output};
use process::{Output, Process};
use provider::{Backend, ProviderEvent, RoleSpec, TurnEnd};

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

/// The provider's session ids, for resuming.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionIds {
    pub partner: Option<String>,
    pub tutor: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ChatConfig {
    pub level: Level,
    pub mode: Mode,
    /// Error categories the Partner should steer the conversation towards.
    pub focus: Vec<Category>,
    /// The voice feature: spoken replies, transcribed input.
    pub spoken: bool,
    /// Sessions to resume; `None` starts a new one.
    pub sessions: SessionIds,
    /// The conversation so far. Seeds a new Partner session when there's none to resume.
    pub history: Vec<(Speaker, String)>,
}

impl ChatConfig {
    pub fn new(level: Level, mode: Mode) -> Self {
        Self { level, mode, focus: Vec::new(), spoken: false, sessions: SessionIds::default(), history: Vec::new() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ChatError {
    /// The provider's CLI isn't installed.
    CliMissing,
    NotLoggedIn,
    /// Usage limit reached; `resets_at` in Unix seconds.
    RateLimited {
        resets_at: Option<i64>,
    },
    Overloaded,
    ProcessExited,
    Failed(String),
}

impl fmt::Display for ChatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChatError::CliMissing => write!(f, "The provider isn't installed; see Settings › Providers."),
            ChatError::NotLoggedIn => write!(f, "The provider isn't signed in."),
            ChatError::RateLimited { .. } => write!(f, "Usage limit reached."),
            ChatError::Overloaded => write!(f, "The model is overloaded right now."),
            ChatError::ProcessExited => write!(f, "The provider stopped unexpectedly."),
            ChatError::Failed(reason) => write!(f, "Something went wrong ({reason})."),
        }
    }
}

/// Connection state worth showing, separate from any one turn.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Ok,
    /// The CLI is retrying an API call.
    Retrying,
    RateLimited {
        resets_at: Option<i64>,
    },
}

#[derive(Clone, Debug)]
pub enum ChatEvent {
    /// A role's session id, to store for resuming.
    Session {
        role: Role,
        id: String,
    },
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
    Feedback {
        turn: TurnId,
        feedback: Feedback,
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

/// One running conversation. Dropping it stops both processes.
pub struct Conversation {
    partner: Arc<RoleProcess>,
    tutor: Arc<RoleProcess>,
    next_turn: TurnId,
}

impl Conversation {
    /// Starts both processes, so the CLI's startup time is hidden while the learner reads.
    pub fn start(backend: &Backend, config: &ChatConfig) -> Result<(Self, Receiver<ChatEvent>), ChatError> {
        let binary = backend.binary().ok_or(ChatError::CliMissing)?;
        let workdir = process::workdir().map_err(|err| ChatError::Failed(err.to_string()))?;
        Self::start_with(backend, binary, workdir, config)
    }

    fn start_with(
        backend: &Backend,
        binary: PathBuf,
        workdir: PathBuf,
        config: &ChatConfig,
    ) -> Result<(Self, Receiver<ChatEvent>), ChatError> {
        let (events, receiver) = async_channel::unbounded();
        let partner = RoleSpec { system_prompt: prompts::partner(config), schema: None, stream: true };
        let tutor =
            RoleSpec { system_prompt: prompts::tutor(config), schema: Some(prompts::TUTOR_SCHEMA), stream: false };

        let role = |role, spec, session: &Option<String>| {
            Arc::new(RoleProcess {
                role,
                backend: backend.clone(),
                binary: binary.clone(),
                workdir: workdir.clone(),
                spec,
                events: events.clone(),
                state: Mutex::new(RoleState { session_id: session.clone(), ..RoleState::default() }),
            })
        };
        let conversation = Self {
            partner: role(Role::Partner, partner, &config.sessions.partner),
            tutor: role(Role::Tutor, tutor, &config.sessions.tutor),
            next_turn: 1,
        };
        conversation.partner.warm_up()?;
        conversation.tutor.warm_up()?;
        Ok((conversation, receiver))
    }

    fn user_message(&self, text: &str) -> String {
        self.partner.backend.provider.user_message(text)
    }

    fn next_turn(&mut self) -> TurnId {
        self.next_turn += 1;
        self.next_turn - 1
    }

    /// Asks the Partner for the opening line of a new chat.
    pub fn open(&mut self) -> TurnId {
        let turn = self.next_turn();
        self.partner.send(turn, self.user_message(prompts::OPENING));
        turn
    }

    /// Sends a learner message to both roles under one turn id. `partner_said`
    /// is the Partner's previous line, which gives the Tutor context.
    pub fn send(&mut self, partner_said: Option<&str>, text: &str) -> TurnId {
        let turn = self.next_turn();
        self.partner.send(turn, self.user_message(text));
        self.tutor.send(turn, self.user_message(&prompts::check_request(partner_said, text)));
        turn
    }

    /// Asks the Partner alone to reply to `text`, e.g. to retry a failed reply.
    pub fn reply(&mut self, text: &str) -> TurnId {
        let turn = self.next_turn();
        self.partner.send(turn, self.user_message(text));
        turn
    }

    /// Asks the Tutor alone to check a learner message, e.g. to retry failed feedback.
    pub fn check(&mut self, partner_said: Option<&str>, text: &str) -> TurnId {
        let turn = self.next_turn();
        self.tutor.send(turn, self.user_message(&prompts::check_request(partner_said, text)));
        turn
    }

    /// Asks the Tutor how to say `english` in German.
    pub fn ask_help(&mut self, english: &str) -> TurnId {
        let turn = self.next_turn();
        self.tutor.send(turn, self.user_message(&prompts::help_request(english)));
        turn
    }

    /// Stops the Partner's reply in progress. It ends with [`ChatEvent::ReplyDone`] and the partial text.
    pub fn interrupt(&self) {
        self.partner.interrupt();
    }

    /// Whether the Partner has replies still to come.
    pub fn is_replying(&self) -> bool {
        !self.partner.lock().pending.is_empty()
    }
}

/// One role's CLI process, shared with its reader thread.
struct RoleProcess {
    role: Role,
    backend: Backend,
    binary: PathBuf,
    workdir: PathBuf,
    spec: RoleSpec,
    events: Sender<ChatEvent>,
    state: Mutex<RoleState>,
}

#[derive(Default)]
struct RoleState {
    process: Option<Process>,
    /// Bumped on every spawn, so output from an earlier process is ignored.
    generation: u64,
    session_id: Option<String>,
    /// The current process was started resuming a session.
    resumed: bool,
    /// The current process has sent [`ProviderEvent::Started`], so its session loaded.
    initialised: bool,
    /// Turns sent and not answered yet, oldest first, with the stdin line to replay after a respawn.
    pending: VecDeque<(TurnId, String)>,
    /// The Partner's reply so far.
    reply: String,
    /// An error reported during the current turn, for its result.
    error: Option<ChatError>,
    interrupted: bool,
}

impl RoleProcess {
    fn lock(&self) -> std::sync::MutexGuard<'_, RoleState> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn emit(&self, event: ChatEvent) {
        // Unbounded, and a closed channel just means nobody listens any more.
        let _ = self.events.try_send(event);
    }

    fn warm_up(self: &Arc<Self>) -> Result<(), ChatError> {
        let mut state = self.lock();
        self.spawn_and_replay(&mut state)
    }

    fn send(self: &Arc<Self>, turn: TurnId, line: String) {
        let mut state = self.lock();
        state.pending.push_back((turn, line.clone()));
        let running = state.process.as_mut().is_some_and(Process::is_running);
        let result = if running {
            let process = state.process.as_mut().expect("checked above");
            process.write_line(&line).map_err(|_| ChatError::ProcessExited)
        } else {
            self.spawn_and_replay(&mut state)
        };
        if let Err(error) = result {
            self.fail_pending(&mut state, error);
        }
    }

    fn interrupt(&self) {
        let mut state = self.lock();
        let Some(&(turn, _)) = state.pending.front() else { return };
        state.interrupted = true;
        let line = self.backend.provider.interrupt(&format!("interrupt-{turn}"));
        if let Some(process) = state.process.as_mut() {
            let _ = process.write_line(&line);
        }
    }

    /// Starts a new process (resuming the session if there is one) and writes every pending turn to it.
    fn spawn_and_replay(self: &Arc<Self>, state: &mut RoleState) -> Result<(), ChatError> {
        state.process = None;
        state.generation += 1;
        state.initialised = false;
        state.reply.clear();
        state.error = None;
        state.interrupted = false;

        state.resumed = state.session_id.is_some();
        let provider = self.backend.provider;
        let args = provider.args(&self.spec, &self.backend.settings, state.session_id.as_deref());

        let generation = state.generation;
        let this = Arc::downgrade(self);
        let mut process = Process::spawn(provider, &self.binary, &args, &self.workdir, move |output| {
            if let Some(this) = this.upgrade() {
                this.on_output(generation, output);
            }
        })
        .map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => ChatError::CliMissing,
            _ => ChatError::Failed(err.to_string()),
        })?;
        for (_, line) in &state.pending {
            process.write_line(line).map_err(|_| ChatError::ProcessExited)?;
        }
        state.process = Some(process);
        Ok(())
    }

    fn fail_pending(&self, state: &mut RoleState, error: ChatError) {
        for (turn, _) in state.pending.drain(..) {
            self.emit(ChatEvent::TurnFailed { turn, role: self.role, error: error.clone() });
        }
    }

    /// Runs on the reader thread.
    fn on_output(self: &Arc<Self>, generation: u64, output: Output) {
        let mut state = self.lock();
        if generation != state.generation {
            return;
        }
        match output {
            Output::Exited => {
                state.process = None;
                let error = state.error.take().unwrap_or(ChatError::ProcessExited);
                self.fail_pending(&mut state, error);
            }
            Output::Event(ProviderEvent::Started { session }) => {
                state.initialised = true;
                if let Some(id) = session
                    && state.session_id.as_ref() != Some(&id)
                {
                    state.session_id = Some(id.clone());
                    self.emit(ChatEvent::Session { role: self.role, id });
                }
            }
            Output::Event(ProviderEvent::Retrying) => self.emit(ChatEvent::Status(Status::Retrying)),
            Output::Event(ProviderEvent::TextDelta(text)) => {
                if let Some(&(turn, _)) = state.pending.front() {
                    state.reply.push_str(&text);
                    self.emit(ChatEvent::ReplyDelta { turn, text });
                }
            }
            Output::Event(ProviderEvent::Error(error)) => {
                if let ChatError::RateLimited { resets_at } = error {
                    self.emit(ChatEvent::Status(Status::RateLimited { resets_at }));
                }
                state.error = Some(error);
            }
            Output::Event(ProviderEvent::TurnEnd(end)) => self.finish_turn(&mut state, end),
        }
    }

    fn finish_turn(self: &Arc<Self>, state: &mut RoleState, end: TurnEnd) {
        if state.resumed && !state.initialised {
            // Resuming failed (the session file is gone): start a fresh
            // session, seeded from the history, and replay what's pending.
            state.session_id = None;
            if let Err(error) = self.spawn_and_replay(state) {
                self.fail_pending(state, error);
            }
            return;
        }

        let Some((turn, _)) = state.pending.pop_front() else { return };
        let reply = std::mem::take(&mut state.reply);
        let error = state.error.take();
        let interrupted = std::mem::take(&mut state.interrupted);

        let event = if end.success {
            self.emit(ChatEvent::Status(Status::Ok));
            match self.role {
                Role::Partner => ChatEvent::ReplyDone { turn, text: end.text.unwrap_or(reply) },
                Role::Tutor => {
                    match end.structured.ok_or_else(|| "no structured output".to_string()).and_then(parse_tutor_output)
                    {
                        Ok(TutorOutput::Feedback(feedback)) => ChatEvent::Feedback { turn, feedback },
                        Ok(TutorOutput::Help(help)) => ChatEvent::Help { turn, help },
                        Err(reason) => {
                            ChatEvent::TurnFailed { turn, role: self.role, error: ChatError::Failed(reason) }
                        }
                    }
                }
            }
        } else if interrupted && self.role == Role::Partner {
            ChatEvent::ReplyDone { turn, text: reply }
        } else {
            ChatEvent::TurnFailed { turn, role: self.role, error: error.unwrap_or(ChatError::Failed(end.reason)) }
        };
        self.emit(event);
    }
}

#[cfg(test)]
mod tests;
