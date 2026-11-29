//! Renders the app's main screens to `docs/screenshots/`, in light and dark mode.
//!
//! Run with `cargo screenshots` (an alias in `.cargo/config.toml`) after any UI
//! change, and commit the updated images with it. The window is drawn offscreen,
//! so no screen-recording permission is needed. Progress lives in an in-memory
//! database and shuffling is seeded, so every run produces the same images.
//!
//! To add a screen, add a [`Step`] sequence to [`scenes`]. Navigate through the
//! views' `#[cfg(feature = "screenshots")]` hooks rather than by clicking
//! coordinates, so layout changes don't break the script.

#[path = "../src/app.rs"]
mod app;
#[allow(dead_code)]
#[path = "../src/content/mod.rs"]
mod content;
#[allow(dead_code)]
#[path = "../src/practice/mod.rs"]
mod practice;
#[allow(dead_code)]
#[path = "../src/store/mod.rs"]
mod store;
#[path = "../src/ui/mod.rs"]
mod ui;

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

use app::{OhMyDeutsch, Section};
use practice::Drill;

const SIZE: (f32, f32) = (1000., 800.);
/// Time for the UI to settle after each step.
const SETTLE: Duration = Duration::from_millis(250);

type Root = Entity<OhMyDeutsch>;

enum Step {
    /// Navigate or change state through the app's hooks.
    Do(fn(&Root, &mut Window, &mut App)),
    /// Press a key, e.g. `"enter"` or `"cmd-e"`.
    Key(&'static str),
    /// Type text into the focused input.
    Type(&'static str),
    /// Save `docs/screenshots/<name>-<mode>.png`.
    Shot(&'static str),
}

use Step::*;

fn scenes() -> Vec<Vec<Step>> {
    vec![
        // Lessons: units, a lesson's reader, and exercise feedback (one right, one wrong).
        vec![Do(|root, _, cx| show(root, Section::Lessons, cx)), Shot("lessons")],
        vec![Do(|root, window, cx| drop(open_lesson(root, window, cx))), Shot("lesson-reader")],
        vec![
            Do(|root, window, cx| {
                let lesson = open_lesson(root, window, cx);
                lesson.update(cx, |lesson, cx| lesson.start_exercises(window, cx));
            }),
            Type("bin"),
            Key("enter"),
            Type("bin"),
            Key("enter"),
            Shot("lesson-exercises"),
        ],
        // Drills: the list, then each drill with its hint revealed and after a wrong answer.
        vec![Do(|root, _, cx| show(root, Section::Drills, cx)), Shot("drills")],
        vec![
            Do(|root, window, cx| open_drill(root, Drill::Articles, window, cx)),
            Key("cmd-e"),
            Shot("drill-articles"),
            Key("1"),
            Shot("drill-articles-feedback"),
        ],
        vec![
            Do(|root, window, cx| open_drill(root, Drill::PrefixVerbs, window, cx)),
            Key("cmd-e"),
            Shot("drill-prefix-verbs"),
            Type("to go"),
            Key("enter"),
            Shot("drill-prefix-verbs-feedback"),
        ],
        vec![
            Do(|root, window, cx| open_drill(root, Drill::IrregularVerbs, window, cx)),
            Key("cmd-e"),
            Shot("drill-irregular-verbs"),
            Type("ging"),
            Key("tab"),
            Type("gegangen"),
            Key("enter"),
            Shot("drill-irregular-verbs-feedback"),
        ],
    ]
}

fn show(root: &Root, section: Section, cx: &mut App) {
    root.update(cx, |root, cx| root.show(section, cx));
}

/// Opens Unit 01, lesson 3 ("Personalpronomen & sein").
fn open_lesson(root: &Root, window: &mut Window, cx: &mut App) -> Entity<ui::lessons::LessonView> {
    show(root, Section::Lessons, cx);
    let (lessons, _) = root.read(cx).panes();
    lessons.update(cx, |lessons, cx| lessons.open(0, 2, window, cx))
}

fn open_drill(root: &Root, drill: Drill, window: &mut Window, cx: &mut App) {
    show(root, Section::Drills, cx);
    let (_, drills) = root.read(cx).panes();
    drills.update(cx, |drills, cx| drills.open(drill, window, cx));
}

fn main() {
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/screenshots");
    std::fs::create_dir_all(&out).expect("create docs/screenshots");

    application().with_assets(assets::Assets).run(move |cx| {
        init(cx);
        ui::drills::init(cx);

        cx.spawn(async move |cx| {
            for mode in [ThemeMode::Light, ThemeMode::Dark] {
                for scene in scenes() {
                    // A fresh window, store and seed per scene keeps them independent.
                    fastrand::seed(7);
                    let window = cx
                        .update(|cx| {
                            cx.set_global(store::Store::open_in_memory().expect("in-memory store"));
                            let bounds = WindowBounds::centered(None, size(px(SIZE.0), px(SIZE.1)), cx);
                            let options = WindowOptions { window_bounds: Some(bounds), ..Default::default() };
                            open_window(options, cx, |window, cx| cx.new(|cx| OhMyDeutsch::new(window, cx)))
                        })
                        .expect("open window");
                    let (handle, root) = window;
                    // The app follows the OS appearance when it opens, so force the mode afterwards.
                    handle
                        .update(cx, |_, window, cx| {
                            Theme::change(mode, Some(window), cx);
                            window.refresh();
                        })
                        .expect("window is open");

                    for step in scene {
                        cx.background_executor().timer(SETTLE).await;
                        let out = out.clone();
                        handle
                            .update(cx, |_, window, cx| match step {
                                Do(action) => action(&root, window, cx),
                                Key(keys) => {
                                    window.dispatch_keystroke(Keystroke::parse(keys).expect("valid keystroke"), cx);
                                }
                                Type(text) => {
                                    for ch in text.chars() {
                                        // `Keystroke::parse` needs a `'static` str; leaking a few bytes is fine here.
                                        let key: &'static str = match ch {
                                            ' ' => "space",
                                            _ => String::leak(ch.to_string()),
                                        };
                                        let mut keystroke = Keystroke::parse(key).expect("valid key");
                                        keystroke.key_char = Some(ch.to_string());
                                        window.dispatch_keystroke(keystroke, cx);
                                    }
                                }
                                Shot(name) => {
                                    // Park the pointer, so the real mouse position can't leave hover highlights.
                                    let corner =
                                        MouseMoveEvent { position: point(px(0.), px(0.)), ..Default::default() };
                                    window.dispatch_event(PlatformInput::MouseMove(corner), cx);
                                    window.draw(cx).clear(cx);
                                    let path = out.join(format!("{name}-{}.png", mode.name()));
                                    window.render_to_image().expect("render").save(&path).expect("save");
                                    println!("{}", path.display());
                                }
                            })
                            .expect("window is open");
                    }
                    handle.update(cx, |_, window, _| window.remove_window()).ok();
                }
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}
