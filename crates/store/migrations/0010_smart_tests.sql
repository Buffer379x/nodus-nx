-- SMART-Tests je Datenträger (orientiert an der SMART-Test-Vorlage).
CREATE TABLE smart_test (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  test_date TEXT NOT NULL,
  kind TEXT NOT NULL,
  note TEXT,
  created_at INTEGER NOT NULL,
  archived_at INTEGER
);

CREATE TABLE smart_test_result (
  test_id INTEGER NOT NULL REFERENCES smart_test(id) ON DELETE CASCADE,
  entity_id INTEGER NOT NULL REFERENCES entity(id) ON DELETE CASCADE,
  status TEXT NOT NULL,
  note TEXT,
  PRIMARY KEY (test_id, entity_id)
);
