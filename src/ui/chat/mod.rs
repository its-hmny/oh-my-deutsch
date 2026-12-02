//! Conversation section: chat in German with Claude, with every message checked.
//!
//! The pane shows the start screen (new chat form and past chats) or one open
//! [`ConversationView`]. The engine lives in [`crate::chat`]; see
//! `docs/design/chat.md` for the design.
//!
//! The Voice section uses the same pane in spoken mode: the start screen adds the
//! speech model setup, lists only voice chats, and opens a [`VoiceView`].
//!
//! Keyboard: Enter on the start screen starts the chat.

mod conversation;
pub mod feedback;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Selectable as _, Sizable as _, WindowExt as _,
    alert::Alert,
    button::{Button, ButtonGroup, ButtonVariant, ButtonVariants as _},
    checkbox::Checkbox,
    group_box::GroupBox,
    h_flex, v_flex,
};
use gpui_kit::*;

use self::conversation::ConversationView;
pub use self::conversation::{ConversationEvent, Opening, goal, rate_limit_text};
use super::kit::kbd;
use super::voice::{VoiceSetup, VoiceView};
use crate::chat::{self, Category, ChatConfig, Mode};
use crate::content::{self, Level};
use crate::practice::Drill;
use crate::store::{self, ConversationSummary, Store};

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
    setup: Option<Entity<VoiceSetup>>,
    /// `None` when Claude Code isn't installed.
    binary: Option<std::path::PathBuf>,
    /// From `claude auth status`; `None` until known.
    logged_in: Option<bool>,
    level: Level,
    mode: ModeChoice,
    /// Selected topic or scenario key, for Topic and Role-play.
    topic: Option<String>,
    /// Recurring mistakes and whether to focus on them.
    focus: Vec<(Category, u32, bool)>,
    recent: Vec<ConversationSummary>,
    error: Option<SharedString>,
    open: Option<Open>,
    _auth_check: Option<Task<()>>,
    _open_subscription: Option<Subscription>,
    _setup_subscription: Option<Subscription>,
}

impl EventEmitter<ChatPaneEvent> for ChatPane {}

impl ChatPane {
    pub fn new(spoken: bool, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let setup = spoken.then(|| cx.new(VoiceSetup::new));
        let setup_subscription = setup.as_ref().map(|setup| cx.subscribe(setup, |_, _, _, cx| cx.notify()));
        let binary = chat::cli::find_binary();
        let auth_check = binary.clone().map(|binary| {
            cx.spawn(async move |this, cx| {
                let logged_in = cx.background_spawn(async move { chat::cli::logged_in(&binary) }).await;
                let _ = this.update(cx, |this, cx| {
                    this.logged_in = logged_in;
                    cx.notify();
                });
            })
        });
        let mut this = Self {
            focus_handle: cx.focus_handle(),
            spoken,
            setup,
            binary,
            logged_in: None,
            level: suggested_level(cx.global::<Store>()),
            mode: ModeChoice::Topic,
            topic: None,
            focus: Vec::new(),
            recent: Vec::new(),
            error: None,
            open: None,
            _auth_check: auth_check,
            _open_subscription: None,
            _setup_subscription: setup_subscription,
        };
        this.refresh(cx);
        this
    }

    /// Acts as if Claude Code is installed and signed in, for `examples/screenshots.rs`,
    /// so the start screen looks the same on every machine. Never runs the CLI.
    #[cfg(feature = "screenshots")]
    pub fn assume_claude_ready(&mut self, cx: &mut Context<Self>) {
        self._auth_check = None;
        self.binary = Some("claude".into());
        self.logged_in = Some(true);
        cx.notify();
    }

    /// Opens a demo voice chat in `phase`, for `examples/screenshots.rs`. Runs no engine.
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

    /// Whether the speech models are installed, or this is the text chat.
    fn models_ready(&self, cx: &App) -> bool {
        self.setup.as_ref().is_none_or(|setup| setup.read(cx).is_ready())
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
        if self.spoken && !self.models_ready(cx) {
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

    fn render_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;

        let levels = ButtonGroup::new("chat-level")
            .outline()
            .small()
            .children(
                Level::ALL.map(|level| Button::new(level.as_str()).label(level.as_str()).selected(self.level == level)),
            )
            .on_click(cx.listener(|this, clicked: &Vec<usize>, _, cx| {
                if let Some(level) = clicked.first().and_then(|&ix| Level::ALL.get(ix)) {
                    this.level = *level;
                    cx.notify();
                }
            }));

        let modes = ButtonGroup::new("chat-mode")
            .outline()
            .small()
            .children(
                ModeChoice::ALL.map(|mode| Button::new(mode.label()).label(mode.label()).selected(self.mode == mode)),
            )
            .on_click(cx.listener(|this, clicked: &Vec<usize>, _, cx| {
                if let Some(mode) = clicked.first().and_then(|&ix| ModeChoice::ALL.get(ix)) {
                    if this.mode != *mode {
                        this.mode = *mode;
                        this.topic = None;
                    }
                    cx.notify();
                }
            }));

        let content = content::get();
        let cards: Vec<(String, String, Level)> = match self.mode {
            ModeChoice::Topic => content.topics.iter().map(|t| (t.key.clone(), t.title.clone(), t.level)).collect(),
            ModeChoice::RolePlay => {
                content.scenarios.iter().map(|s| (s.key.clone(), s.title.clone(), s.level)).collect()
            }
            _ => Vec::new(),
        };
        let cards = cards.into_iter().filter(|(_, _, level)| *level <= self.level).map(|(key, title, _)| {
            let selected = self.topic.as_deref() == Some(key.as_str());
            Button::new(SharedString::from(format!("topic-{key}"))).outline().label(title).selected(selected).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.topic = Some(key.clone());
                    cx.notify();
                }),
            )
        });

        let topic_row: AnyElement = match self.mode {
            ModeChoice::Free => div()
                .text_sm()
                .text_color(muted)
                .child("No fixed topic: talk about whatever you like.")
                .into_any_element(),
            ModeChoice::OfTheDay => {
                let today = self.chosen_mode().map_or("Nothing at this level yet.", Mode::title);
                div().text_sm().child(format!("Today: {today}")).into_any_element()
            }
            ModeChoice::Topic | ModeChoice::RolePlay => h_flex().gap_2().flex_wrap().children(cards).into_any_element(),
        };

        let focus = (!self.focus.is_empty()).then(|| {
            let english = cx.global::<ChatSettings>().english;
            h_flex().gap_4().flex_wrap().children(self.focus.iter().enumerate().map(|(ix, (category, count, on))| {
                let label = if english { category.label_en() } else { category.label() };
                Checkbox::new(("chat-focus", ix)).label(format!("{label} ({count}×)")).checked(*on).on_click(
                    cx.listener(move |this, checked: &bool, _, cx| {
                        if let Some(entry) = this.focus.get_mut(ix) {
                            entry.2 = *checked;
                        }
                        cx.notify();
                    }),
                )
            }))
        });

        let field = |label: &'static str, control: AnyElement| {
            v_flex().gap_1p5().child(div().text_sm().font_weight(FontWeight::MEDIUM).child(label)).child(control)
        };

        GroupBox::new().title("New conversation").child(
            v_flex()
                .gap_4()
                .child(field("Level", levels.into_any_element()))
                .child(field("Mode", modes.into_any_element()))
                .child(field(if self.mode == ModeChoice::RolePlay { "Scenario" } else { "Topic" }, topic_row))
                .children(focus.map(|focus| field("Practise my recurring mistakes", focus.into_any_element())))
                .child(
                    h_flex().justify_end().child(
                        Button::new("start-chat")
                            .primary()
                            .label("Start")
                            .child(kbd("enter"))
                            .disabled(self.chosen_mode().is_none() || !self.models_ready(cx))
                            .on_click(cx.listener(|this, _, window, cx| this.start(window, cx))),
                    ),
                ),
        )
    }

    fn render_recent(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let now = cx.global::<Store>().now();
        let rows: Vec<AnyElement> = if self.recent.is_empty() {
            vec![div().text_sm().text_color(muted).child("No chats yet.").into_any_element()]
        } else {
            self.recent
                .iter()
                .map(|summary| {
                    let resume = summary.clone();
                    let delete = summary.clone();
                    let meta = format!(
                        "{} · {} · {} · {} · {}",
                        ModeChoice::from_stored(&summary.mode),
                        summary.level,
                        relative_day(now, summary.updated_at),
                        plural(summary.turns, "message", "messages"),
                        plural(summary.issues, "issue", "issues"),
                    );
                    h_flex()
                        .id(("chat-recent", summary.id as u64))
                        .gap_3()
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(div().font_weight(FontWeight::MEDIUM).child(summary.title.clone()))
                                .child(div().text_sm().text_color(muted).child(meta)),
                        )
                        .child(
                            Button::new(("resume-chat", summary.id as u64))
                                .small()
                                .label("Resume")
                                .disabled(!self.models_ready(cx))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_view(Opening::Resume(resume.clone()), window, cx)
                                })),
                        )
                        .child(
                            Button::new(("delete-chat", summary.id as u64))
                                .ghost()
                                .small()
                                .icon(IconName::Delete)
                                .tooltip("Delete chat")
                                .on_click(
                                    cx.listener(move |this, _, window, cx| this.confirm_delete(&delete, window, cx)),
                                ),
                        )
                        .into_any_element()
                })
                .collect()
        };
        GroupBox::new().title("Recent").child(v_flex().gap_3().children(rows))
    }
}

impl Render for ChatPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match &self.open {
            Some(Open::Text(view)) => return view.clone().into_any_element(),
            Some(Open::Voice(view)) => return view.clone().into_any_element(),
            None => {}
        }
        if self.binary.is_none() {
            return v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .text_color(cx.theme().muted_foreground)
                .child("Sorry, Claude Code isn't available on this computer.")
                .into_any_element();
        }

        let alerts = [
            self.error.clone().map(|error| Alert::error("chat-pane-error", error).into_any_element()),
            (self.logged_in == Some(false)).then(|| {
                Alert::warning(
                    "chat-login",
                    "Claude Code isn't signed in. Run `claude auth login` in a terminal, then come back.",
                )
                .into_any_element()
            }),
        ];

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
            .child(
                v_flex()
                    .p_8()
                    .gap_4()
                    .max_w(px(760.))
                    .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(div().text_sm().text_color(cx.theme().muted_foreground).child(description))
                    .children(alerts.into_iter().flatten())
                    .children(self.setup.clone())
                    .child(self.render_form(cx))
                    .child(self.render_recent(cx)),
            )
            .into_any_element()
    }
}

/// The highest level with lesson progress, or A1.
fn suggested_level(store: &Store) -> Level {
    let progress = store.lesson_progress().unwrap_or_default();
    content::get()
        .units
        .iter()
        .flat_map(|unit| &unit.lessons)
        .filter(|lesson| progress.contains_key(&lesson.id))
        .map(|lesson| lesson.level)
        .max()
        .unwrap_or(Level::A1)
}

fn plural(count: u32, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

fn relative_day(now: i64, at: i64) -> String {
    const DAY: i64 = 24 * 60 * 60;
    match now.div_euclid(DAY) - at.div_euclid(DAY) {
        ..=0 => "today".to_string(),
        1 => "yesterday".to_string(),
        days => format!("{days} days ago"),
    }
}
