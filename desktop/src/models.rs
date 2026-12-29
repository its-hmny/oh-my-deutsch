//! The models the app downloads once: the speech models Voice uses and the chat
//! model Conversation and Voice run on. Where they live, how to fetch them, and
//! whether they're installed.
//!
//! Each model is downloaded to `<id>.partial` (resumable) and checked against its
//! SHA-256. A speech model is a `.tar.bz2` archive from the sherpa-onnx releases,
//! unpacked and moved to `<id>/`; the chat model is a single GGUF file, moved to
//! `<id>/` as it is.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use bzip2::read::BzDecoder;
use sha2::{Digest, Sha256};

/// One downloadable model.
#[derive(Debug, PartialEq, Eq)]
pub struct Model {
    /// Folder name under the models directory. Never rename: it's where an installed copy lives.
    pub id: &'static str,
    /// Shown in the setup card, e.g. "Thorsten (male)".
    pub title: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    /// Size of the download in bytes.
    pub size: u64,
    pub format: Format,
    /// Files that must exist after unpacking. A [`Format::File`] model has one, the download itself.
    pub files: &'static [&'static str],
}

/// What a model's download is.
#[derive(Debug, PartialEq, Eq)]
pub enum Format {
    /// A `.tar.bz2` archive that unpacks to this folder.
    TarBz2 { dir: &'static str },
    /// The model file itself.
    File,
}

/// Speech recognition: NVIDIA Parakeet TDT 0.6B v3, int8 (CC-BY-4.0).
pub const RECOGNIZER: Model = Model {
    id: "parakeet-tdt-0.6b-v3-int8",
    title: "Parakeet TDT v3",
    url: concat!(
        "https://github.com/k2-fsa/sherpa-onnx/releases/download",
        "/asr-models/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2"
    ),
    // sherpa-onnx replaced this archive on 2026-12-25 with a re-export that keeps the encoder's
    // weights in a separate `encoder.int8.weights`. Copies of the earlier archive still work.
    sha256: "45894326b0394a80b928be7f80dad937e94275acd0ebbd8de356c95f4d539f9d",
    size: 488_140_948,
    format: Format::TarBz2 { dir: "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8" },
    files: &["encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt"],
};

/// German Piper voices (both CC0). The first is the default.
pub const VOICES: &[Model] = &[
    Model {
        id: "piper-de_DE-thorsten-high",
        title: "Thorsten (male)",
        url: concat!(
            "https://github.com/k2-fsa/sherpa-onnx/releases/download",
            "/tts-models/vits-piper-de_DE-thorsten-high.tar.bz2"
        ),
        sha256: "dd4ed1b0d42c30a1a4862fc2b243e8044d52b8889c9ff3d1e99e92028888bc4a",
        size: 115_591_546,
        format: Format::TarBz2 { dir: "vits-piper-de_DE-thorsten-high" },
        files: &["de_DE-thorsten-high.onnx", "tokens.txt"],
    },
    Model {
        id: "piper-de_DE-kerstin-low",
        title: "Kerstin (female)",
        url: concat!(
            "https://github.com/k2-fsa/sherpa-onnx/releases/download",
            "/tts-models/vits-piper-de_DE-kerstin-low.tar.bz2"
        ),
        sha256: "4bfe121d5f690a3b87acecd7ae1e70b48f4589ce6ae9f45a1809e6eb19fad97b",
        size: 67_107_768,
        format: Format::TarBz2 { dir: "vits-piper-de_DE-kerstin-low" },
        files: &["de_DE-kerstin-low.onnx", "tokens.txt"],
    },
];

/// The chat model: Google's Gemma 4 E4B instruction-tuned, quantized to Q4_0
/// (Apache 2.0, [`CHAT_LICENCE`]). The ggml-org copy needs no sign-in.
///
/// Pinned to a commit of the repository, so the file can't change under the checksum.
pub const CHAT: Model = Model {
    id: "gemma-4-e4b-it-q4_0",
    title: "Gemma 4 E4B",
    url: "https://huggingface.co/ggml-org/gemma-4-E4B-it-GGUF/resolve/8903cb408c7df39cde2ed15fac397e6d7be92951/gemma-4-E4B-it-Q4_0.gguf",
    sha256: "a555b900214b477d8880e7832e0b8925e139b0159640036b09fe472b6f2097f2",
    size: 4_590_807_392,
    format: Format::File,
    files: &["model.gguf"],
};

/// The chat model's licence, linked wherever the model is offered.
pub const CHAT_LICENCE: &str = "https://www.apache.org/licenses/LICENSE-2.0";

impl Model {
    /// Where an installed copy lives.
    pub fn dir(&self, root: &Path) -> PathBuf {
        root.join(self.id)
    }

    /// One of [`Self::files`] in the installed copy.
    pub fn file(&self, root: &Path, name: &str) -> PathBuf {
        self.dir(root).join(name)
    }

    pub fn is_installed(&self, root: &Path) -> bool {
        self.files.iter().all(|name| self.file(root, name).is_file())
    }

    fn partial(&self, root: &Path) -> PathBuf {
        root.join(format!("{}.partial", self.id))
    }

    /// Size on disk of the installed copy, or 0.
    pub fn installed_size(&self, root: &Path) -> u64 {
        dir_size(&self.dir(root))
    }

    pub fn find(id: &str) -> Option<&'static Model> {
        [&RECOGNIZER, &CHAT].into_iter().chain(VOICES).find(|model| model.id == id)
    }
}

/// `models` in the app's data folder ([`crate::store::data_dir`]), next to the progress database.
pub fn default_root() -> PathBuf {
    dirs::data_dir().unwrap_or_else(std::env::temp_dir).join("oh-my-deutsch").join("models")
}

/// Shared between a download and the UI showing it.
#[derive(Default)]
pub struct Progress {
    /// Bytes of the archive on disk so far.
    pub done: AtomicU64,
    pub cancel: AtomicBool,
}

impl Progress {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

#[derive(Debug)]
pub enum InstallError {
    Cancelled,
    Network(String),
    /// The checksum didn't match; the file was deleted.
    Damaged,
    Disk(io::Error),
}

impl fmt::Display for InstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InstallError::Cancelled => write!(f, "Cancelled."),
            InstallError::Network(reason) => write!(f, "Download failed ({reason})."),
            InstallError::Damaged => write!(f, "The download was damaged."),
            InstallError::Disk(err) => write!(f, "Couldn't save it ({err})."),
        }
    }
}

impl From<io::Error> for InstallError {
    fn from(err: io::Error) -> Self {
        InstallError::Disk(err)
    }
}

/// Downloads, checks and installs `model` under `root`. Blocking; run it on a background thread.
/// A cancelled or failed download keeps its partial file, so the next call resumes it.
pub fn install(model: &Model, root: &Path, progress: &Progress) -> Result<(), InstallError> {
    fs::create_dir_all(root)?;
    let partial = model.partial(root);
    download(model, &partial, progress)?;
    if sha256_file(&partial)? != model.sha256 {
        let _ = fs::remove_file(&partial);
        return Err(InstallError::Damaged);
    }
    unpack(model, &partial, root)?;
    // A single-file model was moved into place, so there's nothing left to remove.
    match fs::remove_file(&partial) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err.into()),
        _ => Ok(()),
    }
}

/// Deletes an installed model and any partial download.
pub fn remove(model: &Model, root: &Path) -> io::Result<()> {
    let _ = fs::remove_file(model.partial(root));
    match fs::remove_dir_all(model.dir(root)) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
        _ => Ok(()),
    }
}

/// Tries in a row that may end on a dropped connection without getting further, before
/// the download gives up.
const STALLED_TRIES: u32 = 3;

/// How long a connection may stay silent before the try ends.
const STALL_TIMEOUT: Duration = Duration::from_secs(30);

/// Downloads to `partial`, resuming after a dropped connection as long as each try
/// gets further: big files get cut off now and then (Hugging Face's servers drop
/// the chat model's download every few hundred MB).
fn download(model: &Model, partial: &Path, progress: &Progress) -> Result<(), InstallError> {
    resume_while_progressing(partial, progress, Duration::from_secs(1), || download_once(model, partial, progress))
}

/// Runs `attempt` until it succeeds, fails other than on the network, or fails
/// [`STALLED_TRIES`] times in a row without `partial` growing, waiting `pause`
/// longer before each try that follows a stalled one.
fn resume_while_progressing(
    partial: &Path,
    progress: &Progress,
    pause: Duration,
    mut attempt: impl FnMut() -> Result<(), InstallError>,
) -> Result<(), InstallError> {
    let size = || fs::metadata(partial).map_or(0, |meta| meta.len());
    let mut stalled = 0;
    loop {
        let before = size();
        let reason = match attempt() {
            Err(InstallError::Network(reason)) => reason,
            other => return other,
        };
        stalled = if size() > before { 0 } else { stalled + 1 };
        if stalled >= STALLED_TRIES || progress.cancel.load(Ordering::Relaxed) {
            return Err(InstallError::Network(reason));
        }
        std::thread::sleep(pause * stalled);
    }
}

fn download_once(model: &Model, partial: &Path, progress: &Progress) -> Result<(), InstallError> {
    let have = fs::metadata(partial).map_or(0, |meta| meta.len());
    if have >= model.size {
        progress.done.store(have, Ordering::Relaxed);
        return Ok(());
    }
    let mut request = ureq::get(model.url)
        .config()
        // A connection can also go quiet without closing; end it so the next try resumes.
        .timeout_connect(Some(STALL_TIMEOUT))
        .timeout_per_read(Some(STALL_TIMEOUT))
        .build();
    if have > 0 {
        request = request.header("Range", format!("bytes={have}-"));
    }
    let response = request.call().map_err(|err| InstallError::Network(err.to_string()))?;
    // 206 continues the partial file; a plain 200 means the server sent it all again.
    let resumed = response.status().as_u16() == 206;
    let mut file = OpenOptions::new().create(true).append(resumed).write(true).truncate(!resumed).open(partial)?;
    let start = if resumed { have } else { 0 };
    append(response.into_body().into_reader(), &mut file, start, progress)
}

/// Copies `reader` to the end of `file`, which already holds `start` bytes.
fn append(mut reader: impl Read, file: &mut File, start: u64, progress: &Progress) -> Result<(), InstallError> {
    let mut buffer = vec![0; 256 * 1024];
    let mut done = start;
    progress.done.store(done, Ordering::Relaxed);
    loop {
        if progress.cancel.load(Ordering::Relaxed) {
            file.flush()?;
            return Err(InstallError::Cancelled);
        }
        let read = reader.read(&mut buffer).map_err(|err| InstallError::Network(err.to_string()))?;
        if read == 0 {
            file.flush()?;
            return Ok(());
        }
        file.write_all(&buffer[..read])?;
        done += read as u64;
        progress.done.store(done, Ordering::Relaxed);
    }
}

fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Unpacks into a scratch folder first, so a half-unpacked model never looks installed.
/// A [`Format::File`] model is moved into its folder instead.
fn unpack(model: &Model, archive: &Path, root: &Path) -> Result<(), InstallError> {
    let dir = match model.format {
        Format::TarBz2 { dir } => dir,
        Format::File => return place(model, archive, root),
    };
    let scratch = root.join(format!("{}.unpack", model.id));
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch)?;
    if tar::Archive::new(BzDecoder::new(File::open(archive)?)).unpack(&scratch).is_err() {
        let _ = fs::remove_dir_all(&scratch);
        let _ = fs::remove_file(archive);
        return Err(InstallError::Damaged);
    }
    let target = model.dir(root);
    let _ = fs::remove_dir_all(&target);
    fs::rename(scratch.join(dir), &target)?;
    // Piper archives still ship espeak-ng data, but `piper-phonemize` embeds its own.
    let _ = fs::remove_dir_all(target.join("espeak-ng-data"));
    let _ = fs::remove_dir_all(target.join("test_wavs"));
    fs::remove_dir_all(&scratch)?;
    if model.is_installed(root) { Ok(()) } else { Err(InstallError::Damaged) }
}

/// Moves a downloaded model file into its folder, under its one name in [`Model::files`].
fn place(model: &Model, file: &Path, root: &Path) -> Result<(), InstallError> {
    let [name] = model.files else { return Err(InstallError::Damaged) };
    let target = model.dir(root);
    let _ = fs::remove_dir_all(&target);
    fs::create_dir_all(&target)?;
    fs::rename(file, target.join(name))?;
    Ok(())
}

fn dir_size(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else { return 0 };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(meta) if meta.is_dir() => dir_size(&entry.path()),
            Ok(meta) => meta.len(),
            Err(_) => 0,
        })
        .sum()
}

/// Bytes as "487 MB".
pub fn megabytes(bytes: u64) -> String {
    format!("{} MB", (bytes + 500_000) / 1_000_000)
}

#[cfg(test)]
#[path = "models_tests.rs"]
mod tests;
