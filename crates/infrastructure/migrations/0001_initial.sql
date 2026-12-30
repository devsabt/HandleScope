CREATE TABLE sessions (
    id         TEXT PRIMARY KEY,
    kind       TEXT NOT NULL,
    state      TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE TABLE jobs (
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    seq        INTEGER NOT NULL,
    username   TEXT NOT NULL,
    platform   TEXT NOT NULL,
    PRIMARY KEY (session_id, platform, username)
);
CREATE INDEX jobs_order ON jobs (session_id, platform, seq);

CREATE TABLE results (
    session_id  TEXT NOT NULL,
    username    TEXT NOT NULL,
    platform    TEXT NOT NULL,
    status      TEXT NOT NULL,
    confidence  TEXT NOT NULL,
    method      TEXT NOT NULL,
    profile_url TEXT,
    detail      TEXT,
    checked_at  INTEGER NOT NULL,
    duration_ms INTEGER NOT NULL,
    PRIMARY KEY (session_id, platform, username),
    FOREIGN KEY (session_id, platform, username)
        REFERENCES jobs (session_id, platform, username) ON DELETE CASCADE
);
