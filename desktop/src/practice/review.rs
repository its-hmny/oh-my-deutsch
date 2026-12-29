//! The lesson review drill (Wiederholung): which items a session draws, in what
//! order, and when to offer a warm-up review. See `docs/design/lesson-review.md`.
//!
//! The items are the exercise items of the lessons with a run
//! (`content::review`). A session orders them as every drill does (due, never
//! seen, weakest), except that never-seen items are drawn at random weighted
//! towards lessons done long ago and exercise types with low scores; then the
//! session is shuffled, so lessons and types come mixed.

use std::collections::{BTreeMap, HashMap};

use super::Drill;
use super::lesson::gap_count;
use super::session::Session;
use super::setup::{Catalog, CatalogItem, Facet, FacetOption, Setup};
use crate::content::lessons::{ExerciseKind, Item};
use crate::content::review::{self, ReviewItem};
use crate::content::{self, Level};
use crate::store::{self, LessonProgress, Store};

/// Days without practice after which opening a new lesson offers a review first.
pub const WARM_UP_GAP_DAYS: i64 = 3;

/// Items in a warm-up review: the shortest session length, about five minutes.
pub const WARM_UP_LENGTH: usize = 10;

/// Lessons done longer ago than this weigh no more than this.
const MAX_AGE_DAYS: i64 = 56;

const DAY: i64 = 24 * 60 * 60;

/// The weight of a never-reviewed item whose lesson last ran `seconds` ago, and
/// whose exercise type has `correct` of `total` right across the lesson runs.
///
/// `(1 + whole days / 7) × (1 + 4 × miss rate)`, with the days capped at
/// [`MAX_AGE_DAYS`] and the miss rate smoothed as `1 − (correct + 1) / (total + 2)`.
pub fn weight(seconds: i64, correct: u32, total: u32) -> f64 {
    let days = (seconds.max(0) / DAY).min(MAX_AGE_DAYS) as f64;
    let miss = 1. - (f64::from(correct) + 1.) / (f64::from(total) + 2.);
    (1. + days / 7.) * (1. + 4. * miss)
}

/// Orders `items` by weighted random sampling without replacement: each gets
/// `−ln(u) / weight` for a `u` in (0, 1] from `random`, lowest first. Heavier items
/// tend to come first, and every item can.
pub fn weighted_order(items: Vec<(String, f64)>, mut random: impl FnMut() -> f64) -> Vec<String> {
    let mut drawn: Vec<(f64, String)> =
        items.into_iter().map(|(key, weight)| (-random().ln() / weight.max(f64::MIN_POSITIVE), key)).collect();
    drawn.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    drawn.into_iter().map(|(_, key)| key).collect()
}

/// Days since the last practice, if they're enough to offer a warm-up review:
/// `today` and `last_active` are local days, `None` when nothing was practised yet.
pub fn warm_up(today: i64, last_active: Option<i64>) -> Option<i64> {
    let gap = today - last_active?;
    (gap >= WARM_UP_GAP_DAYS).then_some(gap)
}

/// The warm-up's setup: everything done, [`WARM_UP_LENGTH`] items.
pub fn warm_up_setup() -> Setup {
    Setup { max_level: Level::C1, length: WARM_UP_LENGTH, choices: BTreeMap::new() }
}

/// The facet ids, persisted in the drill's setup.
pub const UNIT_FACET: &str = "unit";
pub const KIND_FACET: &str = "kind";

/// The drill's items for its setup: the items of every lesson with a run, by unit and type.
pub fn catalog(progress: &HashMap<String, LessonProgress>) -> Catalog {
    let content = content::get();
    let units = &content.units;
    let items: Vec<CatalogItem> = content
        .review
        .iter()
        .filter(|item| progress.contains_key(&item.lesson(units).id))
        .map(|item| CatalogItem {
            key: item.key.clone(),
            level: item.level(units),
            facets: vec![(UNIT_FACET, item.unit(units).id.as_str()), (KIND_FACET, item.kind(units).id())],
        })
        .collect();

    // Only the units with a lesson done, so the chips are ones that match something.
    let unit_options = units
        .iter()
        .filter(|unit| unit.lessons.iter().any(|lesson| progress.contains_key(&lesson.id)))
        .map(|unit| FacetOption { id: unit.id.as_str(), label: short_title(&unit.title) })
        .collect();
    let kind_options = ExerciseKind::ALL.iter().map(|kind| FacetOption { id: kind.id(), label: kind.name() }).collect();
    Catalog {
        items,
        facets: vec![
            Facet { id: UNIT_FACET, label: "Units", options: unit_options, multiple: true },
            Facet { id: KIND_FACET, label: "Exercise types", options: kind_options, multiple: true },
        ],
    }
}

/// `"Erste Schritte (first steps)"` → `"Erste Schritte"`.
fn short_title(title: &str) -> &str {
    title.split(" (").next().unwrap_or(title).trim()
}

/// The catalog for the learner's lessons so far.
pub fn catalog_for(store: &Store) -> Catalog {
    catalog(&store.lesson_progress().unwrap_or_default())
}

/// A session of the items matching `setup`: due first, then never-seen items by
/// [`weight`], then the weakest; cut to the setup's length and shuffled.
pub fn session(store: &Store, setup: &Setup) -> store::Result<Session> {
    let progress = store.lesson_progress()?;
    let keys = setup.keys(&catalog(&progress));
    let scores: HashMap<String, (u32, u32)> =
        store.lesson_group_scores(None)?.into_iter().map(|(kind, correct, total)| (kind, (correct, total))).collect();
    let now = store.now();
    let content = content::get();

    let mut session = Session::with_unseen_order(Drill::LessonReview, keys, store, setup.length, |unseen| {
        let weighted = unseen
            .drain(..)
            .map(|key| {
                let lesson = review::lesson_of_key(&key);
                let since = progress.get(lesson).map_or(0, |progress| now - progress.last_at);
                let kind = content.review_item(&key).map(|item| item.kind(&content.units).name());
                let (correct, total) = kind.and_then(|kind| scores.get(kind)).copied().unwrap_or((0, 0));
                let weight = weight(since, correct, total);
                (key, weight)
            })
            .collect();
        *unseen = weighted_order(weighted, || 1. - fastrand::f64());
    })?;
    session.shuffle();
    Ok(session)
}

/// The hint shown before answering: the lesson, plus the start of a typed answer.
pub fn hint(item: &ReviewItem) -> String {
    let content = content::get();
    let lesson = &item.lesson(&content.units).title;
    match item.items(&content.units) {
        [entry @ Item::Typed { .. }] => match answer_start(entry) {
            Some(start) => format!("From “{lesson}” · starts with {start}"),
            None => format!("From “{lesson}”"),
        },
        _ => format!("From “{lesson}”"),
    }
}

/// The start of a typed item's main answer: its first word if it has several
/// (`Ich …`), else its first letter (`b…`), or each gap's first letter (`k…, b…`).
pub fn answer_start(item: &Item) -> Option<String> {
    let Item::Typed { accepted, .. } = item else { return None };
    let answer = accepted.first()?;
    let initial = |text: &str| text.trim().chars().next().map(|c| format!("{c}…"));
    if gap_count(item) > 1 {
        let gaps: Vec<String> = answer.split(',').filter_map(initial).collect();
        return Some(gaps.join(", "));
    }
    match answer.split_once(' ') {
        Some((first, _)) => Some(format!("{first} …")),
        None => initial(answer),
    }
}

#[cfg(test)]
#[path = "review_tests.rs"]
mod tests;
