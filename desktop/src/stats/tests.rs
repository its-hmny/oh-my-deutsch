use serde_json::{Value, json};

use super::*;
use crate::content::lessons::ExerciseKind;
use crate::practice::Drill;
use crate::store::{Attempt, GroupScore, Parts, Store};

/// 2026-11-30, a Monday.
const TODAY: i64 = 20_787;

#[test]
fn calendar() {
    assert_eq!(civil(0), (1970, 1, 1));
    assert_eq!(civil(TODAY), (2026, 11, 30));
    assert_eq!(civil(TODAY + 1), (2026, 12, 1));
    assert_eq!(weekday(TODAY), "Mon");
    assert_eq!(day_label(TODAY), "Nov 30");
    assert_eq!(date_label(TODAY + 3), "December 3, 2026");
    assert_eq!(days_ago(TODAY, TODAY - 1), "yesterday");
    assert_eq!(days_ago(TODAY, TODAY - 34), "34 days ago");
}

#[test]
fn day_buckets() {
    let period = Period::new(Range::Week, TODAY, None);
    let buckets = period.buckets();
    assert_eq!(buckets.len(), 7);
    assert_eq!(buckets[6], Bucket { label: "Nov 30".into(), title: "Mon, Nov 30".into() });
    assert_eq!(period.bucket_of(TODAY), Some(6));
    assert_eq!(period.bucket_of(TODAY - 6), Some(0));
    assert_eq!(period.bucket_of(TODAY - 7), None);
}

#[test]
fn week_buckets_end_today() {
    let period = Period::new(Range::Quarter, TODAY, None);
    let buckets = period.buckets();
    assert_eq!(buckets.len(), 13);
    assert_eq!(buckets[12].title, "Nov 24 – Nov 30");
    assert_eq!(period.bucket_of(TODAY - 6), Some(12));
    assert_eq!(period.bucket_of(TODAY - 7), Some(11));
    assert_eq!(period.bucket_of(period.from), Some(0));
}

#[test]
fn all_time_picks_its_unit_from_the_span() {
    assert_eq!(Period::new(Range::All, TODAY, None).buckets().len(), 1);
    assert_eq!(Period::new(Range::All, TODAY, Some(TODAY - 9)).buckets().len(), 10);
    assert_eq!(Period::new(Range::All, TODAY, Some(TODAY - 100)).unit, Unit::Week);

    let year = Period::new(Range::All, TODAY, Some(TODAY - 365));
    let buckets = year.buckets();
    assert_eq!(buckets.first().map(|b| b.label.as_str()), Some("Nov 2025"));
    assert_eq!(buckets.last().map(|b| b.title.as_str()), Some("November 2026"));
    assert_eq!(year.bucket_of(TODAY), Some(buckets.len() - 1));
}

#[test]
fn categories_sort_weakest_first() {
    let category = |label: &str, answers, correct| Category { label: label.into(), tally: Tally { answers, correct } };
    let mut categories = vec![category("few", 2, 0), category("good", 10, 9), category("weak", 10, 4)];
    weakest_first(&mut categories);
    let labels: Vec<_> = categories.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["weak", "good", "few"]);
}

#[test]
fn civil_labels() {
    assert_eq!(civil_label(2026, 11, 28), "November 28, 2026");
    assert_eq!(civil_label(2026, 13, 1), "? 1, 2026");
}

/// The cases in helpers/parity/stats.json, which the mobile app's port (mobile/lib/stats/) runs too.
#[test]
fn parity_cases() {
    let cases: Value = serde_json::from_str(include_str!("../../../helpers/parity/stats.json")).unwrap();
    for case in cases["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let store = parity_store(case);
        for check in case["checks"].as_array().unwrap() {
            let range = match check["range"].as_str().unwrap() {
                "week" => Range::Week,
                "month" => Range::Month,
                "quarter" => Range::Quarter,
                _ => Range::All,
            };
            let actual = match check["report"].as_str().unwrap() {
                "overview" => overview_json(&overview(&store, range).unwrap()),
                "lessons" => lessons_json(&lessons::report(&store, range).unwrap()),
                drill => drill_json(&drill::report(&store, Drill::parse(drill).unwrap(), range).unwrap()),
            };
            assert_eq!(actual, check["expected"], "{name}: {} over {}", check["report"], check["range"]);
        }
    }
}

/// A store with a case's sessions, attempts and lesson runs, its clock at the case's `now`.
fn parity_store(case: &Value) -> Store {
    // The case's times are local wall-clock times; SQLite turns them into Unix seconds in this
    // machine's time zone, as the store reads them back into local days.
    let sqlite = rusqlite::Connection::open_in_memory().unwrap();
    let at = |time: &Value| -> i64 {
        sqlite
            .query_row("SELECT CAST(strftime('%s', ?1, 'utc') AS INTEGER)", [time.as_str().unwrap()], |row| row.get(0))
            .unwrap()
    };
    let mut store = Store::open_in_memory().unwrap();
    store.set_clock(at(&case["now"]));
    let sessions: Vec<i64> = case["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|session| store.start_session(session["source"].as_str().unwrap(), at(&session["startedAt"])).unwrap())
        .collect();
    for row in case["attempts"].as_array().unwrap() {
        let parts = row.get("parts").filter(|parts| !parts.is_null()).map(|parts| Parts {
            praeteritum: parts["praeteritum"].as_bool().unwrap(),
            partizip2: parts["partizip2"].as_bool().unwrap(),
            auxiliary: parts["auxiliary"].as_bool(),
        });
        let attempt = Attempt {
            correct: row["correct"].as_bool().unwrap(),
            answer: row["answer"].as_str().unwrap(),
            session: row["session"].as_u64().map(|ix| sessions[ix as usize]),
            first_try: row["firstTry"].as_bool().unwrap_or(true),
            hinted: row["hinted"].as_bool().unwrap_or(false),
            parts,
        };
        let drill = Drill::parse(row["drill"].as_str().unwrap()).unwrap();
        store.record_attempt_at(drill, row["item"].as_str().unwrap(), &attempt, at(&row["at"])).unwrap();
    }
    for run in case["lessonRuns"].as_array().unwrap() {
        let groups: Vec<GroupScore> = run["groups"]
            .as_array()
            .unwrap()
            .iter()
            .map(|group| GroupScore {
                kind: match group["kind"].as_str().unwrap() {
                    "luecke" => ExerciseKind::Luecke,
                    "auswahl" => ExerciseKind::Auswahl,
                    "uebersetze" => ExerciseKind::Uebersetze,
                    "ordne" => ExerciseKind::Ordne,
                    "umformen" => ExerciseKind::Umformen,
                    "konjugiere" => ExerciseKind::Konjugiere,
                    "zuordnen" => ExerciseKind::Zuordnen,
                    _ => ExerciseKind::Lesen,
                },
                correct: group["correct"].as_u64().unwrap() as u32,
                total: group["total"].as_u64().unwrap() as u32,
            })
            .collect();
        let lesson = run["lesson"].as_str().unwrap();
        store.record_lesson_run_at(lesson, at(&run["startedAt"]), &groups, at(&run["at"])).unwrap();
    }
    store
}

/// `"correct/answers"`.
fn tally_json(tally: Tally) -> Value {
    json!(format!("{}/{}", tally.correct, tally.answers))
}

/// `[label, tally]` of each category with answers; the others depend on the content alone.
fn categories_json(categories: &[Category]) -> Value {
    categories
        .iter()
        .filter(|category| category.tally.answers > 0)
        .map(|c| json!([c.label, tally_json(c.tally)]))
        .collect()
}

fn overview_json(overview: &Overview) -> Value {
    json!({
        "due": overview.due,
        "streak": overview.streak,
        "answers": overview.answers,
        "accuracy": tally_json(overview.accuracy),
        "activity": overview.activity.iter().map(|point| json!({
            "label": point.bucket.label,
            "title": point.bucket.title,
            "answers": point.answers,
            "accuracy": tally_json(point.accuracy),
            // Whole seconds, so the comparison doesn't hang on float formatting.
            "seconds": (f64::from(point.minutes) * 60.).round() as i64,
        })).collect::<Vec<_>>(),
        "vocabulary": overview.vocabulary.iter().map(|vocabulary| json!({
            "drill": vocabulary.drill.as_str(),
            "seen": vocabulary.seen,
            "mastered": vocabulary.mastered,
        })).collect::<Vec<_>>(),
    })
}

fn drill_json(report: &drill::DrillReport) -> Value {
    use drill::Detail;
    let detail = match &report.detail {
        Detail::Articles { confusion, by_article, by_rule } => json!({
            "confusion": confusion,
            "byArticle": categories_json(by_article),
            "byRule": categories_json(by_rule),
        }),
        Detail::PrefixVerbs { by_prefix, separable, inseparable, families } => json!({
            "byPrefix": categories_json(by_prefix),
            "separable": tally_json(*separable),
            "inseparable": tally_json(*inseparable),
            "families": families
                .iter()
                .filter(|family| family.tally.answers > 0)
                .map(|family| json!([family.base, tally_json(family.tally)]))
                .collect::<Vec<_>>(),
        }),
        Detail::Vocabulary { by_part, by_topic } => json!({
            "byPart": categories_json(by_part),
            "byTopic": categories_json(by_topic),
        }),
        Detail::LessonReview { by_kind, by_unit } => json!({
            "byKind": categories_json(by_kind),
            "byUnit": categories_json(by_unit),
        }),
        Detail::Cases { grid, confusion, by_trigger, slips } => json!({
            "grid": grid.iter().map(|row| row.iter().map(|tally| tally_json(*tally)).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "confusion": confusion,
            "byTrigger": categories_json(by_trigger),
            "slips": tally_json(*slips),
        }),
        Detail::IrregularVerbs { parts, by_kind, by_ablaut } => json!({
            "parts": categories_json(parts),
            "byKind": categories_json(by_kind),
            "byAblaut": categories_json(by_ablaut),
        }),
    };
    json!({
        "seen": report.seen,
        "mastered": report.mastered,
        "due": report.due,
        "accuracy": tally_json(report.accuracy),
        "boxes": report.boxes,
        "mastery": report.mastery.iter().map(|(_, count)| count).collect::<Vec<_>>(),
        "byLevel": categories_json(&report.by_level),
        "trouble": report.trouble.iter().map(|item| json!({
            "item": item.item,
            "expected": item.expected,
            "wrong": item.wrong,
            "accuracy": tally_json(item.accuracy),
            "box": item.leitner_box,
            "lastWrong": item.last_wrong,
        })).collect::<Vec<_>>(),
        "detail": detail,
    })
}

fn lessons_json(report: &lessons::LessonsReport) -> Value {
    let score = |(correct, total): (u32, u32)| json!(format!("{correct}/{total}"));
    json!({
        "done": report.done,
        "revisit": report.revisit.iter().map(|lesson| json!({
            "title": lesson.title,
            "best": score(lesson.best),
            "lastRun": lesson.last_run,
        })).collect::<Vec<_>>(),
        "byExercise": categories_json(&report.by_exercise),
        "byKind": categories_json(&report.by_kind),
        // Only what was run: the rest is the course's list of lessons.
        "units": report.units.iter().filter(|unit| unit.done > 0).map(|unit| json!({
            "title": unit.title,
            "done": unit.done,
            "lessons": unit.lessons.iter().filter(|lesson| lesson.runs > 0).map(|lesson| json!({
                "title": lesson.title,
                "best": lesson.best.map(score),
                "runs": lesson.runs,
                "lastRun": lesson.last_run,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}
