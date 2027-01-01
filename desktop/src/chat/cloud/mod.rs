//! Cloud models, for when a chat outgrows the local one: Claude through
//! Anthropic's Messages API, or ChatGPT through OpenAI's Chat Completions, called
//! over HTTP with the learner's own API key ([`keys`]). Each provider is one
//! adapter behind [`Llm`]: the turns as its messages, the Tutor's schema as its
//! structured output, and the reply streamed as server-sent events.
//!
//! What the learner writes is sent to the provider; the app says so wherever a
//! cloud model is chosen.

mod anthropic;
pub mod keys;
mod openai;
mod sse;

use std::fmt;
use std::io::{BufRead, BufReader, Read};
use std::time::Duration;

use serde_json::Value;

use super::ChatError;
use super::engine::{Llm, Loader, Request, Usage};

/// A cloud model's provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Provider {
    Anthropic,
    OpenAi,
}

/// A model the app offers, with what it's good for.
#[derive(Debug, PartialEq)]
pub struct ModelChoice {
    pub id: &'static str,
    pub label: &'static str,
    pub note: &'static str,
}

const ANTHROPIC_MODELS: &[ModelChoice] = &[
    ModelChoice { id: "claude-haiku-5-5", label: "Claude Haiku 5.5", note: "Fast and the cheapest" },
    ModelChoice { id: "claude-sonnet-5-6", label: "Claude Sonnet 5.6", note: "Sharper explanations" },
    ModelChoice { id: "claude-opus-5-6", label: "Claude Opus 5.6", note: "The most capable, and the dearest" },
];

const OPENAI_MODELS: &[ModelChoice] = &[
    ModelChoice { id: "gpt-6-luna", label: "GPT-6 Luna", note: "Fast and the cheapest" },
    ModelChoice { id: "gpt-6.2-sol", label: "GPT-6.2 Sol", note: "Sharper explanations" },
    ModelChoice { id: "gpt-6.3-astra", label: "GPT-6.3 Astra", note: "The most capable, and the dearest" },
];

impl Provider {
    pub const ALL: [Provider; 2] = [Provider::Anthropic, Provider::OpenAi];

    /// As stored in the settings and the keychain.
    pub fn id(self) -> &'static str {
        match self {
            Provider::Anthropic => "anthropic",
            Provider::OpenAi => "openai",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|provider| provider.id() == id)
    }

    /// The company, as errors and the privacy note name it.
    pub fn name(self) -> &'static str {
        match self {
            Provider::Anthropic => "Anthropic",
            Provider::OpenAi => "OpenAI",
        }
    }

    /// The models, as people know them.
    pub fn product(self) -> &'static str {
        match self {
            Provider::Anthropic => "Claude",
            Provider::OpenAi => "ChatGPT",
        }
    }

    /// The models offered, cheapest first; the first is the default.
    pub fn models(self) -> &'static [ModelChoice] {
        match self {
            Provider::Anthropic => ANTHROPIC_MODELS,
            Provider::OpenAi => OPENAI_MODELS,
        }
    }

    pub fn default_model(self) -> &'static str {
        self.models()[0].id
    }

    /// Where to make an API key.
    pub fn keys_url(self) -> &'static str {
        match self {
            Provider::Anthropic => "https://platform.claude.com/settings/keys",
            Provider::OpenAi => "https://platform.openai.com/api-keys",
        }
    }

    /// Where to see what the key has used, and the bill.
    pub fn usage_url(self) -> &'static str {
        match self {
            Provider::Anthropic => "https://platform.claude.com/usage",
            Provider::OpenAi => "https://platform.openai.com/usage",
        }
    }

    /// The privacy policy that covers what's sent.
    pub fn privacy_url(self) -> &'static str {
        match self {
            Provider::Anthropic => "https://www.anthropic.com/legal/privacy",
            Provider::OpenAi => "https://openai.com/policies/privacy-policy",
        }
    }
}

/// A cloud model to chat with, and the key to call it with.
#[derive(Clone, PartialEq, Eq)]
pub struct CloudConfig {
    pub provider: Provider,
    pub model: String,
    pub key: String,
}

// Never print the key.
impl fmt::Debug for CloudConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CloudConfig").field("provider", &self.provider).field("model", &self.model).finish()
    }
}

/// A provider's answer: its status, how long it asks to wait, and the body.
pub(crate) struct Reply {
    pub status: u16,
    /// `retry-after`, in seconds.
    pub retry_after: Option<u64>,
    pub body: Box<dyn BufRead + Send>,
}

/// Why a request got no answer at all.
#[derive(Debug)]
pub(crate) enum Unreached {
    /// No connection: offline, the name didn't resolve, or it timed out.
    Offline,
    Other(String),
}

/// Sends a request: over the network, or to the tests' fake.
pub(crate) trait Transport: Send {
    fn post(&self, url: &str, headers: &[(&'static str, String)], body: String) -> Result<Reply, Unreached>;
}

/// How long to wait to connect, and for the reply to start: a reply streams, so
/// once it starts it can take as long as it takes.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(90);

struct Network(ureq::Agent);

impl Network {
    fn new() -> Self {
        let config = ureq::Agent::config_builder()
            // Error statuses are read like any other, for the provider's own message.
            .http_status_as_error(false)
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_recv_response(Some(RESPONSE_TIMEOUT))
            .user_agent(concat!("oh-my-deutsch/", env!("CARGO_PKG_VERSION")))
            .build();
        Self(ureq::Agent::new_with_config(config))
    }
}

impl Transport for Network {
    fn post(&self, url: &str, headers: &[(&'static str, String)], body: String) -> Result<Reply, Unreached> {
        let mut request = self.0.post(url).header("content-type", "application/json");
        for (name, value) in headers {
            request = request.header(*name, value);
        }
        let response = request.send(body).map_err(|err| match err {
            ureq::Error::Io(_)
            | ureq::Error::Timeout(_)
            | ureq::Error::HostNotFound
            | ureq::Error::ConnectionFailed
            | ureq::Error::Tls(_) => Unreached::Offline,
            other => Unreached::Other(other.to_string()),
        })?;
        let status = response.status().as_u16();
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse::<f64>().ok())
            .map(|seconds| seconds.ceil().max(1.0) as u64);
        let reader: Box<dyn Read + Send> = Box::new(response.into_body().into_reader());
        Ok(Reply { status, retry_after, body: Box::new(BufReader::new(reader)) })
    }
}

/// A cloud model behind [`Llm`].
pub(crate) struct Cloud {
    config: CloudConfig,
    transport: Box<dyn Transport>,
    usage: Option<Usage>,
}

impl Cloud {
    pub(crate) fn new(config: CloudConfig, transport: Box<dyn Transport>) -> Self {
        Self { config, transport, usage: None }
    }
}

impl Llm for Cloud {
    fn generate(&mut self, request: &Request, on_piece: &mut dyn FnMut(&str) -> bool) -> Result<String, ChatError> {
        self.usage = None;
        let provider = self.config.provider;
        let (url, headers, body) = match provider {
            Provider::Anthropic => anthropic::request(&self.config, request),
            Provider::OpenAi => openai::request(&self.config, request),
        };
        let reply = self.transport.post(url, &headers, body.to_string()).map_err(|unreached| match unreached {
            Unreached::Offline => ChatError::Offline { provider: provider.name() },
            Unreached::Other(reason) => ChatError::Failed(reason),
        })?;
        if reply.status != 200 {
            let mut text = String::new();
            let _ = reply.body.take(64 * 1024).read_to_string(&mut text);
            return Err(http_error(provider, reply.status, reply.retry_after, &text));
        }
        let events = sse::Events::new(reply.body);
        match provider {
            Provider::Anthropic => anthropic::read(events, on_piece, &mut self.usage),
            Provider::OpenAi => openai::read(events, on_piece, &mut self.usage),
        }
    }

    fn usage(&self) -> Option<Usage> {
        self.usage
    }
}

/// The [`super::engine::Engine`] lane for a cloud model: nothing to load.
pub fn loader(config: CloudConfig) -> Loader {
    Box::new(move |serve| {
        let mut cloud = Cloud::new(config, Box::new(Network::new()));
        serve(&mut cloud);
        Ok(())
    })
}

/// Checks that `config`'s key works, with the smallest request there is. Blocks.
pub fn check(config: CloudConfig) -> Result<(), ChatError> {
    check_with(config, Box::new(Network::new()))
}

fn check_with(config: CloudConfig, transport: Box<dyn Transport>) -> Result<(), ChatError> {
    use super::engine::Author;
    let request = Request {
        role: super::Role::Partner,
        turns: vec![(Author::User, "Sag nur: Hallo.".into())],
        schema: None,
        max_tokens: 16,
    };
    Cloud::new(config, transport).generate(&request, &mut |_| true).map(drop)
}

/// The error a status other than 200 means. `body` is the provider's error, as JSON.
fn http_error(provider: Provider, status: u16, retry_after: Option<u64>, body: &str) -> ChatError {
    let name = provider.name();
    let error: Value = serde_json::from_str(body).unwrap_or_default();
    let error = &error["error"];
    // Anthropic: `{"error":{"type":…,"message":…,"details":{"error_code":…}}}`;
    // OpenAI: `{"error":{"type":…,"code":…,"message":…}}`.
    let kind = error["type"].as_str().unwrap_or_default();
    let code = error["code"].as_str().or(error["details"]["error_code"].as_str()).unwrap_or_default();
    let message = error["message"].as_str().map(str::to_string);
    let out_of_credit =
        matches!(code, "insufficient_quota" | "enforced_spend_limit_reached" | "billing_hard_limit_reached")
            || kind == "billing_error";
    match status {
        _ if out_of_credit => ChatError::OutOfCredit { provider: name },
        401 => ChatError::BadKey { provider: name },
        402 => ChatError::OutOfCredit { provider: name },
        429 => ChatError::RateLimited { provider: name, retry_after },
        500..=599 => ChatError::Unavailable { provider: name },
        _ => ChatError::Failed(message.unwrap_or_else(|| format!("{name} answered {status}"))),
    }
}

/// Where a text block's pieces go: the caller, while it wants more, and the reply.
fn pass(text: &str, reply: &mut String, on_piece: &mut dyn FnMut(&str) -> bool) -> bool {
    reply.push_str(text);
    on_piece(text)
}

/// A stream that ended or broke before the provider said it was done.
fn cut_short(provider: Provider, err: Option<std::io::Error>) -> ChatError {
    match err {
        Some(_) => ChatError::Offline { provider: provider.name() },
        None => ChatError::Failed(format!("{}'s reply ended early", provider.name())),
    }
}

#[cfg(test)]
mod tests;
