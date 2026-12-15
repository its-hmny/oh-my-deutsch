use gpui_kit::component::{
    ActiveTheme as _, Collapsible as _, IconName, Theme, TitleBar, h_flex,
    menu::AppMenuBar,
    sidebar::{Sidebar, SidebarHeader, SidebarItem as _, SidebarMenu, SidebarMenuItem},
    v_flex,
};
use gpui_kit::*;
use std::sync::{Arc, LazyLock};

use crate::practice::Drill;
use crate::ui::{
    chat::{ChatPane, ChatPaneEvent},
    drills::DrillsPane,
    lessons::LessonsPane,
    progress::ProgressPane,
    providers::ProviderStatus,
    settings::SettingsPane,
    voice::VoiceSetup,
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
    /// Opened with ⌘, or from the sidebar's footer.
    Settings,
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
            Section::Settings => "Settings",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Section::Lessons => IconName::BookOpen,
            Section::Drills => IconName::LayoutDashboard,
            Section::Conversation => IconName::Bot,
            Section::Voice => IconName::Mic,
            Section::Progress => IconName::ChartPie,
            Section::Settings => IconName::Settings,
        }
    }
}

/// Whether the window draws its own title bar with the menu bar in it. macOS
/// has a system menu bar; Windows and Linux don't. On Linux the desktop's own
/// title bar sits above it where there is one (see `prefers_x11` in `lib.rs`),
/// and this bar then holds just the menus.
pub const IN_APP_MENU_BAR: bool = !cfg!(target_os = "macos");

/// Root view: a sidebar on the left, the active section's pane on the right,
/// under the title bar on Windows and Linux.
pub struct OhMyDeutsch {
    section: Section,
    /// Only with [`IN_APP_MENU_BAR`].
    menu_bar: Option<Entity<AppMenuBar>>,
    panes: Panes,
    /// The speech models' downloads, shared by Voice and Settings. Kept across a restore.
    voice_setup: Entity<VoiceSetup>,
    /// Whether the chat provider works, shared by Conversation, Voice and Settings. Kept across a restore.
    providers: Entity<ProviderStatus>,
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
    settings: Entity<SettingsPane>,
    _subscriptions: [Subscription; 3],
}

impl Panes {
    fn new(
        voice_setup: &Entity<VoiceSetup>,
        providers: &Entity<ProviderStatus>,
        window: &mut Window,
        cx: &mut Context<OhMyDeutsch>,
    ) -> Self {
        let chat = cx.new(|cx| ChatPane::new(None, providers.clone(), window, cx));
        let voice = cx.new(|cx| ChatPane::new(Some(voice_setup.clone()), providers.clone(), window, cx));
        let settings = cx.new(|cx| SettingsPane::new(voice_setup.clone(), providers.clone(), cx));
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
            ChatPaneEvent::OpenSettings => {
                this.panes.settings.update(cx, |settings, cx| settings.show_providers(cx));
                this.select(Section::Settings, window, cx);
            }
        };
        let subscriptions = [
            cx.subscribe_in(&chat, window, move |this, _, event, window, cx| open_drill(this, event, window, cx)),
            cx.subscribe_in(&voice, window, move |this, _, event, window, cx| open_drill(this, event, window, cx)),
            cx.subscribe_in(&settings, window, |this, _, _, window, cx| this.reload(window, cx)),
        ];

        Self {
            lessons: cx.new(|cx| LessonsPane::new(window, cx)),
            drills: cx.new(|cx| DrillsPane::new(window, cx)),
            chat,
            voice,
            progress: cx.new(|cx| ProgressPane::new(window, cx)),
            settings,
            _subscriptions: subscriptions,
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

        let voice_setup = cx.new(VoiceSetup::new);
        let providers = cx.new(ProviderStatus::new);
        Self {
            section: Section::Lessons,
            menu_bar: IN_APP_MENU_BAR.then(|| AppMenuBar::new(cx)),
            panes: Panes::new(&voice_setup, &providers, window, cx),
            voice_setup,
            providers,
            _appearance_subscription: appearance_subscription,
        }
    }

    /// Rebuilds every pane from the `Store`, after the data was replaced. An
    /// open drill session or chat closes with its pane.
    pub fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        crate::ui::voice::load_settings(cx);
        crate::ui::providers::load_settings(cx);
        self.providers.update(cx, |providers, cx| providers.check(cx));
        self.panes = Panes::new(&self.voice_setup, &self.providers, window, cx);
        cx.notify();
    }

    /// Shows the menus set with `GlobalState::set_app_menus` in the title bar.
    #[cfg_attr(feature = "screenshots", allow(dead_code))]
    pub fn reload_menu_bar(&mut self, cx: &mut Context<Self>) {
        if let Some(menu_bar) = &self.menu_bar {
            menu_bar.update(cx, |menu_bar, cx| menu_bar.reload(cx));
        }
    }

    /// Rebuilds the panes, for a restore started from the File menu.
    pub fn on_restored(&self, cx: &mut Context<Self>) -> crate::ui::backup::OnRestored {
        let root = cx.entity().downgrade();
        std::rc::Rc::new(move |window, cx| {
            let _ = root.update(cx, |root, cx| root.reload(window, cx));
        })
    }

    /// Navigation hooks for `helpers/screenshots`.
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
    pub fn providers(&self) -> Entity<ProviderStatus> {
        self.providers.clone()
    }

    #[cfg(feature = "screenshots")]
    pub fn settings(&self) -> Entity<SettingsPane> {
        self.panes.settings.clone()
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

    fn render_sidebar(&self, collapsed: bool, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = Section::ALL.map(|section| {
            SidebarMenuItem::new(section.label())
                .icon(section.icon())
                .active(self.section == section)
                .on_click(cx.listener(move |this, _, window, cx| this.select(section, window, cx)))
        });

        let settings = SidebarMenuItem::new(Section::Settings.label())
            .icon(Section::Settings.icon())
            .active(self.section == Section::Settings)
            .on_click(cx.listener(|this, _, window, cx| this.select(Section::Settings, window, cx)));

        let logo = img(LOGO.clone()).size_8().rounded_md();
        Sidebar::new("main-sidebar")
            .collapsed(collapsed)
            .header(SidebarHeader::new().child(if collapsed {
                logo.into_any_element()
            } else {
                h_flex().gap_2().child(logo).child("Oh My Deutsch").into_any_element()
            }))
            .child(SidebarMenu::new().children(items))
            // Settings sits apart from the sections, at the bottom, as in most Mac apps.
            .footer(SidebarMenu::new().collapsed(collapsed).child(settings).render("settings-menu", window, cx))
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
            Section::Settings => self.panes.settings.clone().into_any_element(),
        };

        let workspace = h_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(self.render_sidebar(collapsed, window, cx))
            .child(div().flex_1().min_w_0().h_full().child(pane));

        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .children(self.menu_bar.clone().map(|menu_bar| TitleBar::new().child(menu_bar)))
            .child(workspace)
    }
}
