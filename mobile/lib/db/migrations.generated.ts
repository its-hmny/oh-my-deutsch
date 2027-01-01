// Generated from migrations/ by scripts/migrations.ts. Don't edit; change migrations/ and run `pnpm migrations`.

/** 0000_base.sql: the original tables, created if missing each time the database opens. */
export const BASE: string = `-- The original three tables. Runs every time a database opens, before the numbered files,
-- and doesn't count towards \`user_version\`.
CREATE TABLE IF NOT EXISTS attempts (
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
);
`;

/** The numbered files, in order: step N moves the database to `user_version` N. */
export const MIGRATIONS: readonly string[] = [
  // 0001_sessions.sql
  `-- 1: sessions, first tries, hints, irregular verbs' parts, lesson group scores.
CREATE TABLE sessions (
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
CREATE INDEX attempts_by_time ON attempts (at);
`,
  // 0002_chat_history.sql
  `-- 2: chat history. IF NOT EXISTS because pre-merge builds of the chat branch created these in \`init\`.
CREATE TABLE IF NOT EXISTS conversations (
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
CREATE INDEX IF NOT EXISTS chat_issues_by_turn ON chat_issues (turn_id);
`,
  // 0003_drill_setups.sql
  `-- 3: each drill's last setup (filters and session length), as JSON.
CREATE TABLE drill_setups (
    drill  TEXT NOT NULL PRIMARY KEY,
    setup  TEXT NOT NULL
);
`,
  // 0004_spoken_chats.sql
  `-- 4: voice chats, listed apart from text chats.
ALTER TABLE conversations ADD COLUMN spoken INTEGER NOT NULL DEFAULT 0;
`,
  // 0005_settings.sql
  `-- 5: app settings (voice preferences, the last backup), as text per key.
CREATE TABLE settings (
    key    TEXT NOT NULL PRIMARY KEY,
    value  TEXT NOT NULL
);
`,
  // 0006_chat_tokens.sql
  `-- 6: tokens a chat used on a cloud model, as its provider counted them; 0 on the local model.
ALTER TABLE conversations ADD COLUMN input_tokens INTEGER NOT NULL DEFAULT 0;
ALTER TABLE conversations ADD COLUMN output_tokens INTEGER NOT NULL DEFAULT 0;
`,
];
