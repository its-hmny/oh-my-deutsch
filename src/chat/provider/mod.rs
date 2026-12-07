//! The coding-agent CLIs the chat can run on. A [`Provider`] knows how to find
//! its CLI, check that it works, start one role's process and read its output;
//! the [`Conversation`](super::Conversation) engine does the rest the same way
//! for every provider.
//!
//! Claude Code is the only one so far. Adding another means one module that
//! implements [`Provider`] and one line in [`all`].

mod claude;

use std::fmt;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::ChatError;

/// One option of a provider's setting, e.g. the model `sonnet` shown as "Sonnet".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub id: &'static str,
    pub label: &'static str,
}

/// What one role's process is for.
pub struct RoleSpec {
    pub system_prompt: String,
    /// The JSON schema every reply must follow; `None` for free text.
    pub schema: Option<&'static str>,
    /// Report the reply piece by piece as [`ProviderEvent::TextDelta`]s.
    pub stream: bool,
}

/// A provider's output line, in terms the engine understands.
#[derive(Debug, PartialEq)]
pub enum ProviderEvent {
    /// The process loaded its session: `session` is its id, to store for resuming.
    Started {
        session: Option<String>,
    },
    /// An API call is being retried.
    Retrying,
    /// The next piece of a streamed reply.
    TextDelta(String),
    /// A problem with the current turn; the turn still ends with [`ProviderEvent::TurnEnd`].
    Error(ChatError),
    TurnEnd(TurnEnd),
}

/// The end of a turn.
#[derive(Debug, PartialEq)]
pub struct TurnEnd {
    pub success: bool,
    /// The reply text, if any.
    pub text: Option<String>,
    /// The reply as JSON, for a role with a [`RoleSpec::schema`].
    pub structured: Option<Value>,
    /// Why it failed, in the provider's own words.
    pub reason: String,
}

/// How a provider is set up, saved per provider. Settings › Providers edits it.
#[derive(Clone, Debug, PartialEq)]
pub struct ProviderSettings {
    pub enabled: bool,
    /// The CLI chosen by hand; `None` finds it.
    pub binary: Option<PathBuf>,
    /// One of [`Provider::models`].
    pub model: &'static str,
    /// One of [`Provider::efforts`].
    pub effort: &'static str,
}

impl ProviderSettings {
    pub fn new(provider: &dyn Provider) -> Self {
        Self { enabled: true, binary: None, model: provider.models()[0].id, effort: provider.efforts()[0].id }
    }

    /// Reads `{"enabled":true,"binary":"…","model":"…","effort":"…"}`; anything unknown keeps its default.
    pub fn from_json(provider: &dyn Provider, json: &str) -> Self {
        let mut settings = Self::new(provider);
        let Ok(value) = serde_json::from_str::<Value>(json) else { return settings };
        settings.enabled = value["enabled"].as_bool().unwrap_or(true);
        settings.binary = value["binary"].as_str().map(PathBuf::from);
        let pick =
            |choices: &[Choice], id: Option<&str>| choices.iter().find(|choice| Some(choice.id) == id).map(|c| c.id);
        settings.model = pick(provider.models(), value["model"].as_str()).unwrap_or(settings.model);
        settings.effort = pick(provider.efforts(), value["effort"].as_str()).unwrap_or(settings.effort);
        settings
    }

    pub fn to_json(&self) -> String {
        serde_json::json!({
            "enabled": self.enabled,
            "binary": self.binary.as_ref().map(|path| path.to_string_lossy()),
            "model": self.model,
            "effort": self.effort,
        })
        .to_string()
    }
}

/// Whether a provider's CLI can run a chat.
#[derive(Clone, Debug, PartialEq)]
pub enum Health {
    Ready {
        binary: PathBuf,
        version: Option<String>,
    },
    NotInstalled,
    SignedOut {
        binary: PathBuf,
        version: Option<String>,
    },
    /// The CLI is there but the check failed, e.g. it didn't start.
    Broken {
        binary: PathBuf,
        reason: String,
    },
}

/// A coding-agent CLI the chat can run on.
pub trait Provider: Send + Sync {
    /// Stable id, the key its settings are saved under. Never rename.
    fn id(&self) -> &'static str;
    /// e.g. "Claude Code".
    fn name(&self) -> &'static str;
    /// How to install it, a sentence.
    fn install_hint(&self) -> &'static str;
    /// How to sign in, a sentence.
    fn sign_in_hint(&self) -> &'static str;
    /// The models to choose from, the default first.
    fn models(&self) -> &'static [Choice];
    /// The effort levels to choose from, the default first.
    fn efforts(&self) -> &'static [Choice];

    /// Where the CLI is installed, if it is.
    fn find(&self) -> Option<PathBuf>;
    /// Checks the CLI at `binary`: its version and whether it's signed in.
    /// Blocks for a moment, so call it off the UI thread.
    fn check(&self, binary: &Path) -> Health;

    /// The arguments that start a process for `role`, resuming `session` if given.
    fn args(&self, role: &RoleSpec, settings: &ProviderSettings, session: Option<&str>) -> Vec<String>;
    /// A stdin line that sends `text` as the next user message.
    fn user_message(&self, text: &str) -> String;
    /// A stdin line that stops the turn in progress.
    fn interrupt(&self, request_id: &str) -> String;
    /// One stdout line; `None` for lines that don't matter.
    fn parse(&self, line: &str) -> Option<ProviderEvent>;
}

impl fmt::Debug for dyn Provider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

/// Every provider, in the order Settings lists them.
pub fn all() -> &'static [&'static dyn Provider] {
    &[&claude::ClaudeCode]
}

/// A provider and its settings: what a conversation runs on.
#[derive(Clone, Debug)]
pub struct Backend {
    pub provider: &'static dyn Provider,
    pub settings: ProviderSettings,
}

impl Backend {
    /// The CLI to run: the one chosen in the settings, or the one found.
    pub fn binary(&self) -> Option<PathBuf> {
        match &self.settings.binary {
            Some(binary) => binary.is_file().then(|| binary.clone()),
            None => self.provider.find(),
        }
    }

    /// Finds and checks the CLI. Blocks; call it off the UI thread.
    pub fn health(&self) -> Health {
        match self.binary() {
            Some(binary) => self.provider.check(&binary),
            None => Health::NotInstalled,
        }
    }
}

#[cfg(test)]
mod tests;
