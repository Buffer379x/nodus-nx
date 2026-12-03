-- Schema 3. Sicherungsjobs: aus Duplicati beobachtet oder von Hand.
CREATE TABLE backup_job (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  integration_id INTEGER REFERENCES integration(id) ON DELETE SET NULL,
  external_key TEXT,
  observed TEXT,
  present INTEGER NOT NULL DEFAULT 1,
  manual TEXT NOT NULL DEFAULT '{}',
  created_at INTEGER NOT NULL,
  UNIQUE (integration_id, external_key)
) STRICT;

CREATE TABLE backup_job_entity (
  job_id INTEGER NOT NULL REFERENCES backup_job(id) ON DELETE CASCADE,
  entity_id INTEGER NOT NULL REFERENCES entity(id) ON DELETE CASCADE,
  PRIMARY KEY (job_id, entity_id)
) STRICT, WITHOUT ROWID;

-- Beobachtete Läufe, höchstens 200 je Job.
CREATE TABLE backup_run (
  job_id INTEGER NOT NULL REFERENCES backup_job(id) ON DELETE CASCADE,
  at INTEGER NOT NULL,
  ok INTEGER NOT NULL,
  duration INTEGER,
  message TEXT,
  PRIMARY KEY (job_id, at)
) STRICT, WITHOUT ROWID;
