//! One open chat: the message list, the composer and the Feedback panel.
//!
//! The view owns the [`Conversation`] engine and pumps its events; it saves
//! every message to the `Store` as it goes, so closing the app loses nothing.
//!
//! Keyboard: Enter sends, Shift-Enter adds a line, Esc stops a streaming reply.

use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Sizable as _,
    alert::Alert,
    bubble::{Bubble, BubbleContent, BubbleVariant},
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState, Textarea, TextareaState},
    message::{Message, MessageAlignment, MessageContent, MessageFooter},
    message_scroller::{MessageScroller, MessageScrollerState},
    switch::Switch,
    tag::Tag,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::ChatSettings;
use super::feedback::{self, Located};
use crate::chat::{
    ChatConfig, ChatError, ChatEvent, Conversation, Help, Mode, Role, SessionIds, Speaker, Status, TurnId,
};
use crate::content::Level;
use crate::practice::Drill;
use crate::store::{self, ChatIssue, ConversationSummary, Store};
use crate::ui::kit;

actions!(chat, [StopReply]);

const CONTEXT: &str = "ChatConversation";

const PANEL_WIDTH: Pixels = px(340.);

pub(super) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", StopReply, Some(CONTEXT))]);
}

pub enum ConversationEvent {
    /// Back to the start screen.
    Close,
    OpenDrill {
        drill: Drill,
        key: String,
    },
}

/// What to open.
pub enum Opening {
    New { config: ChatConfig, of_the_day: bool },
    Resume(ConversationSummary),
}

enum Reply {
    Streaming,
    Done,
    Failed(ChatError),
}

enum FeedbackState {
    Pending,
    Ready(Rc<Located>),
    Failed(ChatError),
}

enum Kind {
    Partner(Reply),
    Learner(FeedbackState),
}

struct ChatMessage {
    /// Element identity within this view.
    key: u64,
    /// Row in `chat_turns`.
    stored: Option<i64>,
    /// The engine turn this message waits on, if any.
    turn: Option<TurnId>,
    text: String,
    kind: Kind,
}

impl ChatMessage {
    fn is_partner(&self) -> bool {
        matches!(self.kind, Kind::Partner(_))
    }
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
    /// Row in `conversations`.
    id: Option<i64>,
    title: String,
    level: Level,
    goal: Option<String>,
    conversation: Option<Conversation>,
    /// Why the engine couldn't start.
    start_error: Option<ChatError>,
    messages: Vec<ChatMessage>,
    helps: Vec<HelpEntry>,
    next_key: u64,
    /// The learner message shown in the Feedback panel; `None` follows the latest.
    selected: Option<u64>,
    status: Status,
    /// A problem that affects the whole chat, e.g. not signed in.
    banner: Option<ChatError>,
    store_error: Option<SharedString>,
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

        let mut this = Self {
            id: None,
            title: String::new(),
            level: Level::A1,
            goal: None,
            conversation: None,
            start_error: None,
            messages: Vec::new(),
            helps: Vec::new(),
            next_key: 0,
            selected: None,
            status: Status::Ok,
            banner: None,
            store_error: None,
            scroller: cx.new(|cx| MessageScrollerState::new(0, cx)),
            input,
            help_input,
            _events: None,
            _subscriptions: subscriptions,
        };
        let observe = cx.observe(&this.scroller, |_, _, cx| cx.notify());
        this._subscriptions.push(observe);

        match opening {
            Opening::New { config, of_the_day } => this.start_new(config, of_the_day, cx),
            Opening::Resume(summary) => this.resume(summary, cx),
        }
        this.scroller.update(cx, |state, cx| state.reset(this.messages.len(), cx));
        this
    }

    fn start_new(&mut self, config: ChatConfig, of_the_day: bool, cx: &mut Context<Self>) {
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
            false,
        );
        self.id = self.saved(created);
        let turn = self.conversation.as_mut().map(Conversation::open);
        self.push_partner(turn, cx);
    }

    fn resume(&mut self, summary: ConversationSummary, cx: &mut Context<Self>) {
        self.id = Some(summary.id);
        self.title = summary.title.clone();
        self.level = Level::parse(&summary.level).unwrap_or(Level::A1);
        let mode = summary.topic.as_deref().and_then(Mode::from_key).unwrap_or(Mode::Free);
        self.goal = goal(mode);

        let turns = cx.global::<Store>().chat_turns(summary.id);
        let turns = self.saved(turns).unwrap_or_default();
        let mut history = Vec::new();
        let mut question: Option<String> = None;
        for turn in turns {
            match turn.role.as_str() {
                "partner" if !turn.text.is_empty() => {
                    history.push((Speaker::Partner, turn.text.clone()));
                    let key = self.next_key();
                    self.messages.push(ChatMessage {
                        key,
                        stored: Some(turn.id),
                        turn: None,
                        text: turn.text,
                        kind: Kind::Partner(Reply::Done),
                    });
                }
                "learner" => {
                    history.push((Speaker::Learner, turn.text.clone()));
                    let state = match turn.feedback.as_deref().and_then(crate::chat::Feedback::from_json) {
                        Some(feedback) => FeedbackState::Ready(Rc::new(Located::new(&turn.text, feedback))),
                        None => FeedbackState::Failed(ChatError::Failed("not checked".into())),
                    };
                    let key = self.next_key();
                    self.messages.push(ChatMessage {
                        key,
                        stored: Some(turn.id),
                        turn: None,
                        text: turn.text,
                        kind: Kind::Learner(state),
                    });
                }
                "help_question" => question = Some(turn.text),
                "help_answer" => {
                    if let Some(question) = question.take() {
                        let key = self.next_key();
                        let answer = HelpAnswer::Ready(help_from_stored(&turn.text));
                        self.helps.insert(0, HelpEntry { key, turn: None, question, answer });
                    }
                }
                _ => {}
            }
        }

        let config = ChatConfig {
            sessions: SessionIds { partner: summary.partner_session, tutor: summary.tutor_session },
            history,
            ..ChatConfig::new(self.level, mode)
        };
        self.start_engine(&config, cx);
    }

    /// Starts the engine and the task that pumps its events into this view.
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

    /// Keeps a store result, or shows its error.
    fn saved<T>(&mut self, result: store::Result<T>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(err) => {
                self.store_error = Some(format!("Couldn't save the chat: {err}").into());
                None
            }
        }
    }

    /// Adds an empty Partner message that the reply for `turn` streams into.
    fn push_partner(&mut self, turn: Option<TurnId>, cx: &mut Context<Self>) {
        // Saved now, so the order on disk matches the order on screen.
        let stored = self.id.map(|id| cx.global_mut::<Store>().append_chat_turn(id, "partner", ""));
        let stored = stored.and_then(|result| self.saved(result));
        let key = self.next_key();
        let kind =
            Kind::Partner(if turn.is_some() { Reply::Streaming } else { Reply::Failed(ChatError::ProcessExited) });
        self.messages.push(ChatMessage { key, stored, turn, text: String::new(), kind });
        self.scroller.update(cx, |state, cx| {
            let _ = state.append(1, cx);
        });
    }

    fn is_rate_limited(&self) -> bool {
        matches!(self.status, Status::RateLimited { .. })
    }

    /// The text of the last finished Partner message before `index`.
    fn partner_said(&self, index: usize) -> Option<String> {
        self.messages[..index]
            .iter()
            .rev()
            .find(|message| matches!(message.kind, Kind::Partner(Reply::Done)))
            .map(|message| message.text.clone())
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().trim().to_string();
        if text.is_empty() || self.is_rate_limited() {
            return;
        }
        let partner_said = self.partner_said(self.messages.len());
        let Some(conversation) = self.conversation.as_mut() else { return };
        let turn = conversation.send(partner_said.as_deref(), &text);
        self.input.update(cx, |input, cx| input.set_value("", window, cx));

        let stored = self.id.map(|id| cx.global_mut::<Store>().append_chat_turn(id, "learner", &text));
        let stored = stored.and_then(|result| self.saved(result));
        let key = self.next_key();
        self.messages.push(ChatMessage {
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
        self.selected = None;
        self.scroller.update(cx, |state, cx| state.scroll_to_end(cx));
        cx.notify();
    }

    fn ask_help(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let question = self.help_input.read(cx).value().trim().to_string();
        let Some(conversation) = self.conversation.as_mut().filter(|_| !question.is_empty()) else { return };
        let turn = conversation.ask_help(&question);
        self.help_input.update(cx, |input, cx| input.set_value("", window, cx));
        if let Some(id) = self.id {
            let result = cx.global_mut::<Store>().append_chat_turn(id, "help_question", &question);
            self.saved(result);
        }
        let key = self.next_key();
        self.helps.insert(0, HelpEntry { key, turn: Some(turn), question, answer: HelpAnswer::Pending });
        cx.notify();
    }

    fn stop_reply(&mut self, _: &StopReply, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(conversation) = &self.conversation {
            conversation.interrupt();
        }
        cx.notify();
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
        message.kind = Kind::Partner(Reply::Streaming);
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

    fn remeasure(&mut self, index: usize, cx: &mut Context<Self>) {
        self.scroller.update(cx, |state, cx| {
            let _ = state.remeasure_items(index..index + 1, cx);
        });
        cx.notify();
    }

    fn find(&self, turn: TurnId, partner: bool) -> Option<usize> {
        self.messages.iter().position(|message| message.turn == Some(turn) && message.is_partner() == partner)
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
            ChatEvent::ReplyDelta { turn, text } => {
                if let Some(index) = self.find(turn, true) {
                    self.messages[index].text.push_str(&text);
                    self.remeasure(index, cx);
                }
            }
            ChatEvent::ReplyDone { turn, text } => {
                let Some(index) = self.find(turn, true) else { return };
                if text.trim().is_empty() {
                    // Stopped before it said anything.
                    self.messages.remove(index);
                    self.scroller.update(cx, |state, cx| {
                        let _ = state.splice(index..index + 1, 0, cx);
                    });
                } else {
                    let message = &mut self.messages[index];
                    message.text = text.trim().to_string();
                    message.kind = Kind::Partner(Reply::Done);
                    message.turn = None;
                    if let Some(stored) = message.stored {
                        let text = message.text.clone();
                        let result = cx.global_mut::<Store>().set_chat_turn_text(stored, &text);
                        self.saved(result);
                    }
                    self.remeasure(index, cx);
                }
                self.banner = None;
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
            ChatEvent::Help { turn, help } => {
                let Some(entry) = self.helps.iter_mut().find(|entry| entry.turn == Some(turn)) else { return };
                let stored = help_to_stored(&help);
                entry.answer = HelpAnswer::Ready(help);
                entry.turn = None;
                if let Some(id) = self.id {
                    let result = cx.global_mut::<Store>().append_chat_turn(id, "help_answer", &stored);
                    self.saved(result);
                }
                cx.notify();
            }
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
                            self.messages[index].kind = Kind::Partner(Reply::Failed(error));
                            self.messages[index].turn = None;
                            self.remeasure(index, cx);
                        }
                    }
                    Role::Tutor => {
                        if let Some(index) = self.find(turn, false) {
                            self.messages[index].kind = Kind::Learner(FeedbackState::Failed(error));
                            self.messages[index].turn = None;
                            self.remeasure(index, cx);
                        } else if let Some(entry) = self.helps.iter_mut().find(|entry| entry.turn == Some(turn)) {
                            entry.answer = HelpAnswer::Failed(error);
                            entry.turn = None;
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

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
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
                        Button::new("back-to-chats")
                            .ghost()
                            .small()
                            .icon(IconName::ChevronLeft)
                            .label("All chats")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ConversationEvent::Close))),
                    )
                    .child(div().font_weight(FontWeight::MEDIUM).child(self.title.clone()))
                    .child(Tag::secondary().small().child(self.level.as_str())),
            )
            .children(
                self.goal.clone().map(|goal| div().pl_2().text_sm().text_color(muted).child(format!("Ziel: {goal}"))),
            )
    }

    fn render_row(&mut self, index: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(message) = self.messages.get(index) else { return div().into_any_element() };
        let key = message.key;
        let english = cx.global::<ChatSettings>().english;
        let row = div().id(("chat-row", key)).px_4();

        match &message.kind {
            Kind::Partner(reply) => {
                let muted = cx.theme().muted_foreground;
                let body: AnyElement = match reply {
                    Reply::Streaming if message.text.is_empty() => {
                        div().text_color(muted).child("…").into_any_element()
                    }
                    Reply::Streaming => div().child(format!("{}▍", message.text)).into_any_element(),
                    _ => div().child(message.text.clone()).into_any_element(),
                };
                let mut row_message = Message::new().alignment(MessageAlignment::Start).content(
                    MessageContent::new().bubble(Bubble::new().with_variant(BubbleVariant::Secondary).child(body)),
                );
                if let Reply::Failed(error) = reply {
                    row_message = row_message.footer(
                        MessageFooter::new().child(
                            h_flex()
                                .gap_2()
                                .text_color(cx.theme().danger)
                                .child(format!("Couldn't get a reply. {error}"))
                                .child(
                                    Button::new(("retry-reply", key))
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::RotateCw)
                                        .label("Retry")
                                        .on_click(cx.listener(move |this, _, _, cx| this.retry_reply(key, cx))),
                                ),
                        ),
                    );
                }
                row.child(row_message).into_any_element()
            }
            Kind::Learner(state) => {
                let located = match state {
                    FeedbackState::Ready(located) => Some(located.as_ref()),
                    _ => None,
                };
                // Outlined only when picked, not while the panel just follows the latest message.
                let selected = self.selected == Some(key);
                let text = div()
                    .id(("learner-bubble", key))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected = Some(key);
                        cx.notify();
                    }))
                    .child(feedback::learner_text(("learner-text", key), &message.text, located, english, cx));
                let content = BubbleContent::new()
                    .when(selected, |content| content.border_1().border_color(cx.theme().ring))
                    .child(text);
                let footer = self.render_verdict_line(key, state, cx);
                row.child(
                    Message::new()
                        .alignment(MessageAlignment::End)
                        .content(
                            MessageContent::new()
                                .bubble(Bubble::new().with_variant(BubbleVariant::Tinted).content(content)),
                        )
                        .footer(MessageFooter::new().child(footer)),
                )
                .into_any_element()
            }
        }
    }

    fn render_verdict_line(&self, key: u64, state: &FeedbackState, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        match state {
            FeedbackState::Pending => div().text_color(muted).child("Checking…").into_any_element(),
            FeedbackState::Ready(located) => {
                let (icon, color, title) = feedback::verdict(&located.feedback, cx);
                h_flex()
                    .gap_1()
                    .text_color(color)
                    .child(gpui_kit::component::Icon::new(icon).xsmall())
                    .child(title)
                    .into_any_element()
            }
            FeedbackState::Failed(_) => h_flex()
                .gap_2()
                .text_color(muted)
                .child("Feedback unavailable")
                .child(
                    Button::new(("retry-feedback", key))
                        .ghost()
                        .xsmall()
                        .icon(IconName::RotateCw)
                        .label("Retry")
                        .on_click(cx.listener(move |this, _, _, cx| this.retry_feedback(key, cx))),
                )
                .into_any_element(),
        }
    }

    /// The learner message the Feedback panel shows.
    fn shown_key(&self) -> Option<u64> {
        self.selected.or_else(|| self.messages.iter().rev().find(|message| !message.is_partner()).map(|m| m.key))
    }

    fn render_alerts(&self) -> Vec<AnyElement> {
        let mut alerts = Vec::new();
        if let Some(error) = &self.start_error {
            alerts
                .push(Alert::error("chat-start-error", format!("Couldn't start the chat. {error}")).into_any_element());
        }
        if let Some(ChatError::NotLoggedIn) = self.banner {
            let text = "Claude Code isn't signed in. Run `claude auth login` in a terminal, then retry.";
            alerts.push(Alert::warning("chat-login", text).into_any_element());
        }
        if let Status::RateLimited { resets_at } = self.status {
            alerts.push(Alert::info("chat-limit", rate_limit_text(resets_at)).into_any_element());
        }
        if let Some(error) = &self.store_error {
            alerts.push(Alert::error("chat-store-error", error.clone()).into_any_element());
        }
        alerts
    }

    fn render_composer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let replying = self.conversation.as_ref().is_some_and(Conversation::is_replying);
        let disabled = self.conversation.is_none() || self.is_rate_limited();
        v_flex()
            .gap_1()
            .p_3()
            .border_t_1()
            .border_color(cx.theme().border)
            .when(self.status == Status::Retrying, |this| {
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

    fn render_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let english = cx.global::<ChatSettings>().english;
        let muted = cx.theme().muted_foreground;
        let shown = self.shown_key().and_then(|key| self.messages.iter().find(|message| message.key == key));

        let body: AnyElement = match shown.map(|message| (message, &message.kind)) {
            None => div().text_sm().text_color(muted).child("Write a message to get feedback.").into_any_element(),
            Some((_, Kind::Learner(FeedbackState::Pending))) => {
                div().text_sm().text_color(muted).child("Checking…").into_any_element()
            }
            Some((_, Kind::Learner(FeedbackState::Failed(error)))) => {
                div().text_sm().text_color(muted).child(format!("Feedback unavailable. {error}")).into_any_element()
            }
            Some((message, Kind::Learner(FeedbackState::Ready(located)))) => {
                let (icon, color, title) = feedback::verdict(&located.feedback, cx);
                let cards = located.feedback.issues.iter().enumerate().map(|(ix, issue)| {
                    let practise = feedback::drill_link(issue).map(|(drill, item)| {
                        Button::new(("practise", message.key * 100 + ix as u64))
                            .ghost()
                            .xsmall()
                            .label("Practise in drill")
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(ConversationEvent::OpenDrill { drill, key: item.clone() })
                            }))
                            .into_any_element()
                    });
                    feedback::issue_card(issue, english, practise, cx)
                });
                let feedback = &located.feedback;
                v_flex()
                    .gap_3()
                    .child(kit::judgement(icon, color, title))
                    .child(kit::detail("You wrote", div().text_sm().child(message.text.clone()), cx))
                    .children(cards)
                    .when(!feedback.issues.is_empty(), |this| {
                        this.child(kit::detail("Corrected", div().text_sm().child(feedback.corrected.clone()), cx))
                    })
                    .children(
                        feedback
                            .natural
                            .clone()
                            .map(|natural| kit::detail("More natural", div().text_sm().child(natural), cx)),
                    )
                    .into_any_element()
            }
            Some((_, Kind::Partner(_))) => div().into_any_element(),
        };

        v_flex()
            .id("feedback-panel")
            .w(PANEL_WIDTH)
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .border_l_1()
            .border_color(cx.theme().border)
            .p_4()
            .gap_4()
            .child(
                h_flex().justify_between().child(div().font_weight(FontWeight::SEMIBOLD).child("Feedback")).child(
                    Switch::new("explanations-in-english")
                        .label("English")
                        .checked(english)
                        .tooltip("Show explanations in English")
                        .on_click(cx.listener(|_, checked: &bool, _, cx| {
                            cx.global_mut::<ChatSettings>().english = *checked;
                            cx.notify();
                        })),
                ),
            )
            .child(body)
            .child(self.render_help(english, cx))
    }

    fn render_help(&self, english: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let entries = self.helps.iter().map(|entry| {
            let answer: AnyElement = match &entry.answer {
                HelpAnswer::Pending => div().text_color(muted).child("…").into_any_element(),
                HelpAnswer::Failed(error) => {
                    div().text_color(cx.theme().danger).child(format!("No answer. {error}")).into_any_element()
                }
                HelpAnswer::Ready(help) => {
                    let note = if english { help.note_en.clone() } else { help.note_de.clone() };
                    v_flex()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(help.german.clone()))
                        .children(note.map(|note| div().text_xs().text_color(muted).child(note)))
                        .into_any_element()
                }
            };
            v_flex()
                .id(("help", entry.key))
                .gap_0p5()
                .text_sm()
                .child(div().text_color(muted).child(format!("“{}”", entry.question)))
                .child(answer)
        });

        v_flex()
            .gap_2()
            .pt_4()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Wie sagt man…?"))
            .child(Input::new(&self.help_input).small().disabled(self.conversation.is_none()))
            .children(entries)
    }
}

impl Render for ConversationView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let messages: AnyElement = if self.messages.is_empty() {
            div().flex_1().into_any_element()
        } else {
            MessageScroller::new("chat-messages", self.scroller.clone(), cx.processor(Self::render_row))
                .flex_1()
                .min_h_0()
                .into_any_element()
        };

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
                            .children(self.render_alerts().into_iter().map(|alert| div().px_4().pt_3().child(alert)))
                            .child(messages)
                            .child(self.render_composer(cx)),
                    )
                    .child(self.render_panel(cx)),
            )
    }
}

pub fn goal(mode: Mode) -> Option<String> {
    match mode {
        Mode::RolePlay(scenario) => Some(scenario.learner_goal.clone()),
        _ => None,
    }
}

pub fn rate_limit_text(resets_at: Option<i64>) -> String {
    let Some(resets_at) = resets_at else { return "Usage limit reached. Try again later.".to_string() };
    let minutes = ((resets_at - store::now()).max(0) + 59) / 60;
    let wait = match minutes {
        0..=1 => "a minute".to_string(),
        2..=59 => format!("{minutes} min"),
        _ => format!("{} h {} min", minutes / 60, minutes % 60),
    };
    format!("Usage limit reached. It resets in {wait}; your chat is saved.")
}

/// Help answers are stored as JSON: `german`, `note_de`, `note_en`.
fn help_to_stored(help: &Help) -> String {
    serde_json::json!({ "german": help.german, "note_de": help.note_de, "note_en": help.note_en }).to_string()
}

fn help_from_stored(text: &str) -> Help {
    let value: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    let field = |name: &str| value.get(name).and_then(|v| v.as_str()).map(str::to_string);
    Help {
        german: field("german").unwrap_or_else(|| text.to_string()),
        note_de: field("note_de"),
        note_en: field("note_en"),
    }
}
