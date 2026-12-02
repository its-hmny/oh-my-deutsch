//! Persistent progress: every attempt plus a Leitner spaced-repetition box per item.
//!
//! Items are identified by `(drill, key)`, where `key` is the entry's unique field
//! in its content file (noun `word`, prefix `verb`, irregular `infinitive`).
//!
//! Leitner scheme: a correct answer moves the item up one box (max [`MAX_BOX`]),
//! a wrong answer sends it back to box 1. Each box has a review interval, and an
//! item is *due* once that interval has passed since its last attempt.
//!
//! Drill attempts belong to a session (one sitting of up to 20 items); lesson
//! runs get a session too, so Progress can tell first tries from retries and
//! estimate time practised. The schema evolves through [`MIGRATIONS`], tracked
//! by SQLite's `user_version`. Read-only queries for Progress live in [`stats`].

mod stats;

pub use stats::{AttemptRow, LessonRunRow};

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::Global;
use rusqlite::{Connection, OptionalExtension, params};

use crate::content::lessons::ExerciseKind;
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

/// One answer to record, see [`Store::record_attempt`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Attempt<'a> {
    pub correct: bool,
    pub answer: &'a str,
    /// The session it belongs to, from [`Store::start_session`].
    pub session: Option<i64>,
    /// `false` for an in-session retry of an item answered wrong earlier.
    pub first_try: bool,
    /// The hint (⌘E) was revealed before answering.
    pub hinted: bool,
    /// Per-part results of an irregular verbs answer.
    pub parts: Option<Parts>,
}

/// Which parts of an irregular verbs answer were right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parts {
    pub praeteritum: bool,
    pub partizip2: bool,
    /// `None` when no auxiliary was typed (it's optional).
    pub auxiliary: Option<bool>,
}

impl Parts {
    fn to_json(self) -> String {
        let auxiliary = self.auxiliary.map_or("null", |ok| if ok { "true" } else { "false" });
        format!(r#"{{"praeteritum":{},"partizip2":{},"auxiliary":{auxiliary}}}"#, self.praeteritum, self.partizip2)
    }
}

/// Score of one exercise group in a lesson run.
#[derive(Clone, Copy, Debug)]
pub struct GroupScore {
    pub kind: ExerciseKind,
    pub correct: u32,
    pub total: u32,
}

/// SRS state of one item.
#[derive(Clone, Copy, Debug)]
pub struct ItemState {
    pub leitner_box: u8,
    pub due_at: i64,
}

/// A row of the chat history list.
#[derive(Clone, Debug)]
pub struct ConversationSummary {
    pub id: i64,
    pub title: String,
    /// `free`, `topic`, `role_play` or `of_the_day`.
    pub mode: String,
    /// Topic or scenario key; `None` for a free chat.
    pub topic: Option<String>,
    pub level: String,
    pub partner_session: Option<String>,
    pub tutor_session: Option<String>,
    pub updated_at: i64,
    /// Learner messages.
    pub turns: u32,
    pub issues: u32,
}

/// One stored message of a conversation.
#[derive(Clone, Debug)]
pub struct ChatTurn {
    pub id: i64,
    /// `learner`, `partner`, `help_question` or `help_answer`.
    pub role: String,
    pub text: String,
    /// The Tutor's JSON feedback, on learner turns once it has arrived.
    pub feedback: Option<String>,
}

/// One issue the Tutor found in a learner message, as stored in `chat_issues`.
#[derive(Clone, Debug)]
pub struct ChatIssue {
    pub original: String,
    pub suggestion: String,
    pub category: String,
    /// `error` or `suggestion`.
    pub severity: String,
    pub explanation_de: String,
    pub explanation_en: String,
    pub lemma: Option<String>,
}

pub struct Store {
    conn: Connection,
    /// Bumped on every write, so views can cache what they derive from the store.
    revision: u64,
    /// A fixed "now" instead of the system clock, see [`Store::set_clock`].
    clock: Option<i64>,
}

/// Schema changes after the original three tables, applied in order. Entry `i`
/// moves the database to `user_version` `i + 1`. Never edit a shipped entry;
/// append a new one.
const MIGRATIONS: &[&str] = &[
    // 1: sessions, first tries, hints, irregular verbs' parts, lesson group scores.
    "CREATE TABLE sessions (
         id          INTEGER PRIMARY KEY,
         source      TEXT    NOT NULL,
         started_at  INTEGER NOT NULL,
         ended_at    INTEGER NOT NULL
     );
     ALTER TABLE attempts ADD COLUMN session_id INTEGER REFERENCES sessions (id);
     ALTER TABLE attempts ADD COLUMN first_try INTEGER;
     ALTER TABLE attempts ADD COLUMN hinted INTEGER;
     ALTER TABLE attempts ADD COLUMN parts TEXT;
     ALTER TABLE lesson_runs ADD COLUMN session_id INTEGER REFERENCES sessions (id);
     CREATE TABLE lesson_run_groups (
         run_id    INTEGER NOT NULL REFERENCES lesson_runs (id),
         group_ix  INTEGER NOT NULL,
         kind      TEXT    NOT NULL,
         correct   INTEGER NOT NULL,
         total     INTEGER NOT NULL,
         PRIMARY KEY (run_id, group_ix)
     );
     CREATE INDEX attempts_by_time ON attempts (at);",
    // 2: chat history. IF NOT EXISTS because pre-merge builds of the chat branch created these in `init`.
    "CREATE TABLE IF NOT EXISTS conversations (
         id              INTEGER PRIMARY KEY,
         title           TEXT    NOT NULL,
         mode            TEXT    NOT NULL,
         topic           TEXT,
         level           TEXT    NOT NULL,
         partner_session TEXT,
         tutor_session   TEXT,
         created_at      INTEGER NOT NULL,
         updated_at      INTEGER NOT NULL
     );
     CREATE TABLE IF NOT EXISTS chat_turns (
         id              INTEGER PRIMARY KEY,
         conversation_id INTEGER NOT NULL,
         seq             INTEGER NOT NULL,
         role            TEXT    NOT NULL,
         text            TEXT    NOT NULL,
         feedback        TEXT,
         at              INTEGER NOT NULL
     );
     CREATE INDEX IF NOT EXISTS chat_turns_by_conversation ON chat_turns (conversation_id, seq);
     CREATE TABLE IF NOT EXISTS chat_issues (
         id             INTEGER PRIMARY KEY,
         turn_id        INTEGER NOT NULL,
         original       TEXT    NOT NULL,
         suggestion     TEXT    NOT NULL,
         category       TEXT    NOT NULL,
         severity       TEXT    NOT NULL,
         explanation_de TEXT    NOT NULL,
         explanation_en TEXT    NOT NULL,
         lemma          TEXT,
         at             INTEGER NOT NULL
     );
     CREATE INDEX IF NOT EXISTS chat_issues_by_turn ON chat_issues (turn_id);",
    // 3: each drill's last setup (filters and session length), as JSON.
    "CREATE TABLE drill_setups (
         drill  TEXT NOT NULL PRIMARY KEY,
         setup  TEXT NOT NULL
     );",
    // 4: voice chats, listed apart from text chats.
    "ALTER TABLE conversations ADD COLUMN spoken INTEGER NOT NULL DEFAULT 0;",
];

/// The Leitner box after an answer: up one when correct (new items start in box 1), else back to 1.
pub fn next_box(current: Option<u8>, correct: bool) -> u8 {
    if correct { (current.unwrap_or(1) + 1).min(MAX_BOX) } else { 1 }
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
        let mut store = Self { conn, revision: 0, clock: None };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&mut self) -> Result<()> {
        let version: u32 = self.conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        for (i, migration) in (0u32..).zip(MIGRATIONS).skip(version as usize) {
            let tx = self.conn.transaction()?;
            tx.execute_batch(migration)?;
            tx.pragma_update(None, "user_version", i + 1)?;
            tx.commit()?;
        }
        Ok(())
    }

    /// Pins the store's clock to `now` (Unix seconds), so `examples/screenshots.rs`
    /// renders the same dates on any day.
    pub fn set_clock(&mut self, now: i64) {
        self.clock = Some(now);
    }

    /// The current time in Unix seconds: the system clock, or the one set with [`Self::set_clock`].
    pub fn now(&self) -> i64 {
        self.clock.unwrap_or_else(now)
    }

    /// Changes whenever the store is written to.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Opens a session for `source` (a drill's `as_str()`), started at `started_at`; returns its id.
    pub fn start_session(&mut self, source: &str, started_at: i64) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO sessions (source, started_at, ended_at) VALUES (?1, ?2, ?2)",
            params![source, started_at],
        )?;
        self.revision += 1;
        Ok(self.conn.last_insert_rowid())
    }

    /// Records a first-try attempt outside any session and updates the item's Leitner box.
    pub fn record(&mut self, drill: Drill, item: &str, correct: bool, answer: &str) -> Result<ItemState> {
        self.record_attempt(drill, item, &Attempt { correct, answer, first_try: true, ..Default::default() })
    }

    /// Records an attempt, updates the item's Leitner box and the session's end time.
    pub fn record_attempt(&mut self, drill: Drill, item: &str, attempt: &Attempt) -> Result<ItemState> {
        self.record_attempt_at(drill, item, attempt, self.now())
    }

    /// [`Self::record_attempt`] at a given time, for tests and `examples/screenshots.rs`.
    pub fn record_attempt_at(&mut self, drill: Drill, item: &str, attempt: &Attempt, now: i64) -> Result<ItemState> {
        let current = self.item_state(drill, item)?.map(|s| s.leitner_box);
        let leitner_box = next_box(current, attempt.correct);
        let state = ItemState { leitner_box, due_at: now + INTERVALS[leitner_box as usize - 1] };

        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO attempts (drill, item, correct, answer, at, session_id, first_try, hinted, parts)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                drill.as_str(),
                item,
                attempt.correct,
                attempt.answer,
                now,
                attempt.session,
                attempt.first_try,
                attempt.hinted,
                attempt.parts.map(Parts::to_json),
            ],
        )?;
        if let Some(session) = attempt.session {
            tx.execute("UPDATE sessions SET ended_at = ?2 WHERE id = ?1", params![session, now])?;
        }
        tx.execute(
            "INSERT INTO srs (drill, item, box, due_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (drill, item) DO UPDATE SET box = excluded.box, due_at = excluded.due_at",
            params![drill.as_str(), item, state.leitner_box, state.due_at],
        )?;
        tx.commit()?;
        self.revision += 1;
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

    /// Records a completed run through a lesson's exercises, started at `started_at`,
    /// with one score per exercise group. `lesson` is [`crate::content::lessons::Lesson::id`].
    pub fn record_lesson_run(&mut self, lesson: &str, started_at: i64, groups: &[GroupScore]) -> Result<()> {
        self.record_lesson_run_at(lesson, started_at, groups, self.now())
    }

    /// [`Self::record_lesson_run`] finished at a given time, for tests and `examples/screenshots.rs`.
    pub fn record_lesson_run_at(
        &mut self,
        lesson: &str,
        started_at: i64,
        groups: &[GroupScore],
        now: i64,
    ) -> Result<()> {
        let correct: u32 = groups.iter().map(|group| group.correct).sum();
        let total: u32 = groups.iter().map(|group| group.total).sum();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO sessions (source, started_at, ended_at) VALUES ('lesson', ?1, ?2)",
            params![started_at.min(now), now],
        )?;
        let session = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO lesson_runs (lesson, correct, total, at, session_id) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![lesson, correct, total, now, session],
        )?;
        let run = tx.last_insert_rowid();
        for (ix, group) in (0u32..).zip(groups) {
            tx.execute(
                "INSERT INTO lesson_run_groups (run_id, group_ix, kind, correct, total) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![run, ix, group.kind.name(), group.correct, group.total],
            )?;
        }
        tx.commit()?;
        self.revision += 1;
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

    /// Starts a conversation and returns its id. `spoken` marks a voice chat.
    pub fn create_conversation(
        &mut self,
        title: &str,
        mode: &str,
        topic: Option<&str>,
        level: &str,
        spoken: bool,
    ) -> Result<i64> {
        let now = self.now();
        self.conn.execute(
            "INSERT INTO conversations (title, mode, topic, level, spoken, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![title, mode, topic, level, spoken, now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Saves the Claude Code session ids used to resume the conversation. `None` keeps the stored one.
    pub fn set_chat_sessions(&mut self, id: i64, partner: Option<&str>, tutor: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE conversations SET partner_session = COALESCE(?2, partner_session),
                                      tutor_session = COALESCE(?3, tutor_session)
             WHERE id = ?1",
            params![id, partner, tutor],
        )?;
        Ok(())
    }

    /// Appends a message to a conversation and returns the turn id.
    pub fn append_chat_turn(&mut self, conversation: i64, role: &str, text: &str) -> Result<i64> {
        let now = self.now();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO chat_turns (conversation_id, seq, role, text, at)
             VALUES (?1, (SELECT COALESCE(MAX(seq), 0) + 1 FROM chat_turns WHERE conversation_id = ?1), ?2, ?3, ?4)",
            params![conversation, role, text, now],
        )?;
        let id = tx.last_insert_rowid();
        tx.execute("UPDATE conversations SET updated_at = ?2 WHERE id = ?1", params![conversation, now])?;
        tx.commit()?;
        Ok(id)
    }

    /// Replaces the text of a turn, e.g. a Partner reply that was retried.
    pub fn set_chat_turn_text(&mut self, turn: i64, text: &str) -> Result<()> {
        self.conn.execute("UPDATE chat_turns SET text = ?2 WHERE id = ?1", params![turn, text])?;
        Ok(())
    }

    /// Stores the Tutor's feedback on a learner turn, replacing any earlier feedback.
    pub fn set_chat_feedback(&mut self, turn: i64, feedback_json: &str, issues: &[ChatIssue]) -> Result<()> {
        let now = self.now();
        let tx = self.conn.transaction()?;
        tx.execute("UPDATE chat_turns SET feedback = ?2 WHERE id = ?1", params![turn, feedback_json])?;
        tx.execute("DELETE FROM chat_issues WHERE turn_id = ?1", params![turn])?;
        for issue in issues {
            tx.execute(
                "INSERT INTO chat_issues (turn_id, original, suggestion, category, severity,
                                          explanation_de, explanation_en, lemma, at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    turn,
                    issue.original,
                    issue.suggestion,
                    issue.category,
                    issue.severity,
                    issue.explanation_de,
                    issue.explanation_en,
                    issue.lemma,
                    now
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The text chats (`spoken = false`) or the voice chats, most recently active first.
    pub fn conversations(&self, spoken: bool) -> Result<Vec<ConversationSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.title, c.mode, c.topic, c.level, c.partner_session, c.tutor_session, c.updated_at,
                    (SELECT COUNT(*) FROM chat_turns t WHERE t.conversation_id = c.id AND t.role = 'learner'),
                    (SELECT COUNT(*) FROM chat_issues i JOIN chat_turns t ON t.id = i.turn_id
                     WHERE t.conversation_id = c.id)
             FROM conversations c WHERE c.spoken = ?1 ORDER BY c.updated_at DESC, c.id DESC",
        )?;
        stmt.query_map(params![spoken], |row| {
            Ok(ConversationSummary {
                id: row.get(0)?,
                title: row.get(1)?,
                mode: row.get(2)?,
                topic: row.get(3)?,
                level: row.get(4)?,
                partner_session: row.get(5)?,
                tutor_session: row.get(6)?,
                updated_at: row.get(7)?,
                turns: row.get(8)?,
                issues: row.get(9)?,
            })
        })?
        .collect()
    }

    /// The messages of a conversation, in order.
    pub fn chat_turns(&self, conversation: i64) -> Result<Vec<ChatTurn>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, role, text, feedback FROM chat_turns WHERE conversation_id = ?1 ORDER BY seq")?;
        stmt.query_map(params![conversation], |row| {
            Ok(ChatTurn { id: row.get(0)?, role: row.get(1)?, text: row.get(2)?, feedback: row.get(3)? })
        })?
        .collect()
    }

    /// Deletes a conversation with its messages and issues.
    pub fn delete_conversation(&mut self, id: i64) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM chat_issues WHERE turn_id IN (SELECT id FROM chat_turns WHERE conversation_id = ?1)",
            params![id],
        )?;
        tx.execute("DELETE FROM chat_turns WHERE conversation_id = ?1", params![id])?;
        tx.execute("DELETE FROM conversations WHERE id = ?1", params![id])?;
        tx.commit()
    }

    /// The most frequent error categories since `since` (Unix seconds), most frequent first.
    /// Suggestions don't count.
    pub fn top_issue_categories(&self, since: i64, limit: usize) -> Result<Vec<(String, u32)>> {
        let mut stmt = self.conn.prepare(
            "SELECT category, COUNT(*) AS n FROM chat_issues
             WHERE severity = 'error' AND at >= ?1
             GROUP BY category ORDER BY n DESC, category LIMIT ?2",
        )?;
        stmt.query_map(params![since, limit as i64], |row| Ok((row.get(0)?, row.get(1)?)))?.collect()
    }

    /// The setup `drill` last started with, as saved by [`Self::set_drill_setup`].
    pub fn drill_setup(&self, drill: Drill) -> Result<Option<String>> {
        self.conn
            .query_row("SELECT setup FROM drill_setups WHERE drill = ?1", params![drill.as_str()], |row| row.get(0))
            .optional()
    }

    /// Remembers `drill`'s setup, an opaque JSON string owned by `practice::setup`.
    pub fn set_drill_setup(&mut self, drill: Drill, setup: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO drill_setups (drill, setup) VALUES (?1, ?2)
             ON CONFLICT (drill) DO UPDATE SET setup = excluded.setup",
            params![drill.as_str(), setup],
        )?;
        self.revision += 1;
        Ok(())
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
            params![drill.as_str(), MAX_BOX, self.now()],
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

    fn score(correct: u32, total: u32) -> [GroupScore; 1] {
        [GroupScore { kind: ExerciseKind::Luecke, correct, total }]
    }

    #[test]
    fn lesson_runs() {
        let mut store = Store::open_in_memory().unwrap();
        store.record_lesson_run("01/a", 0, &score(10, 20)).unwrap();
        store.record_lesson_run("01/a", 0, &score(18, 20)).unwrap();
        store.record_lesson_run("01/a", 0, &score(12, 20)).unwrap();
        let progress = store.lesson_progress().unwrap();
        let a = progress["01/a"];
        assert_eq!((a.runs, a.best), (3, (18, 20)));
        assert!(!progress.contains_key("01/b"));
    }

    #[test]
    fn migrates_an_old_database() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE attempts (id INTEGER PRIMARY KEY, drill TEXT NOT NULL, item TEXT NOT NULL,
                 correct INTEGER NOT NULL, answer TEXT NOT NULL, at INTEGER NOT NULL);
             INSERT INTO attempts (drill, item, correct, answer, at) VALUES ('articles', 'Tisch', 1, 'der', 0);",
        )
        .unwrap();
        let mut store = Store::init(conn).unwrap();
        let version: u32 = store.conn.query_row("PRAGMA user_version", [], |row| row.get(0)).unwrap();
        assert_eq!(version as usize, MIGRATIONS.len());

        let session = store.start_session("articles", 100).unwrap();
        let parts = Parts { praeteritum: true, partizip2: false, auxiliary: None };
        let attempt = Attempt {
            correct: false,
            answer: "ging | gegehen",
            session: Some(session),
            parts: Some(parts),
            ..Default::default()
        };
        store.record_attempt_at(Drill::IrregularVerbs, "gehen", &attempt, 130).unwrap();
        let ended: i64 = store.conn.query_row("SELECT ended_at FROM sessions", [], |row| row.get(0)).unwrap();
        assert_eq!(ended, 130);

        // Reopening applies nothing twice.
        let conn = std::mem::replace(&mut store.conn, Connection::open_in_memory().unwrap());
        Store::init(conn).unwrap();
    }

    #[test]
    fn drill_setups() {
        let mut store = Store::open_in_memory().unwrap();
        assert_eq!(store.drill_setup(Drill::Articles).unwrap(), None);
        store.set_drill_setup(Drill::Articles, "{\"a\":1}").unwrap();
        store.set_drill_setup(Drill::Articles, "{\"a\":2}").unwrap();
        assert_eq!(store.drill_setup(Drill::Articles).unwrap().as_deref(), Some("{\"a\":2}"));
        assert_eq!(store.drill_setup(Drill::PrefixVerbs).unwrap(), None);
    }

    #[test]
    fn writes_bump_the_revision() {
        let mut store = Store::open_in_memory().unwrap();
        let before = store.revision();
        store.record(Drill::Articles, "Tisch", true, "der").unwrap();
        assert!(store.revision() > before);
    }

    #[test]
    fn conversations() {
        let mut store = Store::open_in_memory().unwrap();
        let id = store.create_conversation("Im Café", "role_play", Some("cafe"), "A1", false).unwrap();
        store.set_chat_sessions(id, Some("p-1"), None).unwrap();
        store.set_chat_sessions(id, None, Some("t-1")).unwrap();

        store.append_chat_turn(id, "partner", "Guten Tag!").unwrap();
        let turn = store.append_chat_turn(id, "learner", "Ich möchte ein Kaffee.").unwrap();
        let issue = |category: &str, severity: &str| ChatIssue {
            original: "ein".into(),
            suggestion: "einen".into(),
            category: category.into(),
            severity: severity.into(),
            explanation_de: "Akkusativ".into(),
            explanation_en: "Accusative".into(),
            lemma: Some("Kaffee".into()),
        };
        store.set_chat_feedback(turn, "{}", &[issue("case", "error"), issue("style", "suggestion")]).unwrap();
        // Feedback for the same turn replaces the old issues.
        store.set_chat_feedback(turn, "{}", &[issue("case", "error")]).unwrap();

        let list = store.conversations(false).unwrap();
        assert_eq!(list.len(), 1);
        let summary = &list[0];
        assert_eq!((summary.turns, summary.issues), (1, 1));
        assert_eq!((summary.partner_session.as_deref(), summary.tutor_session.as_deref()), (Some("p-1"), Some("t-1")));

        let turns = store.chat_turns(id).unwrap();
        assert_eq!(turns.iter().map(|t| t.role.as_str()).collect::<Vec<_>>(), ["partner", "learner"]);
        assert_eq!(turns[1].feedback.as_deref(), Some("{}"));
        assert_eq!(store.top_issue_categories(0, 3).unwrap(), [("case".to_string(), 1)]);

        store.delete_conversation(id).unwrap();
        assert!(store.conversations(false).unwrap().is_empty());
        assert!(store.top_issue_categories(0, 3).unwrap().is_empty());
    }

    #[test]
    fn voice_chats_are_listed_apart() {
        let mut store = Store::open_in_memory().unwrap();
        let text = store.create_conversation("Familie", "topic", Some("familie"), "A1", false).unwrap();
        let voice = store.create_conversation("Im Café", "role_play", Some("cafe"), "A1", true).unwrap();
        let ids = |spoken| store.conversations(spoken).unwrap().iter().map(|c| c.id).collect::<Vec<_>>();
        assert_eq!(ids(false), [text]);
        assert_eq!(ids(true), [voice]);
    }
}
