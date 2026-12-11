-- 5: app settings (voice preferences, the last backup), as text per key.
CREATE TABLE settings (
    key    TEXT NOT NULL PRIMARY KEY,
    value  TEXT NOT NULL
);
