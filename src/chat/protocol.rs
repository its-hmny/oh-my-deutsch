//! The subset of Claude Code's stream-json protocol the chat uses.
//!
//! Modelled on `sdk.d.ts` in `@anthropic-ai/claude-agent-sdk` 0.3.x. Unknown
//! message types and fields are ignored, so newer CLIs keep working.

use serde::Deserialize;
use serde_json::{Value, json};

/// One line of the CLI's stdout.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    System(System),
    StreamEvent {
        event: StreamEvent,
    },
    Assistant(Assistant),
    Result(TurnResult),
    RateLimitEvent {
        rate_limit_info: RateLimitInfo,
    },
    #[serde(other)]
    Other,
}

/// `system` messages: `init` (once per turn, carries the session id), `api_retry`, `status`, …
#[derive(Debug, Deserialize)]
pub struct System {
    pub subtype: String,
    pub session_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StreamEvent {
    ContentBlockDelta {
        delta: Delta,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Delta {
    TextDelta {
        text: String,
    },
    #[serde(other)]
    Other,
}

/// A completed assistant content block. Only its error matters here.
#[derive(Debug, Deserialize)]
pub struct Assistant {
    /// e.g. `authentication_failed`, `rate_limit`, `overloaded`, `billing_error`.
    pub error: Option<String>,
}

/// The end of a turn.
#[derive(Debug, Deserialize)]
pub struct TurnResult {
    /// `success`, or an error such as `error_during_execution` (also what an
    /// interrupt or a failed `--resume` ends with) or `error_max_structured_output_retries`.
    pub subtype: String,
    #[serde(default)]
    pub is_error: bool,
    /// The reply text, or the structured output serialised as JSON.
    pub result: Option<String>,
    /// Present with `--json-schema`.
    pub structured_output: Option<Value>,
}

impl TurnResult {
    pub fn is_success(&self) -> bool {
        self.subtype == "success" && !self.is_error
    }
}

#[derive(Debug, Deserialize)]
pub struct RateLimitInfo {
    /// `allowed`, `allowed_warning` or `rejected`.
    pub status: String,
    /// Unix seconds.
    #[serde(rename = "resetsAt")]
    pub resets_at: Option<i64>,
}

/// Parses one stdout line. Lines that aren't JSON give `None`.
pub fn parse(line: &str) -> Option<Message> {
    serde_json::from_str(line).ok()
}

/// A stdin line that sends `text` as the next user message.
pub fn user_message(text: &str) -> String {
    json!({ "type": "user", "message": { "role": "user", "content": text } }).to_string()
}

/// A stdin line that interrupts the turn in progress.
pub fn interrupt(request_id: &str) -> String {
    json!({ "type": "control_request", "request_id": request_id, "request": { "subtype": "interrupt" } }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_messages_we_use() {
        let init = r#"{"type":"system","subtype":"init","session_id":"abc","cwd":"/tmp","tools":[]}"#;
        assert!(matches!(parse(init), Some(Message::System(System { session_id: Some(id), .. })) if id == "abc"));

        let delta = r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hal"}}}"#;
        assert!(matches!(
            parse(delta),
            Some(Message::StreamEvent { event: StreamEvent::ContentBlockDelta { delta: Delta::TextDelta { text } } })
                if text == "Hal"
        ));

        let result = r#"{"type":"result","subtype":"success","is_error":false,"result":"{\"n\":1}","structured_output":{"n":1}}"#;
        let Some(Message::Result(result)) = parse(result) else { panic!("not a result") };
        assert!(result.is_success());
        assert_eq!(result.structured_output, Some(json!({ "n": 1 })));

        let limit = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1700000000}}"#;
        assert!(matches!(
            parse(limit),
            Some(Message::RateLimitEvent { rate_limit_info: RateLimitInfo { resets_at: Some(1700000000), .. } })
        ));

        assert!(matches!(parse(r#"{"type":"control_response","response":{}}"#), Some(Message::Other)));
        assert!(parse("not json").is_none());
    }
}
