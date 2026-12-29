use super::*;

const TINY: Model = Model {
    id: "tiny",
    title: "Tiny",
    url: "https://example.invalid/tiny.tar.bz2",
    sha256: "",
    size: 0,
    format: Format::TarBz2 { dir: "tiny-model" },
    files: &["model.onnx", "tokens.txt"],
};

const TINY_FILE: Model = Model {
    id: "tiny-file",
    title: "Tiny file",
    url: "https://example.invalid/tiny.gguf",
    sha256: "",
    size: 0,
    format: Format::File,
    files: &["model.gguf"],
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
    let encoder = bzip2::write::BzEncoder::new(File::create(&archive).unwrap(), bzip2::Compression::default());
    let mut builder = tar::Builder::new(encoder);
    builder.append_dir_all("tiny-model", src.join("tiny-model")).unwrap();
    builder.into_inner().unwrap().finish().unwrap();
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
fn a_single_file_moves_into_the_model_folder() {
    let root = scratch("place");
    let partial = TINY_FILE.partial(&root);
    fs::write(&partial, b"gguf").unwrap();
    unpack(&TINY_FILE, &partial, &root).unwrap();
    assert!(TINY_FILE.is_installed(&root));
    assert_eq!(fs::read(TINY_FILE.file(&root, "model.gguf")).unwrap(), b"gguf");
    assert!(!partial.exists());
    remove(&TINY_FILE, &root).unwrap();
    assert!(!TINY_FILE.is_installed(&root));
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
fn a_dropped_download_resumes_while_it_gets_further() {
    let root = scratch("resume");
    let partial = root.join("file.partial");
    let progress = Progress::default();
    // Each try adds a byte and then drops, until the file has five.
    let mut tries = 0;
    let result = resume_while_progressing(&partial, &progress, Duration::ZERO, || {
        tries += 1;
        let mut have = fs::read(&partial).unwrap_or_default();
        have.push(b'x');
        fs::write(&partial, &have).unwrap();
        if have.len() < 5 { Err(InstallError::Network("dropped".into())) } else { Ok(()) }
    });
    assert!(result.is_ok());
    assert_eq!(tries, 5);
}

#[test]
fn a_stalled_download_gives_up() {
    let root = scratch("stalled");
    let partial = root.join("file.partial");
    let mut tries = 0;
    let result = resume_while_progressing(&partial, &Progress::default(), Duration::ZERO, || {
        tries += 1;
        Err(InstallError::Network("offline".into()))
    });
    assert!(matches!(result, Err(InstallError::Network(reason)) if reason == "offline"));
    assert_eq!(tries, STALLED_TRIES);

    // Other failures aren't tried again.
    tries = 0;
    let result = resume_while_progressing(&partial, &Progress::default(), Duration::ZERO, || {
        tries += 1;
        Err(InstallError::Cancelled)
    });
    assert!(matches!(result, Err(InstallError::Cancelled)));
    assert_eq!(tries, 1);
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
/// (about 3.2 GB). Run with `cargo test --release -- --ignored install_all_models`.
#[test]
#[ignore]
fn install_all_models() {
    let root = default_root();
    for model in [&RECOGNIZER, &CHAT].into_iter().chain(VOICES) {
        if !model.is_installed(&root) {
            eprintln!("Installing {} ({})…", model.title, megabytes(model.size));
            install(model, &root, &Progress::default()).unwrap();
        }
        assert!(model.is_installed(&root));
    }
}

#[test]
fn manifest_ids_are_unique() {
    let mut ids: Vec<&str> = [&RECOGNIZER, &CHAT].into_iter().chain(VOICES).map(|model| model.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), VOICES.len() + 2);
    assert_eq!(Model::find(VOICES[0].id), Some(&VOICES[0]));
    assert_eq!(Model::find(CHAT.id), Some(&CHAT));
    assert_eq!(CHAT.files.len(), 1, "a single-file model has one file");
}
