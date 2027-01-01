//! One open voice chat: the turns, a footer that follows the turn's phase, and
//! the toolbar (pace, voice, listening practice, corrections).
//!
//! The view owns a [`Transcript`] in spoken mode (the chat engine and the saved
//! turns, as in the text chat), a `SpeechState` that records with GPUI Kit's
//! microphone and transcribes with Parakeet, the voice, and the player.
//! [`Phase::on`] decides what each key or event does; this view performs the
//! effects.
//!
//! Keyboard: hold Space to talk (also to re-record or to interrupt the Partner),
//! Enter sends the transcript, Esc cancels, discards or stops.

mod corrections;
mod footer;
mod header;
mod playback;
mod rows;
mod turn;

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::component::{
    alert::Alert,
    h_flex,
    input::{InputEvent, InputState},
    message_scroller::{MessageScroller, MessageScrollerState},
    speech::{SpeechError, SpeechState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::chat::transcript::{Change, Transcript};
use crate::chat::{ChatConfig, ChatEvent, Mode, Role};
use crate::content::Level;
use crate::store::Store;
use crate::ui::chat::{ConversationEvent, Opening, kit};
use crate::voice::player::{Clip, Player};
use crate::voice::stt::{ParakeetRecognizer, SharedTranscriber};
use crate::voice::tts::{Pace, Synthesizer};
use crate::voice::turn::{Input as TurnInput, Phase};

const CONTEXT: &str = "VoiceChat";

pub(super) fn init(_: &mut App) {}

/// What a model load is doing.
enum Load<T> {
    Loading,
    Ready(T),
    Failed(String),
}

pub struct VoiceView {
    focus_handle: FocusHandle,
    transcript: Transcript,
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
    /// What `Effect::SpeakReplay` plays next.
    replay: Option<(u64, Pace)>,
    review: Entity<InputState>,
    /// A short note in the footer, e.g. "Didn't catch that".
    notice: Option<SharedString>,
    mic_error: Option<SpeechError>,
    show_corrections: bool,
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
        let backend = crate::ui::chat_model::backend(cx);
        let events = match opening {
            Opening::New { config, of_the_day } => {
                let config = ChatConfig { spoken: true, ..config };
                let (transcript, events) =
                    Transcript::start_new(cx.global_mut::<Store>(), &backend, &config, of_the_day);
                this.transcript = transcript;
                if events.is_some() {
                    // The Partner speaks first.
                    this.phase = Phase::Waiting;
                }
                events
            }
            Opening::Resume(summary) => {
                let (transcript, _, events) = Transcript::resume(cx.global::<Store>(), &backend, &summary, true);
                this.transcript = transcript;
                events
            }
        };
        this._events = kit::pump(events, cx, Self::on_event);
        this.scroller.update(cx, |state, cx| state.reset(this.transcript.messages.len(), cx));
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
            transcript: Transcript::new("", Level::A1, Mode::Free),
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

    /// A café role-play with one corrected turn, for `helpers/screenshots`.
    /// Runs no engine and loads no models.
    #[cfg(feature = "screenshots")]
    pub fn demo(phase: Phase, window: &mut Window, cx: &mut Context<Self>) -> Self {
        use std::rc::Rc;

        use crate::chat::transcript::{FeedbackState, Kind, Reply};
        use crate::chat::{Feedback, Located};

        let mut this = Self::build(window, cx);
        let cafe = crate::content::get().scenario("cafe").map(Mode::RolePlay).unwrap_or(Mode::Free);
        this.transcript = Transcript::new(cafe.title(), Level::A1, cafe);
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
            let kind = match state {
                Some(state) => Kind::Learner(state),
                None => Kind::Partner { reply: Reply::Done, interrupted: false },
            };
            this.transcript.push_demo(text, kind);
        }
        this.phase = phase;
        match phase {
            Phase::Review => this
                .review
                .update(cx, |review, cx| review.set_value("Ja, und ein Stück Apfelkuchen, bitte.", window, cx)),
            Phase::Speaking => this.speaking = this.transcript.messages.last().map(|message| message.key),
            _ => {}
        }
        this.scroller.update(cx, |state, cx| state.reset(this.transcript.messages.len(), cx));
        this
    }

    // ── The chat engine ──────────────────────────────────────────────────

    fn sync(&self, change: Change, cx: &mut Context<Self>) {
        kit::sync(&self.scroller, change, cx);
    }

    fn remeasure_key(&mut self, key: u64, cx: &mut Context<Self>) {
        if let Some(index) = self.transcript.position(key) {
            self.sync(Change::Changed(index), cx);
        }
    }

    fn on_event(&mut self, event: ChatEvent, cx: &mut Context<Self>) {
        match event {
            // The reply is spoken once complete; until then the bubble shows "…".
            ChatEvent::ReplyDelta { .. } => {}
            ChatEvent::ReplyDone { turn, text } => {
                // Still pending here means the learner talked over it: keep it, don't speak it.
                let talked_over = self.phase != Phase::Waiting;
                let done = self.transcript.reply_done(cx.global_mut::<Store>(), turn, &text, talked_over);
                let Some((change, latest)) = done else { return };
                self.sync(change, cx);
                if latest {
                    self.feed(TurnInput::ReplyDone { empty: matches!(change, Change::Removed(_)) }, cx);
                }
                cx.notify();
            }
            ChatEvent::Feedback { turn, feedback, left } => {
                if let Some(index) = self.transcript.feedback(cx.global_mut::<Store>(), turn, feedback, left) {
                    self.sync(Change::Changed(index), cx);
                }
            }
            ChatEvent::Help { .. } => {}
            ChatEvent::TurnFailed { turn, role, error } => {
                if let Some(index) = self.transcript.turn_failed(turn, role, error) {
                    self.sync(Change::Changed(index), cx);
                    if role == Role::Partner && self.transcript.is_latest_partner(index) {
                        self.feed(TurnInput::ReplyFailed, cx);
                    }
                }
                cx.notify();
            }
            ChatEvent::Status(status) => {
                if self.transcript.set_status(status) {
                    cx.notify();
                }
            }
            ChatEvent::Usage(usage) => {
                self.transcript.used(cx.global_mut::<Store>(), usage);
                cx.notify();
            }
        }
    }

    fn retry_reply(&mut self, key: u64, cx: &mut Context<Self>) {
        let Some(index) = self.transcript.retry_reply(key) else { return };
        if self.phase == Phase::Idle && self.transcript.is_latest_partner(index) {
            self.phase = Phase::Waiting;
        }
        self.sync(Change::Changed(index), cx);
    }

    fn retry_feedback(&mut self, key: u64, cx: &mut Context<Self>) {
        if let Some(index) = self.transcript.retry_feedback(key) {
            self.sync(Change::Changed(index), cx);
        }
    }

    // ── Rendering ────────────────────────────────────────────────────────

    fn render_alerts(&self) -> Vec<AnyElement> {
        let mut alerts = kit::alerts("voice", &self.transcript);
        let model_error = match (&self.stt_load, &self.voice) {
            (Load::Failed(error), _) => Some(format!("Speech recognition couldn't start: {error}.")),
            (_, Load::Failed(error)) => Some(format!("The voice couldn't start: {error} Replies are shown as text.")),
            _ => None,
        };
        if let Some(error) = model_error {
            alerts.push(Alert::error("voice-model-error", error).into_any_element());
        }
        alerts
    }
}

impl Render for VoiceView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let messages: AnyElement = if self.transcript.messages.is_empty() {
            div().flex_1().into_any_element()
        } else {
            MessageScroller::new("voice-messages", self.scroller.clone(), cx.processor(Self::render_row))
                .flex_1()
                .min_h_0()
                .into_any_element()
        };
        let alerts = self.render_alerts();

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
