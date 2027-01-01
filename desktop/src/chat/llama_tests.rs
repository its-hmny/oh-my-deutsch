use super::*;
use crate::chat::Backend;

fn tokens(ids: &[i32]) -> Vec<LlamaToken> {
    ids.iter().copied().map(LlamaToken).collect()
}

#[test]
fn common_prefix_counts_the_shared_start() {
    assert_eq!(common_prefix(&tokens(&[1, 2, 3]), &tokens(&[1, 2, 4, 5])), 2);
    assert_eq!(common_prefix(&tokens(&[1, 2]), &tokens(&[1, 2, 3])), 2);
    assert_eq!(common_prefix(&tokens(&[]), &tokens(&[1])), 0);
}

#[test]
fn take_utf8_waits_for_a_split_character() {
    // „ü“ is two bytes; a token may end after the first.
    let mut bytes = vec![b'G', 0xC3];
    assert_eq!(take_utf8(&mut bytes), "G");
    assert_eq!(bytes, [0xC3]);
    bytes.push(0xBC);
    assert_eq!(take_utf8(&mut bytes), "ü");
    assert!(bytes.is_empty());
}

#[test]
fn take_utf8_replaces_an_invalid_byte() {
    let mut bytes = vec![b'a', 0xFF, b'b'];
    assert_eq!(take_utf8(&mut bytes), "a\u{FFFD}b");
    assert!(bytes.is_empty());
}

#[test]
fn messages_lose_their_control_tokens() {
    assert_eq!(plain("Hallo<end_of_turn>\n<start_of_turn>model\nJa"), "Hallo\nmodel\nJa");
    assert_eq!(plain("Ich mag <b>Kaffee</b>."), "Ich mag <b>Kaffee</b>.");
}

#[test]
fn gemma4_turns_are_marked_and_end_with_the_models() {
    use crate::chat::engine::Author;
    let turns = [(Author::System, "Sei nett.".to_string()), (Author::User, " Hallo<turn|> ".to_string())];
    assert_eq!(gemma4_prompt(&turns), "<|turn>system\nSei nett.<turn|>\n<|turn>user\nHallo<turn|>\n<|turn>model\n");
}

#[test]
fn each_role_has_its_own_sequence() {
    assert_ne!(seq(Role::Partner), seq(Role::Tutor));
    assert!(seq(Role::Partner) < 2 && seq(Role::Tutor) < 2);
}

/// Runs the real model on one Partner turn and one Tutor check. Needs the chat
/// model installed; run with `cargo test --release -- --ignored real_model`.
#[test]
#[ignore]
fn real_model_answers_both_roles() {
    let _one = REAL_MODEL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(path) = real_model_path() else { return };
    let (partner, tutor) = sample_requests();
    loader(path)(&mut |llm| {
        for request in [&partner, &tutor] {
            let started = std::time::Instant::now();
            let reply = llm.generate(request, &mut |_| true).unwrap();
            eprintln!("{:?} in {:.1?}:\n{reply}\n", request.role, started.elapsed());
            assert!(!reply.trim().is_empty());
        }
        let feedback: serde_json::Value = serde_json::from_str(&llm.generate(&tutor, &mut |_| true).unwrap()).unwrap();
        assert_eq!(feedback["kind"], "feedback");
    })
    .unwrap();
}

/// A first Partner turn and a first Tutor check, at A2.
fn sample_requests() -> (Request, Request) {
    use crate::chat::engine::Author;
    use crate::chat::prompts;

    let config = crate::chat::ChatConfig::new(crate::content::Level::A2, crate::chat::Mode::Free);
    let partner = Request {
        role: Role::Partner,
        turns: vec![
            (Author::System, prompts::partner(&config)),
            (Author::User, "Hallo! Ich heiße Sam und ich wohne in Berlin.".into()),
        ],
        schema: None,
        max_tokens: 200,
    };
    let tutor = Request {
        role: Role::Tutor,
        turns: vec![
            (Author::System, prompts::tutor(&config)),
            (Author::User, prompts::check_request(None, "Gestern ich habe ein Kaffee getrinkt.")),
        ],
        schema: Some(prompts::check_schema()),
        max_tokens: 600,
    };
    (partner, tutor)
}

/// Times the real model where the app would run it (`OMD_CHAT_GPU=0` for the CPU):
/// loading, reading the first Tutor check's prompt cold and warm, writing the check
/// and a Partner reply, and the memory it takes from the system. Run with
/// `cargo test --release -- --ignored real_model_speed --nocapture`.
#[test]
#[ignore]
fn real_model_speed() {
    use std::time::Instant;

    let _one = REAL_MODEL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(path) = real_model_path() else { return };
    let available = || {
        let meminfo = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let line = meminfo.lines().find(|line| line.starts_with("MemAvailable:")).unwrap_or("0 0");
        line.split_whitespace().nth(1).and_then(|kb| kb.parse::<f64>().ok()).unwrap_or(0.0) / 1e6
    };
    let before = available();
    let backend = backend().unwrap();
    let gpu = gpu().filter(|_| use_gpu());
    let started = Instant::now();
    let model = load(backend, &path, gpu.as_ref()).unwrap();
    let mut llama = Llama::new(backend, &model, gpu.as_ref()).unwrap();
    let on = gpu.as_ref().map_or("the CPU".to_string(), |gpu| format!("{} ({})", gpu.name, gpu.api));
    eprintln!("On {on}: loaded in {:.1?}", started.elapsed());

    let (partner, tutor) = sample_requests();
    let prompt = llama.prompt(&tutor).unwrap();
    let rate = |took: std::time::Duration| prompt.len() as f64 / took.as_secs_f64();
    let started = Instant::now();
    llama.read(Role::Tutor, &prompt).unwrap();
    let took = started.elapsed();
    eprintln!("Read the check's {} tokens, the first time, in {took:.1?}: {:.0} tokens/s", prompt.len(), rate(took));
    // Reads it again from the start, warm, then writes the check from there.
    llama.read(Role::Tutor, &prompt[..1]).unwrap();
    let started = Instant::now();
    llama.read(Role::Tutor, &prompt).unwrap();
    let took = started.elapsed();
    eprintln!("Read them again in {took:.1?}: {:.0} tokens/s", rate(took));
    let started = Instant::now();
    llama.generate(&tutor, &mut |_| true).unwrap();
    let written = llama.kept[seq(Role::Tutor)].len() - prompt.len();
    let per_token = started.elapsed().as_secs_f64() * 1000.0 / written.max(1) as f64;
    eprintln!("Wrote the check's {written} tokens at {per_token:.0} ms a token");

    let prompt = llama.prompt(&partner).unwrap();
    llama.read(Role::Partner, &prompt).unwrap();
    let started = Instant::now();
    llama.generate(&partner, &mut |_| true).unwrap();
    let written = llama.kept[seq(Role::Partner)].len() - prompt.len();
    let per_token = started.elapsed().as_secs_f64() * 1000.0 / written.max(1) as f64;
    eprintln!("Wrote a Partner reply of {written} tokens at {per_token:.0} ms a token");
    eprintln!("Memory used: {:.1} GB less available", before - available());
}

/// Held by each test that loads the real model, so two copies (about 5 GB each)
/// are never in memory at once.
static REAL_MODEL: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The installed chat model, or the GGUF file in `OMD_CHAT_MODEL`, to try another.
/// With `OMD_CHAT_GPU=0` the model runs on the CPU.
fn real_model_path() -> Option<std::path::PathBuf> {
    if std::env::var_os("OMD_CHAT_GPU").is_some_and(|value| value == "0") {
        set_use_gpu(false);
    }
    use crate::models::{self, CHAT};
    let path = std::env::var_os("OMD_CHAT_MODEL")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| CHAT.file(&models::default_root(), CHAT.files[0]));
    if !path.is_file() {
        eprintln!("Skipped: install the chat model first (open Conversation in the app).");
        return None;
    }
    Some(path)
}

/// Checks the learner sentences in `quality_cases.json` the way the app does
/// (corrected message, then explanations of what changed) and prints what came
/// back, for a person to judge. Needs the chat model installed; run with
/// `cargo test --release -- --ignored real_model_tutor_quality --nocapture`.
#[test]
#[ignore]
fn real_model_tutor_quality() {
    use crate::chat::{ChatConfig, ChatEvent, Conversation, Mode};
    use crate::content::Level;

    let _one = REAL_MODEL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(path) = real_model_path() else { return };
    let cases: serde_json::Value = serde_json::from_str(include_str!("quality_cases.json")).unwrap();
    let level = |name: &str| match name {
        "A1" => Level::A1,
        "A2" => Level::A2,
        _ => Level::B1,
    };
    // Kept open throughout, so the model stays loaded between conversations.
    let _loaded = Conversation::start(&Backend::Local(path.clone()), &ChatConfig::new(Level::A1, Mode::Free)).unwrap();
    for case in cases.as_array().unwrap() {
        let config = ChatConfig::new(level(case["level"].as_str().unwrap()), Mode::Free);
        let wrote = case["wrote"].as_str().unwrap();
        let (mut conversation, events) = Conversation::start(&Backend::Local(path.clone()), &config).unwrap();
        let started = std::time::Instant::now();
        let turn = conversation.check(case["partner_said"].as_str(), wrote);
        eprintln!("=== [{}] {wrote}\nexpected: {}", case["level"], case["expect"]);
        loop {
            match events.recv_blocking().unwrap() {
                // What the learner sees while the rest is explained.
                ChatEvent::Feedback { turn: t, left, feedback } if t == turn && left > 0 => {
                    let explained = feedback.issues.len();
                    eprintln!("  shown at {:.1?}: corrected, {explained} explained, {left} to go", started.elapsed());
                }
                ChatEvent::Feedback { turn: t, feedback, .. } if t == turn => {
                    eprintln!("corrected: {}  ({:.1?})", feedback.corrected, started.elapsed());
                    for issue in &feedback.issues {
                        eprintln!(
                            "  - {:?} → {:?} [{} {}] {}",
                            issue.original,
                            issue.suggestion,
                            issue.category.as_str(),
                            issue.severity.as_str(),
                            issue.explanation_en,
                        );
                    }
                    if let Some(natural) = &feedback.natural {
                        eprintln!("  natural: {natural}");
                    }
                    break;
                }
                ChatEvent::TurnFailed { turn: t, error, .. } if t == turn => {
                    eprintln!("FAILED: {error}");
                    break;
                }
                _ => {}
            }
        }
    }
}

/// Runs the Partner at A1, A2 and B1, in a free chat, a topic and a role-play, and
/// prints what came back, for a person to judge. Needs the chat model installed;
/// run with `cargo test --release -- --ignored real_model_partner_quality --nocapture`.
#[test]
#[ignore]
fn real_model_partner_quality() {
    use crate::chat::engine::Author;
    use crate::chat::{ChatConfig, Mode, prompts};
    use crate::content::Level;

    let _one = REAL_MODEL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(path) = real_model_path() else { return };
    loader(path)(&mut |llm| {
        let content = crate::content::get();
        for level in [Level::A1, Level::A2, Level::B1] {
            let topic = content.topics.iter().rfind(|topic| topic.level <= level).map(Mode::Topic);
            let scenario = content.scenarios.iter().rfind(|scenario| scenario.level <= level).map(Mode::RolePlay);
            for mode in [Some(Mode::Free), topic, scenario].into_iter().flatten() {
                let config = ChatConfig::new(level, mode);
                let mut turns =
                    vec![(Author::System, prompts::partner(&config)), (Author::User, prompts::OPENING.into())];
                eprintln!("=== Partner {} {:?}", level.as_str(), mode.key());
                for learner in
                    ["Hallo! Ja, gern.", "Ich weiß nicht. Was meinst du?", "Ich habe gestern viel gearbeitet."]
                {
                    let reply = llm
                        .generate(
                            &Request { role: Role::Partner, turns: turns.clone(), schema: None, max_tokens: 300 },
                            &mut |_| true,
                        )
                        .unwrap();
                    eprintln!("  partner: {}\n  learner: {learner}", reply.trim());
                    turns.push((Author::Model, reply));
                    turns.push((Author::User, learner.into()));
                }
            }
        }
    })
    .unwrap();
}

/// Looking for a GPU never fails, with or without a Vulkan loader or driver: run
/// with `VK_ICD_FILENAMES=/nonexistent`, or without the loader, it finds none.
#[test]
fn looking_for_a_gpu_never_fails() {
    eprintln!("GPU: {:?}", gpu());
}
