//! The Oh My Deutsch desktop app. `main.rs` only calls [`run`]; the modules are public so
//! `helpers/screenshots` can drive the app. `content` is the shared `oh-my-deutsch-content` crate.

pub mod app;
mod chat;
mod menu;
pub mod practice;
mod stats;
pub mod store;
pub mod ui;
pub mod voice;

// The lessons, drills and chat (content/src/); the mobile app reads the same files.
pub use oh_my_deutsch_content as content;

use gpui_kit::*;

/// The app's identity, also in `packaging/` (the macOS bundle id, the Linux desktop file's name).
/// Windows groups the taskbar by it, Linux by the window's `app_id`.
const APP_ID: &str = "dev.hmny.oh-my-deutsch";

/// Opens the main window and runs the app until it quits.
pub fn run() {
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
