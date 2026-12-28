//! The numbers behind the Progress section, derived from the store and the content.
//!
//! Everything here is plain data: [`overview`], [`drill::report`] and
//! [`lessons::report`] read the store once and return what a Progress tab
//! shows, so the UI only lays it out. See `docs/design/stats.md`.
//!
//! Accuracy counts first tries only: an in-session retry of a missed item
//! says little about what the learner knows.

pub mod drill;
pub mod lessons;
mod overview;

pub use overview::{Overview, overview};

/// Categories with fewer first-try answers than this are shown as "too few answers".
pub const MIN_ANSWERS: u32 = 5;

/// The time range picked in Progress.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Range {
    Week,
    #[default]
    Month,
    Quarter,
    All,
}

impl Range {
    pub const ALL: [Range; 4] = [Range::Week, Range::Month, Range::Quarter, Range::All];

    pub fn label(self) -> &'static str {
        match self {
            Range::Week => "7 days",
            Range::Month => "30 days",
            Range::Quarter => "90 days",
            Range::All => "All",
        }
    }

    fn days(self) -> Option<i64> {
        match self {
            Range::Week => Some(7),
            Range::Month => Some(30),
            Range::Quarter => Some(90),
            Range::All => None,
        }
    }
}

/// How a period is split into chart buckets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unit {
    Day,
    Week,
    Month,
}

/// The local days a [`Range`] covers, ending today, and how they're bucketed.
#[derive(Clone, Copy, Debug)]
pub struct Period {
    /// First day, inclusive.
    pub from: i64,
    /// Last day (today), inclusive.
    pub to: i64,
    unit: Unit,
}

/// One bar or point of a chart over a [`Period`].
#[derive(Clone, Debug, PartialEq)]
pub struct Bucket {
    /// Short axis label, e.g. `"Nov 3"`.
    pub label: String,
    /// Longer tooltip title, e.g. `"Mon, Nov 3"` or `"Nov 3 – Nov 9"`.
    pub title: String,
}

impl Period {
    /// `first_day` is the first day with any practice; it bounds [`Range::All`].
    pub fn new(range: Range, today: i64, first_day: Option<i64>) -> Self {
        let (from, unit) = match range.days() {
            Some(days) => (today - days + 1, if days <= 31 { Unit::Day } else { Unit::Week }),
            None => {
                let from = first_day.unwrap_or(today).min(today);
                let span = today - from + 1;
                let unit = match span {
                    ..=31 => Unit::Day,
                    32..=182 => Unit::Week,
                    _ => Unit::Month,
                };
                (from, unit)
            }
        };
        Self { from, to: today, unit }
    }

    /// The buckets from the first to today.
    pub fn buckets(&self) -> Vec<Bucket> {
        match self.unit {
            Unit::Day => (self.from..=self.to)
                .map(|day| Bucket { label: day_label(day), title: format!("{}, {}", weekday(day), day_label(day)) })
                .collect(),
            Unit::Week => (0..self.week_count())
                .map(|i| {
                    let end = self.to - 7 * (self.week_count() - 1 - i);
                    let start = (end - 6).max(self.from);
                    Bucket { label: day_label(start), title: format!("{} – {}", day_label(start), day_label(end)) }
                })
                .collect(),
            Unit::Month => {
                let first = month_index(self.from);
                (first..=month_index(self.to))
                    .map(|index| {
                        let (year, month) = (index.div_euclid(12), index.rem_euclid(12) as usize);
                        Bucket {
                            label: format!("{} {year}", MONTHS[month]),
                            title: format!("{} {year}", MONTH_NAMES[month]),
                        }
                    })
                    .collect()
            }
        }
    }

    /// Index into [`Self::buckets`] of a day, or `None` outside the period.
    pub fn bucket_of(&self, day: i64) -> Option<usize> {
        if !(self.from..=self.to).contains(&day) {
            return None;
        }
        Some(match self.unit {
            Unit::Day => (day - self.from) as usize,
            Unit::Week => (self.week_count() - 1 - (self.to - day) / 7) as usize,
            Unit::Month => (month_index(day) - month_index(self.from)) as usize,
        })
    }

    /// Weeks end on `to`, so the last bucket is always a full week ending today.
    fn week_count(&self) -> i64 {
        (self.to - self.from) / 7 + 1
    }
}

/// Answers and how many were right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub answers: u32,
    pub correct: u32,
}

impl Tally {
    pub fn add(&mut self, correct: bool) {
        self.answers += 1;
        self.correct += u32::from(correct);
    }

    pub fn add_many(&mut self, correct: u32, total: u32) {
        self.answers += total;
        self.correct += correct;
    }

    /// Share right, 0–100, or `None` without answers.
    pub fn percent(self) -> Option<f32> {
        (self.answers > 0).then_some(100. * self.correct as f32 / self.answers as f32)
    }

    /// Enough answers for the percentage to mean something.
    pub fn is_reliable(self) -> bool {
        self.answers >= MIN_ANSWERS
    }
}

/// A labelled [`Tally`], one bar of an accuracy chart.
#[derive(Clone, Debug, PartialEq)]
pub struct Category {
    pub label: String,
    pub tally: Tally,
}

impl Category {
    fn new(label: impl Into<String>) -> Self {
        Self { label: label.into(), tally: Tally::default() }
    }
}

/// Weakest reliable categories first; those with too few answers keep their order at the end.
fn weakest_first(categories: &mut [Category]) {
    categories.sort_by(|a, b| match (a.tally.is_reliable(), b.tally.is_reliable()) {
        (true, true) => a.tally.percent().partial_cmp(&b.tally.percent()).unwrap_or(std::cmp::Ordering::Equal),
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        (false, false) => std::cmp::Ordering::Equal,
    });
}

/// `"today"`, `"yesterday"` or `"N days ago"`.
pub fn days_ago(today: i64, day: i64) -> String {
    match today - day {
        ..=0 => "today".to_string(),
        1 => "yesterday".to_string(),
        n => format!("{n} days ago"),
    }
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// `(year, month 1–12, day 1–31)` of a day numbered from 1970-01-01
/// (Howard Hinnant's `civil_from_days`).
fn civil(day: i64) -> (i64, u32, u32) {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Months since year 0, for month buckets.
fn month_index(day: i64) -> i64 {
    let (year, month, _) = civil(day);
    year * 12 + i64::from(month) - 1
}

/// `"Nov 3"`.
fn day_label(day: i64) -> String {
    let (_, month, d) = civil(day);
    format!("{} {d}", MONTHS[month as usize - 1])
}

/// `"December 3, 2026"`.
pub fn date_label(day: i64) -> String {
    let (year, month, d) = civil(day);
    civil_label(year, month, d)
}

/// `"December 3, 2026"` for year, month 1–12 and day.
pub fn civil_label(year: i64, month: u32, day: u32) -> String {
    let name = MONTH_NAMES.get(month.wrapping_sub(1) as usize).copied().unwrap_or("?");
    format!("{name} {day}, {year}")
}

fn weekday(day: i64) -> &'static str {
    // 1970-01-01 was a Thursday.
    ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][day.rem_euclid(7) as usize]
}

#[cfg(test)]
mod tests;
