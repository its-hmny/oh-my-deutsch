use super::*;
use crate::store::Attempt;

#[test]
fn streaks() {
    assert_eq!(streak(&[], 10), 0);
    assert_eq!(streak(&[8, 9, 10], 10), 3);
    // Today hasn't been practised yet: the streak still stands.
    assert_eq!(streak(&[7, 8, 9], 10), 3);
    assert_eq!(streak(&[5, 7, 8], 10), 0);
    assert_eq!(streak(&[5, 9, 10], 10), 2);
}

#[test]
fn time_practised_caps_breaks() {
    let row = |session, at| AttemptRow {
        drill: Drill::Articles,
        item: "Tisch".into(),
        correct: true,
        answer: "der".into(),
        at,
        day: 1,
        session,
        first_try: true,
        hinted: false,
        parts: None,
    };
    let attempts = [row(Some(7), 1_010), row(Some(7), 1_030), row(Some(7), 2_000), row(None, 3_000)];
    let starts = HashMap::from([(7, 1_000)]);
    let seconds: i64 = practice_seconds(&attempts, &starts, &[]).iter().map(|(_, s)| s).sum();
    assert_eq!(seconds, 10 + 20 + MAX_ANSWER_SECONDS);
}

#[test]
fn overview_counts_today() {
    let mut store = Store::open_in_memory().unwrap();
    let session = store.start_session("articles", crate::store::now() - 30).unwrap();
    for (item, correct, first_try) in [("Tisch", true, true), ("Lampe", false, true), ("Lampe", true, false)] {
        let attempt = Attempt { correct, answer: "der", session: Some(session), first_try, ..Default::default() };
        store.record_attempt(Drill::Articles, item, &attempt).unwrap();
    }
    let overview = overview(&store, Range::Week).unwrap();
    assert_eq!(overview.answers, 3);
    // The retry doesn't count towards accuracy.
    assert_eq!(overview.accuracy, Tally { answers: 2, correct: 1 });
    assert_eq!(overview.streak, 1);
    assert_eq!(overview.activity.len(), 7);
    assert_eq!(overview.activity[6].answers, 3);
    assert!(overview.activity[6].minutes > 0.);
    assert_eq!(overview.vocabulary[0].seen, 2);
}
