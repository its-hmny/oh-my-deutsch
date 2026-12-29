use std::path::Path;

use super::*;
use crate::content::review::lesson_of_key;
use crate::store::GroupScore;

fn parity_cases() -> serde_json::Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../helpers/parity/review.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The weights, draw order and warm-up rule in helpers/parity/review.json, which the mobile app runs too.
#[test]
fn parity_cases_match() {
    let cases = parity_cases();
    for case in cases["weights"].as_array().unwrap() {
        let actual = weight(
            case["seconds"].as_i64().unwrap(),
            case["correct"].as_u64().unwrap() as u32,
            case["total"].as_u64().unwrap() as u32,
        );
        let expected = case["weight"].as_f64().unwrap();
        assert!((actual - expected).abs() < 1e-9, "{}: {actual}, expected {expected}", case["name"]);
    }
    for case in cases["order"].as_array().unwrap() {
        let items = case["items"].as_array().unwrap();
        let mut us = items.iter().map(|item| item["u"].as_f64().unwrap());
        let weighted =
            items.iter().map(|item| (item["key"].as_str().unwrap().to_string(), item["weight"].as_f64().unwrap()));
        let order = weighted_order(weighted.collect(), || us.next().unwrap());
        let expected: Vec<&str> = case["order"].as_array().unwrap().iter().map(|key| key.as_str().unwrap()).collect();
        assert_eq!(order, expected, "{}", case["name"]);
    }
    for case in cases["warmUp"].as_array().unwrap() {
        let offer = warm_up(case["today"].as_i64().unwrap(), case["lastActive"].as_i64());
        assert_eq!(offer, case["offer"].as_i64(), "{}", case["name"]);
    }
}

#[test]
fn heavier_items_tend_to_come_first() {
    let mut first = 0;
    for _ in 0..1000 {
        let order = weighted_order(vec![("light".into(), 1.), ("heavy".into(), 9.)], || 1. - fastrand::f64());
        first += usize::from(order[0] == "heavy");
    }
    // P(heavy first) = 9 / 10.
    assert!((850..=950).contains(&first), "{first}");
}

#[test]
fn answer_starts() {
    let typed = |prompt: &str, answer: &str| Item::Typed {
        prompt: prompt.into(),
        hint: None,
        accepted: answer.split(" | ").map(String::from).collect(),
    };
    assert_eq!(answer_start(&typed("Ich ___ müde.", "bin")).unwrap(), "b…");
    assert_eq!(answer_start(&typed("I am tired.", "Ich bin müde. | Ich bin erschöpft.")).unwrap(), "Ich …");
    assert_eq!(answer_start(&typed("Ich ___ aus Rom und ___ Italiener.", "komme, bin")).unwrap(), "k…, b…");
    assert_eq!(answer_start(&Item::TrueFalse { prompt: "x".into(), answer: true }), None);
}

/// The catalog and sessions draw only on lessons with a run.
#[test]
fn only_lessons_done() {
    let mut store = Store::open_in_memory().unwrap();
    assert!(catalog_for(&store).items.is_empty());

    let content = content::get();
    let lesson = &content.units[0].lessons[0];
    let kind = lesson.exercises[0].kind;
    store.record_lesson_run(&lesson.id, store.now(), &[GroupScore { kind, correct: 1, total: 2 }]).unwrap();

    let catalog = catalog_for(&store);
    assert!(!catalog.items.is_empty());
    assert!(catalog.items.iter().all(|item| lesson_of_key(&item.key) == lesson.id));
    assert_eq!(catalog.facets[0].options.len(), 1, "only the unit with a lesson done");

    let setup = Setup::new(Level::C1);
    let session = session(&store, &setup).unwrap();
    assert_eq!(session.remaining(), setup.length.min(catalog.items.len()));
    assert!(content.review_item(session.current().unwrap()).is_some());
}

#[test]
fn hints_name_the_lesson() {
    let content = content::get();
    let item = &content.review[0];
    assert!(hint(item).starts_with(&format!("From “{}”", item.lesson(&content.units).title)));
}
