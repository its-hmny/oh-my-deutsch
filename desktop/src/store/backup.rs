//! Backups of the progress database: writing a copy, checking one, and putting
//! one back.
//!
//! A backup is a plain SQLite file, written with `VACUUM INTO` so it's a
//! consistent copy of the live database, never a raw file copy. Restoring
//! copies it into the open connection with SQLite's backup API, so no open
//! file is replaced, then runs the migrations an older backup lacks.

use std::fmt;
use std::path::{Path, PathBuf};

use rusqlite::backup::Backup;
use rusqlite::{Connection, OpenFlags, params};

use super::{MIGRATIONS, Store};

/// What a backup holds, for the restore confirmation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupInfo {
    /// Its `user_version`: how many of [`MIGRATIONS`] it has.
    pub schema: u32,
    /// Its latest answer, lesson run or chat message, as `(local day, "HH:MM")`;
    /// `None` if it has none.
    pub newest: Option<(i64, String)>,
    pub answers: u32,
    pub lesson_runs: u32,
    pub chats: u32,
}

/// Why a backup couldn't be read, made or restored.
#[derive(Debug)]
pub enum BackupError {
    /// Not an SQLite file, or one without the progress tables.
    NotABackup,
    /// `PRAGMA integrity_check` failed.
    Damaged,
    /// Made by a build with more migrations than this one.
    Newer,
    /// The chosen file is the live database itself.
    InUse,
    Sqlite(rusqlite::Error),
    Io(std::io::Error),
}

impl fmt::Display for BackupError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::NotABackup => write!(f, "This file isn't an Oh My Deutsch backup."),
            Self::Damaged => write!(f, "This backup is damaged and can't be restored."),
            Self::Newer => {
                write!(f, "This backup was made by a newer version of Oh My Deutsch. Update the app to restore it.")
            }
            Self::InUse => write!(f, "This is the progress file the app is using, not a backup."),
            Self::Sqlite(err) => write!(f, "{err}."),
            Self::Io(err) => write!(f, "{err}."),
        }
    }
}

impl From<rusqlite::Error> for BackupError {
    fn from(err: rusqlite::Error) -> Self {
        match err.sqlite_error_code() {
            Some(rusqlite::ErrorCode::NotADatabase) => Self::NotABackup,
            Some(rusqlite::ErrorCode::DatabaseCorrupt) => Self::Damaged,
            _ => Self::Sqlite(err),
        }
    }
}

impl From<std::io::Error> for BackupError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

/// Where the safety copies made before a restore go: `backups/` next to the database.
pub fn backups_dir() -> PathBuf {
    super::data_dir().join("backups")
}

/// Checks that `path` is a backup this build can restore, and says what's in it.
/// The file is only read.
pub fn inspect(path: &Path) -> Result<BackupInfo, BackupError> {
    if !path.is_file() {
        return Err(BackupError::NotABackup);
    }
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let integrity: String = conn.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    if integrity != "ok" {
        return Err(BackupError::Damaged);
    }
    let has_table = |name: &str| -> rusqlite::Result<bool> {
        conn.query_row("SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1", [name], |row| {
            row.get::<_, u32>(0).map(|n| n > 0)
        })
    };
    for table in ["attempts", "srs", "lesson_runs"] {
        if !has_table(table)? {
            return Err(BackupError::NotABackup);
        }
    }
    let schema: u32 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if schema as usize > MIGRATIONS.len() {
        return Err(BackupError::Newer);
    }

    Ok(summarize(&conn, schema)?)
}

/// What the database on `conn` holds.
fn summarize(conn: &Connection, schema: u32) -> rusqlite::Result<BackupInfo> {
    let count = |table: &str| -> rusqlite::Result<u32> {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| row.get(0))
    };
    let chats: bool = conn.query_row(
        "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = 'conversations'",
        [],
        |row| row.get(0),
    )?;
    let newest_sql = if chats {
        "SELECT MAX(at) FROM (SELECT MAX(at) AS at FROM attempts UNION ALL SELECT MAX(at) FROM lesson_runs
                              UNION ALL SELECT MAX(at) FROM chat_turns)"
    } else {
        "SELECT MAX(at) FROM (SELECT MAX(at) AS at FROM attempts UNION ALL SELECT MAX(at) FROM lesson_runs)"
    };
    let newest: Option<i64> = conn.query_row(newest_sql, [], |row| row.get(0))?;
    Ok(BackupInfo {
        schema,
        newest: newest.map(|at| local_time(conn, at)).transpose()?,
        answers: count("attempts")?,
        lesson_runs: count("lesson_runs")?,
        chats: if chats { count("conversations")? } else { 0 },
    })
}

/// `at` (Unix seconds) as `(local day, "HH:MM")`.
fn local_time(conn: &Connection, at: i64) -> rusqlite::Result<(i64, String)> {
    conn.query_row(
        "SELECT CAST(strftime('%s', ?1, 'unixepoch', 'localtime') AS INTEGER) / 86400,
                strftime('%H:%M', ?1, 'unixepoch', 'localtime')",
        [at],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
}

/// A safety copy that a restore left in the backups folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SafetyCopyFile {
    pub path: PathBuf,
    /// When the restore happened, in local time, from the file name:
    /// `(year, month 1–12, day, "HH:MM")`.
    pub made: (i64, u32, u32, String),
}

/// The safety copies in `dir`, newest first.
pub fn safety_copies(dir: &Path) -> Vec<SafetyCopyFile> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut copies: Vec<SafetyCopyFile> = entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let made = parse_safety_name(path.file_name()?.to_str()?)?;
            Some(SafetyCopyFile { path, made })
        })
        .collect();
    // The names hold the time, so they sort by it; a `-2` copy came after the one without.
    copies.sort_by(|a, b| {
        let key = |copy: &SafetyCopyFile| copy.path.file_name().map(|name| name.len()).unwrap_or_default();
        (&b.made, key(b), &b.path).cmp(&(&a.made, key(a), &a.path))
    });
    copies
}

/// `before-restore-2026-12-06-091200.db` (or `…-091200-2.db`) → `(2026, 12, 6, "09:12")`.
fn parse_safety_name(name: &str) -> Option<(i64, u32, u32, String)> {
    let stamp = name.strip_prefix("before-restore-")?.strip_suffix(".db")?;
    let (year, rest) = stamp.split_once('-')?;
    let (month, rest) = rest.split_once('-')?;
    let (day, rest) = rest.split_once('-')?;
    let time = rest.get(..6).filter(|time| time.bytes().all(|b| b.is_ascii_digit()))?;
    Some((year.parse().ok()?, month.parse().ok()?, day.parse().ok()?, format!("{}:{}", &time[..2], &time[2..4])))
}

/// The last copy made with Back Up Now…
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LastBackup {
    /// Unix seconds.
    pub at: i64,
    pub path: PathBuf,
}

const LAST_BACKUP: &str = "last_backup";

impl Store {
    /// What the live database holds, as [`inspect`] reports it for a backup.
    pub fn summary(&self) -> rusqlite::Result<BackupInfo> {
        summarize(&self.conn, MIGRATIONS.len() as u32)
    }

    /// `at` (Unix seconds) as `(local day, "HH:MM")`.
    pub fn local_time(&self, at: i64) -> rusqlite::Result<(i64, String)> {
        local_time(&self.conn, at)
    }

    /// Remembers that a backup was just written to `path`, for the Settings page.
    pub fn record_backup(&mut self, path: &Path) -> rusqlite::Result<()> {
        let value = serde_json::json!({ "at": self.now(), "path": path.to_string_lossy() }).to_string();
        self.set_setting(LAST_BACKUP, &value)
    }

    /// The last backup [`Self::record_backup`] remembered.
    pub fn last_backup(&self) -> rusqlite::Result<Option<LastBackup>> {
        let value = self.setting(LAST_BACKUP)?;
        Ok(value.and_then(|value| {
            let value: serde_json::Value = serde_json::from_str(&value).ok()?;
            Some(LastBackup { at: value["at"].as_i64()?, path: PathBuf::from(value["path"].as_str()?) })
        }))
    }

    /// The file name Back Up Now… suggests, e.g. `Oh My Deutsch 2026-12-06.db` (local date).
    pub fn backup_file_name(&self) -> rusqlite::Result<String> {
        let date: String =
            self.conn.query_row("SELECT date(?1, 'unixepoch', 'localtime')", [self.now()], |row| row.get(0))?;
        Ok(format!("Oh My Deutsch {date}.db"))
    }

    /// Writes a consistent copy of the database to `path`, replacing any file
    /// there only once the copy is complete.
    pub fn back_up_to(&self, path: &Path) -> Result<(), BackupError> {
        let mut partial = path.as_os_str().to_owned();
        partial.push(".partial");
        let partial = PathBuf::from(partial);
        if partial.exists() {
            std::fs::remove_file(&partial)?;
        }
        let written = self
            .conn
            .execute("VACUUM INTO ?1", params![partial.to_string_lossy()])
            .map_err(BackupError::from)
            .and_then(|_| std::fs::rename(&partial, path).map_err(BackupError::from));
        if written.is_err() {
            let _ = std::fs::remove_file(&partial);
        }
        written
    }

    /// Replaces all progress with the backup at `path`, after copying the
    /// current data to `safety_dir`. Returns the safety copy's path.
    ///
    /// The backup is checked with [`inspect`] first, and brought up to date
    /// with the migrations it lacks. If that fails, the current data is put back.
    pub fn restore_from(&mut self, path: &Path, safety_dir: &Path) -> Result<PathBuf, BackupError> {
        if self.is_live_file(path) {
            return Err(BackupError::InUse);
        }
        inspect(path)?;
        std::fs::create_dir_all(safety_dir)?;
        let safety = self.safety_path(safety_dir)?;
        self.back_up_to(&safety)?;
        // When this computer last backed up stays true whatever the data is.
        let last_backup = self.setting(LAST_BACKUP)?;

        self.copy_in(path)?;
        if let Err(err) = self.migrate() {
            self.copy_in(&safety)?;
            return Err(err.into());
        }
        match last_backup {
            Some(value) => self.set_setting(LAST_BACKUP, &value)?,
            None => self.remove_setting(LAST_BACKUP)?,
        }
        self.revision += 1;
        Ok(safety)
    }

    /// Overwrites the open database with the one at `path`, in a single step.
    fn copy_in(&mut self, path: &Path) -> Result<(), BackupError> {
        let source = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        Backup::new(&source, &mut self.conn)?.step(-1)?;
        Ok(())
    }

    /// Whether `path` is the file this store has open.
    fn is_live_file(&self, path: &Path) -> bool {
        let live = self.conn.path().filter(|live| !live.is_empty()).and_then(|live| std::fs::canonicalize(live).ok());
        live.is_some() && live == std::fs::canonicalize(path).ok()
    }

    /// `before-restore-2026-12-06-091200.db` in `dir`, by local time, with a
    /// counter if that name is taken.
    fn safety_path(&self, dir: &Path) -> rusqlite::Result<PathBuf> {
        let stamp: String = self.conn.query_row(
            "SELECT strftime('%Y-%m-%d-%H%M%S', ?1, 'unixepoch', 'localtime')",
            [self.now()],
            |row| row.get(0),
        )?;
        let mut path = dir.join(format!("before-restore-{stamp}.db"));
        for n in 2.. {
            if !path.exists() {
                break;
            }
            path = dir.join(format!("before-restore-{stamp}-{n}.db"));
        }
        Ok(path)
    }
}

#[cfg(test)]
#[path = "backup_tests.rs"]
mod tests;
