//! Running a provider's CLI: spawning it and reading its output on a background thread.

use std::io::{self, BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};

use super::provider::{Provider, ProviderEvent};

/// The empty working directory the chat's sessions run in, so no CLAUDE.md is
/// picked up and the sessions stay apart from coding sessions.
pub fn workdir() -> io::Result<PathBuf> {
    let dir = dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("oh-my-deutsch").join("chat");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// A command that runs `binary` without a window of its own. A Windows app
/// without a console otherwise opens one for every console program it starts.
pub fn command(binary: &Path) -> Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut command = Command::new(binary);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// What the reader thread reports.
pub enum Output {
    Event(ProviderEvent),
    /// stdout closed: the process exited.
    Exited,
}

/// A running CLI process. Dropping it kills the process.
pub struct Process {
    child: Child,
    stdin: ChildStdin,
}

impl Process {
    /// Spawns `binary` with `args` in `cwd`. `on_output` runs on a background thread
    /// for every stdout line `provider` parses, then once with [`Output::Exited`].
    pub fn spawn(
        provider: &'static dyn Provider,
        binary: &Path,
        args: &[String],
        cwd: &Path,
        mut on_output: impl FnMut(Output) + Send + 'static,
    ) -> io::Result<Self> {
        let mut child = command(binary)
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdin = child.stdin.take().expect("stdin is piped");
        let stdout = child.stdout.take().expect("stdout is piped");

        std::thread::Builder::new().name("cli-reader".into()).spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if let Some(event) = provider.parse(&line) {
                    on_output(Output::Event(event));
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

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
