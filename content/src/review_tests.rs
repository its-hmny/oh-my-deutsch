use std::collections::HashMap;
use std::path::Path;

use super::*;
use crate::lessons::{Unit, parse_lesson};

fn parity_cases() -> serde_json::Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../helpers/parity/review.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn fixture_unit(name: &str, id: &str) -> Unit {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../helpers/parity/lessons/{name}.md"));
    let lesson = parse_lesson(id.to_string(), &std::fs::read_to_string(path).unwrap()).unwrap();
    Unit { id: "01-test".into(), title: "Test".into(), lessons: vec![lesson] }
}

/// The keys in helpers/parity/review.json, which the mobile app builds too.
#[test]
fn key_parity_cases() {
    for case in parity_cases()["keys"].as_array().unwrap() {
        let unit = fixture_unit(case["lesson"].as_str().unwrap(), case["id"].as_str().unwrap());
        let keys: Vec<String> = items(&[unit]).into_iter().map(|item| item.key).collect();
        let expected: Vec<&str> = case["keys"].as_array().unwrap().iter().map(|key| key.as_str().unwrap()).collect();
        assert_eq!(keys, expected, "{}", case["lesson"]);
    }
}

/// Every review item of the course has its own key, so no two share Leitner state.
#[test]
fn keys_are_unique() {
    let content = crate::get();
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for item in &content.review {
        *seen.entry(&item.key).or_default() += 1;
    }
    let duplicates: Vec<&&str> = seen.iter().filter(|(_, count)| **count > 1).map(|(key, _)| key).collect();
    assert!(duplicates.is_empty(), "review items share a key; reword one of them:\n{duplicates:#?}");
    assert_eq!(content.review_item(&content.review[0].key).unwrap().key, content.review[0].key);
}

#[test]
fn prompts_and_answers_for_lists() {
    let units = [fixture_unit("typed", "01-test/typed")];
    let all = items(&units);
    let texts: Vec<(String, String)> =
        all.iter().map(|item| (prompt_text(item, &units), answer_text(item, &units))).collect();
    assert_eq!(texts[0], ("Du ___ Deutsch. (sprechen)".into(), "sprichst".into()));
    assert_eq!(texts[8], ("I am tired.".into(), "Ich bin müde. / Ich bin erschöpft.".into()));
    assert_eq!(texts[13], ("sein (Präsens): er/sie/es".into(), "ist".into()));

    let units = [fixture_unit("choices", "01-test/choices")];
    let all = items(&units);
    assert_eq!(answer_text(&all[1], &units), "der");
    assert_eq!(prompt_text(&all[3], &units), "Match the words");
    assert_eq!(all[3].items(&units).len(), 3);
    assert_eq!(lesson_of_key(&all[3].key), "01-test/choices");
}
