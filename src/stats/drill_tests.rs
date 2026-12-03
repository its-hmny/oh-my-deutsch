use super::*;
use crate::store::{Attempt, Parts};

fn record(store: &mut Store, drill: Drill, item: &str, correct: bool, answer: &str) {
    store.record(drill, item, correct, answer).unwrap();
}

#[test]
fn articles_report() {
    let mut store = Store::open_in_memory().unwrap();
    record(&mut store, Drill::Articles, "Zeitung", false, "der");
    record(&mut store, Drill::Articles, "Zeitung", false, "das");
    record(&mut store, Drill::Articles, "Tisch", true, "der");

    let report = report(&store, Drill::Articles, Range::Month).unwrap();
    assert_eq!((report.seen, report.accuracy), (2, Tally { answers: 3, correct: 1 }));
    assert_eq!(report.boxes[0], 1); // Zeitung
    assert_eq!(report.boxes[1], 1); // Tisch

    let Detail::Articles { confusion, by_rule, .. } = &report.detail else { panic!("articles detail") };
    assert_eq!(confusion[1], [1, 0, 1]); // die → der once, das once
    assert_eq!(confusion[0][0], 1);
    let ung = by_rule.iter().find(|c| c.label == "-ung").expect("-ung has a bar");
    assert_eq!(ung.tally, Tally { answers: 2, correct: 0 });

    let top = &report.trouble[0];
    assert_eq!((top.item.as_str(), top.expected.as_str(), top.wrong), ("Zeitung", "die", 2));
    assert_eq!(top.last_wrong, "das");
}

#[test]
fn mastery_replays_the_leitner_rules() {
    let mut store = Store::open_in_memory().unwrap();
    for _ in 0..4 {
        record(&mut store, Drill::Articles, "Tisch", true, "der");
    }
    let report = report(&store, Drill::Articles, Range::Week).unwrap();
    assert_eq!(report.mastered, 1);
    assert_eq!(report.mastery.last().map(|(_, count)| *count), Some(1));
    assert_eq!(report.mastery.first().map(|(_, count)| *count), Some(0));
}

#[test]
fn irregular_parts() {
    let mut store = Store::open_in_memory().unwrap();
    let parts = Parts { praeteritum: true, partizip2: false, auxiliary: Some(false) };
    let attempt = Attempt {
        correct: false,
        answer: "trank | ist getrunken",
        first_try: true,
        parts: Some(parts),
        ..Default::default()
    };
    store.record_attempt(Drill::IrregularVerbs, "trinken", &attempt).unwrap();

    let report = report(&store, Drill::IrregularVerbs, Range::All).unwrap();
    let Detail::IrregularVerbs { parts, by_ablaut, .. } = &report.detail else { panic!("irregular detail") };
    let tallies: Vec<_> = parts.iter().map(|c| (c.tally.answers, c.tally.correct)).collect();
    assert_eq!(tallies, [(1, 1), (1, 0), (1, 0)]);
    assert!(by_ablaut.iter().any(|c| c.label == "i–a–u" && c.tally.answers == 1));
    assert_eq!(report.trouble[0].expected, "trank, hat getrunken");
    assert_eq!(report.trouble[0].last_wrong, "trank, ist getrunken");
}
