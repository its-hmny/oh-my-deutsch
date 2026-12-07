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

fn main() {
    application().with_assets(assets::Assets).run(|cx| {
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

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(1000.), px(680.)), cx)),
            titlebar: Some(TitlebarOptions { title: Some("Oh My Deutsch".into()), ..Default::default() }),
            ..Default::default()
        };

        let (window, root) = open_window(options, cx, |window, cx| cx.new(|cx| app::OhMyDeutsch::new(window, cx)))
            .expect("failed to open the main window");
        menu::init(window, &root, cx);
        cx.activate(true);
    });
}
