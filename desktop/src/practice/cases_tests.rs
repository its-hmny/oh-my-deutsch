use std::path::Path;

use serde_json::Value;

use super::*;
use crate::content::{Article, Level};

fn parity_cases() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../helpers/parity/cases.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn text(value: &Value) -> Option<String> {
    value.as_str().map(String::from)
}

fn sentence(case: &Value) -> Sentence {
    let trigger = Trigger::ALL.into_iter().find(|trigger| trigger.id() == case["trigger"]).unwrap();
    Sentence {
        text: text(&case["text"]).unwrap(),
        noun: text(&case["noun"]).unwrap(),
        trigger,
        prep: text(&case["prep"]),
        verb: text(&case["verb"]),
        cues: vec![],
        number: if case["number"] == "plural" { Number::Plural } else { Number::Singular },
        en: String::new(),
        level: Level::A1,
    }
}

fn noun(case: &Value) -> Noun {
    let article = match case["article"].as_str().unwrap() {
        "der" => Article::Der,
        "die" => Article::Die,
        _ => Article::Das,
    };
    Noun {
        word: text(&case["word"]).unwrap(),
        article,
        plural: text(&case["plural"]),
        en: String::new(),
        topic: String::new(),
        level: Level::A1,
        hint: text(&case["hint"]),
        rule: None,
    }
}

/// The judgements, hints, chains and diagnoses in helpers/parity/cases.json, which the phone runs too.
#[test]
fn parity_cases_match() {
    for case in parity_cases()["judge"].as_array().unwrap() {
        let (sentence, noun) = (sentence(&case["sentence"]), noun(&case["noun"]));
        let question = Question { sentence: &sentence, noun: &noun, cue: case["cue"].as_str().unwrap() };
        let picked = Cell::parse(case["picked"].as_str().unwrap()).unwrap();
        assert_eq!(question.judge(picked).id(), case["judgement"], "{case}");
        let diagnosis: Vec<String> = serde_json::from_value(case["diagnosis"].clone()).unwrap();
        assert_eq!(question.diagnosis(picked), diagnosis, "{case}");
        if let Some(hint) = case["hint"].as_str() {
            assert_eq!(question.hint(), hint, "{case}");
        }
        if let Some(filled) = case["filled"].as_str() {
            assert_eq!(question.filled(), filled, "{case}");
        }
        if let Some(chain) = case["chain"].as_array() {
            let expected: Vec<(String, String)> = chain
                .iter()
                .map(|row| (row[0].as_str().unwrap().to_string(), row[1].as_str().unwrap().to_string()))
                .collect();
            let actual: Vec<(String, String)> =
                question.chain().into_iter().map(|(label, value)| (label.to_string(), value)).collect();
            assert_eq!(actual, expected, "{case}");
        }
    }
}

#[test]
fn every_item_has_a_question_and_a_form() {
    for item in &crate::content::get().case_items {
        let question = Question::of(&item.key).unwrap_or_else(|| panic!("{}", item.key));
        assert!(!question.form().is_empty(), "{}", item.key);
        assert!(question.judge(question.expected()).is_correct());
    }
}

#[test]
fn pairs_are_compared() {
    let question = Question::of("Die Vase steht auf ___ Tisch.#der").unwrap();
    assert_eq!(
        question.compare(),
        Some(("Ich stelle die Vase auf den Tisch.".to_string(), "wohin? → Akkusativ".to_string()))
    );
}
