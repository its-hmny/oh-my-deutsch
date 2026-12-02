//! The speech models Voice downloads once: where they live, how to fetch them, and
//! whether they're installed.
//!
//! Each model is a `.tar.bz2` archive from the sherpa-onnx releases. It's
//! downloaded to `<id>.partial` (resumable), checked against its SHA-256,
//! unpacked with macOS's `/usr/bin/tar`, and moved to `<id>/`.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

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
    /// Size of the archive in bytes.
    pub size: u64,
    /// The folder the archive unpacks to.
    archive_dir: &'static str,
    /// Files that must exist after unpacking.
    pub files: &'static [&'static str],
}

/// Speech recognition: NVIDIA Parakeet TDT 0.6B v3, int8 (CC-BY-4.0).
pub const RECOGNIZER: Model = Model {
    id: "parakeet-tdt-0.6b-v3-int8",
    title: "Parakeet TDT v3",
    url: concat!(
        "https://github.com/k2-fsa/sherpa-onnx/releases/download",
        "/asr-models/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2"
    ),
    sha256: "1495e91b59d7fc53ddca91f3431758ec99f8fa253fdb0e1e851be0f72b14b0f9",
    size: 487_211_443,
    archive_dir: "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8",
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
        archive_dir: "vits-piper-de_DE-thorsten-high",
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
        archive_dir: "vits-piper-de_DE-kerstin-low",
        files: &["de_DE-kerstin-low.onnx", "tokens.txt"],
    },
];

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
        std::iter::once(&RECOGNIZER).chain(VOICES).find(|model| model.id == id)
    }
}

/// `~/Library/Application Support/oh-my-deutsch/models`, next to the progress database.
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

/// Downloads, checks and unpacks `model` under `root`. Blocking; run it on a background thread.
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
    fs::remove_file(&partial)?;
    Ok(())
}

/// Deletes an installed model and any partial download.
pub fn remove(model: &Model, root: &Path) -> io::Result<()> {
    let _ = fs::remove_file(model.partial(root));
    match fs::remove_dir_all(model.dir(root)) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
        _ => Ok(()),
    }
}

fn download(model: &Model, partial: &Path, progress: &Progress) -> Result<(), InstallError> {
    let have = fs::metadata(partial).map_or(0, |meta| meta.len());
    if have >= model.size {
        progress.done.store(have, Ordering::Relaxed);
        return Ok(());
    }
    let mut request = ureq::get(model.url);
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
fn unpack(model: &Model, archive: &Path, root: &Path) -> Result<(), InstallError> {
    let scratch = root.join(format!("{}.unpack", model.id));
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch)?;
    let status = Command::new("/usr/bin/tar").arg("-xjf").arg(archive).arg("-C").arg(&scratch).status()?;
    if !status.success() {
        let _ = fs::remove_dir_all(&scratch);
        let _ = fs::remove_file(archive);
        return Err(InstallError::Damaged);
    }
    let target = model.dir(root);
    let _ = fs::remove_dir_all(&target);
    fs::rename(scratch.join(model.archive_dir), &target)?;
    // Piper archives still ship espeak-ng data, but `piper-phonemize` embeds its own.
    let _ = fs::remove_dir_all(target.join("espeak-ng-data"));
    let _ = fs::remove_dir_all(target.join("test_wavs"));
    fs::remove_dir_all(&scratch)?;
    if model.is_installed(root) { Ok(()) } else { Err(InstallError::Damaged) }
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
mod tests {
    use super::*;

    const TINY: Model = Model {
        id: "tiny",
        title: "Tiny",
        url: "https://example.invalid/tiny.tar.bz2",
        sha256: "",
        size: 0,
        archive_dir: "tiny-model",
        files: &["model.onnx", "tokens.txt"],
    };

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("omd-models-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A `.tar.bz2` like the real ones: one top folder with the model files and an espeak folder.
    fn archive(dir: &Path) -> PathBuf {
        let src = dir.join("src");
        fs::create_dir_all(src.join("tiny-model/espeak-ng-data")).unwrap();
        fs::write(src.join("tiny-model/model.onnx"), b"onnx").unwrap();
        fs::write(src.join("tiny-model/tokens.txt"), b"a 0").unwrap();
        let archive = dir.join("tiny.tar.bz2");
        let status = Command::new("/usr/bin/tar")
            .arg("-cjf")
            .arg(&archive)
            .arg("-C")
            .arg(&src)
            .arg("tiny-model")
            .status()
            .unwrap();
        assert!(status.success());
        archive
    }

    #[test]
    fn unpacks_into_the_model_folder() {
        let root = scratch("unpack");
        let archive = archive(&root);
        assert!(!TINY.is_installed(&root));
        unpack(&TINY, &archive, &root).unwrap();
        assert!(TINY.is_installed(&root));
        assert!(!TINY.dir(&root).join("espeak-ng-data").exists());
        assert!(!root.join("tiny.unpack").exists());
        remove(&TINY, &root).unwrap();
        assert!(!TINY.is_installed(&root));
    }

    #[test]
    fn a_broken_archive_is_damaged() {
        let root = scratch("broken");
        let archive = root.join("tiny.tar.bz2");
        fs::write(&archive, b"not an archive").unwrap();
        assert!(matches!(unpack(&TINY, &archive, &root), Err(InstallError::Damaged)));
        assert!(!TINY.is_installed(&root));
    }

    #[test]
    fn sha256_matches_a_known_value() {
        let root = scratch("sha");
        let path = root.join("abc");
        fs::write(&path, b"abc").unwrap();
        assert_eq!(sha256_file(&path).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn append_resumes_and_stops_on_cancel() {
        let root = scratch("append");
        let path = root.join("file.partial");
        fs::write(&path, b"hello ").unwrap();
        let mut file = OpenOptions::new().append(true).open(&path).unwrap();
        let progress = Progress::default();
        append(&b"world"[..], &mut file, 6, &progress).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"hello world");
        assert_eq!(progress.done.load(Ordering::Relaxed), 11);

        progress.cancel();
        assert!(matches!(append(&b"more"[..], &mut file, 11, &progress), Err(InstallError::Cancelled)));
        assert_eq!(fs::read(&path).unwrap(), b"hello world");
    }

    /// Installs every model into the app's models folder, downloading what's missing
    /// (about 670 MB). Run with `cargo test --release -- --ignored install_all_models`.
    #[test]
    #[ignore]
    fn install_all_models() {
        let root = default_root();
        for model in std::iter::once(&RECOGNIZER).chain(VOICES) {
            if !model.is_installed(&root) {
                eprintln!("Installing {} ({})…", model.title, megabytes(model.size));
                install(model, &root, &Progress::default()).unwrap();
            }
            assert!(model.is_installed(&root));
        }
    }

    #[test]
    fn manifest_ids_are_unique() {
        let mut ids: Vec<&str> = std::iter::once(&RECOGNIZER).chain(VOICES).map(|model| model.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), VOICES.len() + 1);
        assert_eq!(Model::find(VOICES[0].id), Some(&VOICES[0]));
    }
}
