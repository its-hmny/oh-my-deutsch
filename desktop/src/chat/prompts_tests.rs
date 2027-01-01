use super::*;
use crate::chat::diff;
use crate::chat::feedback::{Category, TutorOutput, parse_explanations, parse_tutor_output};
use crate::chat::llama::grammar;
use serde_json::Value;

fn changes() -> [diff::Change; 2] {
    [
        diff::Change {
            original: "ich gehe".into(),
            suggestion: "gehe ich".into(),
            category: Some(Category::WordOrder),
        },
        diff::Change { original: "„ein“".into(), suggestion: "einen".into(), category: None },
    ]
}

/// Every object closes its fields and requires all of them, as the cloud's structured outputs want.
fn assert_closed(schema: &Value) {
    match schema {
        Value::Object(map) => {
            if map.get("type").and_then(Value::as_str) == Some("object") {
                assert_eq!(map["additionalProperties"], false, "{schema}");
                let properties: Vec<&String> = map["properties"].as_object().unwrap().keys().collect();
                let required: Vec<&str> =
                    map["required"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
                assert_eq!(properties.len(), required.len(), "{schema}");
            }
            map.values().for_each(assert_closed);
        }
        Value::Array(items) => items.iter().for_each(assert_closed),
        _ => {}
    }
}

#[test]
fn schemas_suit_the_cloud() {
    for schema in [check_schema(), help_schema(), explain_schema(&changes())] {
        let general: Value = serde_json::from_str(schema.for_cloud()).unwrap();
        assert_closed(&general);
        // Nothing the cloud doesn't take.
        let text = general.to_string();
        assert!(!text.contains("prefixItems") && !text.contains("const"), "{text}");
    }
}

#[test]
fn schemas_make_grammars() {
    let check = grammar(&check_schema().exact).unwrap();
    assert!(check.contains("root ::="), "{check}");
    assert!(check.contains("corrected"));
    let help = grammar(&help_schema().exact).unwrap();
    assert!(help.contains("root ::="), "{help}");
}

#[test]
fn partner_prompt_includes_scenario_and_focus() {
    let scenario = crate::content::get().scenario("cafe").unwrap();
    let config = ChatConfig { focus: vec![Category::Case], ..ChatConfig::new(Level::A1, Mode::RolePlay(scenario)) };
    let prompt = partner(&config);
    assert!(prompt.contains(&scenario.learner_goal));
    assert!(prompt.contains("Akkusativ"));
}

#[test]
fn tutor_prompt_examples_parse() {
    let prompt = tutor(&ChatConfig::new(Level::A2, Mode::Free));
    let answers: Vec<&str> = prompt.lines().filter_map(|line| line.strip_prefix("Antwort: ")).collect();
    assert_eq!(answers.len(), 3);
    for answer in [answers[0], answers[2]] {
        let value = serde_json::from_str(answer).unwrap();
        assert!(matches!(parse_tutor_output(value), Ok(TutorOutput::Feedback(_))));
    }
    let issues = parse_explanations(serde_json::from_str(answers[1]).unwrap()).unwrap();
    assert_eq!(issues.len(), 2);
}

#[test]
fn the_example_explains_what_the_diff_finds() {
    let changes = diff::changes(EXAMPLE_WROTE, EXAMPLE_CORRECTED, false);
    let prompt = tutor(&ChatConfig::new(Level::A2, Mode::Free));
    assert!(prompt.contains(&explain_request(&changes)), "{changes:?}");
}

#[test]
fn the_explain_grammar_holds_each_change_in_order() {
    let grammar = grammar(&explain_schema(&changes()).exact).unwrap();
    assert!(grammar.contains("root ::="), "{grammar}");
    let first = grammar.find("ich gehe").expect("the first change");
    let second = grammar.find("einen").expect("the second change");
    assert!(first < second, "{grammar}");
    // The first change's kind is fixed; the second's is any of them.
    assert!(grammar.contains("auxiliary"), "{grammar}");
}

#[test]
fn a_check_ends_with_the_learners_message() {
    let request = check_request(Some("Wie geht's?"), "Gut, „danke“.");
    assert!(request.ends_with(r#""learner_wrote":"Gut, „danke“."}"#), "{request}");
    let value: serde_json::Value = serde_json::from_str(&request).unwrap();
    assert_eq!(value["partner_said"], "Wie geht's?");
    assert!(check_request(None, "Hallo").contains(r#""partner_said":null"#));
}
