//! The Lessons tab: course and unit completion, lessons to revisit, and
//! accuracy by exercise type and lesson kind.

use std::collections::HashMap;

use super::{Category, Period, Range, Tally, days_ago, weakest_first};
use crate::content::{self, lessons::LessonKind};
use crate::store::{Result, Store};

/// A lesson whose best score is below this share is worth revisiting.
const REVISIT_BELOW: f32 = 0.8;
/// A lesson last run this many days ago or more is worth revisiting.
const REVISIT_AFTER_DAYS: i64 = 30;

const KINDS: [LessonKind; 3] = [LessonKind::Grammar, LessonKind::Vocabulary, LessonKind::Conversation];

pub struct LessonsReport {
    /// Lessons with at least one run.
    pub done: u32,
    pub total: u32,
    pub units: Vec<UnitReport>,
    pub revisit: Vec<Revisit>,
    /// By exercise type in the period, weakest first.
    pub by_exercise: Vec<Category>,
    /// By lesson kind in the period.
    pub by_kind: Vec<Category>,
}

pub struct UnitReport {
    /// E.g. `"Unit 01 · Erste Schritte (first steps)"`.
    pub title: String,
    pub done: u32,
    pub lessons: Vec<LessonReport>,
}

pub struct LessonReport {
    pub title: String,
    /// Best score as `(correct, total)`.
    pub best: Option<(u32, u32)>,
    pub runs: u32,
    /// E.g. `"3 days ago"`.
    pub last_run: Option<String>,
}

pub struct Revisit {
    pub title: String,
    pub best: (u32, u32),
    pub last_run: String,
}

pub fn report(store: &Store, range: Range) -> Result<LessonsReport> {
    let today = store.today()?;
    let period = Period::new(range, today, store.first_day()?);
    let progress = store.lesson_progress()?;
    let all_runs = store.lesson_runs(None)?;
    let mut last_day: HashMap<&str, i64> = HashMap::new();
    for run in &all_runs {
        last_day.insert(&run.lesson, run.day);
    }

    let mut units = Vec::new();
    let mut revisit = Vec::new();
    for unit in &content::get().units {
        let number = unit.id.split('-').next().unwrap_or_default();
        let lessons: Vec<LessonReport> = unit
            .lessons
            .iter()
            .map(|lesson| {
                let progress = progress.get(&lesson.id);
                let last = last_day.get(lesson.id.as_str()).copied();
                if let (Some(progress), Some(last)) = (progress, last) {
                    let (correct, total) = progress.best;
                    if (correct as f32) < REVISIT_BELOW * total as f32 || today - last >= REVISIT_AFTER_DAYS {
                        revisit.push(Revisit {
                            title: lesson.title.clone(),
                            best: progress.best,
                            last_run: days_ago(today, last),
                        });
                    }
                }
                LessonReport {
                    title: lesson.title.clone(),
                    best: progress.map(|progress| progress.best),
                    runs: progress.map_or(0, |progress| progress.runs),
                    last_run: last.map(|day| days_ago(today, day)),
                }
            })
            .collect();
        units.push(UnitReport {
            title: format!("Unit {number} · {}", unit.title),
            done: lessons.iter().filter(|lesson| lesson.runs > 0).count() as u32,
            lessons,
        });
    }

    let mut by_exercise: Vec<Category> = store
        .lesson_group_scores(Some(period.from))?
        .into_iter()
        .map(|(kind, correct, total)| Category { label: kind, tally: Tally { answers: total, correct } })
        .collect();
    by_exercise.sort_by(|a, b| a.label.cmp(&b.label));
    weakest_first(&mut by_exercise);

    let mut by_kind: Vec<Category> = KINDS.iter().map(|kind| Category::new(kind.label())).collect();
    let lessons: HashMap<&str, LessonKind> = content::get()
        .units
        .iter()
        .flat_map(|unit| &unit.lessons)
        .map(|lesson| (lesson.id.as_str(), lesson.kind))
        .collect();
    for run in all_runs.iter().filter(|run| run.day >= period.from) {
        if let Some(kind) = lessons.get(run.lesson.as_str()) {
            let ix = KINDS.iter().position(|k| k == kind).expect("every kind is listed");
            by_kind[ix].tally.add_many(run.correct, run.total);
        }
    }

    Ok(LessonsReport {
        done: units.iter().map(|unit| unit.done).sum(),
        total: units.iter().map(|unit| unit.lessons.len() as u32).sum(),
        units,
        revisit,
        by_exercise,
        by_kind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::lessons::ExerciseKind;
    use crate::store::GroupScore;

    #[test]
    fn lessons_report() {
        let mut store = Store::open_in_memory().unwrap();
        let first = &content::get().units[0].lessons[0];
        let groups = [
            GroupScore { kind: ExerciseKind::Luecke, correct: 2, total: 5 },
            GroupScore { kind: ExerciseKind::Auswahl, correct: 5, total: 5 },
        ];
        store.record_lesson_run(&first.id, crate::store::now() - 60, &groups).unwrap();

        let report = report(&store, Range::Month).unwrap();
        assert_eq!(report.done, 1);
        assert_eq!(report.total as usize, content::get().units.iter().map(|u| u.lessons.len()).sum::<usize>());
        assert_eq!(report.units[0].done, 1);
        assert_eq!(report.units[0].lessons[0].last_run.as_deref(), Some("today"));
        // 7 of 10 is below the revisit threshold.
        assert_eq!(report.revisit.len(), 1);
        assert_eq!(report.by_exercise[0].label, "Lücke");
        let kind = KINDS.iter().position(|k| *k == first.kind).unwrap();
        assert_eq!(report.by_kind[kind].tally, Tally { answers: 10, correct: 7 });
    }
}
