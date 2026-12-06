//! The File menu's Back Up Now… and Restore from Backup…: file dialogs, the
//! restore confirmation and the result. The work itself is `store::backup`.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::{
    WindowExt as _,
    button::{Button, ButtonVariant},
    notification::Notification,
};
use gpui_kit::*;

use crate::stats;
use crate::store::Store;
use crate::store::backup::{self, BackupInfo};

actions!(oh_my_deutsch, [BackUpNow, RestoreFromBackup]);

/// Where restores put their safety copies. A global so the screenshots can point it elsewhere.
pub struct BackupsDir(pub PathBuf);

impl Global for BackupsDir {}

pub fn init(cx: &mut App) {
    cx.set_global(BackupsDir(backup::backups_dir()));
}

pub fn backups_dir(cx: &App) -> PathBuf {
    cx.global::<BackupsDir>().0.clone()
}

/// What to do once a backup has replaced the progress: rebuild the panes.
pub type OnRestored = Rc<dyn Fn(&mut Window, &mut App)>;

/// Asks where to save a copy of the progress database, then writes it.
pub fn back_up(window: &mut Window, cx: &mut App) {
    let store = cx.global::<Store>();
    let name = store.backup_file_name().unwrap_or_else(|_| "Oh My Deutsch.db".into());
    let dir = dirs::document_dir().or_else(dirs::home_dir).unwrap_or_else(|| PathBuf::from("."));
    let chosen = cx.prompt_for_new_path(&dir, Some(&name));
    window
        .spawn(cx, async move |cx| {
            let path = match chosen.await {
                Ok(Ok(Some(path))) => path,
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(err)) => return show_error(cx, "Couldn’t back up", format!("{err}.")),
            };
            let written = cx.update(|_, cx| {
                let store = cx.global_mut::<Store>();
                store.back_up_to(&path)?;
                store.record_backup(&path).map_err(backup::BackupError::from)
            });
            if let Ok(Err(err)) = written {
                show_error(cx, "Couldn’t back up", err.to_string());
            }
        })
        .detach();
}

/// Asks for a backup, checks it, confirms, then replaces the progress with it.
pub fn restore(on_restored: OnRestored, window: &mut Window, cx: &mut App) {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some("Restore".into()),
    });
    window
        .spawn(cx, async move |cx| {
            let path = match chosen.await {
                Ok(Ok(Some(mut paths))) if !paths.is_empty() => paths.swap_remove(0),
                Ok(Ok(_)) | Err(_) => return,
                Ok(Err(err)) => return show_error(cx, "Couldn’t restore", format!("{err}.")),
            };
            match backup::inspect(&path) {
                Ok(info) => {
                    let _ =
                        cx.update(|window, cx| confirm_restore(path, backups_dir(cx), &info, on_restored, window, cx));
                }
                Err(err) => show_error(cx, "Couldn’t restore", err.to_string()),
            }
        })
        .detach();
}

/// Asks before replacing the progress with the backup at `path`, which [`backup::inspect`]
/// described as `info`. The current progress is copied to `safety_dir` first.
pub fn confirm_restore(
    path: PathBuf,
    safety_dir: PathBuf,
    info: &BackupInfo,
    on_restored: OnRestored,
    window: &mut Window,
    cx: &mut App,
) {
    let description = format!("{} Your current progress is saved first, so you can switch back.", summary(info));
    window.open_alert_dialog(cx, move |alert, _, _| {
        let (path, safety_dir, on_restored) = (path.clone(), safety_dir.clone(), on_restored.clone());
        alert
            .title("Replace your progress with this backup?")
            .description(description.clone())
            .confirm()
            .ok_text("Restore")
            .ok_variant(ButtonVariant::Danger)
            .cancel_text("Cancel")
            .on_ok(move |_, window, cx| {
                let (path, safety_dir, on_restored) = (path.clone(), safety_dir.clone(), on_restored.clone());
                // Rebuilding the panes and opening the next surface wait until this dialog has closed.
                window.defer(cx, move |window, cx| match cx.global_mut::<Store>().restore_from(&path, &safety_dir) {
                    Ok(safety) => {
                        on_restored(window, cx);
                        notify_restored(safety, window, cx);
                    }
                    Err(err) => open_error(window, cx, "Couldn’t restore", err.to_string()),
                });
                true
            })
    });
}

/// `It holds 1,240 answers, 14 lesson runs and 8 chats, the latest from December 3, 2026, 09:12.`
fn summary(info: &BackupInfo) -> String {
    match &info.newest {
        Some((day, time)) => format!("It holds {}, the latest from {}, {time}.", counts(info), stats::date_label(*day)),
        None => "It holds no answers, lesson runs or chats.".to_string(),
    }
}

/// `1,240 answers, 14 lesson runs and 8 chats`; kinds with none are left out.
pub fn counts(info: &BackupInfo) -> String {
    let mut counts: Vec<String> = [
        (info.answers, "answer", "answers"),
        (info.lesson_runs, "lesson run", "lesson runs"),
        (info.chats, "chat", "chats"),
    ]
    .into_iter()
    .filter(|(count, _, _)| *count > 0)
    .map(|(count, one, many)| plural(count, one, many))
    .collect();
    let Some(last) = counts.pop() else { return "no answers, lesson runs or chats".to_string() };
    if counts.is_empty() { last } else { format!("{} and {last}", counts.join(", ")) }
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

/// The command that shows a file in the platform's file manager.
#[cfg(target_os = "macos")]
pub const REVEAL: &str = "Show in Finder";
#[cfg(target_os = "windows")]
pub const REVEAL: &str = "Show in Explorer";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub const REVEAL: &str = "Show in Files";

fn show_error(cx: &mut AsyncWindowContext, title: &'static str, message: String) {
    let _ = cx.update(|window, cx| open_error(window, cx, title, message));
}

fn open_error(window: &mut Window, cx: &mut App, title: &'static str, message: String) {
    window.open_alert_dialog(cx, move |alert, _, _| alert.title(title).description(message.clone()).ok_text("OK"));
}
