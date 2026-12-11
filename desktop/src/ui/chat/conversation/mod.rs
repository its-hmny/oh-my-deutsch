//! One open chat: the message list, the composer and the Feedback panel.
//!
//! The view owns a [`Transcript`], which runs the engine and saves every message
//! to the `Store` as it goes, so closing the app loses nothing. The view pumps
//! the engine's events into it and keeps the help answers itself.
//!
//! Keyboard: Enter sends, Shift-Enter adds a line, Esc stops a streaming reply.

mod messages;
mod panel;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{InputEvent, InputState, Textarea, TextareaState},
    message_scroller::{MessageScroller, MessageScrollerState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{ConversationEvent, Opening, kit};
use crate::chat::transcript::{Change, Transcript};
use crate::chat::{ChatError, ChatEvent, Conversation, Help, Role, Status, TurnId};
use crate::store::Store;

actions!(chat, [StopReply]);

const CONTEXT: &str = "ChatConversation";

pub(super) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", StopReply, Some(CONTEXT))]);
}

enum HelpAnswer {
    Pending,
    Ready(Help),
    Failed(ChatError),
}

struct HelpEntry {
    key: u64,
    turn: Option<TurnId>,
    question: String,
    answer: HelpAnswer,
}

pub struct ConversationView {
    transcript: Transcript,
    /// Newest first.
    helps: Vec<HelpEntry>,
    next_help_key: u64,
    /// The learner message shown in the Feedback panel; `None` follows the latest.
    selected: Option<u64>,
    scroller: Entity<MessageScrollerState>,
    input: Entity<TextareaState>,
    help_input: Entity<InputState>,
    _events: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ConversationEvent> for ConversationView {}

impl ConversationView {
    pub fn new(opening: Opening, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx).auto_grow(1, 6).submit_on_enter(true).placeholder("Schreib auf Deutsch…")
        });
        let help_input = cx.new(|cx| InputState::new(window, cx).placeholder("How do I say … in German?"));
        let subscriptions = vec![
            cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { shift: false, .. } = event {
                    this.send(window, cx);
                }
            }),
            cx.subscribe_in(&help_input, window, |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.ask_help(window, cx);
                }
            }),
        ];
        input.update(cx, |input, cx| input.focus(window, cx));

        let backend = crate::ui::providers::backend(cx);
        let (transcript, helps, events) = match opening {
            Opening::New { config, of_the_day } => {
                let (transcript, events) =
                    Transcript::start_new(cx.global_mut::<Store>(), &backend, &config, of_the_day);
                (transcript, Vec::new(), events)
            }
            Opening::Resume(summary) => Transcript::resume(cx.global::<Store>(), &backend, &summary, false),
        };
        let mut this = Self {
            transcript,
            helps: Vec::new(),
            next_help_key: 0,
            selected: None,
            scroller: cx.new(|cx| MessageScrollerState::new(0, cx)),
            input,
            help_input,
            _events: kit::pump(events, cx, Self::on_event),
            _subscriptions: subscriptions,
        };
        for (question, help) in helps {
            let key = this.next_help_key();
            this.helps.push(HelpEntry { key, turn: None, question, answer: HelpAnswer::Ready(help) });
        }
        let observe = cx.observe(&this.scroller, |_, _, cx| cx.notify());
        this._subscriptions.push(observe);
        this.scroller.update(cx, |state, cx| state.reset(this.transcript.messages.len(), cx));
        this
    }

    fn next_help_key(&mut self) -> u64 {
        self.next_help_key += 1;
        self.next_help_key
    }

    fn sync(&self, change: Change, cx: &mut Context<Self>) {
        kit::sync(&self.scroller, change, cx);
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().trim().to_string();
        if text.is_empty() || self.transcript.is_rate_limited() {
            return;
        }
        let Some(change) = self.transcript.send(cx.global_mut::<Store>(), text) else { return };
        self.input.update(cx, |input, cx| input.set_value("", window, cx));
        self.sync(change, cx);
        self.selected = None;
        self.scroller.update(cx, |state, cx| state.scroll_to_end(cx));
        cx.notify();
    }

    fn ask_help(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let question = self.help_input.read(cx).value().trim().to_string();
        if question.is_empty() {
            return;
        }
        let Some(turn) = self.transcript.ask_help(cx.global_mut::<Store>(), &question) else { return };
        self.help_input.update(cx, |input, cx| input.set_value("", window, cx));
        let key = self.next_help_key();
        self.helps.insert(0, HelpEntry { key, turn: Some(turn), question, answer: HelpAnswer::Pending });
        cx.notify();
    }

    fn stop_reply(&mut self, _: &StopReply, _: &mut Window, cx: &mut Context<Self>) {
        self.transcript.interrupt();
        cx.notify();
    }

    fn retry_reply(&mut self, key: u64, cx: &mut Context<Self>) {
        if let Some(index) = self.transcript.retry_reply(key) {
            self.sync(Change::Changed(index), cx);
        }
    }

    fn retry_feedback(&mut self, key: u64, cx: &mut Context<Self>) {
        if let Some(index) = self.transcript.retry_feedback(key) {
            self.sync(Change::Changed(index), cx);
        }
    }

    fn on_event(&mut self, event: ChatEvent, cx: &mut Context<Self>) {
        match event {
            ChatEvent::Session { role, id } => self.transcript.save_session(cx.global_mut::<Store>(), role, &id),
            ChatEvent::ReplyDelta { turn, text } => {
                if let Some(index) = self.transcript.reply_delta(turn, &text) {
                    self.sync(Change::Changed(index), cx);
                }
            }
            ChatEvent::ReplyDone { turn, text } => {
                if let Some((change, _)) = self.transcript.reply_done(cx.global_mut::<Store>(), turn, &text, false) {
                    self.sync(change, cx);
                }
            }
            ChatEvent::Feedback { turn, feedback } => {
                if let Some(index) = self.transcript.feedback(cx.global_mut::<Store>(), turn, feedback) {
                    self.sync(Change::Changed(index), cx);
                }
            }
            ChatEvent::Help { turn, help } => {
                let Some(entry) = self.helps.iter_mut().find(|entry| entry.turn == Some(turn)) else { return };
                self.transcript.save_help(cx.global_mut::<Store>(), &help);
                entry.answer = HelpAnswer::Ready(help);
                entry.turn = None;
                cx.notify();
            }
            ChatEvent::TurnFailed { turn, role, error } => {
                match self.transcript.turn_failed(turn, role, error.clone()) {
                    Some(index) => self.sync(Change::Changed(index), cx),
                    // Not a message: a help question.
                    None if role == Role::Tutor => {
                        if let Some(entry) = self.helps.iter_mut().find(|entry| entry.turn == Some(turn)) {
                            entry.answer = HelpAnswer::Failed(error);
                            entry.turn = None;
                        }
                    }
                    None => {}
                }
                cx.notify();
            }
            ChatEvent::Status(status) => {
                if self.transcript.set_status(status) {
                    cx.notify();
                }
            }
        }
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let back = cx.listener(|_, _, _, cx| cx.emit(ConversationEvent::Close));
        v_flex()
            .px_4()
            .py_2()
            .gap_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(kit::title_row("back-to-chats", &self.transcript, back))
            .children(
                self.transcript
                    .goal
                    .map(|goal| div().pl_2().text_sm().text_color(muted).child(format!("Ziel: {goal}"))),
            )
    }

    fn render_composer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let replying = self.transcript.conversation.as_ref().is_some_and(Conversation::is_replying);
        let disabled = self.transcript.conversation.is_none() || self.transcript.is_rate_limited();
        v_flex()
            .gap_1()
            .p_3()
            .border_t_1()
            .border_color(cx.theme().border)
            .when(self.transcript.status == Status::Retrying, |this| {
                this.child(div().text_xs().text_color(cx.theme().muted_foreground).child("Retrying…"))
            })
            .child(
                h_flex()
                    .gap_2()
                    .items_end()
                    .child(div().flex_1().min_w_0().child(Textarea::new(&self.input).disabled(disabled)))
                    .when(replying, |this| {
                        this.child(
                            Button::new("stop-reply")
                                .outline()
                                .icon(IconName::Square)
                                .tooltip("Stop the reply (Esc)")
                                .on_click(cx.listener(|this, _, window, cx| this.stop_reply(&StopReply, window, cx))),
                        )
                    })
                    .child(
                        Button::new("send")
                            .primary()
                            .icon(IconName::ArrowUp)
                            .tooltip("Send (Enter)")
                            .disabled(disabled)
                            .on_click(cx.listener(|this, _, window, cx| this.send(window, cx))),
                    ),
            )
    }
}

impl Render for ConversationView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let messages: AnyElement = if self.transcript.messages.is_empty() {
            div().flex_1().into_any_element()
        } else {
            MessageScroller::new("chat-messages", self.scroller.clone(), cx.processor(Self::render_row))
                .flex_1()
                .min_h_0()
                .into_any_element()
        };
        let alerts = kit::alerts("chat", &self.transcript, cx);

        v_flex()
            .size_full()
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::stop_reply))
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
                            .child(self.render_composer(cx)),
                    )
                    .child(self.render_panel(cx)),
            )
    }
}
