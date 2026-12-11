-- The original three tables. Runs every time a database opens, before the numbered files,
-- and doesn't count towards `user_version`.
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
