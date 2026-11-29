use gpui_kit::component::{ActiveTheme as _, group_box::GroupBox};
use gpui_kit::*;

use super::page;

/// Placeholder for the syllabus: will list the 26 lessons and their exercises.
#[derive(IntoElement)]
pub struct LessonsPane;

impl RenderOnce for LessonsPane {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        page(
            "Lessons",
            "Work through the syllabus one lesson at a time.",
            cx,
        )
        .child(
            GroupBox::new().title("Syllabus").child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("No lessons loaded yet. The 26 syllabus lessons will appear here."),
            ),
        )
    }
}
