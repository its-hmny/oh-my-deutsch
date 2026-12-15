use super::*;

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
fn each_role_has_its_own_sequence() {
    assert_ne!(seq(Role::Partner), seq(Role::Tutor));
    assert!(seq(Role::Partner) < 2 && seq(Role::Tutor) < 2);
}

/// Runs the real model on one Partner turn and one Tutor check. Needs the chat
/// model installed; run with `cargo test --release -- --ignored real_model`.
#[test]
#[ignore]
fn real_model_answers_both_roles() {
    use crate::chat::engine::Author;
    use crate::chat::prompts;
    use crate::models::{self, CHAT};

    let root = models::default_root();
    let path = CHAT.file(&root, CHAT.files[0]);
    if !path.is_file() {
        eprintln!("Skipped: install the chat model first (open Conversation in the app).");
        return;
    }
    let config = crate::chat::ChatConfig::new(crate::content::Level::A2, crate::chat::Mode::Free);
    let partner = Request {
        role: Role::Partner,
        turns: vec![
            (Author::System, prompts::partner(&config)),
            (Author::User, "Hallo! Ich heiße Sam und ich wohne in Berlin.".into()),
        ],
        grammar: None,
        max_tokens: 200,
    };
    let tutor = Request {
        role: Role::Tutor,
        turns: vec![
            (Author::System, prompts::tutor(&config)),
            (Author::User, prompts::check_request(None, "Gestern ich habe ein Kaffee getrinkt.")),
        ],
        grammar: Some(prompts::check_grammar().unwrap()),
        max_tokens: 600,
    };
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
