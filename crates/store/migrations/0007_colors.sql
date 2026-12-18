-- Kuratierte Farbauswahl (0 bis 8) für Adressbereiche und Tags. NULL = neutral.
ALTER TABLE ip_range ADD COLUMN color INTEGER CHECK (color IS NULL OR (color >= 0 AND color <= 8));
ALTER TABLE tag ADD COLUMN color INTEGER CHECK (color IS NULL OR (color >= 0 AND color <= 8));
