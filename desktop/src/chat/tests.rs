use super::*;
use engine::{Llm, Loader};
use std::time::Duration;

/// A stand-in for the model. The Partner says "Hallo!" in three pieces, with
/// `gate` one piece per message on it; the Tutor corrects "Halo" or translates.
/// Every request is recorded.
#[derive(Clone, Default)]
struct Fake {
    requests: Arc<Mutex<Vec<Request>>>,
    gate: Option<Arc<Mutex<std::sync::mpsc::Receiver<()>>>>,
    /// The explanations quote the change a little differently, as a cloud model may.
    loose: bool,
    /// Reported as each request's usage, as a cloud model does.
    usage: Option<Usage>,
}

impl Llm for Fake {
    fn usage(&self) -> Option<Usage> {
        self.usage
    }

    fn generate(&mut self, request: &Request, on_piece: &mut dyn FnMut(&str) -> bool) -> Result<String, ChatError> {
        self.requests.lock().unwrap().push(request.clone());
        let user = &request.turns.last().unwrap().1;
        let reply = match request.role {
            Role::Partner => {
                let mut reply = String::new();
                for piece in ["Hal", "lo", "!"] {
                    if let Some(gate) = &self.gate {
                        gate.lock().unwrap().recv().map_err(|err| err.to_string())?;
                    }
                    reply.push_str(piece);
                    if !on_piece(piece) {
                        break;
                    }
                }
                return Ok(reply);
            }
            Role::Tutor if user.contains("\"check\"") => {
                serde_json::json!({ "kind": "feedback", "corrected": "Hallo!", "natural": "Hallo!" })
            }
            Role::Tutor if user.contains("\"explain\"") => serde_json::json!({
                "kind": "explanations",
                "issues": [{ "original": if self.loose { "„Halo“" } else { "Halo" }, "suggestion": "Hallo",
                             "category": "spelling", "severity": "error", "explanation_en": "With two l.", "lemma": "" }]
            }),
            Role::Tutor => {
                serde_json::json!({ "kind": "help", "german": "Guten Appetit!", "note_en": "" })
            }
        };
        on_piece(&reply.to_string());
        Ok(reply.to_string())
    }
}

impl Fake {
    fn loader(&self) -> Loader {
        let mut fake = self.clone();
        Box::new(move |serve| {
            serve(&mut fake);
            Ok(())
        })
    }

    fn requests(&self, role: Role) -> Vec<Request> {
        self.requests.lock().unwrap().iter().filter(|request| request.role == role).cloned().collect()
    }
}

fn start(fake: &Fake, config: &ChatConfig) -> (Conversation, Receiver<ChatEvent>) {
    Conversation::start_with(Engine::start(vec![fake.loader()]), config)
}

/// As a cloud model runs: a lane per role, and nothing read ahead.
fn start_cloud(fake: &Fake, config: &ChatConfig) -> (Conversation, Receiver<ChatEvent>) {
    let (mut conversation, events) =
        Conversation::start_with(Engine::start(vec![fake.loader(), fake.loader()]), config);
    conversation.warmed = true;
    (conversation, events)
}

fn next(receiver: &Receiver<ChatEvent>) -> ChatEvent {
    for _ in 0..500 {
        match receiver.try_recv() {
            Ok(ChatEvent::Status(_)) => continue,
            Ok(event) => return event,
            Err(_) => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    panic!("no event");
}

/// The events up to the end of `turn`'s reply and its feedback or help.
fn until_done(receiver: &Receiver<ChatEvent>, turn: TurnId, ends: usize) -> Vec<ChatEvent> {
    let mut events = Vec::new();
    let mut ended = 0;
    while ended < ends {
        let event = next(receiver);
        if matches!(&event,
            ChatEvent::ReplyDone { turn: t, .. } | ChatEvent::Feedback { turn: t, left: 0, .. } | ChatEvent::Help { turn: t, .. }
            | ChatEvent::TurnFailed { turn: t, .. } if *t == turn)
        {
            ended += 1;
        }
        events.push(event);
    }
    events
}

#[test]
fn a_turn_streams_the_reply_and_returns_tidy_feedback() {
    let fake = Fake::default();
    let (mut conversation, events) = start(&fake, &ChatConfig::new(Level::A1, Mode::Free));
    let turn = conversation.send(None, "Halo!");
    let events = until_done(&events, turn, 2);

    let deltas: String = events
        .iter()
        .filter_map(|event| match event {
            ChatEvent::ReplyDelta { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(deltas, "Hallo!");
    assert!(events.iter().any(|e| matches!(e, ChatEvent::ReplyDone { text, .. } if text == "Hallo!")));
    let feedbacks: Vec<(&Feedback, usize)> = events
        .iter()
        .filter_map(|event| match event {
            ChatEvent::Feedback { feedback, left, .. } => Some((feedback, *left)),
            _ => None,
        })
        .collect();
    // The corrected message first, while its one change is explained; then all of it.
    let [(partial, 1), (feedback, 0)] = feedbacks[..] else { panic!("{feedbacks:?}") };
    assert_eq!((partial.corrected.as_str(), partial.issues.len()), ("Hallo!", 0));
    assert_eq!(feedback.corrected, "Hallo!");
    assert_eq!(feedback.issues[0].lemma, None);
    // `natural` only repeated `corrected`.
    assert_eq!(feedback.natural, None);

    let [check, explain] = &fake.requests(Role::Tutor)[..] else { panic!("a check and an explanation") };
    assert_eq!(check.schema, Some(prompts::check_schema()));
    assert_eq!(check.turns.len(), 2);
    // The explanation follows on from the check, with the change the diff found.
    assert_eq!(explain.turns[..2], check.turns[..]);
    assert_eq!(explain.turns[2].0, Author::Model);
    assert!(explain.turns[3].1.contains(r#"{"original":"Halo","suggestion":"Hallo"}"#), "{:?}", explain.turns[3]);
    assert!(explain.schema.as_ref().is_some_and(|schema| schema.exact.contains("Halo")));
}

#[test]
fn the_partner_reads_the_conversation_so_far() {
    let fake = Fake::default();
    let (mut conversation, events) = start(&fake, &ChatConfig::new(Level::A1, Mode::Free));
    let opening = conversation.open();
    until_done(&events, opening, 1);
    let turn = conversation.send(None, "Halo!");
    until_done(&events, turn, 2);

    let requests = fake.requests(Role::Partner);
    let authors = |request: &Request| request.turns.iter().map(|(author, _)| *author).collect::<Vec<_>>();
    assert_eq!(authors(&requests[0]), [Author::System, Author::User]);
    assert_eq!(requests[0].turns[1].1, prompts::OPENING);
    assert_eq!(authors(&requests[1]), [Author::System, Author::User, Author::Model, Author::User]);
    assert_eq!(requests[1].turns[2].1, "Hallo!");
    // The second request starts like the first, so the model only reads the new part.
    assert_eq!(requests[1].turns[..2], requests[0].turns[..]);
}

#[test]
fn a_reopened_chat_carries_its_history() {
    let fake = Fake::default();
    let config = ChatConfig {
        history: vec![(Speaker::Partner, "Guten Tag!".into()), (Speaker::Learner, "Tag!".into())],
        ..ChatConfig::new(Level::A1, Mode::Free)
    };
    let (mut conversation, events) = start(&fake, &config);
    let turn = conversation.reply("Tag!");
    until_done(&events, turn, 1);
    let texts: Vec<String> = fake.requests(Role::Partner)[0].turns[1..].iter().map(|(_, t)| t.clone()).collect();
    assert_eq!(texts, [prompts::OPENING, "Guten Tag!", "Tag!"]);
}

#[test]
fn an_interrupted_reply_ends_with_its_partial_text() {
    let (go, gate) = std::sync::mpsc::channel();
    let fake = Fake { gate: Some(Arc::new(Mutex::new(gate))), ..Fake::default() };
    let (mut conversation, events) = start(&fake, &ChatConfig::new(Level::A1, Mode::Free));
    let turn = conversation.open();
    go.send(()).unwrap();
    assert!(matches!(next(&events), ChatEvent::ReplyDelta { text, .. } if text == "Hal"));
    assert!(conversation.is_replying());
    conversation.interrupt();
    // The piece in progress still comes; then the reply stops.
    go.send(()).unwrap();
    let events = until_done(&events, turn, 1);
    assert!(matches!(events.last(), Some(ChatEvent::ReplyDone { text, .. }) if text == "Hallo"));
    assert!(!conversation.is_replying());
}

#[test]
fn a_help_question_gets_an_answer() {
    let fake = Fake::default();
    let (mut conversation, events) = start(&fake, &ChatConfig::new(Level::A1, Mode::Free));
    let turn = conversation.ask_help("enjoy your meal");
    let events = until_done(&events, turn, 1);
    assert!(matches!(&events[0], ChatEvent::Help { help, .. } if help.german == "Guten Appetit!"));
    assert!(fake.requests(Role::Tutor)[0].turns[1].1.contains("enjoy your meal"));
}

#[test]
fn loading_is_reported_until_the_first_answer() {
    let fake = Fake::default();
    let (mut conversation, events) = start(&fake, &ChatConfig::new(Level::A1, Mode::Free));
    let turn = conversation.open();
    let mut statuses = Vec::new();
    for _ in 0..500 {
        match events.try_recv() {
            Ok(ChatEvent::Status(status)) => statuses.push(status),
            Ok(ChatEvent::ReplyDone { turn: t, .. }) if t == turn => break,
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    // The fake loads at once, so the engine may already be loaded when the chat starts.
    assert!(statuses.is_empty() || statuses == [Status::Loading, Status::Ok], "{statuses:?}");
}

#[test]
fn a_model_that_wont_load_fails_the_turns() {
    let engine = Engine::start(vec![Box::new(|_| Err("out of memory".into()))]);
    let (mut conversation, events) = Conversation::start_with(engine, &ChatConfig::new(Level::A1, Mode::Free));
    let turn = conversation.send(None, "Halo!");
    let events = until_done(&events, turn, 2);
    let failed = |role| {
        events.iter().any(|event| {
            matches!(event, ChatEvent::TurnFailed { role: r, error: ChatError::LoadFailed(reason), .. }
                if *r == role && reason == "out of memory")
        })
    };
    assert!(failed(Role::Partner) && failed(Role::Tutor));
    assert!(!conversation.is_replying());
}

#[test]
fn a_missing_model_is_reported() {
    let missing = Backend::Local("/nonexistent/model.gguf".into());
    let result = Conversation::start(&missing, &ChatConfig::new(Level::A1, Mode::Free));
    assert!(matches!(result, Err(ChatError::ModelMissing)));
}

#[test]
fn a_cloud_model_without_a_key_is_reported() {
    let provider = cloud::Provider::Anthropic;
    let backend = Backend::Cloud(CloudConfig { provider, model: provider.default_model().into(), key: " ".into() });
    let result = Conversation::start(&backend, &ChatConfig::new(Level::A1, Mode::Free));
    assert!(matches!(result, Err(ChatError::NoKey { provider: "Anthropic" })));
}

#[test]
fn on_a_cloud_model_the_check_runs_beside_the_reply() {
    // The Partner is held up; the check comes anyway.
    let (go, gate) = std::sync::mpsc::channel();
    let fake = Fake { gate: Some(Arc::new(Mutex::new(gate))), ..Fake::default() };
    let (mut conversation, events) = start_cloud(&fake, &ChatConfig::new(Level::A1, Mode::Free));
    let turn = conversation.send(None, "Halo!");
    let feedback = (0..500).find_map(|_| match next(&events) {
        ChatEvent::Feedback { feedback, left: 0, .. } => Some(feedback),
        _ => None,
    });
    assert_eq!(feedback.unwrap().issues.len(), 1);
    for _ in 0..3 {
        go.send(()).unwrap();
    }
    until_done(&events, turn, 1);
    // Nothing was read ahead.
    assert!(fake.requests(Role::Tutor).iter().all(|request| request.max_tokens > 0));
}

#[test]
fn explanations_get_the_changes_own_words() {
    let fake = Fake { loose: true, ..Fake::default() };
    let (mut conversation, events) = start_cloud(&fake, &ChatConfig::new(Level::A1, Mode::Free));
    let turn = conversation.check(None, "Halo!");
    let events = until_done(&events, turn, 1);
    let Some(ChatEvent::Feedback { feedback, left: 0, .. }) = events.last() else { panic!("{events:?}") };
    assert_eq!(feedback.issues[0].original, "Halo");
}

#[test]
fn a_cloud_models_usage_is_reported_per_request() {
    let fake = Fake { usage: Some(Usage { input: 100, output: 10 }), ..Fake::default() };
    let (mut conversation, events) = start_cloud(&fake, &ChatConfig::new(Level::A1, Mode::Free));
    let turn = conversation.send(None, "Halo!");
    let mut usages = Vec::new();
    let mut ended = 0;
    while ended < 2 {
        match next(&events) {
            ChatEvent::Usage(usage) => usages.push(usage),
            ChatEvent::ReplyDone { turn: t, .. } | ChatEvent::Feedback { turn: t, left: 0, .. } if t == turn => {
                ended += 1
            }
            _ => {}
        }
    }
    // The reply, the check and the explanation; the last may come just after.
    while usages.len() < 3 {
        if let ChatEvent::Usage(usage) = next(&events) {
            usages.push(usage);
        }
    }
    assert_eq!(usages, [Usage { input: 100, output: 10 }; 3]);
}
