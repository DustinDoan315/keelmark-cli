-- Local Keelmark database: ~/Library/Application Support/Keelmark/keelmark.db
-- (Linux: $XDG_DATA_HOME/keelmark, Windows: %LOCALAPPDATA%\Keelmark).
-- Opened with node:sqlite (Node 22.13+) or bun:sqlite in the single binary; no native addon.
-- Team decisions live in .keelmark/ in the repo, not here.
-- Blobs (screenshots, plists, manifests) live next to it in blobs/<sha256>.

CREATE TABLE IF NOT EXISTS releases (
  id          INTEGER PRIMARY KEY,
  app         TEXT NOT NULL,
  store       TEXT NOT NULL,              -- ios | android
  version     TEXT NOT NULL,
  build       TEXT,
  status      TEXT,                       -- draft | in_review | rejected | approved
  approved_at TEXT,
  UNIQUE (app, store, version, build)
);

CREATE TABLE IF NOT EXISTS snapshots (
  id              INTEGER PRIMARY KEY,
  release_id      INTEGER REFERENCES releases(id),
  layer           TEXT NOT NULL,          -- config | listing | prices | binary | evidence
  level           TEXT NOT NULL,          -- project | local-build | submitted-build | store-data
  runtime_version TEXT,
  update_id       TEXT,
  content_hash    TEXT NOT NULL,
  body_json       TEXT NOT NULL,
  captured_at     TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS runs (
  id           TEXT PRIMARY KEY,
  app          TEXT NOT NULL,
  started_at   TEXT NOT NULL,
  exit_code    INTEGER,
  sources_json TEXT,                      -- which adapters ran, failed, were locked or missing
  not_run_json TEXT                       -- rules skipped and the levels they were missing
);

CREATE TABLE IF NOT EXISTS findings (
  id          TEXT PRIMARY KEY,           -- ruleId:store:subject, never versions or text
  app         TEXT NOT NULL,
  rule_id     TEXT NOT NULL,
  severity    TEXT NOT NULL,              -- blocker | warning
  store       TEXT NOT NULL,              -- ios | android | both
  level       TEXT NOT NULL,
  state       TEXT NOT NULL,              -- open | awaiting-proof | intended | closed
  title       TEXT NOT NULL,
  closes_when TEXT NOT NULL,
  first_run   TEXT REFERENCES runs(id),
  last_run    TEXT REFERENCES runs(id),
  closed_run  TEXT REFERENCES runs(id)
);

CREATE TABLE IF NOT EXISTS evidence (
  id              INTEGER PRIMARY KEY,
  claim_id        TEXT NOT NULL,
  store           TEXT NOT NULL,
  build           TEXT,
  runtime_version TEXT,
  update_id       TEXT,
  flow_file       TEXT,
  result          TEXT NOT NULL,          -- pass | fail
  blob_hash       TEXT,
  captured_at     TEXT NOT NULL
);

-- Evidence key: fresh only when store, build, runtime version and update ID all match.
CREATE INDEX IF NOT EXISTS evidence_key
  ON evidence (claim_id, store, build, runtime_version, update_id);
