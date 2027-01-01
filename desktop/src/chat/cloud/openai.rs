//! ChatGPT through OpenAI's Chat Completions API (`POST /v1/chat/completions`),
//! streamed. Chat Completions rather than the newer Responses API because it's
//! the one shape other servers copy, should the app offer them later.
//!
//! - The Tutor's schema goes in `response_format`, strict.
//! - `reasoning_effort` is `low`: a chat reply needs little.
//! - `max_completion_tokens` counts reasoning too, so it gets room for it.
//! - The usage comes in a last chunk of its own (`stream_options.include_usage`).

use std::io::BufRead;

use serde_json::{Value, json};

use super::sse::Events;
use super::{CloudConfig, Provider, cut_short, pass};
use crate::chat::ChatError;
use crate::chat::engine::{Author, Request, Usage};

const URL: &str = "https://api.openai.com/v1/chat/completions";

/// Room for reasoning on top of the reply's own tokens.
const REASONING_ROOM: usize = 4000;

pub fn request(config: &CloudConfig, request: &Request) -> (&'static str, Vec<(&'static str, String)>, Value) {
    let messages: Vec<Value> = request
        .turns
        .iter()
        .map(|(author, text)| {
            let role = match author {
                Author::System => "system",
                Author::User => "user",
                Author::Model => "assistant",
            };
            json!({ "role": role, "content": text })
        })
        .collect();
    let mut body = json!({
        "model": config.model,
        "messages": messages,
        "stream": true,
        "stream_options": { "include_usage": true },
        "max_completion_tokens": request.max_tokens + REASONING_ROOM,
        "reasoning_effort": "low",
    });
    if let Some(schema) = &request.schema {
        let schema: Value = serde_json::from_str(schema.for_cloud()).expect("the app's schemas are JSON");
        body["response_format"] =
            json!({ "type": "json_schema", "json_schema": { "name": "answer", "strict": true, "schema": schema } });
    }
    (URL, vec![("authorization", format!("Bearer {}", config.key))], body)
}

/// Reads the streamed reply: the content of the first choice, passed on as it comes.
pub fn read(
    mut events: Events<impl BufRead>,
    on_piece: &mut dyn FnMut(&str) -> bool,
    usage: &mut Option<Usage>,
) -> Result<String, ChatError> {
    let provider = Provider::OpenAi;
    let mut reply = String::new();
    let mut finish_reason: Option<String> = None;
    loop {
        let event = match events.next_event() {
            Ok(Some(event)) => event,
            // The usage chunk can go missing; the reply is whole once it has a finish reason.
            Ok(None) if finish_reason.is_some() => break,
            Ok(None) => return Err(cut_short(provider, None)),
            Err(err) => return Err(cut_short(provider, Some(err))),
        };
        if event.data.trim() == "[DONE]" {
            break;
        }
        let Ok(data) = serde_json::from_str::<Value>(&event.data) else { continue };
        if data["error"].is_object() {
            return Err(stream_error(&data["error"]));
        }
        if let Some(reported) = data["usage"].as_object() {
            let number = |key: &str| reported.get(key).and_then(Value::as_u64).unwrap_or(0);
            *usage = Some(Usage { input: number("prompt_tokens"), output: number("completion_tokens") });
        }
        let Some(choice) = data["choices"].get(0) else { continue };
        if choice["delta"]["refusal"].as_str().is_some_and(|refusal| !refusal.is_empty()) {
            return Err(ChatError::Refused);
        }
        if let Some(text) = choice["delta"]["content"].as_str()
            && !pass(text, &mut reply, on_piece)
        {
            return Ok(reply);
        }
        if let Some(reason) = choice["finish_reason"].as_str() {
            finish_reason = Some(reason.to_string());
        }
    }
    match finish_reason.as_deref() {
        Some("content_filter") => Err(ChatError::Refused),
        _ => Ok(reply),
    }
}

/// An error sent in the stream, after the reply started.
fn stream_error(error: &Value) -> ChatError {
    let provider = Provider::OpenAi.name();
    match (error["type"].as_str().unwrap_or_default(), error["code"].as_str().unwrap_or_default()) {
        (_, "insufficient_quota") => ChatError::OutOfCredit { provider },
        (_, "rate_limit_exceeded") => ChatError::RateLimited { provider, retry_after: None },
        ("server_error", _) => ChatError::Unavailable { provider },
        _ => ChatError::Failed(error["message"].as_str().unwrap_or("the reply broke off").to_string()),
    }
}
