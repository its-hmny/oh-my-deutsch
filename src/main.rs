// Windows: no console window next to the app. Debug builds keep it for `eprintln!`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod chat;
// The shared modules are consumed piece by piece as the drill UIs land.
#[allow(dead_code)]
mod content;
mod menu;
#[allow(dead_code)]
mod practice;
mod stats;
#[allow(dead_code)]
mod store;
mod ui;
#[allow(dead_code)]
mod voice;

use gpui_kit::*;

/// The app's identity, also in `packaging/` (the macOS bundle id, the Linux desktop file's name).
/// Windows groups the taskbar by it, Linux by the window's `app_id`.
const APP_ID: &str = "dev.hmny.oh-my-deutsch";

fn main() {
    application().with_assets(assets::Assets).run(|cx| {
        cx.set_app_identity(APP_ID, "Oh My Deutsch");
        init(cx);
        ui::theme::init(cx);
        ui::drills::init(cx);
        ui::chat::init(cx);
        ui::voice::init(cx);
        ui::backup::init(cx);
        ui::providers::init(cx);
        cx.set_global(store::Store::open_default().expect("failed to open the progress database"));
        ui::voice::load_settings(cx);
        ui::providers::load_settings(cx);
        // Parse the embedded content up front so a malformed file fails at launch.
        content::get();

        let title = Some("Oh My Deutsch".into());
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(1000.), px(680.)), cx)),
            app_id: Some(APP_ID.into()),
            ..if app::IN_APP_MENU_BAR {
                // The root view draws the title bar, with the menu bar in it.
                WindowOptions {
                    titlebar: Some(TitlebarOptions { title, ..component::TitleBar::title_bar_options() }),
                    window_decorations: cfg!(target_os = "linux").then_some(WindowDecorations::Client),
                    ..component::TitleBar::window_options()
                }
            } else {
                WindowOptions { titlebar: Some(TitlebarOptions { title, ..Default::default() }), ..Default::default() }
            }
        };

        let (window, root) = open_window(options, cx, |window, cx| cx.new(|cx| app::OhMyDeutsch::new(window, cx)))
            .expect("failed to open the main window");
        menu::init(window, &root, cx);
        cx.activate(true);
    });
}
