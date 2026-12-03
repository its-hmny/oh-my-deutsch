use super::*;
use crate::chat::feedback::Category;

#[test]
fn schema_is_valid_json() {
    serde_json::from_str::<serde_json::Value>(TUTOR_SCHEMA).unwrap();
}

#[test]
fn partner_prompt_includes_scenario_focus_and_seed() {
    let scenario = crate::content::get().scenario("cafe").unwrap();
    let config = ChatConfig {
        focus: vec![Category::Case],
        history: vec![(Speaker::Partner, "Was darf es sein?".into())],
        ..ChatConfig::new(Level::A1, Mode::RolePlay(scenario))
    };
    let prompt = partner(&config);
    assert!(prompt.contains(&scenario.learner_goal));
    assert!(prompt.contains("Akkusativ"));
    assert!(prompt.contains("Du: Was darf es sein?"));
}
