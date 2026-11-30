//! Running the `claude` binary: finding it, spawning it in stream-json mode, and
//! reading its output on a background thread.

use std::io::{self, BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};

use super::protocol::{self, Message};

/// Where `claude` may be installed. An app started from Finder doesn't get the
/// shell's `PATH`, so the usual install locations are tried after it.
fn candidates() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).map(|dir| dir.join("claude")).collect())
        .unwrap_or_default();
    paths.extend(["/opt/homebrew/bin/claude", "/usr/local/bin/claude"].map(PathBuf::from));
    if let Some(home) = dirs::home_dir() {
        paths.push(home.join(".local/bin/claude"));
        paths.push(home.join(".claude/local/claude"));
    }
    paths
}

/// The `claude` binary, if it's installed.
pub fn find_binary() -> Option<PathBuf> {
    candidates().into_iter().find(|path| path.is_file())
}

/// Whether Claude Code is signed in, from `claude auth status --json`.
/// `None` if the check itself failed. Blocks for a moment, so call it off the UI thread.
pub fn logged_in(binary: &Path) -> Option<bool> {
    let output = Command::new(binary).args(["auth", "status", "--json"]).stdin(Stdio::null()).output().ok()?;
    let status: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    status.get("loggedIn")?.as_bool()
}

/// The empty working directory the chat's sessions run in, so no CLAUDE.md is
/// picked up and the sessions stay apart from coding sessions.
pub fn workdir() -> io::Result<PathBuf> {
    let dir = dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("oh-my-deutsch").join("chat");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// What the reader thread reports.
pub enum Output {
    Message(Message),
    /// stdout closed: the process exited.
    Exited,
}

/// A running `claude -p` process. Dropping it kills the process.
pub struct ClaudeProcess {
    child: Child,
    stdin: ChildStdin,
}

impl ClaudeProcess {
    /// Spawns `binary` with `args` in `cwd`. `on_output` runs on a background
    /// thread for every parsed stdout line, then once with [`Output::Exited`].
    pub fn spawn(
        binary: &Path,
        args: &[String],
        cwd: &Path,
        mut on_output: impl FnMut(Output) + Send + 'static,
    ) -> io::Result<Self> {
        let mut child = Command::new(binary)
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdin = child.stdin.take().expect("stdin is piped");
        let stdout = child.stdout.take().expect("stdout is piped");

        std::thread::Builder::new().name("claude-reader".into()).spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if let Some(message) = protocol::parse(&line) {
                    on_output(Output::Message(message));
                }
            }
            on_output(Output::Exited);
        })?;

        Ok(Self { child, stdin })
    }

    /// Writes one JSON line to the process's stdin.
    pub fn write_line(&mut self, line: &str) -> io::Result<()> {
        self.stdin.write_all(line.as_bytes())?;
        self.stdin.write_all(b"\n")?;
        self.stdin.flush()
    }

    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for ClaudeProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
