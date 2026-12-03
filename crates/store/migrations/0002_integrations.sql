-- Schema 2. Anbindungen, Abgleich, Zuordnung. source_record war bis hier immer leer.
CREATE TABLE integration (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  kind TEXT NOT NULL,
  name TEXT NOT NULL UNIQUE COLLATE NOCASE,
  base_url TEXT NOT NULL,
  secret BLOB,
  tls_pin TEXT,
  enabled INTEGER NOT NULL DEFAULT 1,
  interval_min INTEGER NOT NULL DEFAULT 5,
  on_start INTEGER NOT NULL DEFAULT 1,
  options TEXT NOT NULL DEFAULT '{}',
  -- Prüflauf: erst nach bestandener Prüfung wird abgeglichen.
  report TEXT,
  checked_at INTEGER,
  passed INTEGER NOT NULL DEFAULT 0,
  state TEXT NOT NULL DEFAULT 'new' CHECK (state IN ('new','ok','error','paused')),
  diagnosis TEXT,
  message TEXT,
  last_run INTEGER,
  last_ok INTEGER,
  next_run INTEGER,
  failures INTEGER NOT NULL DEFAULT 0,
  -- Läufe, in denen auffällig viel fehlte, je Art.
  guard TEXT NOT NULL DEFAULT '{}',
  created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE sync_run (
  id INTEGER PRIMARY KEY,
  integration_id INTEGER NOT NULL REFERENCES integration(id) ON DELETE CASCADE,
  started INTEGER NOT NULL,
  finished INTEGER NOT NULL,
  origin TEXT NOT NULL,
  result TEXT NOT NULL CHECK (result IN ('ok','partial','error')),
  counts TEXT NOT NULL DEFAULT '{}',
  diagnosis TEXT,
  message TEXT
) STRICT;
CREATE INDEX sync_run_integration ON sync_run(integration_id, id);

DROP TABLE source_record;
CREATE TABLE source_record (
  id INTEGER PRIMARY KEY,
  source TEXT NOT NULL CHECK (source IN ('unifi','unraid','docker')),
  integration_id INTEGER NOT NULL REFERENCES integration(id) ON DELETE CASCADE,
  record_type TEXT NOT NULL,
  external_key TEXT NOT NULL,
  attrs TEXT NOT NULL,
  attrs_hash BLOB NOT NULL,
  present INTEGER NOT NULL DEFAULT 1,
  missed INTEGER NOT NULL DEFAULT 0,
  first_seen INTEGER NOT NULL,
  last_seen INTEGER NOT NULL,
  entity_id INTEGER REFERENCES entity(id) ON DELETE SET NULL,
  -- new: eigener Eintrag aus diesem Datensatz, sonst die Stufe der Zuordnung, manual oder kept
  link_level TEXT,
  link_reason TEXT,
  UNIQUE (integration_id, record_type, external_key)
) STRICT;
CREATE INDEX source_record_entity ON source_record(entity_id);

CREATE TABLE match_case (
  id INTEGER PRIMARY KEY,
  record_id INTEGER NOT NULL REFERENCES source_record(id) ON DELETE CASCADE,
  entity_id INTEGER NOT NULL REFERENCES entity(id) ON DELETE CASCADE,
  reasons TEXT NOT NULL DEFAULT '[]',
  against TEXT NOT NULL DEFAULT '[]',
  state TEXT NOT NULL DEFAULT 'open' CHECK (state IN ('open','separate')),
  created_at INTEGER NOT NULL,
  decided_at INTEGER,
  UNIQUE (record_id, entity_id)
) STRICT;

ALTER TABLE entity ADD COLUMN archived_by TEXT;
-- Zusammengeführte Einträge bleiben als Hülle, damit Trennen möglich ist.
ALTER TABLE entity ADD COLUMN merged_into INTEGER REFERENCES entity(id) ON DELETE CASCADE;
