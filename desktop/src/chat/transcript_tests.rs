use super::*;
use crate::chat::{Category, Issue, Severity};

fn feedback() -> Feedback {
    Feedback {
        corrected: "Ich möchte einen Kaffee.".into(),
        natural: None,
        issues: vec![Issue {
            original: "ein".into(),
            suggestion: "einen".into(),
            category: Category::Case,
            severity: Severity::Error,
            explanation_de: "Akkusativ.".into(),
            explanation_en: "Accusative.".into(),
            lemma: Some("Kaffee".into()),
        }],
    }
}

/// A saved chat with no engine, and the store it's saved in.
fn saved_chat() -> (Transcript, Store) {
    let mut store = Store::open_in_memory().unwrap();
    let mut transcript = Transcript::new("Freies Gespräch", Level::A1, Mode::Free);
    transcript.id = Some(store.create_conversation("Freies Gespräch", "free", None, "A1", false).unwrap());
    (transcript, store)
}

#[test]
fn messages_are_saved_in_order_and_filled_in_by_events() {
    let (mut transcript, mut store) = saved_chat();
    let id = transcript.id.unwrap();
    transcript.push_partner(&mut store, Some(1));
    transcript.reply_delta(1, "Hal");
    assert_eq!(transcript.messages[0].text, "Hal");
    assert_eq!(transcript.reply_done(&mut store, 1, " Hallo! ", false), Some((Change::Changed(0), true)));
    assert!(matches!(transcript.messages[0].kind, Kind::Partner { reply: Reply::Done, interrupted: false }));

    assert_eq!(transcript.push_learner(&mut store, "Ich möchte ein Kaffee.".into(), 2), Change::Added(2));
    // Shown while the rest is explained, but not saved yet.
    let corrected = Feedback { issues: Vec::new(), ..feedback() };
    assert_eq!(transcript.feedback(&mut store, 2, corrected, 1), Some(1));
    assert!(matches!(transcript.messages[1].kind, Kind::Learner(FeedbackState::Explaining { left: 1, .. })));
    assert_eq!(transcript.messages[1].turn, Some(2));
    assert_eq!(store.chat_turns(id).unwrap()[1].feedback, None);

    assert_eq!(transcript.feedback(&mut store, 2, feedback(), 0), Some(1));
    let Kind::Learner(FeedbackState::Ready(located)) = &transcript.messages[1].kind else { panic!("no feedback") };
    assert_eq!(located.spans, vec![vec![12..15]]);
    assert_eq!(transcript.messages[1].turn, None);

    let turns = store.chat_turns(id).unwrap();
    let texts: Vec<_> = turns.iter().map(|turn| (turn.role.as_str(), turn.text.as_str())).collect();
    assert_eq!(texts, [("partner", "Hallo!"), ("learner", "Ich möchte ein Kaffee."), ("partner", "")]);
    assert_eq!(turns[1].feedback.as_deref().and_then(Feedback::from_json), Some(feedback()));
    assert_eq!(store.top_issue_categories(0, 3).unwrap(), [("case".to_string(), 1)]);
}

#[test]
fn an_empty_reply_is_removed_and_a_talked_over_one_kept() {
    let (mut transcript, mut store) = saved_chat();
    transcript.push_partner(&mut store, Some(1));
    transcript.push_partner(&mut store, Some(2));
    // Only the newest reply is marked interrupted.
    assert_eq!(transcript.reply_done(&mut store, 1, "Hallo!", true), Some((Change::Changed(0), false)));
    assert!(matches!(transcript.messages[0].kind, Kind::Partner { interrupted: false, .. }));
    assert_eq!(transcript.reply_done(&mut store, 2, "Na?", true), Some((Change::Changed(1), true)));
    assert!(matches!(transcript.messages[1].kind, Kind::Partner { interrupted: true, .. }));

    transcript.push_partner(&mut store, Some(3));
    assert_eq!(transcript.reply_done(&mut store, 3, "  ", false), Some((Change::Removed(2), true)));
    assert_eq!(transcript.messages.len(), 2);
    // A turn with no message, e.g. one already finished.
    assert_eq!(transcript.reply_done(&mut store, 3, "Hallo!", false), None);
}

#[test]
fn failures_mark_the_message_and_the_chat() {
    let (mut transcript, mut store) = saved_chat();
    transcript.push_learner(&mut store, "Hallo".into(), 1);
    let load_failed = ChatError::LoadFailed("out of memory".into());
    assert_eq!(transcript.turn_failed(1, Role::Tutor, load_failed.clone()), Some(0));
    assert!(matches!(transcript.messages[0].kind, Kind::Learner(FeedbackState::Failed(ChatError::LoadFailed(_)))));
    assert_eq!(transcript.banner, Some(load_failed));

    assert_eq!(transcript.turn_failed(1, Role::Partner, ChatError::Stopped), Some(1));
    assert!(matches!(transcript.messages[1].kind, Kind::Partner { reply: Reply::Failed(_), .. }));
    // A help question has no message.
    assert_eq!(transcript.turn_failed(2, Role::Tutor, ChatError::Failed("bad JSON".into())), None);

    assert!(transcript.set_status(Status::Loading));
    assert!(!transcript.set_status(Status::Loading));
    assert!(transcript.set_status(Status::Ok));
    transcript.push_partner(&mut store, Some(3));
    transcript.reply_done(&mut store, 3, "Hallo!", false);
    assert_eq!(transcript.banner, None);
}

#[test]
fn context_comes_from_the_messages_before() {
    let (mut transcript, mut store) = saved_chat();
    transcript.push_partner(&mut store, Some(1));
    transcript.reply_done(&mut store, 1, "Wie geht's?", false);
    transcript.push_learner(&mut store, "Gut, danke.".into(), 2);
    assert_eq!(transcript.partner_said(3).as_deref(), Some("Wie geht's?"));
    assert_eq!(transcript.partner_said(0), None);
    assert_eq!(transcript.prompt_before(2).as_deref(), Some("Gut, danke."));
    assert_eq!(transcript.prompt_before(0), None);
    assert!(transcript.is_latest_partner(2));
    assert!(!transcript.is_latest_partner(0));
    // No engine, nothing sent.
    assert_eq!(transcript.send(&mut store, "Und dir?".into()), None);
    assert_eq!(transcript.retry_reply(transcript.messages[2].key), None);
}

#[test]
fn a_saved_chat_is_restored_with_its_history_and_help() {
    let mut store = Store::open_in_memory().unwrap();
    let id = store.create_conversation("Im Café", "role_play", Some("cafe"), "A2", true).unwrap();
    store.append_chat_turn(id, "partner", "Guten Tag!").unwrap();
    let learner = store.append_chat_turn(id, "learner", "Ich möchte ein Kaffee.").unwrap();
    store.set_chat_feedback(learner, &feedback().to_json(), &[]).unwrap();
    store.append_chat_turn(id, "learner", "Danke.").unwrap();
    // A reply that never arrived.
    store.append_chat_turn(id, "partner", "").unwrap();
    store.append_chat_turn(id, "help_question", "bill").unwrap();
    let help = Help { german: "die Rechnung".into(), note_en: Some("feminine".into()) };
    store.append_chat_turn(id, "help_answer", &help_to_stored(&help)).unwrap();

    let summary = store.conversations(true).unwrap().remove(0);
    let (transcript, config, helps) = Transcript::restore(&store, &summary, true);
    assert_eq!((transcript.id, transcript.title.as_str(), transcript.level), (Some(id), "Im Café", Level::A2));
    assert!(transcript.goal.is_some());
    assert_eq!(transcript.messages.len(), 3);
    assert!(matches!(transcript.messages[1].kind, Kind::Learner(FeedbackState::Ready(_))));
    assert!(matches!(transcript.messages[2].kind, Kind::Learner(FeedbackState::Failed(_))));
    assert_eq!(config.history.len(), 3);
    assert!(config.spoken);
    assert_eq!(helps, [("bill".to_string(), help)]);
}

#[test]
fn stores_the_mode_and_help() {
    assert_eq!(stored_mode(Mode::Free, false), "free");
    assert_eq!(stored_mode(Mode::Free, true), "of_the_day");
    let help = Help { german: "die Rechnung".into(), note_en: Some("feminine".into()) };
    assert_eq!(help_from_stored(&help_to_stored(&help)), help);
    // Answers saved with a German note too, before notes became English-only.
    let older = help_from_stored(r#"{"german":"die Rechnung","note_de":"feminin","note_en":"feminine"}"#);
    assert_eq!(older, help);
    // Answers saved as plain text.
    assert_eq!(help_from_stored("die Rechnung").german, "die Rechnung");
}
