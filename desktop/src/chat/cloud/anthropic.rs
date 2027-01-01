//! Claude through Anthropic's Messages API (`POST /v1/messages`), streamed.
//!
//! - The system prompt is cached, so the Tutor's long prompt is cheap after the
//!   first check of a chat, and so is the Partner's history.
//! - The Tutor's schema goes in `output_config.format`.
//! - Thinking stays adaptive at effort `low`: the current Opus and Sonnet can't
//!   turn it off, and a chat reply needs little.
//! - No `temperature`: the current models refuse it.
//! - Where a model has them, server-side fallbacks answer a request a safety
//!   classifier declines, from the model Anthropic picks for it.

use std::io::BufRead;

use serde_json::{Value, json};

use super::sse::Events;
use super::{CloudConfig, Provider, cut_short, pass};
use crate::chat::ChatError;
use crate::chat::engine::{Author, Request, Usage};

const URL: &str = "https://api.anthropic.com/v1/messages";
const VERSION: &str = "2026-10-21";
const FALLBACKS_BETA: &str = "server-side-fallback-2026-07-01";

/// Room for thinking on top of the reply's own tokens: `max_tokens` counts both.
const THINKING_ROOM: usize = 4000;

/// Models with server-side fallbacks (Haiku has none).
fn has_fallbacks(model: &str) -> bool {
    model.starts_with("claude-opus-") || model.starts_with("claude-sonnet-")
}

pub fn request(config: &CloudConfig, request: &Request) -> (&'static str, Vec<(&'static str, String)>, Value) {
    let system: Vec<&str> =
        request.turns.iter().filter(|(author, _)| *author == Author::System).map(|(_, text)| text.as_str()).collect();
    let messages: Vec<Value> = request
        .turns
        .iter()
        .filter_map(|(author, text)| match author {
            Author::System => None,
            Author::User => Some(json!({ "role": "user", "content": text })),
            Author::Model => Some(json!({ "role": "assistant", "content": text })),
        })
        .collect();
    let mut output_config = json!({ "effort": "low" });
    if let Some(schema) = &request.schema {
        let schema: Value = serde_json::from_str(schema.for_cloud()).expect("the app's schemas are JSON");
        output_config["format"] = json!({ "type": "json_schema", "schema": schema });
    }
    let mut body = json!({
        "model": config.model,
        "max_tokens": request.max_tokens + THINKING_ROOM,
        "stream": true,
        // The system prompt and every message before the last are cached for the next request.
        "cache_control": { "type": "ephemeral" },
        "messages": messages,
        "output_config": output_config,
    });
    if !system.is_empty() {
        body["system"] = json!(system.join("\n\n"));
    }
    let mut headers = vec![("x-api-key", config.key.clone()), ("anthropic-version", VERSION.to_string())];
    if has_fallbacks(&config.model) {
        body["fallbacks"] = json!("default");
        headers.push(("anthropic-beta", FALLBACKS_BETA.to_string()));
    }
    (URL, headers, body)
}

/// Reads the streamed reply: the text of its text blocks, passed on as it comes.
pub fn read(
    mut events: Events<impl BufRead>,
    on_piece: &mut dyn FnMut(&str) -> bool,
    usage: &mut Option<Usage>,
) -> Result<String, ChatError> {
    let provider = Provider::Anthropic;
    let mut reply = String::new();
    let mut stop_reason: Option<String> = None;
    loop {
        let event = match events.next_event() {
            Ok(Some(event)) => event,
            Ok(None) => return Err(cut_short(provider, None)),
            Err(err) => return Err(cut_short(provider, Some(err))),
        };
        let Ok(data) = serde_json::from_str::<Value>(&event.data) else { continue };
        match data["type"].as_str().unwrap_or_default() {
            "message_start" => count(usage, &data["message"]["usage"]),
            "content_block_start" => {
                // A fallback model takes over from one that declined. What the first one
                // wrote was shown, but the reply is what the second one writes.
                if data["content_block"]["type"] == "fallback" {
                    reply.clear();
                }
            }
            "content_block_delta" if data["delta"]["type"] == "text_delta" => {
                let text = data["delta"]["text"].as_str().unwrap_or_default();
                if !pass(text, &mut reply, on_piece) {
                    return Ok(reply);
                }
            }
            "message_delta" => {
                count(usage, &data["usage"]);
                if let Some(reason) = data["delta"]["stop_reason"].as_str() {
                    stop_reason = Some(reason.to_string());
                }
            }
            "message_stop" => break,
            "error" => return Err(stream_error(&data["error"])),
            _ => {}
        }
    }
    match stop_reason.as_deref() {
        Some("refusal") => Err(ChatError::Refused),
        // The structured output never matched the schema; asking again can work.
        Some("schema_enforcement_failed") => Err(ChatError::Failed("the answer didn't fit its form".into())),
        _ => Ok(reply),
    }
}

/// Adds what a `usage` object reports. `message_start` has the input, `message_delta`
/// the output so far; each count is the request's total, so the largest wins.
fn count(usage: &mut Option<Usage>, reported: &Value) {
    if !reported.is_object() {
        return;
    }
    let number = |key: &str| reported[key].as_u64().unwrap_or(0);
    let input = number("input_tokens") + number("cache_creation_input_tokens") + number("cache_read_input_tokens");
    let usage = usage.get_or_insert_default();
    usage.input = usage.input.max(input);
    usage.output = usage.output.max(number("output_tokens"));
}

/// An error sent in the stream, after the reply started.
fn stream_error(error: &Value) -> ChatError {
    let provider = Provider::Anthropic.name();
    match error["type"].as_str().unwrap_or_default() {
        "overloaded_error" | "api_error" => ChatError::Unavailable { provider },
        "rate_limit_error" => ChatError::RateLimited { provider, retry_after: None },
        "authentication_error" => ChatError::BadKey { provider },
        "billing_error" => ChatError::OutOfCredit { provider },
        _ => ChatError::Failed(error["message"].as_str().unwrap_or("the reply broke off").to_string()),
    }
}
