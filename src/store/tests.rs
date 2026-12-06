use super::*;

#[test]
fn leitner_boxes() {
    let mut store = Store::open_in_memory().unwrap();
    let d = Drill::Articles;
    assert!(store.item_state(d, "Tisch").unwrap().is_none());

    assert_eq!(store.record(d, "Tisch", true, "der").unwrap().leitner_box, 2);
    assert_eq!(store.record(d, "Tisch", true, "der").unwrap().leitner_box, 3);
    assert_eq!(store.record(d, "Tisch", false, "die").unwrap().leitner_box, 1);
    for _ in 0..10 {
        store.record(d, "Tisch", true, "der").unwrap();
    }
    assert_eq!(store.item_state(d, "Tisch").unwrap().unwrap().leitner_box, MAX_BOX);

    let stats = store.stats(d).unwrap();
    assert_eq!((stats.attempts, stats.correct, stats.seen, stats.mastered), (13, 12, 1, 1));
    assert_eq!(store.stats(Drill::PrefixVerbs).unwrap().attempts, 0);
}

fn score(correct: u32, total: u32) -> [GroupScore; 1] {
    [GroupScore { kind: ExerciseKind::Luecke, correct, total }]
}

#[test]
fn lesson_runs() {
    let mut store = Store::open_in_memory().unwrap();
    store.record_lesson_run("01/a", 0, &score(10, 20)).unwrap();
    store.record_lesson_run("01/a", 0, &score(18, 20)).unwrap();
    store.record_lesson_run("01/a", 0, &score(12, 20)).unwrap();
    let progress = store.lesson_progress().unwrap();
    let a = progress["01/a"];
    assert_eq!((a.runs, a.best), (3, (18, 20)));
    assert!(!progress.contains_key("01/b"));
}

#[test]
fn migrates_an_old_database() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(
        "CREATE TABLE attempts (id INTEGER PRIMARY KEY, drill TEXT NOT NULL, item TEXT NOT NULL,
                 correct INTEGER NOT NULL, answer TEXT NOT NULL, at INTEGER NOT NULL);
             INSERT INTO attempts (drill, item, correct, answer, at) VALUES ('articles', 'Tisch', 1, 'der', 0);",
    )
    .unwrap();
    let mut store = Store::init(conn).unwrap();
    let version: u32 = store.conn.query_row("PRAGMA user_version", [], |row| row.get(0)).unwrap();
    assert_eq!(version as usize, MIGRATIONS.len());

    let session = store.start_session("articles", 100).unwrap();
    let parts = Parts { praeteritum: true, partizip2: false, auxiliary: None };
    let attempt = Attempt {
        correct: false,
        answer: "ging | gegehen",
        session: Some(session),
        parts: Some(parts),
        ..Default::default()
    };
    store.record_attempt_at(Drill::IrregularVerbs, "gehen", &attempt, 130).unwrap();
    let ended: i64 = store.conn.query_row("SELECT ended_at FROM sessions", [], |row| row.get(0)).unwrap();
    assert_eq!(ended, 130);

    // Reopening applies nothing twice.
    let conn = std::mem::replace(&mut store.conn, Connection::open_in_memory().unwrap());
    Store::init(conn).unwrap();
}

#[test]
fn drill_setups() {
    let mut store = Store::open_in_memory().unwrap();
    assert_eq!(store.drill_setup(Drill::Articles).unwrap(), None);
    store.set_drill_setup(Drill::Articles, "{\"a\":1}").unwrap();
    store.set_drill_setup(Drill::Articles, "{\"a\":2}").unwrap();
    assert_eq!(store.drill_setup(Drill::Articles).unwrap().as_deref(), Some("{\"a\":2}"));
    assert_eq!(store.drill_setup(Drill::PrefixVerbs).unwrap(), None);
}

#[test]
fn writes_bump_the_revision() {
    let mut store = Store::open_in_memory().unwrap();
    let before = store.revision();
    store.record(Drill::Articles, "Tisch", true, "der").unwrap();
    assert!(store.revision() > before);
}

#[test]
fn conversations() {
    let mut store = Store::open_in_memory().unwrap();
    let id = store.create_conversation("Im Café", "role_play", Some("cafe"), "A1", false).unwrap();
    store.set_chat_sessions(id, Some("p-1"), None).unwrap();
    store.set_chat_sessions(id, None, Some("t-1")).unwrap();

    store.append_chat_turn(id, "partner", "Guten Tag!").unwrap();
    let turn = store.append_chat_turn(id, "learner", "Ich möchte ein Kaffee.").unwrap();
    let issue = |category: &str, severity: &str| ChatIssue {
        original: "ein".into(),
        suggestion: "einen".into(),
        category: category.into(),
        severity: severity.into(),
        explanation_de: "Akkusativ".into(),
        explanation_en: "Accusative".into(),
        lemma: Some("Kaffee".into()),
    };
    store.set_chat_feedback(turn, "{}", &[issue("case", "error"), issue("style", "suggestion")]).unwrap();
    // Feedback for the same turn replaces the old issues.
    store.set_chat_feedback(turn, "{}", &[issue("case", "error")]).unwrap();

    let list = store.conversations(false).unwrap();
    assert_eq!(list.len(), 1);
    let summary = &list[0];
    assert_eq!((summary.turns, summary.issues), (1, 1));
    assert_eq!((summary.partner_session.as_deref(), summary.tutor_session.as_deref()), (Some("p-1"), Some("t-1")));

    let turns = store.chat_turns(id).unwrap();
    assert_eq!(turns.iter().map(|t| t.role.as_str()).collect::<Vec<_>>(), ["partner", "learner"]);
    assert_eq!(turns[1].feedback.as_deref(), Some("{}"));
    assert_eq!(store.top_issue_categories(0, 3).unwrap(), [("case".to_string(), 1)]);

    store.delete_conversation(id).unwrap();
    assert!(store.conversations(false).unwrap().is_empty());
    assert!(store.top_issue_categories(0, 3).unwrap().is_empty());
}

#[test]
fn voice_chats_are_listed_apart() {
    let mut store = Store::open_in_memory().unwrap();
    let text = store.create_conversation("Familie", "topic", Some("familie"), "A1", false).unwrap();
    let voice = store.create_conversation("Im Café", "role_play", Some("cafe"), "A1", true).unwrap();
    let ids = |spoken| store.conversations(spoken).unwrap().iter().map(|c| c.id).collect::<Vec<_>>();
    assert_eq!(ids(false), [text]);
    assert_eq!(ids(true), [voice]);
}

#[test]
fn settings() {
    let mut store = Store::open_in_memory().unwrap();
    assert_eq!(store.setting("voice").unwrap(), None);
    store.set_setting("voice", "a").unwrap();
    store.set_setting("voice", "b").unwrap();
    assert_eq!(store.setting("voice").unwrap().as_deref(), Some("b"));
    store.remove_setting("voice").unwrap();
    assert_eq!(store.setting("voice").unwrap(), None);
}
