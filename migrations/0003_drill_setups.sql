-- 3: each drill's last setup (filters and session length), as JSON.
CREATE TABLE drill_setups (
    drill  TEXT NOT NULL PRIMARY KEY,
    setup  TEXT NOT NULL
);
