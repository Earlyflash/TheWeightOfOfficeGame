-- Telemetry storage (#253). Dates only, never times: see docs/TELEMETRY.md.

-- One row per install that has uploaded. The secret's SHA-256 lets only
-- that install upload as itself or delete its data.
CREATE TABLE installs (
  install_id   TEXT PRIMARY KEY,
  secret_hash  TEXT NOT NULL,
  first_day    TEXT NOT NULL
);

-- One row per event; (install_id, seq) makes retries harmless.
CREATE TABLE events (
  install_id    TEXT NOT NULL,
  seq           INTEGER NOT NULL,
  received_day  TEXT NOT NULL,
  event_day     TEXT NOT NULL,
  game_version  TEXT NOT NULL,
  type          TEXT NOT NULL,
  game_id       TEXT,
  payload       TEXT NOT NULL,
  PRIMARY KEY (install_id, seq)
);
CREATE INDEX events_type_day ON events (type, received_day);
CREATE INDEX events_received_day ON events (received_day);

-- One row per file in R2, so pulling (#256), deleting and retention don't
-- have to list the bucket. A newer upload of the same file replaces it.
CREATE TABLE files (
  install_id    TEXT NOT NULL,
  kind          TEXT NOT NULL,
  id            TEXT NOT NULL,
  r2_key        TEXT NOT NULL,
  game_version  TEXT NOT NULL,
  uploaded_day  TEXT NOT NULL,
  bytes         INTEGER NOT NULL,
  PRIMARY KEY (install_id, kind, id)
);
CREATE INDEX files_uploaded_day ON files (uploaded_day);

-- Per-install daily caps.
CREATE TABLE daily_usage (
  install_id  TEXT NOT NULL,
  day         TEXT NOT NULL,
  events      INTEGER NOT NULL DEFAULT 0,
  files       INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (install_id, day)
);
