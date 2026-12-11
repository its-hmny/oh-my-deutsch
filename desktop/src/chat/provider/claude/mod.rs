//! Claude Code: `claude -p` in stream-json mode. See `docs/design/chat.md`.

mod protocol;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use self::protocol::{Delta, Message, StreamEvent};
use super::{Choice, Health, Provider, ProviderEvent, ProviderSettings, RoleSpec, TurnEnd};
use crate::chat::{ChatError, process};

pub struct ClaudeCode;

const MODELS: &[Choice] = &[
    Choice { id: "sonnet", label: "Sonnet" },
    Choice { id: "opus", label: "Opus" },
    Choice { id: "haiku", label: "Haiku" },
];

/// Both roles need little reasoning, so low keeps replies quick.
const EFFORTS: &[Choice] = &[
    Choice { id: "low", label: "Low" },
    Choice { id: "medium", label: "Medium" },
    Choice { id: "high", label: "High" },
];

/// Where `claude` may be installed, given `PATH` and the home folder. An app
/// started from Finder or a desktop launcher doesn't get the shell's `PATH`, so
/// the usual install locations are tried after it. On Windows only the native
/// installer's `claude.exe` works: npm's `claude.cmd` runs through `cmd.exe`,
/// which can't pass the multi-line system prompts.
fn candidates(path: Option<OsString>, home: Option<PathBuf>, windows: bool) -> Vec<PathBuf> {
    let name = if windows { "claude.exe" } else { "claude" };
    let mut paths: Vec<PathBuf> =
        path.map(|path| std::env::split_paths(&path).map(|dir| dir.join(name)).collect()).unwrap_or_default();
    if !windows {
        paths.extend(["/opt/homebrew/bin/claude", "/usr/local/bin/claude"].map(PathBuf::from));
    }
    if let Some(home) = home {
        paths.push(home.join(".local").join("bin").join(name));
        if !windows {
            paths.push(home.join(".claude/local/claude"));
        }
    }
    paths
}

/// `2.1.4` from `2.1.4 (Claude Code)`. A wrapper may print its own version on
/// another line, so the Claude Code line wins.
fn parse_version(output: &str) -> Option<String> {
    let version = |line: &str| {
        line.split_whitespace().next().filter(|word| word.starts_with(|c: char| c.is_ascii_digit())).map(String::from)
    };
    output
        .lines()
        .find(|line| line.contains("(Claude Code)"))
        .and_then(version)
        .or_else(|| output.lines().find_map(version))
}

/// Maps the `error` of an `assistant` message.
fn error_from_code(code: &str) -> ChatError {
    match code {
        "authentication_failed" | "oauth_org_not_allowed" | "verification_required" => ChatError::NotLoggedIn,
        "rate_limit" => ChatError::RateLimited { resets_at: None },
        "overloaded" | "server_error" => ChatError::Overloaded,
        other => ChatError::Failed(other.to_string()),
    }
}

impl Provider for ClaudeCode {
    fn id(&self) -> &'static str {
        "claude-code"
    }

    fn name(&self) -> &'static str {
        "Claude Code"
    }

    fn install_hint(&self) -> &'static str {
        "Install it from claude.ai/code."
    }

    fn sign_in_hint(&self) -> &'static str {
        "Run `claude auth login` in a terminal."
    }

    fn models(&self) -> &'static [Choice] {
        MODELS
    }

    fn efforts(&self) -> &'static [Choice] {
        EFFORTS
    }

    fn find(&self) -> Option<PathBuf> {
        candidates(std::env::var_os("PATH"), dirs::home_dir(), cfg!(windows)).into_iter().find(|path| path.is_file())
    }

    fn check(&self, binary: &Path) -> Health {
        let run = |args: &[&str]| process::command(binary).args(args).stdin(Stdio::null()).output();
        let version = match run(&["--version"]) {
            Ok(output) => parse_version(&String::from_utf8_lossy(&output.stdout)),
            Err(err) => return Health::Broken { binary: binary.to_path_buf(), reason: err.to_string() },
        };
        let status = run(&["auth", "status", "--json"])
            .ok()
            .and_then(|output| serde_json::from_slice::<serde_json::Value>(&output.stdout).ok());
        let binary = binary.to_path_buf();
        match status.as_ref().and_then(|status| status.get("loggedIn")?.as_bool()) {
            Some(true) => Health::Ready { binary, version },
            Some(false) => Health::SignedOut { binary, version },
            None => Health::Broken { binary, reason: "`claude auth status` gave no answer".into() },
        }
    }

    fn args(&self, role: &RoleSpec, settings: &ProviderSettings, session: Option<&str>) -> Vec<String> {
        let mut args: Vec<String> = [
            "-p",
            "--verbose",
            "--output-format",
            "stream-json",
            "--input-format",
            "stream-json",
            "--model",
            settings.model,
            "--effort",
            settings.effort,
            "--tools",
            "",
            "--strict-mcp-config",
            "--disable-slash-commands",
            "--safe-mode",
            "--permission-mode",
            "dontAsk",
            "--permission-prompts",
            "none",
        ]
        .map(String::from)
        .to_vec();
        if role.stream {
            args.push("--include-partial-messages".into());
        }
        if let Some(schema) = role.schema {
            args.extend(["--json-schema".into(), schema.into()]);
        }
        args.extend(["--system-prompt".into(), role.system_prompt.clone()]);
        if let Some(session) = session {
            args.extend(["--resume".into(), session.into()]);
        }
        args
    }

    fn user_message(&self, text: &str) -> String {
        protocol::user_message(text)
    }

    fn interrupt(&self, request_id: &str) -> String {
        protocol::interrupt(request_id)
    }

    fn parse(&self, line: &str) -> Option<ProviderEvent> {
        match protocol::parse(line)? {
            Message::System(system) => match system.subtype.as_str() {
                "init" => Some(ProviderEvent::Started { session: system.session_id }),
                "api_retry" => Some(ProviderEvent::Retrying),
                _ => None,
            },
            Message::StreamEvent { event: StreamEvent::ContentBlockDelta { delta: Delta::TextDelta { text } } } => {
                Some(ProviderEvent::TextDelta(text))
            }
            Message::Assistant(assistant) => assistant.error.map(|code| ProviderEvent::Error(error_from_code(&code))),
            Message::RateLimitEvent { rate_limit_info } => (rate_limit_info.status == "rejected")
                .then_some(ProviderEvent::Error(ChatError::RateLimited { resets_at: rate_limit_info.resets_at })),
            Message::Result(result) => Some(ProviderEvent::TurnEnd(TurnEnd {
                success: result.is_success(),
                text: result.result,
                structured: result.structured_output,
                reason: result.subtype,
            })),
            Message::StreamEvent { .. } | Message::Other => None,
        }
    }
}

#[cfg(test)]
mod tests;
