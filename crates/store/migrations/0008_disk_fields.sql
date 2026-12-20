-- Feste Datenträger-Felder (orientiert an der Festplatten-Vorlage) und Bestätigung für Abweichungen.
ALTER TABLE entity ADD COLUMN bay TEXT;
ALTER TABLE entity ADD COLUMN disk_media TEXT;
ALTER TABLE entity ADD COLUMN disk_size TEXT;
ALTER TABLE entity ADD COLUMN disk_rpm TEXT;
ALTER TABLE entity ADD COLUMN disk_cache TEXT;
ALTER TABLE entity ADD COLUMN disk_interface TEXT;
ALTER TABLE entity ADD COLUMN disk_serial TEXT;
ALTER TABLE entity ADD COLUMN disk_firmware TEXT;
ALTER TABLE entity ADD COLUMN disk_fw_update TEXT;
ALTER TABLE entity ADD COLUMN disk_made TEXT;
ALTER TABLE entity ADD COLUMN disk_bought TEXT;

ALTER TABLE field_override ADD COLUMN acked_value TEXT;

-- Vorhandene gleichnamige eigene Felder von Datenträgern in die festen Felder übernehmen (ohne Datenverlust).
INSERT OR IGNORE INTO field_override (entity_id, field, value, set_at)
SELECT cv.entity_id,
  CASE
    WHEN lower(cf.name) IN ('bay', 'schacht', 'einschub') THEN 'bay'
    WHEN lower(cf.name) IN ('typ', 'bauart', 'media') THEN 'disk_media'
    WHEN lower(cf.name) IN ('größe', 'grösse', 'groesse', 'kapazität', 'size') THEN 'disk_size'
    WHEN lower(cf.name) IN ('rpm', 'drehzahl') THEN 'disk_rpm'
    WHEN lower(cf.name) IN ('puffer', 'cache') THEN 'disk_cache'
    WHEN lower(cf.name) IN ('anschluss', 'interface', 'schnittstelle') THEN 'disk_interface'
    WHEN lower(cf.name) IN ('serial', 'seriennummer') THEN 'disk_serial'
    WHEN lower(cf.name) IN ('firmware', 'fw') THEN 'disk_firmware'
    WHEN lower(cf.name) IN ('update', 'firmware-update') THEN 'disk_fw_update'
    WHEN lower(cf.name) IN ('herstellung', 'herstellungsdatum', 'baujahr') THEN 'disk_made'
    WHEN lower(cf.name) IN ('kaufdatum', 'kauf', 'gekauft', 'anschaffung') THEN 'disk_bought'
  END AS mapped,
  cv.value,
  0
FROM custom_value cv
JOIN custom_field cf ON cf.id = cv.field_id
JOIN entity e ON e.id = cv.entity_id
WHERE e.kind = 'disk' AND mapped IS NOT NULL AND trim(cv.value) <> '';

UPDATE entity SET
  bay = (SELECT value FROM field_override WHERE entity_id = entity.id AND field = 'bay'),
  disk_media = (SELECT value FROM field_override WHERE entity_id = entity.id AND field = 'disk_media'),
  disk_size = (SELECT value FROM field_override WHERE entity_id = entity.id AND field = 'disk_size'),
  disk_rpm = (SELECT value FROM field_override WHERE entity_id = entity.id AND field = 'disk_rpm'),
  disk_cache = (SELECT value FROM field_override WHERE entity_id = entity.id AND field = 'disk_cache'),
  disk_interface = (SELECT value FROM field_override WHERE entity_id = entity.id AND field = 'disk_interface'),
  disk_serial = (SELECT value FROM field_override WHERE entity_id = entity.id AND field = 'disk_serial'),
  disk_firmware = (SELECT value FROM field_override WHERE entity_id = entity.id AND field = 'disk_firmware'),
  disk_fw_update = (SELECT value FROM field_override WHERE entity_id = entity.id AND field = 'disk_fw_update'),
  disk_made = (SELECT value FROM field_override WHERE entity_id = entity.id AND field = 'disk_made'),
  disk_bought = (SELECT value FROM field_override WHERE entity_id = entity.id AND field = 'disk_bought')
WHERE kind = 'disk';
