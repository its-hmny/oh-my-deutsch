//! Read-only queries behind the Progress section.
//!
//! Rows come back raw; `crate::stats` groups and buckets them, since content
//! (levels, articles, prefixes, …) isn't in the database.
//!
//! Days are *local* calendar days, numbered from 1970-01-01: the local
//! wall-clock time read as if it were UTC, divided by a day. SQLite applies
//! the time zone, so day boundaries follow the learner's clock.

use std::collections::HashMap;

use rusqlite::params;

use super::{Parts, Result, Store};
use crate::practice::Drill;

/// The local day of a Unix timestamp column or value, as an SQL expression.
macro_rules! local_day {
    ($at:literal) => {
        concat!("(CAST(strftime('%s', ", $at, ", 'unixepoch', 'localtime') AS INTEGER) / 86400)")
    };
}

/// One drill attempt.
#[derive(Clone, Debug)]
pub struct AttemptRow {
    pub drill: Drill,
    pub item: String,
    pub correct: bool,
    pub answer: String,
    pub at: i64,
    pub day: i64,
    pub session: Option<i64>,
    /// Attempts from before sessions were tracked count as first tries.
    pub first_try: bool,
    pub hinted: bool,
    pub parts: Option<Parts>,
}

/// One scored lesson run.
#[derive(Clone, Debug)]
pub struct LessonRunRow {
    pub lesson: String,
    pub correct: u32,
    pub total: u32,
    pub day: i64,
    /// Seconds from starting the exercises to finishing them; `None` for runs from before sessions.
    pub seconds: Option<i64>,
}

impl Store {
    /// Today's local day.
    pub fn today(&self) -> Result<i64> {
        self.conn.query_row(concat!("SELECT ", local_day!("?1")), params![self.now()], |row| row.get(0))
    }

    /// The first local day with any practice, or `None` before the first answer.
    pub fn first_day(&self) -> Result<Option<i64>> {
        self.conn.query_row(
            concat!(
                "SELECT MIN(day) FROM (SELECT ",
                local_day!("MIN(at)"),
                " AS day FROM attempts UNION ALL SELECT ",
                local_day!("MIN(at)"),
                " FROM lesson_runs)"
            ),
            [],
            |row| row.get(0),
        )
    }

    /// Every local day with at least one drill answer or lesson run, ascending.
    pub fn active_days(&self) -> Result<Vec<i64>> {
        let mut stmt = self.conn.prepare(concat!(
            "SELECT ",
            local_day!("at"),
            " AS day FROM attempts UNION SELECT ",
            local_day!("at"),
            " FROM lesson_runs ORDER BY day"
        ))?;
        stmt.query_map([], |row| row.get(0))?.collect()
    }

    /// Attempts of one drill (or all), on or after local day `from` (or all time), oldest first.
    pub fn attempts(&self, drill: Option<Drill>, from: Option<i64>) -> Result<Vec<AttemptRow>> {
        let mut stmt = self.conn.prepare(concat!(
            "SELECT drill, item, correct, answer, at, ",
            local_day!("at"),
            " AS day, session_id, COALESCE(first_try, 1), COALESCE(hinted, 0),
                    json_extract(parts, '$.praeteritum'), json_extract(parts, '$.partizip2'),
                    json_extract(parts, '$.auxiliary')
             FROM attempts
             WHERE (?1 IS NULL OR drill = ?1) AND (?2 IS NULL OR day >= ?2)
             ORDER BY id"
        ))?;
        let rows = stmt.query_map(params![drill.map(Drill::as_str), from], |row| {
            let drill: String = row.get(0)?;
            let praeteritum: Option<bool> = row.get(9)?;
            let partizip2: Option<bool> = row.get(10)?;
            let auxiliary: Option<bool> = row.get(11)?;
            // Rows of a drill this build doesn't know are skipped.
            let Some(drill) = Drill::parse(&drill) else { return Ok(None) };
            Ok(Some(AttemptRow {
                drill,
                item: row.get(1)?,
                correct: row.get(2)?,
                answer: row.get(3)?,
                at: row.get(4)?,
                day: row.get(5)?,
                session: row.get(6)?,
                first_try: row.get(7)?,
                hinted: row.get(8)?,
                parts: praeteritum.zip(partizip2).map(|(praeteritum, partizip2)| Parts {
                    praeteritum,
                    partizip2,
                    auxiliary,
                }),
            }))
        })?;
        rows.filter_map(Result::transpose).collect()
    }

    /// When each drill session started, by session id.
    pub fn session_starts(&self) -> Result<HashMap<i64, i64>> {
        let mut stmt = self.conn.prepare("SELECT id, started_at FROM sessions WHERE source != 'lesson'")?;
        stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?.collect()
    }

    /// Scored lesson runs on or after local day `from` (or all time), oldest first.
    pub fn lesson_runs(&self, from: Option<i64>) -> Result<Vec<LessonRunRow>> {
        let mut stmt = self.conn.prepare(concat!(
            "SELECT r.lesson, r.correct, r.total, ",
            local_day!("r.at"),
            " AS day, s.ended_at - s.started_at
             FROM lesson_runs r LEFT JOIN sessions s ON s.id = r.session_id
             WHERE ?1 IS NULL OR day >= ?1
             ORDER BY r.id"
        ))?;
        stmt.query_map(params![from], |row| {
            Ok(LessonRunRow {
                lesson: row.get(0)?,
                correct: row.get(1)?,
                total: row.get(2)?,
                day: row.get(3)?,
                seconds: row.get(4)?,
            })
        })?
        .collect()
    }

    /// `(exercise kind name, correct, total)` per exercise group of the lesson runs
    /// on or after local day `from` (or all time).
    pub fn lesson_group_scores(&self, from: Option<i64>) -> Result<Vec<(String, u32, u32)>> {
        let mut stmt = self.conn.prepare(concat!(
            "SELECT g.kind, SUM(g.correct), SUM(g.total)
             FROM lesson_run_groups g JOIN lesson_runs r ON r.id = g.run_id
             WHERE ?1 IS NULL OR ",
            local_day!("r.at"),
            " >= ?1
             GROUP BY g.kind"
        ))?;
        stmt.query_map(params![from], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?.collect()
    }
}

#[cfg(test)]
#[path = "stats_tests.rs"]
mod tests;
