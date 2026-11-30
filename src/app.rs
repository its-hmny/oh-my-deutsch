use gpui_kit::component::{
    ActiveTheme as _, IconName, Theme, h_flex,
    sidebar::{Sidebar, SidebarHeader, SidebarMenu, SidebarMenuItem},
};
use gpui_kit::*;
use std::sync::{Arc, LazyLock};

use crate::ui::{drills::DrillsPane, lessons::LessonsPane, progress::ProgressPane};

/// App logo shown in the sidebar header (the full-size icon lives in `assets/icon.png`).
static LOGO: LazyLock<Arc<Image>> =
    LazyLock::new(|| Arc::new(Image::from_bytes(ImageFormat::Png, include_bytes!("../assets/logo-128.png").to_vec())));

/// Top-level navigation sections shown in the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Lessons,
    Drills,
    Progress,
}

impl Section {
    const ALL: [Section; 3] = [Section::Lessons, Section::Drills, Section::Progress];

    fn label(self) -> &'static str {
        match self {
            Section::Lessons => "Lessons",
            Section::Drills => "Drills",
            Section::Progress => "Progress",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Section::Lessons => IconName::BookOpen,
            Section::Drills => IconName::LayoutDashboard,
            Section::Progress => IconName::ChartPie,
        }
    }
}

/// Root view: a sidebar on the left, the active section's pane on the right.
pub struct OhMyDeutsch {
    section: Section,
    lessons: Entity<LessonsPane>,
    drills: Entity<DrillsPane>,
    progress: Entity<ProgressPane>,
    _appearance_subscription: Subscription,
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
            lessons: cx.new(|cx| LessonsPane::new(window, cx)),
            drills: cx.new(|cx| DrillsPane::new(window, cx)),
            progress: cx.new(|cx| ProgressPane::new(window, cx)),
            _appearance_subscription: appearance_subscription,
        }
    }

    /// Navigation hooks for `examples/screenshots.rs`.
    #[cfg(feature = "screenshots")]
    pub fn show(&mut self, section: Section, cx: &mut Context<Self>) {
        self.section = section;
        cx.notify();
    }

    #[cfg(feature = "screenshots")]
    pub fn panes(&self) -> (Entity<LessonsPane>, Entity<DrillsPane>) {
        (self.lessons.clone(), self.drills.clone())
    }

    #[cfg(feature = "screenshots")]
    pub fn progress(&self) -> Entity<ProgressPane> {
        self.progress.clone()
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let items = Section::ALL.map(|section| {
            SidebarMenuItem::new(section.label()).icon(section.icon()).active(self.section == section).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.section = section;
                    cx.notify();
                }),
            )
        });

        Sidebar::new("main-sidebar")
            .header(
                SidebarHeader::new()
                    .child(h_flex().gap_2().child(img(LOGO.clone()).size_8().rounded_md()).child("Oh My Deutsch")),
            )
            .child(SidebarMenu::new().children(items))
    }
}

impl Render for OhMyDeutsch {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pane = match self.section {
            Section::Lessons => self.lessons.clone().into_any_element(),
            Section::Drills => self.drills.clone().into_any_element(),
            Section::Progress => self.progress.clone().into_any_element(),
        };

        h_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.render_sidebar(cx))
            .child(div().flex_1().min_w_0().h_full().child(pane))
    }
}
