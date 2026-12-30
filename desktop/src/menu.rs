//! The menu bar and its shortcuts. macOS shows it in the system menu bar;
//! Windows and Linux in the window's title bar ([`crate::app::IN_APP_MENU_BAR`]).
//!
//! The commands are app-level actions aimed at the main window's root view, so
//! they work whatever has focus. A listener on the root view's element would
//! miss them when nothing is focused, because the action then starts at the
//! window root, above that element.

use gpui_kit::component::GlobalState;
use gpui_kit::component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
use gpui_kit::*;

use crate::app::{OhMyDeutsch, Section};
use crate::practice::Drill;
use crate::ui::backup::{self, BackUpNow, RestoreFromBackup};
use crate::ui::kit::secondary;

actions!(
    oh_my_deutsch,
    [
        About,
        Quit,
        Hide,
        HideOthers,
        ShowAll,
        Minimize,
        Zoom,
        ShowLessons,
        ShowDrills,
        ShowConversation,
        ShowVoice,
        ShowProgress,
        StartArticles,
        StartPrefixVerbs,
        StartIrregularVerbs,
        StartVocabularyEnDe,
        StartVocabularyDeEn,
        StartLessonReview,
        StartCases,
        OpenSettings,
    ]
);

/// Builds the menu bar for the main window, whose root view is `root`.
///
/// Closing that window quits the app, like Cmd+Q: there is no way to reopen it
/// from the Dock.
pub fn init(window: AnyWindowHandle, root: &Entity<OhMyDeutsch>, cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    on_root::<About>(window, root, cx, |_, window, cx| about(window, cx));
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    on_root::<Minimize>(window, root, cx, |_, window, _| window.minimize_window());
    on_root::<Zoom>(window, root, cx, |_, window, _| window.zoom_window());
    on_root::<ShowLessons>(window, root, cx, |root, window, cx| root.select(Section::Lessons, window, cx));
    on_root::<ShowDrills>(window, root, cx, |root, window, cx| root.select(Section::Drills, window, cx));
    on_root::<ShowConversation>(window, root, cx, |root, window, cx| root.select(Section::Conversation, window, cx));
    on_root::<ShowVoice>(window, root, cx, |root, window, cx| root.select(Section::Voice, window, cx));
    on_root::<ShowProgress>(window, root, cx, |root, window, cx| root.select(Section::Progress, window, cx));
    on_root::<StartArticles>(window, root, cx, |root, window, cx| root.start_drill(Drill::Articles, window, cx));
    on_root::<StartPrefixVerbs>(window, root, cx, |root, window, cx| root.start_drill(Drill::PrefixVerbs, window, cx));
    on_root::<StartIrregularVerbs>(window, root, cx, |root, window, cx| {
        root.start_drill(Drill::IrregularVerbs, window, cx)
    });
    on_root::<StartVocabularyEnDe>(window, root, cx, |root, window, cx| {
        root.start_drill(Drill::VocabularyEnDe, window, cx)
    });
    on_root::<StartVocabularyDeEn>(window, root, cx, |root, window, cx| {
        root.start_drill(Drill::VocabularyDeEn, window, cx)
    });
    on_root::<StartLessonReview>(window, root, cx, |root, window, cx| {
        root.start_drill(Drill::LessonReview, window, cx)
    });
    on_root::<StartCases>(window, root, cx, |root, window, cx| root.start_drill(Drill::Cases, window, cx));
    on_root::<OpenSettings>(window, root, cx, |root, window, cx| root.select(Section::Settings, window, cx));
    on_root::<BackUpNow>(window, root, cx, |_, window, cx| backup::back_up(window, cx));
    on_root::<RestoreFromBackup>(window, root, cx, |root, window, cx| {
        backup::restore(root.on_restored(cx), window, cx)
    });
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();

    // The menus copy their shortcuts from the keymap, so bind the keys first.
    // `secondary` is ⌘ on macOS and Ctrl elsewhere.
    cx.bind_keys([
        KeyBinding::new(secondary!("q"), Quit, None),
        KeyBinding::new(secondary!("1"), ShowLessons, None),
        KeyBinding::new(secondary!("2"), ShowDrills, None),
        KeyBinding::new(secondary!("3"), ShowConversation, None),
        KeyBinding::new(secondary!("4"), ShowVoice, None),
        KeyBinding::new(secondary!("5"), ShowProgress, None),
        KeyBinding::new(secondary!("shift-1"), StartArticles, None),
        KeyBinding::new(secondary!("shift-2"), StartPrefixVerbs, None),
        KeyBinding::new(secondary!("shift-3"), StartIrregularVerbs, None),
        KeyBinding::new(secondary!("shift-4"), StartVocabularyEnDe, None),
        KeyBinding::new(secondary!("shift-5"), StartVocabularyDeEn, None),
        KeyBinding::new(secondary!("shift-6"), StartLessonReview, None),
        KeyBinding::new(secondary!("shift-7"), StartCases, None),
        KeyBinding::new(secondary!(","), OpenSettings, None),
    ]);
    // Window-management shortcuts only macOS has; elsewhere Ctrl+H and Ctrl+M mean other things.
    #[cfg(target_os = "macos")]
    cx.bind_keys([
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("alt-cmd-h", HideOthers, None),
        KeyBinding::new("cmd-m", Minimize, None),
    ]);
    cx.set_menus(menus());
    if crate::app::IN_APP_MENU_BAR {
        GlobalState::global_mut(cx).set_app_menus(menus().into_iter().map(Menu::owned).collect());
        root.update(cx, |root, cx| root.reload_menu_bar(cx));
    }
}

/// The menu bar. macOS gets the Mac layout; Windows and Linux get theirs, with
/// Settings and Quit under File and About under Help, and without the items
/// their title bar's buttons already cover.
fn menus() -> Vec<Menu> {
    // The focused text field handles these; the OS actions keep the
    // platform's own Edit items (dictation, emoji) alongside them.
    let edit = Menu::new("Edit").items([
        MenuItem::os_action("Undo", Undo, OsAction::Undo),
        MenuItem::os_action("Redo", Redo, OsAction::Redo),
        MenuItem::separator(),
        MenuItem::os_action("Cut", Cut, OsAction::Cut),
        MenuItem::os_action("Copy", Copy, OsAction::Copy),
        MenuItem::os_action("Paste", Paste, OsAction::Paste),
        MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
    ]);
    let go = Menu::new("Go").items([
        MenuItem::action(Section::Lessons.label(), ShowLessons),
        MenuItem::action(Section::Drills.label(), ShowDrills),
        MenuItem::action(Section::Conversation.label(), ShowConversation),
        MenuItem::action(Section::Voice.label(), ShowVoice),
        MenuItem::action(Section::Progress.label(), ShowProgress),
        MenuItem::separator(),
        MenuItem::action("Articles Drill", StartArticles),
        MenuItem::action("Prefix Verbs Drill", StartPrefixVerbs),
        MenuItem::action("Irregular Verbs Drill", StartIrregularVerbs),
        MenuItem::action("Vocabulary Drill (EN → DE)", StartVocabularyEnDe),
        MenuItem::action("Vocabulary Drill (DE → EN)", StartVocabularyDeEn),
        MenuItem::action("Lesson Review", StartLessonReview),
        MenuItem::action("Cases Drill", StartCases),
    ]);
    let back_up = MenuItem::action("Back Up Now…", BackUpNow);
    let restore = MenuItem::action("Restore from Backup…", RestoreFromBackup);

    if cfg!(target_os = "macos") {
        vec![
            Menu::new("Oh My Deutsch").items([
                MenuItem::action("About Oh My Deutsch", About),
                MenuItem::action("Settings…", OpenSettings),
                MenuItem::separator(),
                MenuItem::action("Hide Oh My Deutsch", Hide),
                MenuItem::action("Hide Others", HideOthers),
                MenuItem::action("Show All", ShowAll),
                MenuItem::separator(),
                MenuItem::action("Quit Oh My Deutsch", Quit),
            ]),
            Menu::new("File").items([back_up, restore]),
            edit,
            go,
            Menu::new("Window").items([MenuItem::action("Minimize", Minimize), MenuItem::action("Zoom", Zoom)]),
        ]
    } else {
        // Windows calls it Exit, Linux desktops Quit.
        let quit = if cfg!(target_os = "windows") { "Exit" } else { "Quit" };
        vec![
            Menu::new("File").items([
                back_up,
                restore,
                MenuItem::separator(),
                MenuItem::action("Settings…", OpenSettings),
                MenuItem::separator(),
                MenuItem::action(quit, Quit),
            ]),
            edit,
            go,
            Menu::new("Help").items([MenuItem::action("About Oh My Deutsch", About)]),
        ]
    }
}

/// Shows the app's name and version, the workspace version in the root `Cargo.toml` (see
/// docs/RELEASING.md). GPUI has no standard About panel, so this is a plain
/// alert: on macOS, a sheet on the main window.
fn about(window: &mut Window, cx: &mut App) {
    let version = format!("Version {}", env!("CARGO_PKG_VERSION"));
    // The answer doesn't matter: OK just closes it.
    drop(window.prompt(PromptLevel::Info, "Oh My Deutsch", Some(&version), &["OK"], cx));
}

/// Runs `command` on the root view when action `A` fires.
fn on_root<A: Action>(
    window: AnyWindowHandle,
    root: &Entity<OhMyDeutsch>,
    cx: &mut App,
    command: impl Fn(&mut OhMyDeutsch, &mut Window, &mut Context<OhMyDeutsch>) + 'static,
) {
    let root = root.downgrade();
    let command = std::rc::Rc::new(command);
    cx.on_action(move |_: &A, cx| {
        let (root, command) = (root.clone(), command.clone());
        // A key press or menu command dispatches while the window is being
        // updated, and it can't be updated again until that finishes.
        cx.defer(move |cx| {
            window
                .update(cx, |_, window, cx| {
                    root.update(cx, |root, cx| command(root, window, cx)).ok();
                })
                .ok();
        });
    });
}
