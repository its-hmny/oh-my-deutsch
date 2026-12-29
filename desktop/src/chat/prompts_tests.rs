use super::*;
use crate::chat::diff;
use crate::chat::feedback::{Category, TutorOutput, parse_explanations, parse_tutor_output};

#[test]
fn schemas_are_valid_json() {
    for schema in [CHECK_SCHEMA, HELP_SCHEMA] {
        serde_json::from_str::<serde_json::Value>(schema).unwrap();
    }
}

#[test]
fn schemas_make_grammars() {
    let check = check_grammar().unwrap();
    assert!(check.contains("root ::="), "{check}");
    assert!(check.contains("corrected"));
    let help = help_grammar().unwrap();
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
    let changes = [
        diff::Change {
            original: "ich gehe".into(),
            suggestion: "gehe ich".into(),
            category: Some(Category::WordOrder),
        },
        diff::Change { original: "„ein“".into(), suggestion: "einen".into(), category: None },
    ];
    let grammar = explain_grammar(&changes).unwrap();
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
