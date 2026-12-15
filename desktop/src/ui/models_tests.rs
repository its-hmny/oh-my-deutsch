// Not `super::*`: that would bring in `gpui_kit::test` in place of the std `#[test]`.
use super::{CHAT, Model, Purpose, RECOGNIZER, VOICES};
use std::path::{Path, PathBuf};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("omd-ui-models-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Makes `model` look installed under `root`.
fn install(model: &Model, root: &Path) {
    std::fs::create_dir_all(model.dir(root)).unwrap();
    for name in model.files {
        std::fs::write(model.file(root, name), b"").unwrap();
    }
}

#[test]
fn chat_needs_the_chat_model() {
    let root = scratch("chat");
    assert_eq!(Purpose::Chat.missing(&root), [&CHAT]);
    install(&CHAT, &root);
    assert!(Purpose::Chat.missing(&root).is_empty());
}

#[test]
fn voice_needs_the_recognizer_and_any_voice() {
    let root = scratch("voice");
    assert_eq!(Purpose::Voice.missing(&root), [&RECOGNIZER, &VOICES[0]]);
    install(&VOICES[1], &root);
    assert_eq!(Purpose::Voice.missing(&root), [&RECOGNIZER]);
    install(&RECOGNIZER, &root);
    assert!(Purpose::Voice.missing(&root).is_empty());
}

#[test]
fn each_card_lists_its_models() {
    assert_eq!(Purpose::Chat.rows(), [("Chat model", &CHAT)]);
    assert_eq!(Purpose::Voice.rows().len(), VOICES.len() + 1);
}
