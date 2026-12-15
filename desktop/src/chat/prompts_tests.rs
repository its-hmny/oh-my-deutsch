use super::*;
use crate::chat::feedback::{Category, TutorOutput, parse_tutor_output};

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
    assert!(check.contains("auxiliary"));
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
fn tutor_prompt_examples_parse_as_feedback() {
    let prompt = tutor(&ChatConfig::new(Level::A2, Mode::Free));
    let answers: Vec<&str> = prompt.lines().filter_map(|line| line.strip_prefix("Antwort: ")).collect();
    assert_eq!(answers.len(), 2);
    for answer in answers {
        let value = serde_json::from_str(answer).unwrap();
        assert!(matches!(parse_tutor_output(value), Ok(TutorOutput::Feedback(_))));
    }
}
