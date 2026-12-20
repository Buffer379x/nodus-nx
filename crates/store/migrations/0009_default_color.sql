-- Ohne Farbe entfällt: bestehende Einträge ohne Farbe bekommen die erste Farbe (0 = Grau).
UPDATE tag SET color = 0 WHERE color IS NULL;
UPDATE ip_range SET color = 0 WHERE color IS NULL;
