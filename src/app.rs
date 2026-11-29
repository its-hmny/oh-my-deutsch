use gpui_kit::component::{
    ActiveTheme as _, IconName, h_flex,
    sidebar::{Sidebar, SidebarHeader, SidebarMenu, SidebarMenuItem},
};
use gpui_kit::*;

use crate::ui::{drills::DrillsPane, lessons::LessonsPane};

/// Top-level navigation sections shown in the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Lessons,
    Drills,
}

impl Section {
    const ALL: [Section; 2] = [Section::Lessons, Section::Drills];

    fn label(self) -> &'static str {
        match self {
            Section::Lessons => "Lessons",
            Section::Drills => "Drills",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Section::Lessons => IconName::BookOpen,
            Section::Drills => IconName::LayoutDashboard,
        }
    }
}

/// Root view: a sidebar on the left, the active section's pane on the right.
pub struct OhMyDeutsch {
    section: Section,
}

impl OhMyDeutsch {
    pub fn new() -> Self {
        Self {
            section: Section::Lessons,
        }
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let items = Section::ALL.map(|section| {
            SidebarMenuItem::new(section.label())
                .icon(section.icon())
                .active(self.section == section)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.section = section;
                    cx.notify();
                }))
        });

        Sidebar::new("main-sidebar")
            .header(SidebarHeader::new().child("Oh My Deutsch"))
            .child(SidebarMenu::new().children(items))
    }
}

impl Render for OhMyDeutsch {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pane = match self.section {
            Section::Lessons => LessonsPane.into_any_element(),
            Section::Drills => DrillsPane.into_any_element(),
        };

        h_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.render_sidebar(cx))
            .child(div().flex_1().h_full().child(pane))
    }
}
