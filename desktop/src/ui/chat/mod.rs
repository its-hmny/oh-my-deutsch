//! Conversation section: chat in German with a model on this computer, with every
//! message checked.
//!
//! The pane shows the start screen (new chat form and past chats) or one open
//! [`ConversationView`]. The engine lives in [`crate::chat`]; see
//! `docs/design/chat.md` for the design.
//!
//! Until the chat model is downloaded, the start screen shows its setup card. The
//! Voice section uses the same pane in spoken mode: the start screen adds the
//! speech model setup, lists only voice chats, and opens a [`VoiceView`].
//!
//! Keyboard: Enter on the start screen starts the chat.

mod conversation;
pub mod feedback;
pub mod kit;
mod start;

use gpui_kit::component::{ActiveTheme as _, WindowExt as _, alert::Alert, button::ButtonVariant, v_flex};
use gpui_kit::*;

use self::conversation::ConversationView;
use super::models::ModelSetup;
use super::voice::VoiceView;
use crate::chat::{self, Category, ChatConfig, Mode};
use crate::content::{self, Level};
use crate::practice::{Drill, setup};
use crate::store::{self, ConversationSummary, Store};
use crate::ui::kit::column;

actions!(chat_start, [StartChat]);

const CONTEXT: &str = "ChatStart";

/// How far back recurring mistakes are counted.
const FOCUS_WINDOW: i64 = 14 * 24 * 60 * 60;

/// Chat preferences that last while the app runs.
#[derive(Default)]
pub struct ChatSettings {
    /// Show explanations in English instead of German.
    pub english: bool,
}

impl Global for ChatSettings {}

/// Registers the chat's key bindings. Call once at startup.
pub fn init(cx: &mut App) {
    cx.set_global(ChatSettings::default());
    cx.bind_keys([KeyBinding::new("enter", StartChat, Some(CONTEXT))]);
    conversation::init(cx);
}

/// What an open chat, typed or spoken, asks the pane to do.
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

pub enum ChatPaneEvent {
    /// Open a drill with this item first.
    OpenDrill { drill: Drill, key: String },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModeChoice {
    Free,
    Topic,
    RolePlay,
    OfTheDay,
}

impl ModeChoice {
    const ALL: [ModeChoice; 4] = [ModeChoice::Free, ModeChoice::Topic, ModeChoice::RolePlay, ModeChoice::OfTheDay];

    fn label(self) -> &'static str {
        match self {
            ModeChoice::Free => "Free chat",
            ModeChoice::Topic => "Topic",
            ModeChoice::RolePlay => "Role-play",
            ModeChoice::OfTheDay => "Of the day",
        }
    }

    fn from_stored(mode: &str) -> &'static str {
        match mode {
            "topic" => "Topic",
            "role_play" => "Role-play",
            "of_the_day" => "Of the day",
            _ => "Free chat",
        }
    }
}

/// The open chat, typed or spoken.
enum Open {
    Text(Entity<ConversationView>),
    Voice(Entity<VoiceView>),
}

pub struct ChatPane {
    focus_handle: FocusHandle,
    /// The Voice section's pane: voice chats only.
    spoken: bool,
    /// The speech model setup, in spoken mode.
    setup: Option<Entity<ModelSetup>>,
    /// The chat model's setup, shared with Settings and the other chat pane.
    chat_setup: Entity<ModelSetup>,
    level: Level,
    mode: ModeChoice,
    /// Selected topic or scenario key, for Topic and Role-play.
    topic: Option<String>,
    /// Recurring mistakes and whether to focus on them.
    focus: Vec<(Category, u32, bool)>,
    recent: Vec<ConversationSummary>,
    error: Option<SharedString>,
    open: Option<Open>,
    _chat_setup_subscription: Subscription,
    _open_subscription: Option<Subscription>,
    _setup_subscription: Option<Subscription>,
}

impl EventEmitter<ChatPaneEvent> for ChatPane {}

impl ChatPane {
    /// A Conversation pane, or with `setup` (the speech models, shared with Settings) the Voice pane.
    pub fn new(
        setup: Option<Entity<ModelSetup>>,
        chat_setup: Entity<ModelSetup>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let spoken = setup.is_some();
        let setup_subscription = setup.as_ref().map(|setup| cx.subscribe(setup, |_, _, _, cx| cx.notify()));
        let chat_setup_subscription = cx.subscribe(&chat_setup, |_, _, _, cx| cx.notify());
        let mut this = Self {
            focus_handle: cx.focus_handle(),
            spoken,
            setup,
            chat_setup,
            level: setup::lesson_level(cx.global::<Store>()),
            mode: ModeChoice::Topic,
            topic: None,
            focus: Vec::new(),
            recent: Vec::new(),
            error: None,
            open: None,
            _chat_setup_subscription: chat_setup_subscription,
            _open_subscription: None,
            _setup_subscription: setup_subscription,
        };
        this.refresh(cx);
        this
    }

    /// Opens a demo voice chat in `phase`, for `helpers/screenshots`. Runs no engine.
    #[cfg(feature = "screenshots")]
    pub fn open_voice_demo(&mut self, phase: crate::voice::turn::Phase, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.new(|cx| VoiceView::demo(phase, window, cx));
        self.open = Some(Open::Voice(view));
        cx.notify();
    }

    /// Gives the start screen keyboard focus, e.g. when the section is selected.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_none() {
            self.focus_handle.focus(window, cx);
        }
    }

    /// Reloads past chats and recurring mistakes.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let store = cx.global::<Store>();
        let recent = store.conversations(self.spoken);
        let top = store.top_issue_categories(store.now() - FOCUS_WINDOW, 3);
        match (recent, top) {
            (Ok(recent), Ok(top)) => {
                self.recent = recent;
                self.focus = top
                    .into_iter()
                    .filter_map(|(category, count)| Some((Category::parse(&category)?, count, true)))
                    .collect();
                self.error = None;
            }
            (Err(err), _) | (_, Err(err)) => self.error = Some(format!("Couldn't load your chats: {err}").into()),
        }
        cx.notify();
    }

    /// The mode the form describes, or `None` until a topic is picked.
    fn chosen_mode(&self) -> Option<Mode> {
        let content = content::get();
        match self.mode {
            ModeChoice::Free => Some(Mode::Free),
            ModeChoice::Topic => content.topic(self.topic.as_deref()?).map(Mode::Topic),
            ModeChoice::RolePlay => content.scenario(self.topic.as_deref()?).map(Mode::RolePlay),
            ModeChoice::OfTheDay => chat::topic_of_the_day(self.level, store::now().div_euclid(24 * 60 * 60)),
        }
    }

    /// Whether the chat model is installed, and for Voice the speech models.
    fn models_ready(&self, cx: &App) -> bool {
        self.chat_setup.read(cx).is_ready() && self.setup.as_ref().is_none_or(|setup| setup.read(cx).is_ready())
    }

    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mode) = self.chosen_mode() else { return };
        if !self.models_ready(cx) {
            return;
        }
        let config = ChatConfig {
            focus: self.focus.iter().filter(|(_, _, on)| *on).map(|(category, _, _)| *category).collect(),
            spoken: self.spoken,
            ..ChatConfig::new(self.level, mode)
        };
        let of_the_day = self.mode == ModeChoice::OfTheDay;
        self.open_view(Opening::New { config, of_the_day }, window, cx);
    }

    fn open_view(&mut self, opening: Opening, window: &mut Window, cx: &mut Context<Self>) {
        if !self.models_ready(cx) {
            return;
        }
        let on_event =
            |this: &mut Self, event: &ConversationEvent, window: &mut Window, cx: &mut Context<Self>| match event {
                ConversationEvent::Close => {
                    this.open = None;
                    this._open_subscription = None;
                    this.refresh(cx);
                    this.focus_handle.focus(window, cx);
                }
                ConversationEvent::OpenDrill { drill, key } => {
                    cx.emit(ChatPaneEvent::OpenDrill { drill: *drill, key: key.clone() })
                }
            };
        let (open, subscription) = if self.spoken {
            let view = cx.new(|cx| VoiceView::new(opening, window, cx));
            let subscription =
                cx.subscribe_in(&view, window, move |this, _, event, window, cx| on_event(this, event, window, cx));
            (Open::Voice(view), subscription)
        } else {
            let view = cx.new(|cx| ConversationView::new(opening, window, cx));
            let subscription =
                cx.subscribe_in(&view, window, move |this, _, event, window, cx| on_event(this, event, window, cx));
            (Open::Text(view), subscription)
        };
        self._open_subscription = Some(subscription);
        self.open = Some(open);
        cx.notify();
    }

    fn on_start(&mut self, _: &StartChat, window: &mut Window, cx: &mut Context<Self>) {
        self.start(window, cx);
    }

    fn confirm_delete(&mut self, summary: &ConversationSummary, window: &mut Window, cx: &mut Context<Self>) {
        let id = summary.id;
        let title = format!("Delete “{}”?", summary.title);
        let pane = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let pane = pane.clone();
            alert
                .title(title.clone())
                .description("The messages and their feedback are deleted too.")
                .confirm()
                .ok_text("Delete")
                .ok_variant(ButtonVariant::Danger)
                .cancel_text("Cancel")
                .on_ok(move |_, _, cx| {
                    let _ = pane.update(cx, |this, cx| {
                        if let Err(err) = cx.global_mut::<Store>().delete_conversation(id) {
                            this.error = Some(format!("Couldn't delete the chat: {err}").into());
                        }
                        this.refresh(cx);
                    });
                    true
                })
        });
    }
}

impl Render for ChatPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match &self.open {
            Some(Open::Text(view)) => return view.clone().into_any_element(),
            Some(Open::Voice(view)) => return view.clone().into_any_element(),
            None => {}
        }
        let alerts = self.error.clone().map(|error| Alert::error("chat-pane-error", error).into_any_element());

        let (title, description) = if self.spoken {
            ("Voice", "Talk in German, out loud. Hold Space to speak; everything you say gets checked.")
        } else {
            ("Conversation", "Chat in German. Every message you write gets checked as you go.")
        };

        div()
            .id("chat-start")
            .size_full()
            .overflow_y_scroll()
            .track_focus(&self.focus_handle)
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::on_start))
            .child(column(
                px(760.),
                v_flex()
                    .p_8()
                    .gap_4()
                    .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(div().text_sm().text_color(cx.theme().muted_foreground).child(description))
                    .children(alerts)
                    // Once set up, the models are managed in Settings › Chat model and Settings › Voice.
                    .children(Some(self.chat_setup.clone()).filter(|setup| !setup.read(cx).is_ready()))
                    .children(self.setup.clone().filter(|setup| !setup.read(cx).is_ready()))
                    .child(self.render_form(cx))
                    .child(self.render_recent(cx)),
            ))
            .into_any_element()
    }
}
