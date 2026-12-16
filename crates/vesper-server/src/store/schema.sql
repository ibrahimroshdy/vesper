-- The hub's database. Each migration starts with a "-- migration N" line and runs once, in
-- order; PRAGMA user_version records the last one applied. Never edit a migration that has
-- shipped: add the next one.

-- migration 1
CREATE TABLE layouts (
    id INTEGER PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    rev INTEGER NOT NULL DEFAULT 0,
    -- The live version. No foreign key: versions point back at layouts.
    current_version_id INTEGER,
    updated_at INTEGER NOT NULL
);

CREATE TABLE versions (
    id INTEGER PRIMARY KEY,
    layout_id INTEGER NOT NULL REFERENCES layouts(id) ON DELETE CASCADE,
    rev INTEGER NOT NULL,
    layout_json TEXT NOT NULL,
    summary TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX versions_by_layout ON versions(layout_id, id);

CREATE TABLE snapshots (
    id INTEGER PRIMARY KEY,
    version_id INTEGER NOT NULL REFERENCES versions(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX snapshots_by_version ON snapshots(version_id);

CREATE TABLE templates (
    id INTEGER PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    layout_json TEXT NOT NULL,
    builtin INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);

CREATE TABLE walls (
    id INTEGER PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    key_hash TEXT NOT NULL UNIQUE,
    layout_id INTEGER NOT NULL REFERENCES layouts(id),
    profile_json TEXT NOT NULL,
    version TEXT NOT NULL DEFAULT '',
    address TEXT,
    claimed_at INTEGER NOT NULL,
    last_seen_at INTEGER,
    last_heartbeat_json TEXT,
    -- Seconds of Identify asked for; they start when the wall next fetches its state.
    identify_requested INTEGER,
    identify_until INTEGER
);

CREATE TABLE pending_walls (
    key_hash TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    profile_json TEXT NOT NULL,
    version TEXT NOT NULL DEFAULT '',
    suggested_name TEXT,
    address TEXT,
    first_seen_at INTEGER NOT NULL,
    last_seen_at INTEGER NOT NULL
);

CREATE TABLE sessions (
    id INTEGER PRIMARY KEY,
    token_hash TEXT NOT NULL UNIQUE,
    created_at INTEGER NOT NULL,
    last_seen_at INTEGER NOT NULL,
    user_agent TEXT NOT NULL DEFAULT ''
);

-- migration 2
-- Display fit: what each wall read about its screen (JSON `DisplayInfo`, from its enrolment and
-- heartbeats), how the owner set it to drive that screen (JSON `DisplaySettings`, null for the
-- defaults) and until when it shows the calibration card.
ALTER TABLE walls ADD COLUMN display_json TEXT;
ALTER TABLE walls ADD COLUMN display_settings_json TEXT;
ALTER TABLE walls ADD COLUMN calibrate_until INTEGER;
ALTER TABLE pending_walls ADD COLUMN display_json TEXT;

-- migration 3
-- Messages (W23 to W27): a short notice shown over the screens of some walls, or every wall, from
-- `created_at` until `until` (unix seconds; ending one early moves `until` to then). `every_wall`
-- 1 covers every claimed wall, one claimed while it is up too; else `message_walls` names them.
-- `sender` is `panel` or `token`. A wall's rotation stands still under messages: `held_secs` is
-- the time it has stood still under messages, counted up to `held_through`; `held_since` is when
-- the run of messages still up at `held_through` began (NULL when none is). A message goes as
-- soon as it has ended and every wall has counted it (W27).
-- AUTOINCREMENT: ended messages are deleted at once, and an id an automation kept must never
-- come back as another message's (ending it would end the wrong one).
CREATE TABLE messages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    text TEXT NOT NULL,
    title TEXT,
    every_wall INTEGER NOT NULL,
    sender TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    until INTEGER NOT NULL
);

CREATE TABLE message_walls (
    message_id INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    wall_id INTEGER NOT NULL REFERENCES walls(id) ON DELETE CASCADE,
    PRIMARY KEY (message_id, wall_id)
);

CREATE INDEX message_walls_by_wall ON message_walls(wall_id);
CREATE INDEX messages_by_until ON messages(until);

ALTER TABLE walls ADD COLUMN held_secs INTEGER NOT NULL DEFAULT 0;
ALTER TABLE walls ADD COLUMN held_through INTEGER NOT NULL DEFAULT 0;
ALTER TABLE walls ADD COLUMN held_since INTEGER;

-- migration 4
-- Calendars added from the panel (D48 to D50): read beside the config file's feeds, at most eight
-- in all, names unique across both (any case). A link feed keeps its address sealed in `link`
-- (secret.rs: XChaCha20-Poly1305, bound to the row and the field); `host` is all of it the panel
-- and the API ever show. A CalDAV feed names its account and its calendar's address on that
-- server (no secret in it: the password is the account's). An account keeps its password sealed,
-- once for all its calendars, and goes with its last one. AUTOINCREMENT: a sealed value is bound
-- to its row's id, so an id is never given to another row.
CREATE TABLE calendar_accounts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    provider TEXT NOT NULL,
    server TEXT NOT NULL,
    username TEXT NOT NULL,
    password BLOB NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE calendar_feeds (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    colour TEXT NOT NULL,
    host TEXT NOT NULL,
    link BLOB,
    account_id INTEGER REFERENCES calendar_accounts(id) ON DELETE CASCADE,
    calendar TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK ((link IS NULL) <> (account_id IS NULL))
);

CREATE UNIQUE INDEX calendar_feeds_by_name ON calendar_feeds(name COLLATE NOCASE);
CREATE INDEX calendar_feeds_by_account ON calendar_feeds(account_id);

-- One row once the hub has had a calendar of any kind (the config file's count too). A wall keeps
-- what it is not told about, so from then on a hub with no calendar says so to its walls (W34).
CREATE TABLE had_calendar (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    since INTEGER NOT NULL
);
