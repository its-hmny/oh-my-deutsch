use std::io::Cursor;
use std::sync::{Arc, Mutex};

use super::*;
use crate::chat::engine::{Author, Schema};
use crate::chat::prompts;

/// A request as the fake saw it.
#[derive(Clone, Debug)]
struct Sent {
    url: String,
    headers: Vec<(&'static str, String)>,
    body: Value,
}

/// Answers every request with one status and body, and records it.
#[derive(Clone)]
struct Fake {
    status: u16,
    retry_after: Option<u64>,
    body: &'static str,
    offline: bool,
    sent: Arc<Mutex<Vec<Sent>>>,
}

impl Fake {
    fn new(status: u16, body: &'static str) -> Self {
        Self { status, retry_after: None, body, offline: false, sent: Arc::default() }
    }

    fn offline() -> Self {
        Self { offline: true, ..Self::new(0, "") }
    }

    fn sent(&self) -> Sent {
        self.sent.lock().unwrap().last().cloned().expect("a request")
    }
}

impl Transport for Fake {
    fn post(&self, url: &str, headers: &[(&'static str, String)], body: String) -> Result<Reply, Unreached> {
        let body = serde_json::from_str(&body).expect("the request is JSON");
        self.sent.lock().unwrap().push(Sent { url: url.into(), headers: headers.to_vec(), body });
        if self.offline {
            return Err(Unreached::Offline);
        }
        Ok(Reply { status: self.status, retry_after: self.retry_after, body: Box::new(Cursor::new(self.body)) })
    }
}

fn config(provider: Provider) -> CloudConfig {
    CloudConfig { provider, model: provider.default_model().into(), key: "sk-test".into() }
}

fn partner_request() -> Request {
    Request {
        role: crate::chat::Role::Partner,
        turns: vec![
            (Author::System, "Du bist nett.".into()),
            (Author::User, "[Das Gespräch beginnt.]".into()),
            (Author::Model, "Hallo!".into()),
            (Author::User, "Hallo, ich bin Sam.".into()),
        ],
        schema: None,
        max_tokens: 300,
    }
}

fn check_request() -> Request {
    Request {
        role: crate::chat::Role::Tutor,
        turns: vec![(Author::System, "Prüfe.".into()), (Author::User, "{\"kind\":\"check\"}".into())],
        schema: Some(prompts::check_schema()),
        max_tokens: 600,
    }
}

/// Runs `request` on a cloud model whose transport is `fake`; returns the reply,
/// the pieces it came in, and the usage.
fn run(provider: Provider, fake: &Fake, request: &Request) -> (Result<String, ChatError>, Vec<String>, Option<Usage>) {
    let mut cloud = Cloud::new(config(provider), Box::new(fake.clone()));
    let mut pieces = Vec::new();
    let result = cloud.generate(request, &mut |piece| {
        pieces.push(piece.to_string());
        true
    });
    (result, pieces, cloud.usage())
}

#[test]
fn events_are_read_one_at_a_time() {
    let stream = "event: a\ndata: {\"x\":1}\n\n: keep-alive\n\ndata: one\ndata: two\r\n\r\ndata: last";
    let mut events = sse::Events::new(Cursor::new(stream));
    let first = events.next_event().unwrap().unwrap();
    assert_eq!((first.name.as_deref(), first.data.as_str()), (Some("a"), "{\"x\":1}"));
    assert_eq!(events.next_event().unwrap().unwrap().data, "one\ntwo");
    assert_eq!(events.next_event().unwrap().unwrap().data, "last");
    assert_eq!(events.next_event().unwrap(), None);
}

#[test]
fn anthropic_gets_the_system_prompt_apart_and_streams_the_reply() {
    let fake = Fake::new(200, include_str!("fixtures/anthropic_reply.sse"));
    let (reply, pieces, usage) = run(Provider::Anthropic, &fake, &partner_request());
    assert_eq!(reply.unwrap(), "Hallo! Schön, dich kennenzulernen. Was machst du gern?");
    assert_eq!(pieces.len(), 2);
    // Cached input counts too.
    assert_eq!(usage, Some(Usage { input: 412 + 1630, output: 19 }));

    let sent = fake.sent();
    assert_eq!(sent.url, "https://api.anthropic.com/v1/messages");
    assert!(sent.headers.contains(&("x-api-key", "sk-test".into())));
    assert!(sent.headers.iter().any(|(name, _)| *name == "anthropic-version"));
    let body = &sent.body;
    assert_eq!(body["model"], "claude-haiku-5-5");
    assert_eq!(body["system"], "Du bist nett.");
    assert_eq!(body["stream"], true);
    assert_eq!(body["cache_control"]["type"], "ephemeral");
    let roles: Vec<&str> = body["messages"].as_array().unwrap().iter().map(|m| m["role"].as_str().unwrap()).collect();
    assert_eq!(roles, ["user", "assistant", "user"]);
    // Nothing the current models refuse, and no fallbacks for Haiku.
    assert!(body.get("temperature").is_none() && body.get("output_config").unwrap().get("format").is_none());
    assert!(body.get("fallbacks").is_none());
}

#[test]
fn anthropic_holds_the_tutor_to_the_general_schema() {
    let fake = Fake::new(200, include_str!("fixtures/anthropic_check.sse"));
    let changes = [crate::chat::diff::Change { original: "ein".into(), suggestion: "einen".into(), category: None }];
    let request = Request { schema: Some(prompts::explain_schema(&changes)), ..check_request() };
    let mut cloud = Cloud::new(config(Provider::Anthropic), Box::new(fake.clone()));
    cloud.generate(&request, &mut |_| true).unwrap();
    let format = &fake.sent().body["output_config"]["format"];
    assert_eq!(format["type"], "json_schema");
    let schema = format["schema"].to_string();
    assert!(!schema.contains("prefixItems") && !schema.contains("einen"), "{schema}");
}

#[test]
fn anthropic_skips_thinking_and_returns_the_json() {
    let fake = Fake::new(200, include_str!("fixtures/anthropic_check.sse"));
    let (reply, _, usage) = run(Provider::Anthropic, &fake, &check_request());
    let value: Value = serde_json::from_str(&reply.unwrap()).unwrap();
    assert_eq!(value["corrected"], "Gestern habe ich einen Kaffee getrunken.");
    assert_eq!(usage, Some(Usage { input: 2130, output: 48 }));
}

#[test]
fn anthropic_sonnet_and_opus_ask_for_fallbacks() {
    let fake = Fake::new(200, include_str!("fixtures/anthropic_fallback.sse"));
    let config = CloudConfig { model: "claude-opus-5-6".into(), ..config(Provider::Anthropic) };
    let mut cloud = Cloud::new(config, Box::new(fake.clone()));
    let reply = cloud.generate(&partner_request(), &mut |_| true).unwrap();
    // What the declining model wrote before the fallback isn't part of the reply.
    assert_eq!(reply, "Erzähl mal!");
    let sent = fake.sent();
    assert_eq!(sent.body["fallbacks"], "default");
    assert!(sent.headers.iter().any(|(name, value)| *name == "anthropic-beta" && value.contains("fallback")));
}

#[test]
fn anthropic_refusals_and_stream_errors_are_reported() {
    let fake = Fake::new(200, include_str!("fixtures/anthropic_refusal.sse"));
    assert_eq!(run(Provider::Anthropic, &fake, &partner_request()).0, Err(ChatError::Refused));
    let fake = Fake::new(200, include_str!("fixtures/anthropic_overloaded.sse"));
    assert_eq!(
        run(Provider::Anthropic, &fake, &partner_request()).0,
        Err(ChatError::Unavailable { provider: "Anthropic" })
    );
}

#[test]
fn a_stop_ends_the_reply_early() {
    let fake = Fake::new(200, include_str!("fixtures/anthropic_reply.sse"));
    let mut cloud = Cloud::new(config(Provider::Anthropic), Box::new(fake));
    assert_eq!(cloud.generate(&partner_request(), &mut |_| false).unwrap(), "Hallo! Schön, ");
}

#[test]
fn a_stream_cut_short_is_an_error() {
    let cut = include_str!("fixtures/anthropic_reply.sse").split("event: message_delta").next().unwrap();
    let cut: &'static str = Box::leak(cut.to_string().into_boxed_str());
    let (reply, _, _) = run(Provider::Anthropic, &Fake::new(200, cut), &partner_request());
    assert!(matches!(reply, Err(ChatError::Failed(_))), "{reply:?}");
}

#[test]
fn openai_sends_every_turn_as_a_message_and_streams_the_reply() {
    let fake = Fake::new(200, include_str!("fixtures/openai_reply.sse"));
    let (reply, pieces, usage) = run(Provider::OpenAi, &fake, &partner_request());
    assert_eq!(reply.unwrap(), "Hallo! Schön, dich kennenzulernen. Was machst du gern?");
    // The empty first piece is passed on too; it changes nothing.
    assert_eq!(pieces.concat(), "Hallo! Schön, dich kennenzulernen. Was machst du gern?");
    assert_eq!(usage, Some(Usage { input: 2041, output: 27 }));

    let sent = fake.sent();
    assert_eq!(sent.url, "https://api.openai.com/v1/chat/completions");
    assert!(sent.headers.contains(&("authorization", "Bearer sk-test".into())));
    let body = &sent.body;
    assert_eq!(body["model"], "gpt-6-luna");
    let roles: Vec<&str> = body["messages"].as_array().unwrap().iter().map(|m| m["role"].as_str().unwrap()).collect();
    assert_eq!(roles, ["system", "user", "assistant", "user"]);
    assert_eq!(body["stream_options"]["include_usage"], true);
    assert!(body.get("response_format").is_none() && body.get("max_tokens").is_none());
}

#[test]
fn openai_holds_the_tutor_to_a_strict_schema() {
    let fake = Fake::new(200, include_str!("fixtures/openai_reply.sse"));
    let _ = run(Provider::OpenAi, &fake, &check_request());
    let format = &fake.sent().body["response_format"];
    assert_eq!(format["type"], "json_schema");
    assert_eq!(format["json_schema"]["strict"], true);
    assert_eq!(format["json_schema"]["schema"]["additionalProperties"], false);
}

#[test]
fn openai_refusals_are_reported() {
    let fake = Fake::new(200, include_str!("fixtures/openai_refusal.sse"));
    assert_eq!(run(Provider::OpenAi, &fake, &check_request()).0, Err(ChatError::Refused));
}

#[test]
fn http_errors_say_what_to_do() {
    let error = |provider, status, body: &'static str, retry_after| {
        let fake = Fake { retry_after, ..Fake::new(status, body) };
        run(provider, &fake, &partner_request()).0.unwrap_err()
    };
    let anthropic = Provider::Anthropic;
    let openai = Provider::OpenAi;
    assert_eq!(
        error(
            anthropic,
            401,
            r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#,
            None
        ),
        ChatError::BadKey { provider: "Anthropic" }
    );
    assert_eq!(
        error(
            anthropic,
            429,
            r#"{"type":"error","error":{"type":"rate_limit_error","message":"slow down"}}"#,
            Some(20)
        ),
        ChatError::RateLimited { provider: "Anthropic", retry_after: Some(20) }
    );
    assert_eq!(
        error(
            anthropic,
            429,
            r#"{"type":"error","error":{"type":"rate_limit_error","message":"cap","details":{"error_code":"enforced_spend_limit_reached"}}}"#,
            None
        ),
        ChatError::OutOfCredit { provider: "Anthropic" }
    );
    assert_eq!(
        error(anthropic, 529, r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#, None),
        ChatError::Unavailable { provider: "Anthropic" }
    );
    assert_eq!(
        error(
            anthropic,
            400,
            r#"{"type":"error","error":{"type":"invalid_request_error","message":"bad model"}}"#,
            None
        ),
        ChatError::Failed("bad model".into())
    );
    assert_eq!(
        error(
            openai,
            401,
            r#"{"error":{"message":"Incorrect API key provided","type":"invalid_request_error","code":"invalid_api_key"}}"#,
            None
        ),
        ChatError::BadKey { provider: "OpenAI" }
    );
    assert_eq!(
        error(
            openai,
            429,
            r#"{"error":{"message":"quota","type":"insufficient_quota","code":"insufficient_quota"}}"#,
            None
        ),
        ChatError::OutOfCredit { provider: "OpenAI" }
    );
    assert_eq!(error(openai, 503, "Service Unavailable", None), ChatError::Unavailable { provider: "OpenAI" });
}

#[test]
fn no_connection_is_offline() {
    assert_eq!(
        run(Provider::OpenAi, &Fake::offline(), &partner_request()).0,
        Err(ChatError::Offline { provider: "OpenAI" })
    );
}

#[test]
fn checking_a_key_makes_one_small_request() {
    let fake = Fake::new(200, include_str!("fixtures/anthropic_reply.sse"));
    assert_eq!(check_with(config(Provider::Anthropic), Box::new(fake.clone())), Ok(()));
    assert_eq!(fake.sent.lock().unwrap().len(), 1);
    let fake = Fake::new(401, r#"{"error":{"type":"authentication_error","message":"no"}}"#);
    assert_eq!(
        check_with(config(Provider::Anthropic), Box::new(fake)),
        Err(ChatError::BadKey { provider: "Anthropic" })
    );
}

#[test]
fn the_key_never_shows_in_debug_output() {
    assert!(!format!("{:?}", config(Provider::Anthropic)).contains("sk-test"));
}

#[test]
fn every_provider_offers_its_default_first() {
    for provider in Provider::ALL {
        assert_eq!(provider.models()[0].id, provider.default_model());
        assert_eq!(Provider::from_id(provider.id()), Some(provider));
    }
}

/// A schema with no separate general form goes to the cloud as written.
#[test]
fn a_plain_schema_is_sent_as_is() {
    let schema = Schema::plain(r#"{"type":"object"}"#);
    assert_eq!(schema.for_cloud(), r#"{"type":"object"}"#);
}

// Live tests: run with the provider's key in the environment, e.g.
// `ANTHROPIC_API_KEY=… cargo test live_anthropic -- --ignored --nocapture`.

/// Asks the real model for a reply and a check, as a chat does.
fn live(provider: Provider, variable: &str) {
    let Ok(key) = std::env::var(variable) else {
        eprintln!("{variable} isn't set; skipped");
        return;
    };
    let model = std::env::var("CLOUD_MODEL").unwrap_or_else(|_| provider.default_model().into());
    let mut cloud = Cloud::new(CloudConfig { provider, model, key }, Box::new(Network::new()));
    let config = crate::chat::ChatConfig::new(crate::content::Level::A2, crate::chat::Mode::Free);
    let reply = Request {
        role: crate::chat::Role::Partner,
        turns: vec![(Author::System, prompts::partner(&config)), (Author::User, prompts::OPENING.into())],
        schema: None,
        max_tokens: 300,
    };
    let mut pieces = 0;
    let text = cloud.generate(&reply, &mut |_| {
        pieces += 1;
        true
    });
    eprintln!("partner ({pieces} pieces, {:?}): {text:?}", cloud.usage());
    assert!(!text.unwrap().trim().is_empty());

    let check = Request {
        role: crate::chat::Role::Tutor,
        turns: vec![
            (Author::System, prompts::tutor(&config)),
            (Author::User, prompts::check_request(None, "Gestern ich habe ein Kaffee getrinkt.")),
        ],
        schema: Some(prompts::check_schema()),
        max_tokens: 600,
    };
    let text = cloud.generate(&check, &mut |_| true).unwrap();
    eprintln!("tutor ({:?}): {text}", cloud.usage());
    let value: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["kind"], "feedback");
    assert!(value["corrected"].as_str().unwrap().contains("getrunken"));

    let changes = crate::chat::diff::changes(
        "Gestern ich habe ein Kaffee getrinkt.",
        value["corrected"].as_str().unwrap(),
        false,
    );
    let mut turns = check.turns.clone();
    turns.push((Author::Model, text));
    turns.push((Author::User, prompts::explain_request(&changes)));
    let explain = Request { turns, schema: Some(prompts::explain_schema(&changes)), ..check };
    let text = cloud.generate(&explain, &mut |_| true).unwrap();
    eprintln!("explanations ({:?}): {text}", cloud.usage());
    let issues = crate::chat::feedback::parse_explanations(serde_json::from_str(&text).unwrap()).unwrap();
    assert_eq!(issues.len(), changes.len());

    let bad = CloudConfig { key: "sk-wrong".into(), ..cloud.config.clone() };
    assert_eq!(super::check(bad), Err(ChatError::BadKey { provider: provider.name() }));
}

#[test]
#[ignore = "calls Anthropic with ANTHROPIC_API_KEY"]
fn live_anthropic() {
    live(Provider::Anthropic, "ANTHROPIC_API_KEY");
}

#[test]
#[ignore = "calls OpenAI with OPENAI_API_KEY"]
fn live_openai() {
    live(Provider::OpenAi, "OPENAI_API_KEY");
}
