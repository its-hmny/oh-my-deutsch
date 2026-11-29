pub mod drills;
pub mod lessons;

use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::*;

/// Common page frame for a main pane: a heading, a short description, then content.
pub fn page(title: impl Into<SharedString>, description: impl Into<SharedString>, cx: &App) -> Div {
    v_flex()
        .size_full()
        .p_8()
        .gap_4()
        .child(
            div()
                .text_2xl()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.into()),
        )
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(description.into()),
        )
}
