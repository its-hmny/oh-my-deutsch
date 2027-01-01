use super::{ChatModelSettings, Provider};

#[test]
fn the_local_model_is_the_default() {
    let settings = ChatModelSettings::from_json("");
    assert_eq!(settings.provider, None);
    assert!(settings.cloud().is_none());
    assert_eq!(settings.model(Provider::Anthropic).id, "claude-haiku-5-5");
}

#[test]
fn the_choice_round_trips() {
    let mut settings = ChatModelSettings { provider: Some(Provider::OpenAi), ..Default::default() };
    settings.set_model(Provider::OpenAi, "gpt-6.2-sol");
    let read = ChatModelSettings::from_json(&settings.to_json());
    assert_eq!(read.provider, Some(Provider::OpenAi));
    assert_eq!(read.model(Provider::OpenAi).id, "gpt-6.2-sol");
    assert_eq!(read.describe().as_deref(), Some("GPT-6.2 Sol via OpenAI"));
    // The key is never part of what's stored.
    assert!(!settings.to_json().contains("key"));
}

#[test]
fn an_unknown_model_falls_back_to_the_default() {
    let read = ChatModelSettings::from_json(r#"{"provider":"anthropic","models":{"anthropic":"claude-2"}}"#);
    assert_eq!(read.model(Provider::Anthropic).id, "claude-haiku-5-5");
    // No key read yet: a chat would start without one, and say so.
    assert_eq!(read.cloud().unwrap().key, "");
}
