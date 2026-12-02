//! One open voice chat: the turns, a footer that follows the turn's phase, and
//! the toolbar (pace, voice, listening practice, corrections).
//!
//! The view owns the chat engine (spoken mode), a `SpeechState` that records
//! with GPUI Kit's microphone and transcribes with Parakeet, the voice, and the
//! player. [`Phase::on`] decides what each key or event does; this view
//! performs the effects and saves every turn to the `Store`, like the text chat.
//!
//! Keyboard: hold Space to talk (also to re-record or to interrupt the Partner),
//! Enter sends the transcript, Esc cancels, discards or stops.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _,
    alert::Alert,
    bubble::{Bubble, BubbleContent, BubbleVariant},
    button::{Button, ButtonGroup, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    message::{Message, MessageAlignment, MessageContent, MessageFooter},
    message_scroller::{MessageScroller, MessageScrollerState},
    speech::{SpeechError, SpeechEvent, SpeechState, SpeechWaveform},
    spinner::Spinner,
    switch::Switch,
    tag::Tag,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{VoiceSettings, installed_voices, models_root};
use crate::chat::{
    ChatConfig, ChatError, ChatEvent, Conversation, Feedback, Mode, Role, SessionIds, Speaker, Status, TurnId,
};
use crate::content::Level;
use crate::store::{self, ChatIssue, Store};
use crate::ui::chat::feedback::{self, Located};
use crate::ui::chat::{ChatSettings, ConversationEvent, Opening, goal, rate_limit_text};
use crate::ui::kit;
use crate::voice::models::Model;
use crate::voice::player::{Clip, Player};
use crate::voice::stt::{ParakeetRecognizer, SharedTranscriber, Transcriber};
use crate::voice::timing;
use crate::voice::tts::{Pace, Synthesizer};
use crate::voice::turn::{Effect, Input as TurnInput, Phase};

const CONTEXT: &str = "VoiceChat";

const PANEL_WIDTH: Pixels = px(340.);

/// System Settings › Privacy & Security › Microphone.
const MICROPHONE_SETTINGS: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone";

pub(super) fn init(_: &mut App) {}

enum Reply {
    /// The Partner is still writing it.
    Pending,
    Done,
    Failed(ChatError),
}

enum FeedbackState {
    Pending,
    Ready(Rc<Located>),
    Failed,
}

enum Kind {
    Partner { reply: Reply, interrupted: bool },
    Learner(FeedbackState),
}

struct VoiceMessage {
    /// Element identity within this view.
    key: u64,
    /// Row in `chat_turns`.
    stored: Option<i64>,
    turn: Option<TurnId>,
    text: String,
    kind: Kind,
}

impl VoiceMessage {
    fn is_partner(&self) -> bool {
        matches!(self.kind, Kind::Partner { .. })
    }
}

/// What a model load is doing.
enum Load<T> {
    Loading,
    Ready(T),
    Failed(String),
}

pub struct VoiceView {
    focus_handle: FocusHandle,
    /// Row in `conversations`.
    id: Option<i64>,
    title: String,
    level: Level,
    goal: Option<String>,
    conversation: Option<Conversation>,
    start_error: Option<ChatError>,
    messages: Vec<VoiceMessage>,
    next_key: u64,
    phase: Phase,
    speech: Entity<SpeechState>,
    transcriber: SharedTranscriber,
    stt_load: Load<()>,
    /// The loaded voice and its id.
    voice: Load<(&'static str, Arc<Synthesizer>)>,
    player: Player,
    /// Synthesised replies, by message key and pace label, for replays.
    clips: HashMap<(u64, &'static str), Arc<Clip>>,
    /// The Partner message being spoken, or waiting for the voice to load.
    speaking: Option<u64>,
    /// What [`Effect::SpeakReplay`] plays next.
    replay: Option<(u64, Pace)>,
    review: Entity<InputState>,
    /// A short note in the footer, e.g. "Didn't catch that".
    notice: Option<SharedString>,
    mic_error: Option<SpeechError>,
    show_corrections: bool,
    status: Status,
    banner: Option<ChatError>,
    store_error: Option<SharedString>,
    scroller: Entity<MessageScrollerState>,
    _events: Option<Task<()>>,
    _loads: Vec<Task<()>>,
    _playback: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ConversationEvent> for VoiceView {}

impl VoiceView {
    pub fn new(opening: Opening, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::build(window, cx);
        this.load_transcriber(cx);
        this.load_voice(cx);
        match opening {
            Opening::New { config, of_the_day } => this.start_new(config, of_the_day, cx),
            Opening::Resume(summary) => this.resume(summary, cx),
        }
        this.scroller.update(cx, |state, cx| state.reset(this.messages.len(), cx));
        this
    }

    /// The view with nothing loaded and nothing started.
    fn build(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let transcriber: SharedTranscriber = Default::default();
        let recognizer = ParakeetRecognizer::new(transcriber.clone());
        let speech = cx.new(|cx| {
            let state = SpeechState::new(cx).recognizer(recognizer).system_fallback(false);
            #[cfg(feature = "screenshots")]
            let state = match cx.try_global::<crate::voice::stt::TestInput>() {
                Some(input) => state.input(input.clone()),
                None => state,
            };
            state
        });
        let review = cx.new(|cx| InputState::new(window, cx).placeholder("What you said"));
        let subscriptions = vec![
            cx.subscribe_in(&speech, window, Self::on_speech),
            cx.subscribe_in(&review, window, |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.input(TurnInput::Send, window, cx);
                }
            }),
        ];

        let mut this = Self {
            focus_handle: cx.focus_handle(),
            id: None,
            title: String::new(),
            level: Level::A1,
            goal: None,
            conversation: None,
            start_error: None,
            messages: Vec::new(),
            next_key: 0,
            phase: Phase::Idle,
            speech,
            transcriber,
            stt_load: Load::Loading,
            voice: Load::Loading,
            player: Player::default(),
            clips: HashMap::new(),
            speaking: None,
            replay: None,
            review,
            notice: None,
            mic_error: None,
            show_corrections: false,
            status: Status::Ok,
            banner: None,
            store_error: None,
            scroller: cx.new(|cx| MessageScrollerState::new(0, cx)),
            _events: None,
            _loads: Vec::new(),
            _playback: None,
            _subscriptions: subscriptions,
        };
        let observe = cx.observe(&this.scroller, |_, _, cx| cx.notify());
        this._subscriptions.push(observe);
        this.focus_handle.focus(window, cx);
        this
    }

    /// A café role-play with one corrected turn, for `examples/screenshots.rs`.
    /// Runs no engine and loads no models.
    #[cfg(feature = "screenshots")]
    pub fn demo(phase: Phase, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::build(window, cx);
        let cafe = crate::content::get().scenario("cafe").map(Mode::RolePlay).unwrap_or(Mode::Free);
        this.title = cafe.title().to_string();
        this.goal = goal(cafe);
        this.stt_load = Load::Ready(());
        let feedback = Feedback::from_json(
            r#"{"corrected":"Ich möchte einen Kaffee, bitte.","issues":[{"original":"ein","suggestion":"einen",
            "category":"case","severity":"error","lemma":"Kaffee",
            "explanation_de":"„möchten“ braucht den Akkusativ: der Kaffee → einen Kaffee.",
            "explanation_en":"„möchten“ takes the accusative: der Kaffee → einen Kaffee."}]}"#,
        )
        .expect("demo feedback");
        let learner = "Ich möchte ein Kaffee, bitte.";
        let turns = [
            ("Guten Tag! Was darf ich Ihnen bringen?", None),
            (learner, Some(FeedbackState::Ready(Rc::new(Located::new(learner, feedback))))),
            ("Gern! Möchten Sie auch ein Stück Kuchen dazu?", None),
        ];
        for (text, state) in turns {
            let key = this.next_key();
            let kind = match state {
                Some(state) => Kind::Learner(state),
                None => Kind::Partner { reply: Reply::Done, interrupted: false },
            };
            this.messages.push(VoiceMessage { key, stored: None, turn: None, text: text.to_string(), kind });
        }
        this.phase = phase;
        match phase {
            Phase::Review => this
                .review
                .update(cx, |review, cx| review.set_value("Ja, und ein Stück Apfelkuchen, bitte.", window, cx)),
            Phase::Speaking => this.speaking = Some(this.next_key),
            _ => {}
        }
        this.scroller.update(cx, |state, cx| state.reset(this.messages.len(), cx));
        this
    }

    // ── Models ───────────────────────────────────────────────────────────

    fn load_transcriber(&mut self, cx: &mut Context<Self>) {
        let root = models_root(cx);
        self._loads.push(cx.spawn(async move |this, cx| {
            let start = Instant::now();
            let loaded = cx.background_spawn(async move { Transcriber::load(&root) }).await;
            timing::log_span("stt load", start);
            let _ = this.update(cx, |this, cx| {
                match loaded {
                    Ok(transcriber) => {
                        *this.transcriber.borrow_mut() = Some(Arc::new(transcriber));
                        this.stt_load = Load::Ready(());
                    }
                    Err(error) => this.stt_load = Load::Failed(error),
                }
                cx.notify();
            });
        }));
    }

    /// Loads the voice chosen in the settings, falling back to any installed voice.
    fn load_voice(&mut self, cx: &mut Context<Self>) {
        let wanted = cx.global::<VoiceSettings>().voice;
        let installed = installed_voices(cx);
        let Some(model) = installed.iter().find(|voice| voice.id == wanted).or(installed.first()).copied() else {
            self.voice = Load::Failed("No voice is installed.".into());
            return;
        };
        if matches!(&self.voice, Load::Ready((id, _)) if *id == model.id) {
            return;
        }
        self.voice = Load::Loading;
        self.clips.clear();
        let root = models_root(cx);
        self._loads.push(cx.spawn(async move |this, cx| {
            let start = Instant::now();
            let loaded = cx.background_spawn(async move { Synthesizer::load(model, &root) }).await;
            timing::log_span("tts load", start);
            let _ = this.update(cx, |this, cx| {
                this.voice = match loaded {
                    Ok(synthesizer) => Load::Ready((model.id, Arc::new(synthesizer))),
                    Err(error) => Load::Failed(error),
                };
                // A reply that arrived while the voice was loading.
                if let Some(key) = this.speaking.filter(|_| this.phase == Phase::Speaking) {
                    this.play(key, cx.global::<VoiceSettings>().pace, cx);
                }
                cx.notify();
            });
        }));
    }

    fn choose_voice(&mut self, voice: &'static Model, cx: &mut Context<Self>) {
        cx.global_mut::<VoiceSettings>().voice = voice.id;
        self.load_voice(cx);
        cx.notify();
    }

    // ── The chat engine (as in the text chat) ────────────────────────────

    fn start_new(&mut self, config: ChatConfig, of_the_day: bool, cx: &mut Context<Self>) {
        let config = ChatConfig { spoken: true, ..config };
        self.title = config.mode.title().to_string();
        self.level = config.level;
        self.goal = goal(config.mode);
        let mode = match config.mode {
            _ if of_the_day => "of_the_day",
            Mode::Free => "free",
            Mode::Topic(_) => "topic",
            Mode::RolePlay(_) => "role_play",
        };
        if !self.start_engine(&config, cx) {
            return;
        }
        let created = cx.global_mut::<Store>().create_conversation(
            &self.title,
            mode,
            config.mode.key(),
            config.level.as_str(),
            true,
        );
        self.id = self.saved(created);
        let turn = self.conversation.as_mut().map(Conversation::open);
        self.push_partner(turn, cx);
        // The Partner speaks first.
        self.phase = Phase::Waiting;
    }

    fn resume(&mut self, summary: store::ConversationSummary, cx: &mut Context<Self>) {
        self.id = Some(summary.id);
        self.title = summary.title.clone();
        self.level = Level::parse(&summary.level).unwrap_or(Level::A1);
        let mode = summary.topic.as_deref().and_then(Mode::from_key).unwrap_or(Mode::Free);
        self.goal = goal(mode);

        let turns = cx.global::<Store>().chat_turns(summary.id);
        let turns = self.saved(turns).unwrap_or_default();
        let mut history = Vec::new();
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
                        None => FeedbackState::Failed,
                    })
                }
                _ => continue,
            };
            let key = self.next_key();
            self.messages.push(VoiceMessage { key, stored: Some(turn.id), turn: None, text: turn.text, kind });
        }

        let config = ChatConfig {
            spoken: true,
            sessions: SessionIds { partner: summary.partner_session, tutor: summary.tutor_session },
            history,
            ..ChatConfig::new(self.level, mode)
        };
        self.start_engine(&config, cx);
    }

    fn start_engine(&mut self, config: &ChatConfig, cx: &mut Context<Self>) -> bool {
        match Conversation::start(config) {
            Ok((conversation, events)) => {
                self.conversation = Some(conversation);
                self._events = Some(cx.spawn(async move |this, cx| {
                    while let Ok(event) = events.recv().await {
                        if this.update(cx, |this, cx| this.on_event(event, cx)).is_err() {
                            break;
                        }
                    }
                }));
                true
            }
            Err(error) => {
                self.start_error = Some(error);
                false
            }
        }
    }

    fn next_key(&mut self) -> u64 {
        self.next_key += 1;
        self.next_key
    }

    fn saved<T>(&mut self, result: store::Result<T>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(err) => {
                self.store_error = Some(format!("Couldn't save the chat: {err}").into());
                None
            }
        }
    }

    fn push_partner(&mut self, turn: Option<TurnId>, cx: &mut Context<Self>) {
        // Saved now, so the order on disk matches the order on screen.
        let stored = self.id.map(|id| cx.global_mut::<Store>().append_chat_turn(id, "partner", ""));
        let stored = stored.and_then(|result| self.saved(result));
        let key = self.next_key();
        let reply = if turn.is_some() { Reply::Pending } else { Reply::Failed(ChatError::ProcessExited) };
        self.messages.push(VoiceMessage {
            key,
            stored,
            turn,
            text: String::new(),
            kind: Kind::Partner { reply, interrupted: false },
        });
        self.scroller.update(cx, |state, cx| {
            let _ = state.append(1, cx);
        });
    }

    fn partner_said(&self, index: usize) -> Option<String> {
        self.messages[..index]
            .iter()
            .rev()
            .find(|message| matches!(message.kind, Kind::Partner { reply: Reply::Done, .. }))
            .map(|message| message.text.clone())
    }

    fn is_rate_limited(&self) -> bool {
        matches!(self.status, Status::RateLimited { .. })
    }

    fn find(&self, turn: TurnId, partner: bool) -> Option<usize> {
        self.messages.iter().position(|message| message.turn == Some(turn) && message.is_partner() == partner)
    }

    fn remeasure(&mut self, index: usize, cx: &mut Context<Self>) {
        self.scroller.update(cx, |state, cx| {
            let _ = state.remeasure_items(index..index + 1, cx);
        });
        cx.notify();
    }

    fn remeasure_key(&mut self, key: u64, cx: &mut Context<Self>) {
        if let Some(index) = self.messages.iter().position(|message| message.key == key) {
            self.remeasure(index, cx);
        }
    }

    /// Whether `index` is the newest Partner message, the one the learner waits for.
    fn is_latest_partner(&self, index: usize) -> bool {
        self.messages.iter().rposition(VoiceMessage::is_partner) == Some(index)
    }

    fn on_event(&mut self, event: ChatEvent, cx: &mut Context<Self>) {
        match event {
            ChatEvent::Session { role, id } => {
                if let Some(conversation) = self.id {
                    let (partner, tutor) = match role {
                        Role::Partner => (Some(id.as_str()), None),
                        Role::Tutor => (None, Some(id.as_str())),
                    };
                    let result = cx.global_mut::<Store>().set_chat_sessions(conversation, partner, tutor);
                    self.saved(result);
                }
            }
            // The reply is spoken once complete; until then the bubble shows "…".
            ChatEvent::ReplyDelta { .. } => {}
            ChatEvent::ReplyDone { turn, text } => {
                let Some(index) = self.find(turn, true) else { return };
                let latest = self.is_latest_partner(index);
                let text = text.trim().to_string();
                let empty = text.is_empty();
                if empty {
                    // Stopped before it said anything.
                    self.messages.remove(index);
                    self.scroller.update(cx, |state, cx| {
                        let _ = state.splice(index..index + 1, 0, cx);
                    });
                } else {
                    // Still pending here means the learner talked over it: keep it, don't speak it.
                    let interrupted = self.phase != Phase::Waiting && latest;
                    let message = &mut self.messages[index];
                    message.text = text.clone();
                    message.kind = Kind::Partner { reply: Reply::Done, interrupted };
                    message.turn = None;
                    if let Some(stored) = message.stored {
                        let result = cx.global_mut::<Store>().set_chat_turn_text(stored, &text);
                        self.saved(result);
                    }
                    self.remeasure(index, cx);
                }
                self.banner = None;
                if latest {
                    self.feed(TurnInput::ReplyDone { empty }, cx);
                }
                cx.notify();
            }
            ChatEvent::Feedback { turn, feedback } => {
                let Some(index) = self.find(turn, false) else { return };
                let message = &mut self.messages[index];
                let issues: Vec<ChatIssue> = feedback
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
                    .collect();
                let json = feedback.to_json();
                message.kind = Kind::Learner(FeedbackState::Ready(Rc::new(Located::new(&message.text, feedback))));
                message.turn = None;
                if let Some(stored) = message.stored {
                    let result = cx.global_mut::<Store>().set_chat_feedback(stored, &json, &issues);
                    self.saved(result);
                }
                self.remeasure(index, cx);
            }
            ChatEvent::Help { .. } => {}
            ChatEvent::TurnFailed { turn, role, error } => {
                if matches!(error, ChatError::NotLoggedIn | ChatError::CliMissing) {
                    self.banner = Some(error.clone());
                }
                if let ChatError::RateLimited { resets_at } = error {
                    self.status = Status::RateLimited { resets_at };
                }
                match role {
                    Role::Partner => {
                        if let Some(index) = self.find(turn, true) {
                            let latest = self.is_latest_partner(index);
                            self.messages[index].kind =
                                Kind::Partner { reply: Reply::Failed(error), interrupted: false };
                            self.messages[index].turn = None;
                            self.remeasure(index, cx);
                            if latest {
                                self.feed(TurnInput::ReplyFailed, cx);
                            }
                        }
                    }
                    Role::Tutor => {
                        if let Some(index) = self.find(turn, false) {
                            self.messages[index].kind = Kind::Learner(FeedbackState::Failed);
                            self.messages[index].turn = None;
                            self.remeasure(index, cx);
                        }
                    }
                }
                cx.notify();
            }
            ChatEvent::Status(status) => {
                if status != self.status {
                    self.status = status;
                    cx.notify();
                }
            }
        }
    }

    fn retry_reply(&mut self, key: u64, cx: &mut Context<Self>) {
        let Some(index) = self.messages.iter().position(|message| message.key == key) else { return };
        let prompt = self.messages[..index].iter().rev().find(|message| !message.is_partner()).map(|m| m.text.clone());
        let Some(conversation) = self.conversation.as_mut() else { return };
        let turn = match prompt {
            Some(text) => conversation.reply(&text),
            None => conversation.open(),
        };
        let message = &mut self.messages[index];
        message.turn = Some(turn);
        message.text.clear();
        message.kind = Kind::Partner { reply: Reply::Pending, interrupted: false };
        if self.phase == Phase::Idle && self.is_latest_partner(index) {
            self.phase = Phase::Waiting;
        }
        self.remeasure(index, cx);
    }

    fn retry_feedback(&mut self, key: u64, cx: &mut Context<Self>) {
        let Some(index) = self.messages.iter().position(|message| message.key == key) else { return };
        let partner_said = self.partner_said(index);
        let Some(conversation) = self.conversation.as_mut() else { return };
        let message = &mut self.messages[index];
        message.turn = Some(conversation.check(partner_said.as_deref(), &message.text));
        message.kind = Kind::Learner(FeedbackState::Pending);
        self.remeasure(index, cx);
    }

    // ── The turn ─────────────────────────────────────────────────────────

    /// Feeds `input` to the state machine and performs its effects.
    fn feed(&mut self, input: TurnInput, cx: &mut Context<Self>) -> bool {
        let (phase, effects) = self.phase.on(input);
        let changed = phase != self.phase || !effects.is_empty();
        self.phase = phase;
        for effect in effects {
            self.perform(effect, cx);
        }
        if changed {
            cx.notify();
        }
        changed
    }

    /// Like [`Self::feed`], for inputs whose effects need the window.
    fn input(&mut self, input: TurnInput, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if input == TurnInput::Send && !self.can_send(cx) {
            return false;
        }
        let discard = matches!(self.phase, Phase::Review) && matches!(input, TurnInput::Talk | TurnInput::Escape);
        let send = self.phase == Phase::Review && input == TurnInput::Send;
        if send {
            self.send(cx);
        }
        let changed = self.feed(input, cx);
        if discard || send {
            self.review.update(cx, |review, cx| review.set_value("", window, cx));
            self.focus_handle.focus(window, cx);
        }
        changed
    }

    fn perform(&mut self, effect: Effect, cx: &mut Context<Self>) {
        match effect {
            Effect::StartRecording => {
                self.notice = None;
                self.mic_error = None;
                self.speech.update(cx, |speech, cx| speech.start(cx));
            }
            Effect::StopRecording => self.speech.update(cx, |speech, cx| speech.stop(cx)),
            Effect::CancelRecording => self.speech.update(cx, |speech, cx| speech.cancel(cx)),
            // The view clears the field; it needs the window.
            Effect::Discard => {}
            Effect::NothingHeard => self.notice = Some("Didn't catch that. Hold Space and try again.".into()),
            // Sent in `input`, before the phase changed.
            Effect::Send => {}
            Effect::Interrupt => {
                if let Some(conversation) = &self.conversation {
                    conversation.interrupt();
                }
            }
            Effect::SpeakReply => {
                let key = self.messages.iter().rev().find(|message| message.is_partner()).map(|message| message.key);
                if let Some(key) = key {
                    self.play(key, cx.global::<VoiceSettings>().pace, cx);
                }
            }
            Effect::SpeakReplay => {
                if let Some((key, pace)) = self.replay.take() {
                    self.play(key, pace, cx);
                }
            }
            Effect::StopPlayback => self.stop_playback(cx),
        }
    }

    fn can_send(&self, cx: &App) -> bool {
        self.phase == Phase::Review && !self.is_rate_limited() && !self.review.read(cx).value().trim().is_empty()
    }

    /// Sends the reviewed transcript, as the text chat sends a typed message.
    fn send(&mut self, cx: &mut Context<Self>) {
        let text = self.review.read(cx).value().trim().to_string();
        let partner_said = self.partner_said(self.messages.len());
        let Some(conversation) = self.conversation.as_mut() else { return };
        let turn = conversation.send(partner_said.as_deref(), &text);

        let stored = self.id.map(|id| cx.global_mut::<Store>().append_chat_turn(id, "learner", &text));
        let stored = stored.and_then(|result| self.saved(result));
        let key = self.next_key();
        self.messages.push(VoiceMessage {
            key,
            stored,
            turn: Some(turn),
            text,
            kind: Kind::Learner(FeedbackState::Pending),
        });
        self.scroller.update(cx, |state, cx| {
            let _ = state.append(1, cx);
        });
        self.push_partner(Some(turn), cx);
        self.scroller.update(cx, |state, cx| state.scroll_to_end(cx));
    }

    fn on_speech(&mut self, _: &Entity<SpeechState>, event: &SpeechEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            SpeechEvent::Started | SpeechEvent::Partial(_) => {}
            SpeechEvent::Final(text) => {
                let text = text.trim().to_string();
                let empty = text.is_empty();
                if !empty {
                    self.review.update(cx, |review, cx| review.set_value(text, window, cx));
                }
                self.feed(TurnInput::Heard { empty }, cx);
            }
            SpeechEvent::Cancelled => {
                self.feed(TurnInput::RecordingFailed, cx);
            }
            SpeechEvent::Error(error) => {
                self.mic_error = Some(error.clone());
                self.feed(TurnInput::RecordingFailed, cx);
            }
        }
    }

    // ── Keys ─────────────────────────────────────────────────────────────

    fn editing(&self, window: &Window, cx: &App) -> bool {
        self.review.read(cx).focus_handle(cx).is_focused(window)
    }

    /// Space, Enter and Esc, before any focused button sees them: a clicked
    /// button keeps focus and would otherwise take Space as a click.
    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        if keystroke.modifiers.modified() {
            return;
        }
        let editing = self.editing(window, cx);
        let handled = match keystroke.key.as_str() {
            "space" if !editing => {
                if !event.is_held && self.phase.can_talk() && self.can_talk() {
                    self.input(TurnInput::Talk, window, cx);
                }
                true
            }
            "enter" if !editing => self.input(TurnInput::Send, window, cx),
            "escape" if editing => {
                self.focus_handle.focus(window, cx);
                true
            }
            "escape" => self.input(TurnInput::Escape, window, cx),
            _ => false,
        };
        if handled {
            cx.stop_propagation();
        }
    }

    fn on_key_up(&mut self, event: &KeyUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "space" && !self.editing(window, cx) && self.phase == Phase::Recording {
            self.input(TurnInput::Release, window, cx);
            cx.stop_propagation();
        }
    }

    /// Whether recording can start at all: the recognizer is loaded and the chat is running.
    fn can_talk(&self) -> bool {
        matches!(self.stt_load, Load::Ready(())) && self.conversation.is_some()
    }

    fn click_mic(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = if self.phase == Phase::Recording { TurnInput::Release } else { TurnInput::Talk };
        if input == TurnInput::Release || self.can_talk() {
            self.input(input, window, cx);
        }
        self.focus_handle.focus(window, cx);
    }

    // ── Playback ─────────────────────────────────────────────────────────

    /// Speaks Partner message `key` at `pace`, from the cache when it was spoken before.
    fn play(&mut self, key: u64, pace: Pace, cx: &mut Context<Self>) {
        self.stop_playback(cx);
        self.speaking = Some(key);
        self.remeasure_key(key, cx);
        let Load::Ready((_, synthesizer)) = &self.voice else {
            // Played once the voice has loaded; a failed voice just ends the turn.
            if matches!(self.voice, Load::Failed(_)) {
                self.speaking = None;
                self.feed(TurnInput::PlaybackEnded, cx);
            }
            return;
        };
        let clip = match self.clips.get(&(key, pace.label)) {
            Some(clip) if clip.is_complete() && !clip.is_cancelled() => clip.clone(),
            _ => {
                let Some(text) = self.messages.iter().find(|m| m.key == key).map(|m| m.text.clone()) else { return };
                let clip = Clip::new(synthesizer.sample_rate());
                self.clips.insert((key, pace.label), clip.clone());
                let (synthesizer, filling) = (synthesizer.clone(), clip.clone());
                cx.background_spawn(async move { synthesizer.speak(&text, pace.engine_speed(), &filling) }).detach();
                clip
            }
        };
        if let Err(error) = self.player.play(clip) {
            self.notice = Some(format!("Couldn't play audio ({error}).").into());
            self.speaking = None;
            self.feed(TurnInput::PlaybackEnded, cx);
            return;
        }
        // Watch for the end of playback.
        self._playback = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(100)).await;
                let playing = this.update(cx, |this, _| this.player.is_playing());
                match playing {
                    Ok(true) => continue,
                    Ok(false) => {
                        let _ = this.update(cx, |this, cx| {
                            let key = this.speaking.take();
                            if let Some(key) = key {
                                this.remeasure_key(key, cx);
                            }
                            this.feed(TurnInput::PlaybackEnded, cx);
                        });
                        break;
                    }
                    Err(_) => break,
                }
            }
        }));
    }

    fn stop_playback(&mut self, cx: &mut Context<Self>) {
        self.player.stop();
        self._playback = None;
        // An unfinished clip can't be replayed later.
        self.clips.retain(|_, clip| {
            if !clip.is_complete() {
                clip.cancel();
            }
            clip.is_complete()
        });
        if let Some(key) = self.speaking.take() {
            self.remeasure_key(key, cx);
        }
    }

    fn replay(&mut self, key: u64, pace: Pace, cx: &mut Context<Self>) {
        self.replay = Some((key, pace));
        self.feed(TurnInput::Replay, cx);
        self.replay = None;
    }

    // ── Rendering ────────────────────────────────────────────────────────

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let settings = cx.global::<VoiceSettings>();
        let (pace, hide_text, chosen) = (settings.pace, settings.hide_text, settings.voice);

        // 0.7× is left to "Slower", which plays one turn two steps down.
        let paces = &Pace::ALL[1..];
        let pace_group = ButtonGroup::new("voice-pace")
            .outline()
            .xsmall()
            .children(paces.iter().map(|p| Button::new(p.label).label(p.label).selected(*p == pace)))
            .on_click(cx.listener(|_, clicked: &Vec<usize>, _, cx| {
                if let Some(pace) = clicked.first().and_then(|&ix| Pace::ALL[1..].get(ix)) {
                    cx.global_mut::<VoiceSettings>().pace = *pace;
                    cx.notify();
                }
            }));

        let voices = installed_voices(cx);
        let loaded = match &self.voice {
            Load::Ready((id, _)) => Some(*id),
            _ => None,
        };
        let voice_group = (voices.len() > 1).then(|| {
            let names: Vec<&'static Model> = voices.clone();
            ButtonGroup::new("voice-voice")
                .outline()
                .xsmall()
                .children(voices.iter().map(|voice| {
                    let name = voice.title.split(' ').next().unwrap_or(voice.title);
                    Button::new(voice.id).label(name).selected(loaded.unwrap_or(chosen) == voice.id)
                }))
                .on_click(cx.listener(move |this, clicked: &Vec<usize>, _, cx| {
                    if let Some(voice) = clicked.first().and_then(|&ix| names.get(ix)) {
                        this.choose_voice(voice, cx);
                    }
                }))
        });

        let corrections = self.corrections_count();
        let goal = self.goal.clone().map(|goal| format!("Ziel: {goal}")).unwrap_or_default();
        v_flex()
            .px_4()
            .py_2()
            .gap_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("back-to-voice-chats")
                            .ghost()
                            .small()
                            .icon(IconName::ChevronLeft)
                            .label("All chats")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ConversationEvent::Close))),
                    )
                    .child(div().font_weight(FontWeight::MEDIUM).child(self.title.clone()))
                    .child(Tag::secondary().small().child(self.level.as_str()))
                    .child(div().flex_1())
                    .child(
                        Button::new("voice-corrections")
                            .ghost()
                            .small()
                            .label(format!("Corrections ({corrections})"))
                            .selected(self.show_corrections)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_corrections = !this.show_corrections;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                h_flex()
                    .gap_3()
                    .pl_2()
                    .child(div().flex_1().min_w_0().truncate().text_sm().text_color(muted).child(goal))
                    .child(h_flex().gap_2().child(div().text_sm().text_color(muted).child("Pace")).child(pace_group))
                    .children(voice_group)
                    .child(
                        Switch::new("voice-hide-text")
                            .label("Hide text")
                            .checked(hide_text)
                            .tooltip("Listening practice: show the Partner's words after they're spoken")
                            .on_click(cx.listener(|_, checked: &bool, _, cx| {
                                cx.global_mut::<VoiceSettings>().hide_text = *checked;
                                cx.notify();
                            })),
                    ),
            )
    }

    fn corrections_count(&self) -> usize {
        self.messages
            .iter()
            .map(|message| match &message.kind {
                Kind::Learner(FeedbackState::Ready(located)) => located.feedback.issues.len(),
                _ => 0,
            })
            .sum()
    }

    fn render_row(&mut self, index: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(message) = self.messages.get(index) else { return div().into_any_element() };
        let key = message.key;
        let row = div().id(("voice-row", key)).px_4();
        match &message.kind {
            Kind::Partner { reply, interrupted } => self.render_partner(row, message, reply, *interrupted, cx),
            Kind::Learner(state) => self.render_learner(row, message, state, cx),
        }
    }

    fn render_partner(
        &self,
        row: Stateful<Div>,
        message: &VoiceMessage,
        reply: &Reply,
        interrupted: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = message.key;
        let muted = cx.theme().muted_foreground;
        let speaking = self.speaking == Some(key);
        let hide = cx.global::<VoiceSettings>().hide_text && speaking;
        let pace = cx.global::<VoiceSettings>().pace;

        let body: AnyElement = match reply {
            Reply::Pending => div().text_color(muted).child("…").into_any_element(),
            _ if hide => h_flex()
                .gap_2()
                .text_color(muted)
                .child(Icon::new(IconName::Play).xsmall())
                .child("Listening…")
                .into_any_element(),
            _ => div().child(message.text.clone()).into_any_element(),
        };

        let footer: Option<AnyElement> = match reply {
            Reply::Pending => None,
            Reply::Failed(error) => Some(
                h_flex()
                    .gap_2()
                    .text_color(cx.theme().danger)
                    .child(format!("Couldn't get a reply. {error}"))
                    .child(
                        Button::new(("voice-retry-reply", key))
                            .ghost()
                            .xsmall()
                            .icon(IconName::RotateCw)
                            .label("Retry")
                            .on_click(cx.listener(move |this, _, _, cx| this.retry_reply(key, cx))),
                    )
                    .into_any_element(),
            ),
            Reply::Done => {
                let can_replay = matches!(self.phase, Phase::Idle | Phase::Speaking);
                // While this turn plays, the footer has Stop.
                let replay = (!speaking).then(|| {
                    Button::new(("voice-replay", key))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Play)
                        .label("Replay")
                        .disabled(!can_replay)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.replay(key, cx.global::<VoiceSettings>().pace, cx);
                            this.focus_handle.focus(window, cx);
                        }))
                });
                let slower =
                    Button::new(("voice-slower", key)).ghost().xsmall().label("Slower").disabled(!can_replay).on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.replay(key, pace.slower(), cx);
                            this.focus_handle.focus(window, cx);
                        }),
                    );
                Some(
                    h_flex()
                        .gap_1()
                        .children(replay)
                        .child(slower)
                        .when(interrupted, |this| this.child(div().text_xs().text_color(muted).child("Interrupted")))
                        .into_any_element(),
                )
            }
        };

        let mut row_message = Message::new()
            .alignment(MessageAlignment::Start)
            .content(MessageContent::new().bubble(Bubble::new().with_variant(BubbleVariant::Secondary).child(body)));
        if let Some(footer) = footer {
            row_message = row_message.footer(MessageFooter::new().child(footer));
        }
        row.child(row_message).into_any_element()
    }

    fn render_learner(
        &self,
        row: Stateful<Div>,
        message: &VoiceMessage,
        state: &FeedbackState,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = message.key;
        let english = cx.global::<ChatSettings>().english;
        let muted = cx.theme().muted_foreground;
        let located = match state {
            FeedbackState::Ready(located) => Some(located.as_ref()),
            _ => None,
        };
        let text = feedback::learner_text(("voice-learner-text", key), &message.text, located, english, cx);

        let card: AnyElement = match state {
            FeedbackState::Pending => div().text_color(muted).child("Checking…").into_any_element(),
            FeedbackState::Failed => h_flex()
                .gap_2()
                .text_color(muted)
                .child("Feedback unavailable")
                .child(
                    Button::new(("voice-retry-feedback", key))
                        .ghost()
                        .xsmall()
                        .icon(IconName::RotateCw)
                        .label("Retry")
                        .on_click(cx.listener(move |this, _, _, cx| this.retry_feedback(key, cx))),
                )
                .into_any_element(),
            FeedbackState::Ready(located) => {
                let (icon, color, title) = feedback::verdict(&located.feedback, cx);
                let verdict = h_flex().gap_1().text_color(color).child(Icon::new(icon).xsmall()).child(title);
                if located.feedback.issues.is_empty() {
                    verdict.into_any_element()
                } else {
                    let cards = located.feedback.issues.iter().enumerate().map(|(ix, issue)| {
                        let practise = self.practise_button(key, ix, issue, cx);
                        feedback::issue_card(issue, english, practise, cx)
                    });
                    v_flex()
                        .gap_2()
                        .w(px(420.))
                        .max_w_full()
                        .child(verdict)
                        .children(cards)
                        .child(kit::detail("Corrected", div().text_sm().child(located.feedback.corrected.clone()), cx))
                        .into_any_element()
                }
            }
        };

        row.child(
            Message::new()
                .alignment(MessageAlignment::End)
                .content(MessageContent::new().bubble(
                    Bubble::new().with_variant(BubbleVariant::Tinted).content(BubbleContent::new().child(text)),
                ))
                .footer(MessageFooter::new().child(card)),
        )
        .into_any_element()
    }

    fn practise_button(
        &self,
        key: u64,
        ix: usize,
        issue: &crate::chat::Issue,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        feedback::drill_link(issue).map(|(drill, item)| {
            Button::new(("voice-practise", key * 100 + ix as u64))
                .ghost()
                .xsmall()
                .label("Practise in drill")
                .on_click(
                    cx.listener(move |_, _, _, cx| cx.emit(ConversationEvent::OpenDrill { drill, key: item.clone() })),
                )
                .into_any_element()
        })
    }

    fn render_alerts(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut alerts = Vec::new();
        if let Some(error) = &self.start_error {
            alerts.push(
                Alert::error("voice-start-error", format!("Couldn't start the chat. {error}")).into_any_element(),
            );
        }
        if let Some(ChatError::NotLoggedIn) = self.banner {
            let text = "Claude Code isn't signed in. Run `claude auth login` in a terminal, then retry.";
            alerts.push(Alert::warning("voice-login", text).into_any_element());
        }
        if let Status::RateLimited { resets_at } = self.status {
            alerts.push(Alert::info("voice-limit", rate_limit_text(resets_at)).into_any_element());
        }
        if let Some(error) = &self.store_error {
            alerts.push(Alert::error("voice-store-error", error.clone()).into_any_element());
        }
        let model_error = match (&self.stt_load, &self.voice) {
            (Load::Failed(error), _) => Some(format!("Speech recognition couldn't start: {error}.")),
            (_, Load::Failed(error)) => Some(format!("The voice couldn't start: {error} Replies are shown as text.")),
            _ => None,
        };
        if let Some(error) = model_error {
            alerts.push(Alert::error("voice-model-error", error).into_any_element());
        }
        let _ = cx;
        alerts
    }

    fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let hint = |text: &'static str| div().text_sm().text_color(muted).child(text);
        let mic = Button::new("voice-mic")
            .icon(IconName::Mic)
            .when(self.phase == Phase::Recording, |button| button.primary())
            .disabled(!self.can_talk() && self.phase != Phase::Recording)
            .tooltip("Hold Space to talk")
            .on_click(cx.listener(|this, _, window, cx| this.click_mic(window, cx)));

        let body: AnyElement = if let Some(error) = &self.mic_error {
            self.render_mic_error(error, cx).into_any_element()
        } else {
            match self.phase {
                Phase::Idle if matches!(self.stt_load, Load::Loading) => h_flex()
                    .gap_3()
                    .child(mic)
                    .child(Spinner::new().small())
                    .child(hint("Loading speech recognition…"))
                    .into_any_element(),
                Phase::Idle => h_flex()
                    .gap_3()
                    .child(mic)
                    .child(
                        h_flex()
                            .gap_1()
                            .text_sm()
                            .text_color(muted)
                            .child("Hold")
                            .child(kit::kbd("space"))
                            .child("to speak"),
                    )
                    .into_any_element(),
                Phase::Recording => h_flex()
                    .gap_3()
                    .child(mic)
                    .child(SpeechWaveform::new(&self.speech).liquid().flex_1().min_w_0())
                    .child(hint("Release to finish · Esc to cancel"))
                    .into_any_element(),
                Phase::Transcribing => {
                    h_flex().gap_3().child(Spinner::new().small()).child(hint("Transcribing…")).into_any_element()
                }
                Phase::Review => self.render_review(cx).into_any_element(),
                Phase::Waiting => h_flex()
                    .gap_3()
                    .child(Spinner::new().small())
                    .child(hint("Thinking…"))
                    .child(div().flex_1())
                    .child(hint("Space to interrupt"))
                    .into_any_element(),
                Phase::Speaking => h_flex()
                    .gap_3()
                    .child(Icon::new(IconName::Play).small().text_color(cx.theme().primary))
                    .child(hint("Speaking…"))
                    .child(div().flex_1())
                    .child(hint("Space to interrupt"))
                    .child(
                        Button::new("voice-stop-speaking")
                            .outline()
                            .small()
                            .icon(IconName::Square)
                            .label("Stop")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.input(TurnInput::Escape, window, cx);
                            })),
                    )
                    .into_any_element(),
            }
        };

        v_flex()
            .gap_2()
            .p_3()
            .min_h(px(64.))
            .justify_center()
            .border_t_1()
            .border_color(cx.theme().border)
            .when(self.status == Status::Retrying, |this| this.child(hint("Retrying…")))
            .children(self.notice.clone().map(|notice| div().text_sm().text_color(cx.theme().warning).child(notice)))
            .child(body)
    }

    fn render_review(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(Input::new(&self.review)))
                    .child(
                        Button::new("voice-send")
                            .primary()
                            .label("Send")
                            .child(kit::kbd("enter"))
                            .disabled(!self.can_send(cx))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.input(TurnInput::Send, window, cx);
                            })),
                    )
                    .child(Button::new("voice-discard").ghost().label("Discard").child(kit::kbd("escape")).on_click(
                        cx.listener(|this, _, window, cx| {
                            this.input(TurnInput::Escape, window, cx);
                        }),
                    )),
            )
            .child(
                h_flex()
                    .justify_between()
                    .text_xs()
                    .text_color(muted)
                    .child("Fix what was misheard, not your grammar.")
                    .child(h_flex().gap_1().child("Hold").child(kit::kbd("space")).child("to re-record")),
            )
    }

    fn render_mic_error(&self, error: &SpeechError, cx: &mut Context<Self>) -> impl IntoElement {
        let (text, settings) = match error {
            SpeechError::PermissionDenied => (
                "Microphone access is off. Turn it on in System Settings › Privacy & Security › Microphone."
                    .to_string(),
                true,
            ),
            SpeechError::NoInputDevice => ("No microphone found.".to_string(), false),
            other => (format!("Recording failed: {other}."), false),
        };
        h_flex()
            .gap_3()
            .child(div().flex_1().text_sm().text_color(cx.theme().danger).child(text))
            .when(settings, |this| {
                this.child(
                    Button::new("voice-open-settings")
                        .small()
                        .label("Open System Settings")
                        .on_click(|_, _, cx| cx.open_url(MICROPHONE_SETTINGS)),
                )
            })
            .child(Button::new("voice-mic-retry").small().label("Try again").on_click(cx.listener(
                |this, _, window, cx| {
                    this.mic_error = None;
                    this.focus_handle.focus(window, cx);
                    cx.notify();
                },
            )))
    }

    fn render_corrections(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let english = cx.global::<ChatSettings>().english;
        let muted = cx.theme().muted_foreground;
        let mut entries: Vec<AnyElement> = Vec::new();
        for message in self.messages.iter().rev() {
            let Kind::Learner(FeedbackState::Ready(located)) = &message.kind else { continue };
            for (ix, issue) in located.feedback.issues.iter().enumerate() {
                let practise = self.practise_button(message.key + 1_000_000, ix, issue, cx);
                entries.push(feedback::issue_card(issue, english, practise, cx).into_any_element());
            }
        }
        if entries.is_empty() {
            entries.push(div().text_sm().text_color(muted).child("No corrections yet.").into_any_element());
        }
        v_flex()
            .id("voice-corrections-panel")
            .w(PANEL_WIDTH)
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .border_l_1()
            .border_color(cx.theme().border)
            .p_4()
            .gap_3()
            .child(
                h_flex().justify_between().child(div().font_weight(FontWeight::SEMIBOLD).child("Corrections")).child(
                    Switch::new("voice-explanations-in-english")
                        .label("English")
                        .checked(english)
                        .tooltip("Show explanations in English")
                        .on_click(cx.listener(|_, checked: &bool, _, cx| {
                            cx.global_mut::<ChatSettings>().english = *checked;
                            cx.notify();
                        })),
                ),
            )
            .children(entries)
    }
}

impl Render for VoiceView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let messages: AnyElement = if self.messages.is_empty() {
            div().flex_1().into_any_element()
        } else {
            MessageScroller::new("voice-messages", self.scroller.clone(), cx.processor(Self::render_row))
                .flex_1()
                .min_h_0()
                .into_any_element()
        };
        let alerts = self.render_alerts(cx);

        v_flex()
            .size_full()
            .track_focus(&self.focus_handle)
            .key_context(CONTEXT)
            .capture_key_down(cx.listener(Self::on_key_down))
            .capture_key_up(cx.listener(Self::on_key_up))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if !this.editing(window, cx) {
                        this.focus_handle.focus(window, cx);
                    }
                }),
            )
            .child(self.render_header(cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .children(alerts.into_iter().map(|alert| div().px_4().pt_3().child(alert)))
                            .child(messages)
                            .child(self.render_footer(cx)),
                    )
                    .when(self.show_corrections, |this| this.child(self.render_corrections(cx))),
            )
    }
}
