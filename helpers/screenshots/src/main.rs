//! Renders the app's main screens to `docs/screenshots/`, in light and dark mode.
//!
//! Run with `cargo screenshots` (an alias in `.cargo/config.toml`) after any UI
//! change, and commit the updated images with it. The window is drawn offscreen,
//! so no screen-recording permission is needed. Progress lives in an in-memory
//! database, shuffling is seeded and the clock and timezone are pinned, so every run
//! produces the same images, on any day. macOS only: GPUI implements `render_to_image`
//! (drawing a window offscreen) only there.
//!
//! To add a screen, add a [`Step`] sequence to [`scenes`]. Navigate through the
//! views' `#[cfg(feature = "screenshots")]` hooks in `desktop/src` rather than by clicking
//! coordinates, so layout changes don't break the script.

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

use oh_my_deutsch::app::{OhMyDeutsch, Section};
use oh_my_deutsch::practice::Drill;
use oh_my_deutsch::ui::kit::secondary;
use oh_my_deutsch::ui::progress::Tab;
use oh_my_deutsch::voice::turn::Phase;
use oh_my_deutsch::{content, models, practice, store, ui};

const SIZE: (f32, f32) = (1000., 800.);
/// The pinned "now" (2026-11-30 12:00 UTC), so Progress shows the same dates on any day.
const NOW: i64 = 1_796_040_000;
/// The display scale every image is rendered at (Retina).
const SCALE: f32 = 2.;
/// Time for the UI to settle after each step.
const SETTLE: Duration = Duration::from_millis(250);

type Root = Entity<OhMyDeutsch>;

enum Step {
    /// Navigate or change state through the app's hooks.
    Do(fn(&Root, &mut Window, &mut App)),
    /// Press a key, e.g. `"enter"` or `secondary!("e")`.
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
        // A lesson opened after five days off offers a review first.
        vec![
            Do(|root, window, cx| {
                seed_lessons_done(cx.global_mut::<store::Store>());
                drop(open_lesson(root, window, cx));
            }),
            Shot("lesson-warm-up"),
        ],
        // Conversation: the start screen before the chat model is downloaded (past chats are
        // empty in a fresh store).
        vec![Do(|root, _, cx| show(root, Section::Conversation, cx)), Shot("conversation")],
        // Voice: the start screen before setup, and a voice chat while reviewing and speaking.
        vec![Do(|root, _, cx| show(root, Section::Voice, cx)), Shot("voice")],
        vec![Do(|root, window, cx| open_voice(root, Phase::Review, window, cx)), Shot("voice-review")],
        vec![
            Do(|root, window, cx| {
                cx.global_mut::<ui::voice::VoiceSettings>().hide_text = true;
                open_voice(root, Phase::Speaking, window, cx);
            }),
            Shot("voice-speaking"),
        ],
        // Drills: the list, a setup screen with a remembered choice, then each drill (started
        // from its setup with Enter) with its hint revealed and after a wrong answer.
        vec![Do(|root, _, cx| show(root, Section::Drills, cx)), Shot("drills")],
        vec![
            Do(|root, window, cx| {
                let catalog = ui::drills::catalog(Drill::Articles, cx.global::<store::Store>());
                let mut setup = practice::setup::Setup::new(content::Level::A2);
                for topic in ["food", "home"] {
                    setup.choose(&catalog.facets[0], Some(topic));
                }
                practice::setup::save(cx.global_mut::<store::Store>(), Drill::Articles, &setup).expect("save setup");
                open_drill(root, Drill::Articles, window, cx);
            }),
            Shot("drill-setup"),
        ],
        vec![
            Do(|root, window, cx| open_drill(root, Drill::Articles, window, cx)),
            Key("enter"),
            Key(secondary!("e")),
            Shot("drill-articles"),
            Key("1"),
            Shot("drill-articles-feedback"),
        ],
        vec![
            Do(|root, window, cx| open_drill(root, Drill::PrefixVerbs, window, cx)),
            Key("enter"),
            Key(secondary!("e")),
            Shot("drill-prefix-verbs"),
            Type("to go"),
            Key("enter"),
            Shot("drill-prefix-verbs-feedback"),
        ],
        vec![
            Do(|root, window, cx| open_drill(root, Drill::IrregularVerbs, window, cx)),
            Key("enter"),
            Key(secondary!("e")),
            Shot("drill-irregular-verbs"),
            Type("ging"),
            Key("tab"),
            Type("gegangen"),
            Key("enter"),
            Shot("drill-irregular-verbs-feedback"),
        ],
        vec![
            Do(|root, window, cx| open_drill(root, Drill::VocabularyEnDe, window, cx)),
            Key("enter"),
            Key(secondary!("e")),
            Shot("drill-vocabulary-en-de"),
            Type("die Haus"),
            Key("enter"),
            Shot("drill-vocabulary-en-de-feedback"),
        ],
        vec![
            Do(|root, window, cx| open_drill(root, Drill::VocabularyDeEn, window, cx)),
            Key("enter"),
            Key(secondary!("e")),
            Shot("drill-vocabulary-de-en"),
            Type("to go"),
            Key("enter"),
            Shot("drill-vocabulary-de-en-feedback"),
        ],
        vec![
            Do(|root, window, cx| {
                seed_lessons_done(cx.global_mut::<store::Store>());
                open_drill(root, Drill::LessonReview, window, cx);
            }),
            Key("enter"),
            Key(secondary!("e")),
            Shot("drill-lesson-review"),
            Type("ist"),
            Key("enter"),
            Shot("drill-lesson-review-feedback"),
        ],
        // A row picked with its case key, then a gender key answers.
        vec![
            Do(|root, window, cx| open_drill(root, Drill::Cases, window, cx)),
            Key("enter"),
            Key(secondary!("e")),
            Key("a"),
            Shot("drill-cases"),
            Key("m"),
            Shot("drill-cases-feedback"),
        ],
        // Progress, over six weeks of made-up practice.
        vec![Do(|root, window, cx| show_progress(root, window, Tab::Overview, cx)), Shot("progress-overview")],
        vec![
            Do(|root, window, cx| show_progress(root, window, Tab::Drill(Drill::Articles), cx)),
            Shot("progress-articles"),
        ],
        vec![
            Do(|root, window, cx| show_progress(root, window, Tab::Drill(Drill::PrefixVerbs), cx)),
            Shot("progress-prefix-verbs"),
        ],
        vec![
            Do(|root, window, cx| show_progress(root, window, Tab::Drill(Drill::IrregularVerbs), cx)),
            Shot("progress-irregular-verbs"),
        ],
        vec![
            Do(|root, window, cx| show_progress(root, window, Tab::Drill(Drill::VocabularyEnDe), cx)),
            Shot("progress-vocabulary-en-de"),
        ],
        vec![
            Do(|root, window, cx| show_progress(root, window, Tab::Drill(Drill::LessonReview), cx)),
            Shot("progress-lesson-review"),
        ],
        vec![Do(|root, window, cx| show_progress(root, window, Tab::Drill(Drill::Cases), cx)), Shot("progress-cases")],
        vec![Do(|root, window, cx| show_progress(root, window, Tab::Lessons, cx)), Shot("progress-lessons")],
        // File > Restore from Backup…: the confirmation, then the result.
        vec![
            Do(|root, window, cx| {
                let backup = seed_backups(cx);
                let info = store::backup::inspect(&backup).expect("a valid backup");
                let on_restored = root.update(cx, |root, cx| root.on_restored(cx));
                let safety_dir = ui::backup::backups_dir(cx);
                ui::backup::confirm_restore(backup, safety_dir, &info, on_restored, window, cx);
            }),
            Shot("restore-confirm"),
            Key("enter"),
            Shot("restore-done"),
        ],
        // Settings: the Data page after a backup and a restore, then the Voice page.
        vec![
            Do(|root, window, cx| {
                let backup = seed_backups(cx);
                let safety_dir = ui::backup::backups_dir(cx);
                let store = cx.global_mut::<store::Store>();
                store.restore_from(&backup, &safety_dir).expect("restore");
                store.record_backup(&backup).expect("record the backup");
                root.update(cx, |root, cx| root.select(Section::Settings, window, cx));
            }),
            Shot("settings-data"),
        ],
        vec![
            Do(|root, window, cx| {
                root.update(cx, |root, cx| root.select(Section::Settings, window, cx));
                root.read(cx).settings().update(cx, |settings, cx| settings.show_voice(cx));
            }),
            Shot("settings-voice"),
        ],
        vec![
            Do(|root, window, cx| {
                root.update(cx, |root, cx| root.select(Section::Settings, window, cx));
                root.read(cx).settings().update(cx, |settings, cx| settings.show_chat_model(cx));
            }),
            Shot("settings-chat-model"),
        ],
    ]
}

/// Seeds the history, backs it up to an empty temp folder and points the
/// backups folder there; returns the backup.
fn seed_backups(cx: &mut App) -> PathBuf {
    let dir = std::env::temp_dir().join("oh-my-deutsch-screenshots");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the temp dir");
    cx.set_global(ui::backup::BackupsDir(dir.join("backups")));
    let backup = dir.join("Oh My Deutsch 2026-11-30.db");
    let store = cx.global_mut::<store::Store>();
    seed_history(store);
    store.back_up_to(&backup).expect("back up");
    backup
}

fn show_progress(root: &Root, window: &mut Window, tab: Tab, cx: &mut App) {
    // Park the pointer now, so a chart's hover tooltip has faded out by the shot.
    let corner = MouseMoveEvent { position: point(px(0.), px(0.)), ..Default::default() };
    window.dispatch_event(PlatformInput::MouseMove(corner), cx);
    seed_history(cx.global_mut::<store::Store>());
    show(root, Section::Progress, cx);
    root.read(cx).progress().update(cx, |progress, cx| progress.show(tab, cx));
}

/// Six weeks of practice with a few days off: drill sessions with retries and
/// hints, and the first lessons run once or twice.
fn seed_history(store: &mut store::Store) {
    const DAY: i64 = 24 * 60 * 60;
    let content = content::get();
    let today = store.now();
    let mut lessons = content.units.iter().flat_map(|unit| &unit.lessons).take(14).cycle();
    for days_ago in (0..42).rev() {
        // Days off, but none lately, so there's a streak.
        if days_ago > 5 && fastrand::u8(..10) < 2 {
            continue;
        }
        let mut at = today - days_ago * DAY - 3 * 60 * 60;
        // Cases are seeded after the rest (`seed_cases`), so the other drills' history stays the same.
        for drill in Drill::ALL.into_iter().filter(|drill| *drill != Drill::Cases) {
            if fastrand::bool() {
                continue;
            }
            let keys: Vec<String> = match drill {
                Drill::Articles => content.nouns.iter().take(160).map(|n| n.word.clone()).collect(),
                Drill::PrefixVerbs => content.prefix_verbs.iter().take(90).map(|v| v.verb.clone()).collect(),
                Drill::IrregularVerbs => {
                    content.irregular_verbs.iter().take(120).map(|v| v.infinitive.clone()).collect()
                }
                Drill::VocabularyEnDe | Drill::VocabularyDeEn => {
                    content.vocabulary.iter().take(400).map(|w| w.key.clone()).collect()
                }
                // The items of the lessons the history runs.
                Drill::LessonReview => content.review.iter().take(250).map(|item| item.key.clone()).collect(),
                Drill::Cases => unreachable!("seeded by seed_cases"),
            };
            let session = store.start_session(drill.as_str(), at).expect("session");
            // Practice pays off: later days go better.
            let skill = 0.55 + 0.35 * (42 - days_ago) as f32 / 42.;
            for _ in 0..20 {
                let key = &keys[fastrand::usize(..keys.len())];
                let mut first_try = true;
                loop {
                    at += fastrand::i64(8..40);
                    let correct = fastrand::f32() < if first_try { skill } else { 0.8 };
                    let (answer, parts) = demo_answer(drill, key, correct);
                    let attempt = store::Attempt {
                        correct,
                        answer: &answer,
                        session: Some(session),
                        first_try,
                        hinted: fastrand::u8(..10) == 0,
                        parts,
                    };
                    store.record_attempt_at(drill, key, &attempt, at).expect("attempt");
                    if correct {
                        break;
                    }
                    first_try = false;
                }
            }
            at += 5 * 60;
        }
        if days_ago % 3 == 0 {
            let lesson = lessons.next().expect("cycles");
            let groups: Vec<_> = lesson
                .exercises
                .iter()
                .map(|group| {
                    let total = group.items.len() as u32;
                    let correct = total - fastrand::u32(..=total.div_ceil(2));
                    store::GroupScore { kind: group.kind, correct, total }
                })
                .collect();
            store.record_lesson_run_at(&lesson.id, at, &groups, at + 8 * 60).expect("lesson run");
        }
    }
    seed_cases(store);
}

/// The first two lessons of Unit 01, run five days ago and nothing since: the review
/// drill has items, and opening lesson 3 offers a warm-up.
fn seed_lessons_done(store: &mut store::Store) {
    let now = store.now();
    let at = now - 5 * 24 * 60 * 60;
    for lesson in content::get().units[0].lessons.iter().take(2) {
        let groups: Vec<_> = lesson
            .exercises
            .iter()
            .map(|group| {
                let total = group.items.len() as u32;
                store::GroupScore { kind: group.kind, correct: total.saturating_sub(1), total }
            })
            .collect();
        store.record_lesson_run_at(&lesson.id, at - 10 * 60, &groups, at).expect("lesson run");
    }
}

/// A plausible answer for the demo history.
/// Three weeks of the cases drill, every other day, with slips among the mistakes.
fn seed_cases(store: &mut store::Store) {
    use content::cases::{Case, Cell, Gender};
    use practice::cases::Question;
    const DAY: i64 = 24 * 60 * 60;
    let content = content::get();
    let today = store.now();
    let cells: Vec<Cell> =
        Case::ALL.into_iter().flat_map(|case| Gender::ALL.map(|gender| Cell { case, gender })).collect();
    for days_ago in (0..21).rev().step_by(2) {
        let mut at = today - days_ago * DAY - 2 * 60 * 60;
        let session = store.start_session(Drill::Cases.as_str(), at).expect("session");
        let skill = 0.5 + 0.35 * (21 - days_ago) as f32 / 21.;
        for _ in 0..15 {
            let key = &content.case_items[fastrand::usize(..content.case_items.len())].key;
            let question = Question::of(key).expect("demo key");
            let mut first_try = true;
            loop {
                at += fastrand::i64(8..40);
                let correct = fastrand::f32() < if first_try { skill } else { 0.8 };
                let picked = if correct {
                    question.expected()
                } else {
                    let wrong: Vec<Cell> = cells
                        .iter()
                        .copied()
                        .filter(|cell| *cell != question.expected() && question.form_at(*cell).is_some())
                        .collect();
                    wrong[fastrand::usize(..wrong.len())]
                };
                let answer = picked.id();
                let attempt = store::Attempt {
                    correct,
                    answer: &answer,
                    session: Some(session),
                    first_try,
                    hinted: fastrand::u8(..10) == 0,
                    parts: None,
                };
                store.record_attempt_at(Drill::Cases, key, &attempt, at).expect("attempt");
                if correct {
                    break;
                }
                first_try = false;
            }
        }
    }
}

fn demo_answer(drill: Drill, key: &str, correct: bool) -> (String, Option<store::Parts>) {
    let content = content::get();
    match drill {
        Drill::Articles => {
            let right = content.noun(key).expect("demo key").article.as_str();
            let wrong = ["der", "die", "das"].into_iter().filter(|a| *a != right).nth(fastrand::usize(..2));
            ((if correct { right } else { wrong.expect("two others") }).to_string(), None)
        }
        Drill::PrefixVerbs => {
            let verb = content.prefix_verb(key).expect("demo key");
            ((if correct { verb.meanings[0].as_str() } else { "to stand" }).to_string(), None)
        }
        Drill::IrregularVerbs => {
            let verb = content.irregular_verb(key).expect("demo key");
            let parts = if correct {
                store::Parts { praeteritum: true, partizip2: true, auxiliary: None }
            } else {
                let praeteritum = fastrand::bool();
                store::Parts {
                    praeteritum,
                    partizip2: praeteritum || fastrand::bool(),
                    auxiliary: Some(fastrand::bool()),
                }
            };
            let praeteritum = if parts.praeteritum {
                verb.praeteritum.clone()
            } else {
                format!("{}te", verb.infinitive.trim_end_matches("en"))
            };
            (format!("{praeteritum} | {}", verb.partizip2), Some(parts))
        }
        Drill::VocabularyEnDe => {
            let word = content.word(key).expect("demo key");
            ((if correct { word.key.as_str() } else { "Haus" }).to_string(), None)
        }
        Drill::VocabularyDeEn => {
            let word = content.word(key).expect("demo key");
            ((if correct { word.meanings[0].as_str() } else { "house" }).to_string(), None)
        }
        Drill::LessonReview => {
            let item = content.review_item(key).expect("demo key");
            let right = content::review::answer_text(item, &content.units);
            ((if correct { right } else { "ist".to_string() }), None)
        }
        Drill::Cases => unreachable!("seeded by seed_cases"),
    }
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

fn open_voice(root: &Root, phase: Phase, window: &mut Window, cx: &mut App) {
    show(root, Section::Voice, cx);
    root.read(cx).voice().update(cx, |voice, cx| voice.open_voice_demo(phase, window, cx));
}

fn open_drill(root: &Root, drill: Drill, window: &mut Window, cx: &mut App) {
    root.update(cx, |root, cx| root.start_drill(drill, window, cx));
}

fn main() {
    // Day boundaries are local, so pin the timezone too. Nothing else runs yet.
    unsafe { std::env::set_var("TZ", "UTC") };
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/screenshots");
    std::fs::create_dir_all(&out).expect("create docs/screenshots");

    application().with_assets(assets::Assets).run(move |cx| {
        init(cx);
        ui::theme::init(cx);
        ui::drills::init(cx);
        ui::chat::init(cx);
        ui::models::init(cx);
        ui::voice::init(cx);
        // The local model, and no keychain reads: shots stay the same on every machine.
        ui::chat_model::init(cx);
        ui::backup::init(cx);
        // A models folder that's never created, so Conversation and Voice look the same on every machine.
        let root = models::default_root().with_file_name("screenshot-models");
        cx.set_global(ui::models::ModelsRoot(root));
        // A blinking caret is visible in some shots and not others; keep it steady.
        Theme::update(cx, |theme| theme.cursor_blink = gpui_kit::component::input::CursorBlink::steady());

        cx.spawn(async move |cx| {
            for mode in [ThemeMode::Light, ThemeMode::Dark] {
                for scene in scenes() {
                    // A fresh window, store and seed per scene keeps them independent.
                    fastrand::seed(7);
                    let window = cx
                        .update(|cx| {
                            let mut store = store::Store::open_in_memory().expect("in-memory store");
                            store.set_clock(NOW);
                            cx.set_global(store);
                            let bounds = WindowBounds::centered(None, size(px(SIZE.0), px(SIZE.1)), cx);
                            let options = WindowOptions { window_bounds: Some(bounds), ..Default::default() };
                            open_window(options, cx, |window, cx| cx.new(|cx| OhMyDeutsch::new(window, cx)))
                        })
                        .await
                        .expect("open window");
                    let (handle, root) = window;
                    // The app follows the OS appearance when it opens, so force the mode afterwards.
                    handle
                        .update(cx, |_, window, cx| {
                            // Images take the scale of the window's display; keep them all at 2×.
                            if window.scale_factor() != SCALE {
                                eprintln!(
                                    "error: the window opened at {}×, not {SCALE}×. Run this with a Retina display as \
                                     the active one (e.g. focus a window on the built-in screen); nothing was saved.",
                                    window.scale_factor()
                                );
                                std::process::exit(1);
                            }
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
