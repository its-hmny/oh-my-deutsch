//! Persistent progress: every attempt plus a Leitner spaced-repetition box per item.
//!
//! Items are identified by `(drill, key)`, where `key` is the entry's unique field
//! in its content file (noun `word`, prefix `verb`, irregular `infinitive`).
//!
//! Leitner scheme: a correct answer moves the item up one box (max [`MAX_BOX`]),
//! a wrong answer sends it back to box 1. Each box has a review interval, and an
//! item is *due* once that interval has passed since its last attempt.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::Global;
use rusqlite::{Connection, OptionalExtension, params};

use crate::practice::Drill;

pub const MAX_BOX: u8 = 5;

const DAY: i64 = 24 * 60 * 60;

/// Review interval in seconds for each box (index 0 = box 1).
const INTERVALS: [i64; MAX_BOX as usize] = [0, DAY, 3 * DAY, 7 * DAY, 21 * DAY];

pub type Result<T> = rusqlite::Result<T>;

/// Aggregate numbers for one drill.
#[derive(Clone, Copy, Debug, Default)]
pub struct DrillStats {
    pub attempts: u32,
    pub correct: u32,
    /// Distinct items answered at least once.
    pub seen: u32,
    /// Items in the top Leitner box.
    pub mastered: u32,
    /// Seen items whose review is due now.
    pub due: u32,
}

/// Results of a lesson's exercises across all runs.
#[derive(Clone, Copy, Debug)]
pub struct LessonProgress {
    pub runs: u32,
    /// Best score so far, as `(correct, total)`.
    pub best: (u32, u32),
    pub last_at: i64,
}

/// SRS state of one item.
#[derive(Clone, Copy, Debug)]
pub struct ItemState {
    pub leitner_box: u8,
    pub due_at: i64,
}

pub struct Store {
    conn: Connection,
}

/// Lets views reach the store via `cx.global::<Store>()` / `cx.global_mut::<Store>()`.
impl Global for Store {}

impl Store {
    /// Opens (or creates) the database in the platform data dir,
    /// e.g. `~/Library/Application Support/oh-my-deutsch/progress.db` on macOS.
    pub fn open_default() -> Result<Self> {
        let dir = dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("oh-my-deutsch");
        std::fs::create_dir_all(&dir).map_err(|err| rusqlite::Error::ToSqlConversionFailure(err.into()))?;
        Self::open(dir.join("progress.db"))
    }

    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS attempts (
                 id      INTEGER PRIMARY KEY,
                 drill   TEXT    NOT NULL,
                 item    TEXT    NOT NULL,
                 correct INTEGER NOT NULL,
                 answer  TEXT    NOT NULL,
                 at      INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS attempts_by_item ON attempts (drill, item);
             CREATE TABLE IF NOT EXISTS srs (
                 drill   TEXT    NOT NULL,
                 item    TEXT    NOT NULL,
                 box     INTEGER NOT NULL,
                 due_at  INTEGER NOT NULL,
                 PRIMARY KEY (drill, item)
             );
             CREATE TABLE IF NOT EXISTS lesson_runs (
                 id      INTEGER PRIMARY KEY,
                 lesson  TEXT    NOT NULL,
                 correct INTEGER NOT NULL,
                 total   INTEGER NOT NULL,
                 at      INTEGER NOT NULL
             );",
        )?;
        Ok(Self { conn })
    }

    /// Records an attempt and updates the item's Leitner box.
    pub fn record(&mut self, drill: Drill, item: &str, correct: bool, answer: &str) -> Result<ItemState> {
        let now = now();
        let current = self.item_state(drill, item)?.map_or(1, |s| s.leitner_box);
        let leitner_box = if correct { (current + 1).min(MAX_BOX) } else { 1 };
        let state = ItemState { leitner_box, due_at: now + INTERVALS[leitner_box as usize - 1] };

        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO attempts (drill, item, correct, answer, at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![drill.as_str(), item, correct, answer, now],
        )?;
        tx.execute(
            "INSERT INTO srs (drill, item, box, due_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (drill, item) DO UPDATE SET box = excluded.box, due_at = excluded.due_at",
            params![drill.as_str(), item, state.leitner_box, state.due_at],
        )?;
        tx.commit()?;
        Ok(state)
    }

    /// SRS state of an item, or `None` if it was never answered.
    pub fn item_state(&self, drill: Drill, item: &str) -> Result<Option<ItemState>> {
        self.conn
            .query_row(
                "SELECT box, due_at FROM srs WHERE drill = ?1 AND item = ?2",
                params![drill.as_str(), item],
                |row| Ok(ItemState { leitner_box: row.get(0)?, due_at: row.get(1)? }),
            )
            .optional()
    }

    /// Every item of the drill that has been answered at least once, with its state.
    pub fn item_states(&self, drill: Drill) -> Result<Vec<(String, ItemState)>> {
        let mut stmt = self.conn.prepare("SELECT item, box, due_at FROM srs WHERE drill = ?1")?;
        stmt.query_map(params![drill.as_str()], |row| {
            Ok((row.get(0)?, ItemState { leitner_box: row.get(1)?, due_at: row.get(2)? }))
        })?
        .collect()
    }

    /// Records a completed run through a lesson's exercises.
    /// `lesson` is [`crate::content::lessons::Lesson::id`].
    pub fn record_lesson_run(&mut self, lesson: &str, correct: u32, total: u32) -> Result<()> {
        self.conn.execute(
            "INSERT INTO lesson_runs (lesson, correct, total, at) VALUES (?1, ?2, ?3, ?4)",
            params![lesson, correct, total, now()],
        )?;
        Ok(())
    }

    /// Progress of every lesson that has been run at least once, keyed by lesson id.
    pub fn lesson_progress(&self) -> Result<HashMap<String, LessonProgress>> {
        let mut stmt = self.conn.prepare(
            "SELECT lesson, COUNT(*), MAX(at),
                    (SELECT correct FROM lesson_runs b WHERE b.lesson = a.lesson
                     ORDER BY CAST(correct AS REAL) / MAX(total, 1) DESC, at DESC LIMIT 1),
                    (SELECT total FROM lesson_runs b WHERE b.lesson = a.lesson
                     ORDER BY CAST(correct AS REAL) / MAX(total, 1) DESC, at DESC LIMIT 1)
             FROM lesson_runs a GROUP BY lesson",
        )?;
        stmt.query_map([], |row| {
            Ok((
                row.get(0)?,
                LessonProgress { runs: row.get(1)?, last_at: row.get(2)?, best: (row.get(3)?, row.get(4)?) },
            ))
        })?
        .collect()
    }

    pub fn stats(&self, drill: Drill) -> Result<DrillStats> {
        let (attempts, correct) = self.conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(correct), 0) FROM attempts WHERE drill = ?1",
            params![drill.as_str()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let (seen, mastered, due) = self.conn.query_row(
            "SELECT COUNT(*),
                    COALESCE(SUM(box = ?2), 0),
                    COALESCE(SUM(due_at <= ?3), 0)
             FROM srs WHERE drill = ?1",
            params![drill.as_str(), MAX_BOX, now()],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        Ok(DrillStats { attempts, correct, seen, mastered, due })
    }
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leitner_boxes() {
        let mut store = Store::open_in_memory().unwrap();
        let d = Drill::Articles;
        assert!(store.item_state(d, "Tisch").unwrap().is_none());

        assert_eq!(store.record(d, "Tisch", true, "der").unwrap().leitner_box, 2);
        assert_eq!(store.record(d, "Tisch", true, "der").unwrap().leitner_box, 3);
        assert_eq!(store.record(d, "Tisch", false, "die").unwrap().leitner_box, 1);
        for _ in 0..10 {
            store.record(d, "Tisch", true, "der").unwrap();
        }
        assert_eq!(store.item_state(d, "Tisch").unwrap().unwrap().leitner_box, MAX_BOX);

        let stats = store.stats(d).unwrap();
        assert_eq!((stats.attempts, stats.correct, stats.seen, stats.mastered), (13, 12, 1, 1));
        assert_eq!(store.stats(Drill::PrefixVerbs).unwrap().attempts, 0);
    }

    #[test]
    fn lesson_runs() {
        let mut store = Store::open_in_memory().unwrap();
        store.record_lesson_run("01/a", 10, 20).unwrap();
        store.record_lesson_run("01/a", 18, 20).unwrap();
        store.record_lesson_run("01/a", 12, 20).unwrap();
        let progress = store.lesson_progress().unwrap();
        let a = progress["01/a"];
        assert_eq!((a.runs, a.best), (3, (18, 20)));
        assert!(!progress.contains_key("01/b"));
    }
}
