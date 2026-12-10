-- Seit wann ein Datensatz fehlt. Ältere fehlende zählen ab ihrer letzten Meldung.
ALTER TABLE source_record ADD COLUMN gone_at INTEGER;
UPDATE source_record SET gone_at = last_seen WHERE present = 0;
