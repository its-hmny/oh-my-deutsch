//! The Overview tab: today's figures, activity over the period, and vocabulary per drill.

use std::collections::HashMap;

use super::{Bucket, Period, Range, Tally};
use crate::practice::Drill;
use crate::store::{AttemptRow, LessonRunRow, Result, Store};

/// A gap between two answers longer than this counts as a break, not practice.
const MAX_ANSWER_SECONDS: i64 = 120;
/// A lesson run counts for at most this long.
const MAX_LESSON_SECONDS: i64 = 60 * 60;

pub struct Overview {
    /// Items due now, across drills.
    pub due: u32,
    /// Consecutive days with practice, up to today (or yesterday, if today has none yet).
    pub streak: u32,
    /// Drill answers and lesson exercise items in the period.
    pub answers: u32,
    pub accuracy: Tally,
    /// One point per bucket of the period.
    pub activity: Vec<Activity>,
    pub vocabulary: Vec<Vocabulary>,
}

pub struct Activity {
    pub bucket: Bucket,
    pub answers: u32,
    pub accuracy: Tally,
    pub minutes: f32,
}

/// How far through one drill's items the learner is.
pub struct Vocabulary {
    pub drill: Drill,
    pub total: u32,
    pub seen: u32,
    pub mastered: u32,
}

pub fn overview(store: &Store, range: Range) -> Result<Overview> {
    let today = store.today()?;
    let period = Period::new(range, today, store.first_day()?);
    let attempts = store.attempts(None, Some(period.from))?;
    let runs = store.lesson_runs(Some(period.from))?;

    let mut activity: Vec<Activity> = period
        .buckets()
        .into_iter()
        .map(|bucket| Activity { bucket, answers: 0, accuracy: Tally::default(), minutes: 0. })
        .collect();
    for row in &attempts {
        if let Some(point) = period.bucket_of(row.day).and_then(|ix| activity.get_mut(ix)) {
            point.answers += 1;
            if row.first_try {
                point.accuracy.add(row.correct);
            }
        }
    }
    for run in &runs {
        if let Some(point) = period.bucket_of(run.day).and_then(|ix| activity.get_mut(ix)) {
            point.answers += run.total;
            point.accuracy.add_many(run.correct, run.total);
        }
    }
    for (day, seconds) in practice_seconds(&attempts, &store.session_starts()?, &runs) {
        if let Some(point) = period.bucket_of(day).and_then(|ix| activity.get_mut(ix)) {
            point.minutes += seconds as f32 / 60.;
        }
    }

    let mut accuracy = Tally::default();
    for point in &activity {
        accuracy.add_many(point.accuracy.correct, point.accuracy.answers);
    }

    let mut due = 0;
    let mut vocabulary = Vec::new();
    for drill in Drill::ALL {
        let stats = store.stats(drill)?;
        due += stats.due;
        vocabulary.push(Vocabulary {
            drill,
            total: super::drill::item_count(drill) as u32,
            seen: stats.seen,
            mastered: stats.mastered,
        });
    }

    Ok(Overview {
        due,
        streak: streak(&store.active_days()?, today),
        answers: activity.iter().map(|point| point.answers).sum(),
        accuracy,
        activity,
        vocabulary,
    })
}

/// Consecutive active days ending today, or yesterday when today has no practice yet.
fn streak(active_days: &[i64], today: i64) -> u32 {
    let Some(&last) = active_days.last() else { return 0 };
    if last < today - 1 {
        return 0;
    }
    let mut expected = last;
    let mut count = 0;
    for &day in active_days.iter().rev() {
        if day != expected {
            break;
        }
        count += 1;
        expected -= 1;
    }
    count
}

/// Estimated seconds practised, as `(day, seconds)` pieces.
///
/// A drill answer counts the time since the previous answer of its session (or
/// the session's start), capped at [`MAX_ANSWER_SECONDS`]; answers from before
/// sessions were tracked count nothing. A lesson run counts from starting the
/// exercises to finishing, capped at [`MAX_LESSON_SECONDS`].
fn practice_seconds(
    attempts: &[AttemptRow],
    session_starts: &HashMap<i64, i64>,
    runs: &[LessonRunRow],
) -> Vec<(i64, i64)> {
    let mut previous: HashMap<i64, i64> = HashMap::new();
    let mut pieces = Vec::new();
    // Attempts come oldest first, so each session's answers are in order.
    for row in attempts {
        let Some(session) = row.session else { continue };
        let Some(&start) = previous.get(&session).or_else(|| session_starts.get(&session)) else { continue };
        pieces.push((row.day, (row.at - start).clamp(0, MAX_ANSWER_SECONDS)));
        previous.insert(session, row.at);
    }
    for run in runs {
        if let Some(seconds) = run.seconds {
            pieces.push((run.day, seconds.clamp(0, MAX_LESSON_SECONDS)));
        }
    }
    pieces
}

#[cfg(test)]
#[path = "overview_tests.rs"]
mod tests;
