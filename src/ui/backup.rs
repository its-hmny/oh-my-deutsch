//! The File menu's Back Up Now… and Restore from Backup…: file dialogs, the
//! restore confirmation and the result. The work itself is `store::backup`.

use std::path::PathBuf;

use gpui_kit::component::{
    WindowExt as _,
    button::{Button, ButtonVariant},
    notification::Notification,
};
use gpui_kit::*;

use crate::app::OhMyDeutsch;
use crate::stats;
use crate::store::Store;
use crate::store::backup::{self, BackupInfo};

/// Asks where to save a copy of the progress database, then writes it.
#[cfg_attr(feature = "screenshots", allow(dead_code))] // the screenshots have no menu bar
pub fn back_up(window: &mut Window, cx: &mut Context<OhMyDeutsch>) {
    let store = cx.global::<Store>();
    let name = store.backup_file_name().unwrap_or_else(|_| "Oh My Deutsch.db".into());
    let dir = dirs::document_dir().or_else(dirs::home_dir).unwrap_or_else(|| PathBuf::from("."));
    let chosen = cx.prompt_for_new_path(&dir, Some(&name));
    cx.spawn_in(window, async move |_, cx| {
        let path = match chosen.await {
            Ok(Ok(Some(path))) => path,
            Ok(Ok(None)) | Err(_) => return,
            Ok(Err(err)) => return show_error(cx, "Couldn’t back up", format!("{err}.")),
        };
        let written = cx.update(|_, cx| cx.global::<Store>().back_up_to(&path));
        if let Ok(Err(err)) = written {
            show_error(cx, "Couldn’t back up", err.to_string());
        }
    })
    .detach();
}

/// Asks for a backup, checks it, confirms, then replaces the progress with it.
#[cfg_attr(feature = "screenshots", allow(dead_code))]
pub fn restore(window: &mut Window, cx: &mut Context<OhMyDeutsch>) {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some("Restore".into()),
    });
    cx.spawn_in(window, async move |root, cx| {
        let path = match chosen.await {
            Ok(Ok(Some(mut paths))) if !paths.is_empty() => paths.swap_remove(0),
            Ok(Ok(_)) | Err(_) => return,
            Ok(Err(err)) => return show_error(cx, "Couldn’t restore", format!("{err}.")),
        };
        match backup::inspect(&path) {
            Ok(info) => {
                let _ = cx.update(|window, cx| confirm_restore(root, path, backup::backups_dir(), &info, window, cx));
            }
            Err(err) => show_error(cx, "Couldn’t restore", err.to_string()),
        }
    })
    .detach();
}

/// The restore confirmation for the backup at `path`, as Restore from Backup… opens it,
/// with the safety copy going to `safety_dir`. For `examples/screenshots.rs`.
#[cfg(feature = "screenshots")]
pub fn open_confirmation(
    root: WeakEntity<OhMyDeutsch>,
    path: PathBuf,
    safety_dir: PathBuf,
    window: &mut Window,
    cx: &mut App,
) {
    let info = backup::inspect(&path).expect("a valid backup");
    confirm_restore(root, path, safety_dir, &info, window, cx);
}

/// Asks before replacing the progress with the backup at `path`; the current
/// progress is copied to `safety_dir` first.
fn confirm_restore(
    root: WeakEntity<OhMyDeutsch>,
    path: PathBuf,
    safety_dir: PathBuf,
    info: &BackupInfo,
    window: &mut Window,
    cx: &mut App,
) {
    let description = format!("{} Your current progress is saved first, so you can switch back.", summary(info));
    window.open_alert_dialog(cx, move |alert, _, _| {
        let (root, path, safety_dir) = (root.clone(), path.clone(), safety_dir.clone());
        alert
            .title("Replace your progress with this backup?")
            .description(description.clone())
            .confirm()
            .ok_text("Restore")
            .ok_variant(ButtonVariant::Danger)
            .cancel_text("Cancel")
            .on_ok(move |_, window, cx| {
                let (root, path, safety_dir) = (root.clone(), path.clone(), safety_dir.clone());
                // Rebuilding the panes and opening the next surface wait until this dialog has closed.
                window.defer(cx, move |window, cx| match cx.global_mut::<Store>().restore_from(&path, &safety_dir) {
                    Ok(safety) => {
                        let _ = root.update(cx, |root, cx| root.reload(window, cx));
                        notify_restored(safety, window, cx);
                    }
                    Err(err) => open_error(window, cx, "Couldn’t restore", err.to_string()),
                });
                true
            })
    });
}

/// `It holds 1,240 answers, 14 lesson runs and 8 chats, the latest from December 3, 2026, 09:12.`
/// Kinds with none are left out.
fn summary(info: &BackupInfo) -> String {
    let mut counts: Vec<String> = [
        (info.answers, "answer", "answers"),
        (info.lesson_runs, "lesson run", "lesson runs"),
        (info.chats, "chat", "chats"),
    ]
    .into_iter()
    .filter(|(count, _, _)| *count > 0)
    .map(|(count, one, many)| plural(count, one, many))
    .collect();
    let (Some(last), Some((day, time))) = (counts.pop(), &info.newest) else {
        return "It holds no answers, lesson runs or chats.".to_string();
    };
    let counts = if counts.is_empty() { last } else { format!("{} and {last}", counts.join(", ")) };
    format!("It holds {counts}, the latest from {}, {time}.", stats::date_label(*day))
}

/// `"1 chat"`, `"1,240 answers"`.
fn plural(count: u32, one: &str, many: &str) -> String {
    let digits = count.to_string();
    let mut grouped = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    format!("{grouped} {}", if count == 1 { one } else { many })
}

fn notify_restored(safety: PathBuf, window: &mut Window, cx: &mut App) {
    let note = Notification::success("Your previous progress was saved first.").title("Progress restored").action(
        move |_, _, _| {
            let safety = safety.clone();
            Button::new("reveal-safety-copy").label(REVEAL).on_click(move |_, _, cx| cx.reveal_path(&safety))
        },
    );
    window.push_notification(note, cx);
}

#[cfg(target_os = "macos")]
const REVEAL: &str = "Show in Finder";
#[cfg(target_os = "windows")]
const REVEAL: &str = "Show in Explorer";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const REVEAL: &str = "Show in Files";

fn show_error(cx: &mut AsyncWindowContext, title: &'static str, message: String) {
    let _ = cx.update(|window, cx| open_error(window, cx, title, message));
}

fn open_error(window: &mut Window, cx: &mut App, title: &'static str, message: String) {
    window.open_alert_dialog(cx, move |alert, _, _| alert.title(title).description(message.clone()).ok_text("OK"));
}
