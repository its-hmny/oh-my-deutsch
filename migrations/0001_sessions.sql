-- 1: sessions, first tries, hints, irregular verbs' parts, lesson group scores.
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
