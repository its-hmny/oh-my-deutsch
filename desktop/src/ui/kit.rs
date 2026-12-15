//! Building blocks shared by the drills, the chat, the lessons and Settings, so
//! judgements, "what to remember" cards and page columns look the same everywhere.

use gpui_kit::component::{ActiveTheme as _, Icon, IconName, h_flex, kbd::Kbd, v_flex};
use gpui_kit::*;
use std::path::Path;

/// A shortcut on the platform's main modifier: `secondary!("e")` is ⌘E on macOS
/// and Ctrl+E on Windows and Linux. GPUI's own `secondary-` alias doesn't work
/// here: `KeyBinding::new` and `Keystroke::parse` reject it at runtime.
#[macro_export]
macro_rules! secondary {
    ($keys:literal) => {
        if cfg!(target_os = "macos") { concat!("cmd-", $keys) } else { concat!("ctrl-", $keys) }
    };
}
pub use crate::secondary;

/// A key hint, e.g. `kbd("enter")` or `kbd(secondary!("e"))`.
pub fn kbd(keystroke: &'static str) -> Kbd {
    Kbd::new(Keystroke::parse(keystroke).expect("valid keystroke"))
}

/// A judgement line: a coloured icon and title, e.g. "Correct" or "2 errors".
pub fn judgement(icon: IconName, color: Hsla, title: impl Into<SharedString>) -> Div {
    h_flex()
        .gap_2()
        .items_center()
        .text_lg()
        .text_color(color)
        .font_weight(FontWeight::SEMIBOLD)
        .child(Icon::new(icon))
        .child(title.into())
}

/// A bordered card with everything worth memorising.
pub fn details(cx: &App) -> Div {
    let theme = cx.theme();
    v_flex().gap_3().p_4().rounded(theme.radius).border_1().border_color(theme.border)
}

/// A labelled line inside [`details`].
pub fn detail(label: impl Into<SharedString>, value: impl IntoElement, cx: &App) -> Div {
    v_flex().gap_0p5().child(div().text_xs().text_color(cx.theme().muted_foreground).child(label.into())).child(value)
}

/// A page's column: `content` at most `max_width` wide, centred in the pane, so
/// a wide window leaves even space on both sides rather than all of it on the right.
pub fn column(max_width: impl Into<Length> + Clone, content: impl IntoElement) -> Div {
    v_flex().w_full().items_center().child(v_flex().w_full().max_w(max_width).child(content))
}

/// `path` as the learner reads it: the home folder as `~` on macOS and Linux,
/// where that's how paths are written. Windows has no `~`, so it gets the full path.
pub fn short_path(path: &Path) -> String {
    short_path_in(path, dirs::home_dir().as_deref(), cfg!(windows))
}

fn short_path_in(path: &Path, home: Option<&Path>, windows: bool) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if !windows => format!("~/{}", rest.display()),
        _ => path.display().to_string(),
    }
}

#[cfg(test)]
#[path = "kit_tests.rs"]
mod tests;
