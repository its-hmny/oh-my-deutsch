mod app;
mod chat;
// The shared modules are consumed piece by piece as the drill UIs land.
#[allow(dead_code)]
mod content;
#[allow(dead_code)]
mod practice;
mod stats;
#[allow(dead_code)]
mod store;
mod ui;

use gpui_kit::*;

actions!(oh_my_deutsch, [Quit]);

fn main() {
    application().with_assets(assets::Assets).run(|cx| {
        init(cx);
        ui::theme::init(cx);
        ui::drills::init(cx);
        ui::chat::init(cx);
        init_quit(cx);
        cx.set_global(store::Store::open_default().expect("failed to open the progress database"));
        // Parse the embedded content up front so a malformed file fails at launch.
        content::get();

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(1000.), px(680.)), cx)),
            titlebar: Some(TitlebarOptions { title: Some("Oh My Deutsch".into()), ..Default::default() }),
            ..Default::default()
        };

        open_window(options, cx, |window, cx| cx.new(|cx| app::OhMyDeutsch::new(window, cx)))
            .expect("failed to open the main window");
        cx.activate(true);
    });
}

/// Cmd+Q and the app menu's Quit item end the app, and so does closing its only window: there is no
/// way to reopen it from the Dock.
fn init_quit(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    // The menu copies its shortcut from the keymap, so bind the key first.
    cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
    cx.set_menus([Menu::new("Oh My Deutsch").items([MenuItem::action("Quit Oh My Deutsch", Quit)])]);
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
}
