# Backup and restore: design

Status: agreed with the owner on 2026-12-06 and built on the
`feature/backup` branch. At the coordinator's request, this branch also makes
the `store`, `app.rs` and menu changes. The same day the owner added a
**Settings** section, with the backup commands on its Data page and the voice
preferences on a Voice page; see "Settings" below.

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
| Commands | *Back Up Now…* and *Restore from Backup…*, in a new **File** menu (between the app menu and Edit) and on *Settings › Data*. Progress stays information-only ([stats.md](stats.md)). |
| Settings | A **Settings** section at the bottom of the sidebar, opened with ⌘, (*Oh My Deutsch › Settings…*), the usual Mac shortcut. It's a pane in the main window, not a separate window (owner decision). Two tabs, **Data** and **Voice**, under a *Settings* title like Progress's tabs. |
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
6. The app rebuilds every pane from the store and stays in the same section,
   and reloads the voice preferences. An open drill session or chat closes
   without saving anything more, since its ids belong to the data that was
   replaced. When this computer last backed up (`last_backup`) is kept.
7. A notification, `Progress restored · Your previous progress was saved
   first.`, with *Show in Finder* (*Show in Explorer* on Windows, *Show in
   Files* on Linux), which reveals the safety copy
   ([screenshot](../screenshots/restore-done-light.png)). To switch back, the
   learner restores that file, listed on *Settings › Data*.

## Settings

The owner saw a separate Settings window and a Backup tab in Progress as
previews, and chose a section in the main window. GPUI Kit's `Settings`
component was tried first; its own search field and page list made a second
sidebar for only two pages, so the pane is a *Settings* title and two
underlined tabs instead, like Progress. Each tab is one list of rows (name and
explanation on the left, the control on the right) with no group headings,
which the owner found redundant.

**Data** ([screenshot](../screenshots/settings-data-light.png)):

| Item | Shows | Button |
| --- | --- | --- |
| Your progress | `1,956 answers, 13 lesson runs and 8 chats, kept in ~/Library/Application Support/oh-my-deutsch.` | *Show in Finder* (reveals `progress.db`) |
| Back up | `Last backup: December 3, 2026, 09:12, to Oh My Deutsch 2026-12-03.db.`, or `No backups yet. Save a copy somewhere safe, like iCloud Drive or a USB stick.` | *Back Up Now…* |
| Restore | `Replace your progress with a backup. Your current progress is saved first.` | *Restore from Backup…* |
| Before the restore on *date* (one per safety copy, newest first) | what it holds | *Restore…*, through the same confirmation |

The last backup is remembered by `Store::record_backup` in the `settings`
table (migration 5). The page is read again whenever the store's revision
changes.

**Voice** ([screenshot](../screenshots/settings-voice-light.png)): *Voice*
(the installed voices; disabled until one is), *Pace* (0.8× to 1.1×; 0.7× is
left to a chat's *Slower*), *Hide text*, and the speech models card with its
downloads and removals. The preferences used to reset at each launch; they're
now saved in the `settings` table under `voice`. The Voice pane shows the
models card only until Voice is set up, and shares its download state with
this page.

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
  - `Store::summary()`, `record_backup`, `last_backup`, `local_time`, and
    `safety_copies(dir)`, which reads each copy's time from its name.
- `src/ui/backup.rs`: the two commands, the confirmation (`confirm_restore`,
  which takes what to do once restored), the notification and the error
  alerts, and the `BackupsDir` global the screenshots point elsewhere.
- `src/ui/settings.rs`: `SettingsPane`, the Data and Voice pages. It emits
  `Restored` after a restore started there.
- `src/ui/voice`: `load_settings` and `update_settings` save the voice
  preferences; `ChatPane::new` takes the shared `VoiceSetup`.
- `src/app.rs`: the panes moved into a `Panes` struct, so
  `OhMyDeutsch::reload` can rebuild them all after a restore; `Section::Settings`
  sits in the sidebar's footer.
- `src/menu.rs`: the File menu, *Settings…* (⌘,) in the app menu, and their
  actions.
- `src/stats`: `date_label(day)`, `"December 3, 2026"`, for the confirmation.
- `examples/screenshots.rs`: a scene that backs up the seeded history to a temp
  folder, opens the confirmation, presses Enter and shows the result; and the
  two Settings pages.

The tests run against `Store::open_in_memory()` and files in a fresh temp
folder: a backup can be inspected; it replaces an existing file and leaves no
`.partial`; non-databases, other databases and newer backups are rejected; a
restore replaces the data, keeps a readable safety copy and never overwrites
an earlier one; an original-schema (`user_version` 0) backup is migrated to the
current schema; a rejected restore changes nothing and makes no safety copy;
the live file is refused; the suggested name follows the pinned clock; the
last backup is remembered and survives a restore; safety copies are listed
newest first; settings are saved, replaced and removed.
