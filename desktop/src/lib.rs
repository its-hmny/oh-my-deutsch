//! The Oh My Deutsch desktop app. `main.rs` only calls [`run`]; the modules are public so
//! `helpers/screenshots` can drive the app. `content` is the shared `oh-my-deutsch-content` crate.

pub mod app;
mod chat;
mod menu;
pub mod models;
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
    let app = application().with_assets(assets::Assets);
    #[cfg(target_os = "linux")]
    let app = {
        let mut display = GraphicalEnvironment::detect();
        let has_x11 = display.x11_display.as_ref().is_some_and(|name| !name.is_empty());
        if prefers_x11(display.desktop_environment().as_deref(), has_x11) {
            display.wayland_display = None;
        }
        app.with_windowing(WindowingRequest::Windowed(display))
    };
    app.run(|cx| {
        cx.set_app_identity(APP_ID, "Oh My Deutsch");
        init(cx);
        ui::theme::init(cx);
        ui::drills::init(cx);
        ui::chat::init(cx);
        ui::models::init(cx);
        ui::voice::init(cx);
        ui::chat_model::init(cx);
        ui::backup::init(cx);
        cx.set_global(store::Store::open_default().expect("failed to open the progress database"));
        ui::voice::load_settings(cx);
        ui::chat_model::load_settings(cx);
        ui::settings::load_chat_gpu(cx);
        // Parse the embedded content up front so a malformed file fails at launch.
        content::get();

        let title = Some("Oh My Deutsch".into());
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(1000.), px(680.)), cx)),
            app_id: Some(APP_ID.into()),
            ..if app::IN_APP_MENU_BAR {
                // The root view draws the title bar, with the menu bar in it. On Linux
                // the window asks the desktop for its own title bar (the default) and
                // the root view's keeps just the menus; where the desktop draws none,
                // as GNOME doesn't under Wayland, the root view's adds the window buttons.
                WindowOptions {
                    titlebar: Some(TitlebarOptions { title, ..component::TitleBar::title_bar_options() }),
                    ..component::TitleBar::window_options()
                }
            } else {
                WindowOptions { titlebar: Some(TitlebarOptions { title, ..Default::default() }), ..Default::default() }
            }
        };

        // The window opens on a later turn of the event loop; the menu actions need its handle.
        let opening = open_window(options, cx, |window, cx| cx.new(|cx| app::OhMyDeutsch::new(window, cx)));
        cx.spawn(async move |cx| {
            let (window, root) = opening.await.expect("failed to open the main window");
            cx.update(|cx| {
                menu::init(window, &root, cx);
                cx.activate(true);
            });
        })
        .detach();
    });
}

/// Whether to connect through XWayland rather than Wayland, so the desktop draws
/// the window's title bar. GNOME draws none for Wayland apps, only for X11 ones;
/// other desktops (KDE, Sway) draw one for either. `desktop` is
/// `XDG_CURRENT_DESKTOP`, such as `ubuntu:GNOME`.
#[cfg(any(target_os = "linux", test))]
fn prefers_x11(desktop: Option<&str>, has_x11: bool) -> bool {
    has_x11 && desktop.is_some_and(|desktop| desktop.split(':').any(|name| name.eq_ignore_ascii_case("gnome")))
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
