use std::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::content::lessons::ExerciseKind;
use crate::practice::Drill;
use crate::store::GroupScore;

/// A fresh, empty folder under the system temp dir, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("oh-my-deutsch-backup-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// An in-memory store with one answer for `item`, a lesson run and a chat.
fn store_with(item: &str) -> Store {
    let mut store = Store::open_in_memory().unwrap();
    store.set_clock(1_796_558_400); // 2026-12-06 12:00 UTC
    store.record(Drill::Articles, item, true, "der").unwrap();
    store.record_lesson_run("01/a", 0, &[GroupScore { kind: ExerciseKind::Luecke, correct: 3, total: 4 }]).unwrap();
    let chat = store.create_conversation("Im Café", "free", None, "A2", false).unwrap();
    store.append_chat_turn(chat, "learner", "Ich möchte einen Kaffee.").unwrap();
    store
}

#[test]
fn a_backup_can_be_inspected() {
    let dir = TempDir::new();
    let path = dir.join("backup.db");
    store_with("Hund").back_up_to(&path).unwrap();

    let info = inspect(&path).unwrap();
    assert_eq!(info.schema as usize, MIGRATIONS.len());
    assert_eq!((info.answers, info.lesson_runs, info.chats), (1, 1, 1));
    assert!(info.newest.is_some());
    assert_eq!(dir.files(), ["backup.db"]);
}

#[test]
fn a_backup_replaces_an_existing_file() {
    let dir = TempDir::new();
    let path = dir.join("backup.db");
    std::fs::write(&path, "old").unwrap();
    store_with("Hund").back_up_to(&path).unwrap();
    assert_eq!(inspect(&path).unwrap().answers, 1);
    assert_eq!(dir.files(), ["backup.db"]);
}

#[test]
fn inspect_rejects_what_isnt_a_backup() {
    let dir = TempDir::new();
    assert!(matches!(inspect(&dir.join("missing.db")), Err(BackupError::NotABackup)));

    let text = dir.join("notes.db");
    std::fs::write(&text, "Hallo, this is not a database at all, just some text.").unwrap();
    assert!(matches!(inspect(&text), Err(BackupError::NotABackup)));

    let other = dir.join("other.db");
    Connection::open(&other).unwrap().execute_batch("CREATE TABLE things (id INTEGER);").unwrap();
    assert!(matches!(inspect(&other), Err(BackupError::NotABackup)));
}

#[test]
fn inspect_rejects_a_newer_backup() {
    let dir = TempDir::new();
    let path = dir.join("backup.db");
    store_with("Hund").back_up_to(&path).unwrap();
    Connection::open(&path).unwrap().pragma_update(None, "user_version", MIGRATIONS.len() as u32 + 1).unwrap();
    assert!(matches!(inspect(&path), Err(BackupError::Newer)));
}

#[test]
fn restore_replaces_the_data_and_keeps_a_safety_copy() {
    let dir = TempDir::new();
    let path = dir.join("backup.db");
    store_with("Hund").back_up_to(&path).unwrap();

    let mut store = store_with("Katze");
    let revision = store.revision();
    let safety = store.restore_from(&path, &dir.join("backups")).unwrap();
    assert!(store.item_state(Drill::Articles, "Hund").unwrap().is_some());
    assert!(store.item_state(Drill::Articles, "Katze").unwrap().is_none());
    assert_ne!(store.revision(), revision);

    // The safety copy holds what was there before.
    assert!(safety.file_name().unwrap().to_string_lossy().starts_with("before-restore-"));
    let before = Store::open(&safety).unwrap();
    assert!(before.item_state(Drill::Articles, "Katze").unwrap().is_some());

    // A second restore in the same second doesn't overwrite the first safety copy.
    let second = store.restore_from(&path, &dir.join("backups")).unwrap();
    assert_ne!(second, safety);
}

#[test]
fn restore_migrates_an_older_backup() {
    let dir = TempDir::new();
    let path = dir.join("old.db");
    Connection::open(&path)
        .unwrap()
        .execute_batch(
            "CREATE TABLE attempts (id INTEGER PRIMARY KEY, drill TEXT NOT NULL, item TEXT NOT NULL,
                     correct INTEGER NOT NULL, answer TEXT NOT NULL, at INTEGER NOT NULL);
             CREATE TABLE srs (drill TEXT NOT NULL, item TEXT NOT NULL, box INTEGER NOT NULL,
                     due_at INTEGER NOT NULL, PRIMARY KEY (drill, item));
             CREATE TABLE lesson_runs (id INTEGER PRIMARY KEY, lesson TEXT NOT NULL, correct INTEGER NOT NULL,
                     total INTEGER NOT NULL, at INTEGER NOT NULL);
             INSERT INTO attempts (drill, item, correct, answer, at) VALUES ('articles', 'Tisch', 1, 'der', 0);
             INSERT INTO srs VALUES ('articles', 'Tisch', 2, 86400);",
        )
        .unwrap();
    let info = inspect(&path).unwrap();
    assert_eq!((info.schema, info.answers, info.chats), (0, 1, 0));

    let mut store = store_with("Hund");
    store.restore_from(&path, &dir.join("backups")).unwrap();
    let version: u32 = store.conn.query_row("PRAGMA user_version", [], |row| row.get(0)).unwrap();
    assert_eq!(version as usize, MIGRATIONS.len());
    assert_eq!(store.item_state(Drill::Articles, "Tisch").unwrap().unwrap().leitner_box, 2);
    // Tables and columns from later migrations work.
    store.set_drill_setup(Drill::Articles, "{}").unwrap();
    assert!(store.conversations(true).unwrap().is_empty());
}

#[test]
fn a_rejected_restore_changes_nothing() {
    let dir = TempDir::new();
    let path = dir.join("notes.db");
    std::fs::write(&path, "not a database, only some words to fill the file up a bit.").unwrap();
    let mut store = store_with("Katze");
    assert!(matches!(store.restore_from(&path, &dir.join("backups")), Err(BackupError::NotABackup)));
    assert!(store.item_state(Drill::Articles, "Katze").unwrap().is_some());
    assert!(!dir.join("backups").exists());
}

#[test]
fn restore_refuses_the_live_file() {
    let dir = TempDir::new();
    let path = dir.join("progress.db");
    let mut store = Store::open(&path).unwrap();
    assert!(matches!(store.restore_from(&path, &dir.join("backups")), Err(BackupError::InUse)));
}

#[test]
fn backup_file_name_uses_the_store_clock() {
    let name = store_with("Hund").backup_file_name().unwrap();
    // Noon UTC is the 5th, 6th or 7th in any time zone.
    assert!(["05", "06", "07"].iter().any(|day| name == format!("Oh My Deutsch 2026-12-{day}.db")), "{name}");
}

#[test]
fn the_last_backup_is_remembered_and_survives_a_restore() {
    let dir = TempDir::new();
    let path = dir.join("Oh My Deutsch 2026-12-06.db");
    let mut store = store_with("Hund");
    assert_eq!(store.last_backup().unwrap(), None);
    store.back_up_to(&path).unwrap();
    store.record_backup(&path).unwrap();
    let last = LastBackup { at: store.now(), path: path.clone() };
    assert_eq!(store.last_backup().unwrap().as_ref(), Some(&last));

    // The backup was made before it was recorded, so it doesn't know about itself.
    store.restore_from(&path, &dir.join("backups")).unwrap();
    assert_eq!(store.last_backup().unwrap(), Some(last));
}

#[test]
fn the_summary_counts_the_live_data() {
    let info = store_with("Hund").summary().unwrap();
    assert_eq!((info.schema as usize, info.answers, info.lesson_runs, info.chats), (MIGRATIONS.len(), 1, 1, 1));
}

#[test]
fn safety_copies_are_listed_newest_first() {
    let dir = TempDir::new();
    for name in [
        "before-restore-2026-12-06-091200.db",
        "before-restore-2026-12-06-091200-2.db",
        "before-restore-2026-11-28-184000.db",
        "Oh My Deutsch 2026-12-06.db",
        "before-restore-garbage.db",
    ] {
        std::fs::write(dir.join(name), "").unwrap();
    }
    let copies = safety_copies(&dir.0);
    let names: Vec<_> = copies.iter().map(|copy| copy.path.file_name().unwrap().to_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "before-restore-2026-12-06-091200-2.db",
            "before-restore-2026-12-06-091200.db",
            "before-restore-2026-11-28-184000.db"
        ]
    );
    assert_eq!(copies[2].made, (2026, 11, 28, "18:40".to_string()));
    assert!(safety_copies(&dir.join("missing")).is_empty());
}

/// A backup made before `migrations/` existed restores and migrates as it did.
#[test]
fn restores_a_backup_made_before_the_shared_migrations() {
    let dir = TempDir::new();
    for version in [3, crate::store::tests::legacy::MIGRATIONS.len()] {
        let path = dir.join(&format!("old-{version}.db"));
        let conn = crate::store::tests::legacy::database(version);
        conn.execute(
            "INSERT INTO attempts (drill, item, correct, answer, at) VALUES ('articles', 'Tisch', 1, 'der', 0)",
            [],
        )
        .unwrap();
        conn.execute("VACUUM INTO ?1", [path.to_str().unwrap()]).unwrap();
        assert_eq!(inspect(&path).unwrap().schema as usize, version);

        let mut store = Store::open_in_memory().unwrap();
        store.restore_from(&path, &dir.join("safety")).unwrap();
        assert_eq!(store.stats(Drill::Articles).unwrap().attempts, 1);
        let user_version: u32 = store.conn.query_row("PRAGMA user_version", [], |row| row.get(0)).unwrap();
        assert_eq!(user_version as usize, MIGRATIONS.len());
    }
}
