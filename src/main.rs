mod app;
mod ui;

use gpui_kit::*;

fn main() {
    application().with_assets(assets::Assets).run(|cx| {
        init(cx);

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(1000.), px(680.)), cx)),
            titlebar: Some(TitlebarOptions {
                title: Some("Oh My Deutsch".into()),
                ..Default::default()
            }),
            ..Default::default()
        };

        open_window(options, cx, |window, cx| {
            cx.new(|cx| app::OhMyDeutsch::new(window, cx))
        })
        .expect("failed to open the main window");
        cx.activate(true);
    });
}
