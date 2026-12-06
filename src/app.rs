use gpui_kit::component::{
    ActiveTheme as _, IconName, Theme, h_flex,
    sidebar::{Sidebar, SidebarHeader, SidebarMenu, SidebarMenuItem},
};
use gpui_kit::*;
use std::sync::{Arc, LazyLock};

use crate::practice::Drill;
use crate::ui::{
    chat::{ChatPane, ChatPaneEvent},
    drills::DrillsPane,
    lessons::LessonsPane,
    progress::ProgressPane,
};

/// App logo shown in the sidebar header (the full-size icon lives in `assets/icon.png`).
static LOGO: LazyLock<Arc<Image>> =
    LazyLock::new(|| Arc::new(Image::from_bytes(ImageFormat::Png, include_bytes!("../assets/logo-128.png").to_vec())));

/// Below this window width the sidebar collapses to icons, leaving the room to the pane.
const COLLAPSE_SIDEBAR_BELOW: Pixels = px(860.);

/// Top-level navigation sections shown in the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Lessons,
    Drills,
    Conversation,
    Voice,
    Progress,
}

impl Section {
    const ALL: [Section; 5] =
        [Section::Lessons, Section::Drills, Section::Conversation, Section::Voice, Section::Progress];

    pub fn label(self) -> &'static str {
        match self {
            Section::Lessons => "Lessons",
            Section::Drills => "Drills",
            Section::Conversation => "Conversation",
            Section::Voice => "Voice",
            Section::Progress => "Progress",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Section::Lessons => IconName::BookOpen,
            Section::Drills => IconName::LayoutDashboard,
            Section::Conversation => IconName::Bot,
            Section::Voice => IconName::Mic,
            Section::Progress => IconName::ChartPie,
        }
    }
}

/// Root view: a sidebar on the left, the active section's pane on the right.
pub struct OhMyDeutsch {
    section: Section,
    panes: Panes,
    _appearance_subscription: Subscription,
}

/// One pane per section, built from the `Store`; rebuilt after a restore.
struct Panes {
    lessons: Entity<LessonsPane>,
    drills: Entity<DrillsPane>,
    chat: Entity<ChatPane>,
    /// The Voice section: the chat pane in spoken mode.
    voice: Entity<ChatPane>,
    progress: Entity<ProgressPane>,
    _chat_subscriptions: [Subscription; 2],
}

impl Panes {
    fn new(window: &mut Window, cx: &mut Context<OhMyDeutsch>) -> Self {
        let chat = cx.new(|cx| ChatPane::new(false, window, cx));
        let voice = cx.new(|cx| ChatPane::new(true, window, cx));
        // "Practise in drill" on a chat correction opens that drill.
        let open_drill = |this: &mut OhMyDeutsch,
                          event: &ChatPaneEvent,
                          window: &mut Window,
                          cx: &mut Context<OhMyDeutsch>| match event {
            ChatPaneEvent::OpenDrill { drill, key } => {
                this.section = Section::Drills;
                this.panes.drills.update(cx, |drills, cx| drills.open_with_item(*drill, key.clone(), window, cx));
                cx.notify();
            }
        };
        let chat_subscriptions = [
            cx.subscribe_in(&chat, window, move |this, _, event, window, cx| open_drill(this, event, window, cx)),
            cx.subscribe_in(&voice, window, move |this, _, event, window, cx| open_drill(this, event, window, cx)),
        ];

        Self {
            lessons: cx.new(|cx| LessonsPane::new(window, cx)),
            drills: cx.new(|cx| DrillsPane::new(window, cx)),
            chat,
            voice,
            progress: cx.new(|cx| ProgressPane::new(window, cx)),
            _chat_subscriptions: chat_subscriptions,
        }
    }
}

impl OhMyDeutsch {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Follow the OS light/dark setting, now and whenever it changes.
        Theme::sync_system_appearance(Some(window), cx);
        let appearance_subscription = cx.observe_window_appearance(window, |_, window, cx| {
            Theme::sync_system_appearance(Some(window), cx);
            window.refresh();
        });

        Self {
            section: Section::Lessons,
            panes: Panes::new(window, cx),
            _appearance_subscription: appearance_subscription,
        }
    }

    /// Rebuilds every pane from the `Store` and shows Lessons, after the data
    /// was replaced. An open drill session or chat closes with its pane.
    pub fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.panes = Panes::new(window, cx);
        self.section = Section::Lessons;
        cx.notify();
    }

    /// Navigation hooks for `examples/screenshots.rs`.
    #[cfg(feature = "screenshots")]
    pub fn show(&mut self, section: Section, cx: &mut Context<Self>) {
        self.section = section;
        cx.notify();
    }

    #[cfg(feature = "screenshots")]
    pub fn panes(&self) -> (Entity<LessonsPane>, Entity<DrillsPane>) {
        (self.panes.lessons.clone(), self.panes.drills.clone())
    }

    #[cfg(feature = "screenshots")]
    pub fn progress(&self) -> Entity<ProgressPane> {
        self.panes.progress.clone()
    }

    #[cfg(feature = "screenshots")]
    pub fn chat(&self) -> Entity<ChatPane> {
        self.panes.chat.clone()
    }

    #[cfg(feature = "screenshots")]
    pub fn voice(&self) -> Entity<ChatPane> {
        self.panes.voice.clone()
    }

    /// Shows `section`, as its sidebar item does.
    pub fn select(&mut self, section: Section, window: &mut Window, cx: &mut Context<Self>) {
        self.section = section;
        match section {
            Section::Conversation => self.panes.chat.update(cx, |chat, cx| chat.focus(window, cx)),
            Section::Voice => self.panes.voice.update(cx, |voice, cx| voice.focus(window, cx)),
            _ => {}
        }
        cx.notify();
    }

    /// Opens `drill`'s setup screen in the Drills section; Enter there starts the session.
    pub fn start_drill(&mut self, drill: Drill, window: &mut Window, cx: &mut Context<Self>) {
        self.section = Section::Drills;
        self.panes.drills.update(cx, |drills, cx| drills.open(drill, window, cx));
        cx.notify();
    }

    fn render_sidebar(&self, collapsed: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let items = Section::ALL.map(|section| {
            SidebarMenuItem::new(section.label())
                .icon(section.icon())
                .active(self.section == section)
                .on_click(cx.listener(move |this, _, window, cx| this.select(section, window, cx)))
        });

        let logo = img(LOGO.clone()).size_8().rounded_md();
        Sidebar::new("main-sidebar")
            .collapsed(collapsed)
            .header(SidebarHeader::new().child(if collapsed {
                logo.into_any_element()
            } else {
                h_flex().gap_2().child(logo).child("Oh My Deutsch").into_any_element()
            }))
            .child(SidebarMenu::new().children(items))
    }
}

impl Render for OhMyDeutsch {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let collapsed = window.viewport_size().width < COLLAPSE_SIDEBAR_BELOW;
        let pane = match self.section {
            Section::Lessons => self.panes.lessons.clone().into_any_element(),
            Section::Drills => self.panes.drills.clone().into_any_element(),
            Section::Conversation => self.panes.chat.clone().into_any_element(),
            Section::Voice => self.panes.voice.clone().into_any_element(),
            Section::Progress => self.panes.progress.clone().into_any_element(),
        };

        h_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.render_sidebar(collapsed, cx))
            .child(div().flex_1().min_w_0().h_full().child(pane))
    }
}
