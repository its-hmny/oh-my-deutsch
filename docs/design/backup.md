# Backup and restore: design

Status: agreed with the owner on 2026-12-06 and built on the
`feature/backup` branch. At the coordinator's request, this branch also makes
the `store`, `app.rs` and menu changes.

## Purpose

All progress lives in one SQLite file, `progress.db` in the platform data
directory (`dirs::data_dir()/oh-my-deutsch/`). It holds every drill answer and
Leitner box, lesson runs, drill setups, and the text and voice chats. If that
file is lost, months of history go with it, and there is no way to move it to
another computer.

Backup answers both: the learner saves a copy wherever they like (iCloud
Drive, a USB stick, another Mac) and restores it later or elsewhere.

What isn't in `progress.db` isn't backed up: the speech models (`models/`,
large and downloaded again on demand) and Claude Code's own session files. A
restored chat on another computer still shows its whole transcript. Resuming
it falls back to fresh sessions seeded with the last turns, as
[chat.md](chat.md#resuming-a-chat) already describes.

## Decisions

| Topic | Decision |
| --- | --- |
| Automatic backups | **None** (owner decision). The learner backs up by hand. The only copies the app makes on its own are the safety copies before a restore. |
| Commands | A new **File** menu, between the app menu and Edit: *Back Up Now…* and *Restore from Backup…*. No buttons in the panes, since Progress only shows information ([stats.md](stats.md)). |
| Format | **SQLite only** (owner decision): a backup is a `.db` file, the same format as `progress.db`, and Restore reads it. No JSON or CSV export. |
| Making a copy | `VACUUM INTO`: a consistent, compacted copy of the live database, never a raw copy of the open file. |
| Restoring | SQLite's online backup API copies the backup into the open connection (rusqlite's `backup` feature, agreed with the owner). No open file is renamed or overwritten, which Windows forbids. |
| Restore safety | Validate the file, copy the current data to `backups/before-restore-….db`, replace, migrate, then rebuild the panes. |

## Commands

Both use the platform's file dialogs (`cx.prompt_for_new_path`,
`cx.prompt_for_paths`), which GPUI provides on macOS, Windows and Linux.

### Back Up Now…

A save dialog in the user's Documents folder (or their home folder), named
`Oh My Deutsch 2026-12-06.db` by `store.now()`'s local date. The copy is one
`VACUUM INTO`, a few milliseconds for a database of a few MB, so there is no
progress state. It's written to `<name>.partial` and renamed into place, so a
failed copy never replaces a file the dialog agreed to overwrite. A failure
opens an alert, `Couldn’t back up`, with the reason. Success needs no message:
the file is where the learner put it.

### Restore from Backup…

1. An open dialog for one file.
2. The file is checked (see "Validation"). If it fails, an alert,
   `Couldn’t restore`, says why, and nothing changes.
3. A confirmation, as an alert dialog
   ([screenshot](../screenshots/restore-confirm-light.png)):

   ```
   Replace your progress with this backup?

   It holds 1,956 answers and 13 lesson runs, the latest from
   November 30, 2026, 09:49. Your current progress is saved first,
   so you can switch back.

                                   [ Cancel ]  [ Restore ]
   ```

   *Restore* has the danger style; Escape and *Cancel* leave everything as it
   was. Kinds with no rows (here, chats) are left out of the counts. The date
   is the backup's latest answer, lesson run or chat message, since a file's
   modification time doesn't survive every copy.
4. The current data is copied to `backups/before-restore-2026-12-06-091200.db`
   next to `progress.db`. A second restore in the same second gets `-2`.
   Safety copies are never pruned; they are small and only made here.
5. The backup replaces the live data, and the migrations it lacks run. If a
   migration fails, the safety copy is put back and the error is shown.
6. The app rebuilds every pane from the store and shows Lessons. An open drill
   session or chat closes without saving anything more, since its ids belong
   to the data that was replaced.
7. A notification, `Progress restored · Your previous progress was saved
   first.`, with *Show in Finder* (*Show in Explorer* on Windows, *Show in
   Files* on Linux), which reveals the safety copy
   ([screenshot](../screenshots/restore-done-light.png)). To switch back, the
   learner restores that file.

## Validation

`store::backup::inspect(path)` opens the file read-only, apart from the live
store, and returns a `BackupInfo { schema, newest, answers, lesson_runs,
chats }` or a `BackupError`, whose `Display` is the message the alert shows:

| Check | Error | Message |
| --- | --- | --- |
| The file exists and is an SQLite database | `NotABackup` | This file isn't an Oh My Deutsch backup. |
| `PRAGMA integrity_check` is `ok` | `Damaged` | This backup is damaged and can't be restored. |
| It has the original `attempts`, `srs` and `lesson_runs` tables | `NotABackup` | (as above) |
| `user_version` ≤ `MIGRATIONS.len()` | `Newer` | This backup was made by a newer version of Oh My Deutsch. Update the app to restore it. |
| It isn't the open `progress.db` itself | `InUse` | This is the progress file the app is using, not a backup. |

An older `user_version` is fine: the restored data is migrated, the same way
an old `progress.db` is at launch.

## Code

- `src/store/backup.rs`, tests in `backup_tests.rs`:
  - `inspect(path)`, see "Validation".
  - `Store::backup_file_name()`: the suggested name, by `self.now()`.
  - `Store::back_up_to(path)`: `VACUUM INTO` a `.partial` file, then rename.
  - `Store::restore_from(path, safety_dir)`: inspect, safety copy, copy in with
    one `Backup::step(-1)`, migrate (or put the safety copy back), bump
    `revision`. Returns the safety copy's path.
  - `backups_dir()`: `backups/` next to `progress.db`.
- `src/ui/backup.rs`: the two commands, the confirmation, the notification
  and the error alerts. `open_confirmation` is the screenshots' hook.
- `src/app.rs`: the panes moved into a `Panes` struct, so
  `OhMyDeutsch::reload` can rebuild them all after a restore.
- `src/menu.rs`: the File menu and its `BackUpNow` and `RestoreFromBackup`
  actions. Neither has a shortcut.
- `src/stats`: `date_label(day)`, `"December 3, 2026"`, for the confirmation.
- `examples/screenshots.rs`: a scene that backs up the seeded history to a temp
  folder, opens the confirmation, presses Enter and shows the result.

The tests run against `Store::open_in_memory()` and files in a fresh temp
folder: a backup can be inspected; it replaces an existing file and leaves no
`.partial`; non-databases, other databases and newer backups are rejected; a
restore replaces the data, keeps a readable safety copy and never overwrites
an earlier one; an original-schema (`user_version` 0) backup is migrated to the
current schema; a rejected restore changes nothing and makes no safety copy;
the live file is refused; the suggested name follows the pinned clock.
