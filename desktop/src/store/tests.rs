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

    store.add_chat_tokens(id, Tokens { input: 2000, output: 40 }).unwrap();
    store.add_chat_tokens(id, Tokens { input: 2100, output: 60 }).unwrap();

    let list = store.conversations(false).unwrap();
    assert_eq!(list.len(), 1);
    let summary = &list[0];
    assert_eq!((summary.turns, summary.issues), (1, 1));
    assert_eq!(summary.tokens, Tokens { input: 4100, output: 100 });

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

#[test]
fn migrations_are_numbered_without_gaps() {
    for file in MIGRATIONS_DIR.entries() {
        let name = file.path().to_string_lossy();
        assert!(name.ends_with(".sql") || name == "README.md", "migrations/{name}: only .sql files belong there");
    }
    let mut names: Vec<&str> = migration_files().map(|(name, _)| name).collect();
    names.sort();
    assert_eq!(names.first(), Some(&"0000_base.sql"));
    for (n, name) in names.iter().enumerate() {
        let (number, rest) = name.split_once('_').unwrap_or_else(|| panic!("migrations/{name}: not NNNN_name.sql"));
        assert_eq!(number, format!("{n:04}"), "migrations/{name}: files must be numbered 0000, 0001, … with no gaps");
        assert!(rest.len() > ".sql".len(), "migrations/{name}: needs a name after the number");
    }
    assert_eq!(MIGRATIONS.len(), names.len() - 1);
}

/// The schema as SQLite records it (every table and index), with whitespace collapsed.
fn schema(conn: &Connection) -> Vec<String> {
    let mut stmt = conn.prepare("SELECT sql FROM sqlite_master WHERE sql IS NOT NULL ORDER BY name").unwrap();
    let rows = stmt.query_map([], |row| row.get::<_, String>(0)).unwrap();
    rows.map(|sql| sql.unwrap().split_whitespace().collect::<Vec<_>>().join(" ")).collect()
}

/// Databases made before `migrations/` existed, at every schema version, open as they did, and
/// end up like a new database: the old schema plus the migrations added since.
#[test]
fn opens_databases_made_before_the_shared_migrations() {
    assert!(MIGRATIONS.len() >= legacy::MIGRATIONS.len());
    let reference = schema(&Store::init(legacy::database(legacy::MIGRATIONS.len())).unwrap().conn);
    assert_eq!(schema(&Store::open_in_memory().unwrap().conn), reference, "a new database has the same schema");

    for version in 0..=legacy::MIGRATIONS.len() {
        let conn = legacy::database(version);
        conn.execute_batch(
            "INSERT INTO attempts (drill, item, correct, answer, at) VALUES ('articles', 'Tisch', 1, 'der', 0);
             INSERT INTO srs (drill, item, box, due_at) VALUES ('articles', 'Tisch', 2, 86400);
             INSERT INTO lesson_runs (lesson, correct, total, at) VALUES ('01/a', 3, 4, 0);",
        )
        .unwrap();
        let store = Store::init(conn).unwrap();
        let user_version: u32 = store.conn.query_row("PRAGMA user_version", [], |row| row.get(0)).unwrap();
        assert_eq!(user_version as usize, MIGRATIONS.len(), "from version {version}");
        assert_eq!(schema(&store.conn), reference, "from version {version}");

        let state = store.item_state(Drill::Articles, "Tisch").unwrap().unwrap();
        assert_eq!((state.leitner_box, state.due_at), (2, 86400));
        assert_eq!(store.stats(Drill::Articles).unwrap().attempts, 1);
        assert_eq!(store.lesson_progress().unwrap()["01/a"].best, (3, 4));
    }
}

/// The schema code from before `migrations/`, frozen: the original tables `init` created, and
/// the `MIGRATIONS` strings. Databases and backups made by earlier builds look like this.
pub(super) mod legacy {
    use rusqlite::Connection;

    pub const INIT: &str = "CREATE TABLE IF NOT EXISTS attempts (
             id      INTEGER PRIMARY KEY,
             drill   TEXT    NOT NULL,
             item    TEXT    NOT NULL,
             correct INTEGER NOT NULL,
             answer  TEXT    NOT NULL,
             at      INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS attempts_by_item ON attempts (drill, item);
         CREATE TABLE IF NOT EXISTS srs (
             drill   TEXT    NOT NULL,
             item    TEXT    NOT NULL,
             box     INTEGER NOT NULL,
             due_at  INTEGER NOT NULL,
             PRIMARY KEY (drill, item)
         );
         CREATE TABLE IF NOT EXISTS lesson_runs (
             id      INTEGER PRIMARY KEY,
             lesson  TEXT    NOT NULL,
             correct INTEGER NOT NULL,
             total   INTEGER NOT NULL,
             at      INTEGER NOT NULL
         );";

    pub const MIGRATIONS: &[&str] = &[
        // 1: sessions, first tries, hints, irregular verbs' parts, lesson group scores.
        "CREATE TABLE sessions (
             id          INTEGER PRIMARY KEY,
             source      TEXT    NOT NULL,
             started_at  INTEGER NOT NULL,
             ended_at    INTEGER NOT NULL
         );
         ALTER TABLE attempts ADD COLUMN session_id INTEGER REFERENCES sessions (id);
         ALTER TABLE attempts ADD COLUMN first_try INTEGER;
         ALTER TABLE attempts ADD COLUMN hinted INTEGER;
         ALTER TABLE attempts ADD COLUMN parts TEXT;
         ALTER TABLE lesson_runs ADD COLUMN session_id INTEGER REFERENCES sessions (id);
         CREATE TABLE lesson_run_groups (
             run_id    INTEGER NOT NULL REFERENCES lesson_runs (id),
             group_ix  INTEGER NOT NULL,
             kind      TEXT    NOT NULL,
             correct   INTEGER NOT NULL,
             total     INTEGER NOT NULL,
             PRIMARY KEY (run_id, group_ix)
         );
         CREATE INDEX attempts_by_time ON attempts (at);",
        // 2: chat history. IF NOT EXISTS because pre-merge builds of the chat branch created these in `init`.
        "CREATE TABLE IF NOT EXISTS conversations (
             id              INTEGER PRIMARY KEY,
             title           TEXT    NOT NULL,
             mode            TEXT    NOT NULL,
             topic           TEXT,
             level           TEXT    NOT NULL,
             partner_session TEXT,
             tutor_session   TEXT,
             created_at      INTEGER NOT NULL,
             updated_at      INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS chat_turns (
             id              INTEGER PRIMARY KEY,
             conversation_id INTEGER NOT NULL,
             seq             INTEGER NOT NULL,
             role            TEXT    NOT NULL,
             text            TEXT    NOT NULL,
             feedback        TEXT,
             at              INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS chat_turns_by_conversation ON chat_turns (conversation_id, seq);
         CREATE TABLE IF NOT EXISTS chat_issues (
             id             INTEGER PRIMARY KEY,
             turn_id        INTEGER NOT NULL,
             original       TEXT    NOT NULL,
             suggestion     TEXT    NOT NULL,
             category       TEXT    NOT NULL,
             severity       TEXT    NOT NULL,
             explanation_de TEXT    NOT NULL,
             explanation_en TEXT    NOT NULL,
             lemma          TEXT,
             at             INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS chat_issues_by_turn ON chat_issues (turn_id);",
        // 3: each drill's last setup (filters and session length), as JSON.
        "CREATE TABLE drill_setups (
             drill  TEXT NOT NULL PRIMARY KEY,
             setup  TEXT NOT NULL
         );",
        // 4: voice chats, listed apart from text chats.
        "ALTER TABLE conversations ADD COLUMN spoken INTEGER NOT NULL DEFAULT 0;",
        // 5: app settings (voice preferences, the last backup), as text per key.
        "CREATE TABLE settings (
             key    TEXT NOT NULL PRIMARY KEY,
             value  TEXT NOT NULL
         );",
    ];

    /// A database as a build from before `migrations/` left it at `user_version` `version`.
    pub fn database(version: usize) -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(INIT).unwrap();
        for (i, migration) in MIGRATIONS.iter().enumerate().take(version) {
            let tx = conn.transaction().unwrap();
            tx.execute_batch(migration).unwrap();
            tx.pragma_update(None, "user_version", i as u32 + 1).unwrap();
            tx.commit().unwrap();
        }
        conn
    }
}

/// The cases in helpers/parity/leitner.json, which the mobile app's port (mobile/lib/store/) runs too.
#[test]
fn leitner_parity_cases() {
    let cases: serde_json::Value = serde_json::from_str(include_str!("../../../helpers/parity/leitner.json")).unwrap();
    for case in cases["nextBox"].as_array().unwrap() {
        let current = case["current"].as_u64().map(|leitner_box| leitner_box as u8);
        let next = next_box(current, case["correct"].as_bool().unwrap());
        assert_eq!(u64::from(next), case["box"].as_u64().unwrap(), "{case}");
    }
    for sequence in cases["sequences"].as_array().unwrap() {
        let name = sequence["name"].as_str().unwrap();
        let mut store = Store::open_in_memory().unwrap();
        for answer in sequence["answers"].as_array().unwrap() {
            let attempt = Attempt {
                correct: answer["correct"].as_bool().unwrap(),
                answer: "",
                first_try: true,
                ..Default::default()
            };
            let at = answer["at"].as_i64().unwrap();
            let state = store.record_attempt_at(Drill::Articles, "Tisch", &attempt, at).unwrap();
            let expected = (answer["box"].as_i64().unwrap(), answer["dueAt"].as_i64().unwrap());
            assert_eq!((i64::from(state.leitner_box), state.due_at), expected, "{name}: {answer}");
            let stored = store.item_state(Drill::Articles, "Tisch").unwrap().unwrap();
            assert_eq!((i64::from(stored.leitner_box), stored.due_at), expected, "{name}: {answer}, stored");
        }
        for check in sequence["due"].as_array().unwrap() {
            store.set_clock(check["now"].as_i64().unwrap());
            assert_eq!(
                store.stats(Drill::Articles).unwrap().due == 1,
                check["due"].as_bool().unwrap(),
                "{name}: {check}"
            );
        }
        assert_eq!(
            store.stats(Drill::Articles).unwrap().mastered == 1,
            sequence["mastered"].as_bool().unwrap(),
            "{name}"
        );
    }
}
