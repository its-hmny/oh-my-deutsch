use gpui_kit::component::{ActiveTheme as _, group_box::GroupBox, v_flex};
use gpui_kit::*;

use super::page;

/// Lessons section: units and their lessons from `content/lessons/`.
///
/// Placeholder listing; the lesson reader and exercises are built on top of this.
pub struct LessonsPane;

impl LessonsPane {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for LessonsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let units = crate::content::get().units.iter().map(|unit| {
            let lessons = unit.lessons.iter().map(|lesson| {
                div().text_sm().child(format!("{} · {} exercises", lesson.title, lesson.item_count()))
            });
            GroupBox::new().title(unit.title.clone()).child(v_flex().gap_1().children(lessons))
        });

        page("Lessons", "Work through the syllabus one lesson at a time.", cx)
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child("Reader coming soon."))
            .children(units)
    }
}
