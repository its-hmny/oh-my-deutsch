use std::rc::Rc;

use gpui_kit::component::{Theme, ThemeSet};
use gpui_kit::*;

/// Installs the app's palette as the light and dark themes. The main window then applies the half that
/// matches the OS appearance.
pub fn init(cx: &mut App) {
    let themes: ThemeSet = serde_json::from_str(include_str!("../../assets/themes/oh-my-deutsch.json"))
        .expect("the embedded theme file is valid");
    Theme::update(cx, |theme| {
        for config in themes.themes {
            if config.mode.is_dark() {
                theme.dark_theme = Rc::new(config);
            } else {
                theme.light_theme = Rc::new(config);
            }
        }
    });
}
