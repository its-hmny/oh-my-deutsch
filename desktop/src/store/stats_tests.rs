use super::*;
use crate::content::lessons::ExerciseKind;
use crate::store::{Attempt, GroupScore};

#[test]
fn attempts_carry_their_details() {
    let mut store = Store::open_in_memory().unwrap();
    let session = store.start_session("irregular_verbs", 1_000).unwrap();
    let parts = Parts { praeteritum: true, partizip2: false, auxiliary: Some(false) };
    let attempt = Attempt {
        correct: false,
        answer: "ging | hat gegangen",
        session: Some(session),
        first_try: false,
        hinted: true,
        parts: Some(parts),
    };
    store.record_attempt_at(Drill::IrregularVerbs, "gehen", &attempt, 1_060).unwrap();
    store.record(Drill::Articles, "Tisch", true, "der").unwrap();

    let rows = store.attempts(Some(Drill::IrregularVerbs), None).unwrap();
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!((row.session, row.first_try, row.hinted, row.parts), (Some(session), false, true, Some(parts)));
    assert_eq!(store.session_starts().unwrap()[&session], 1_000);

    let all = store.attempts(None, None).unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(all[1].drill, Drill::Articles);
    assert!(all[1].first_try && all[1].parts.is_none());

    // Only today's attempt is on or after today.
    let today = store.today().unwrap();
    assert_eq!(store.attempts(None, Some(today)).unwrap().len(), 1);
    assert_eq!(store.active_days().unwrap().last(), Some(&today));
}

#[test]
fn lesson_runs_and_groups() {
    let mut store = Store::open_in_memory().unwrap();
    let groups = [
        GroupScore { kind: ExerciseKind::Luecke, correct: 4, total: 5 },
        GroupScore { kind: ExerciseKind::Uebersetze, correct: 1, total: 3 },
    ];
    let now = crate::store::now();
    store.record_lesson_run_at("01/a", now - 300, &groups, now).unwrap();
    store.record_lesson_run_at("01/a", now - 100, &groups[..1], now).unwrap();

    let runs = store.lesson_runs(None).unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!((runs[0].correct, runs[0].total, runs[0].seconds), (5, 8, Some(300)));

    let mut scores = store.lesson_group_scores(None).unwrap();
    scores.sort();
    assert_eq!(scores, [("Lücke".to_string(), 8, 10), ("Übersetze".to_string(), 1, 3)]);
    assert_eq!(store.first_day().unwrap(), Some(store.today().unwrap()));
}
