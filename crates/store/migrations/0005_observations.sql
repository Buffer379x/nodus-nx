-- Herkunft und Aktualität beobachteter Werte. Die Werte füllt der einmalige Neuaufbau beim Start (sync::reconcile).
ALTER TABLE interface ADD COLUMN present INTEGER NOT NULL DEFAULT 1;
ALTER TABLE address ADD COLUMN record_id INTEGER REFERENCES source_record(id) ON DELETE SET NULL;
CREATE INDEX address_record ON address(record_id);
