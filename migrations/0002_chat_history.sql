-- 2: chat history. IF NOT EXISTS because pre-merge builds of the chat branch created these in `init`.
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
