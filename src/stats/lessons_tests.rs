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
