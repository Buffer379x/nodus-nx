# Datenmodell

Angelegt in `crates/store/migrations`. Grundgedanke: **Quelldatensätze** sagen, was jede Quelle behauptet. Ein **Gerät** ist die Verknüpfung mehrerer Quelldatensätze plus manuelle Angaben. Der angezeigte Wert wird daraus berechnet.

```mermaid
erDiagram
  INTEGRATION ||--o{ SOURCE_RECORD : liefert
  INTEGRATION ||--o{ SYNC_RUN : fuehrt_aus
  ENTITY ||--o{ SOURCE_RECORD : verknuepft
  ENTITY ||--o{ FIELD_OVERRIDE : hat
  ENTITY ||--o{ INTERFACE : hat
  ENTITY ||--o{ CUSTOM_VALUE : hat
  ENTITY }o--o{ TAG : traegt
  ENTITY }o--o| ENTITY : laeuft_auf
  ENTITY }o--o| CATEGORY : gehoert_zu
  INTERFACE ||--o{ ADDRESS : traegt
  NETWORK ||--o{ ADDRESS : enthaelt
  NETWORK ||--o{ IP_RANGE : gliedert
  ENTITY ||--o{ CHANGE : protokolliert
  SOURCE_RECORD ||--o{ MATCH_CASE : offen
  CUSTOM_FIELD ||--o{ CUSTOM_VALUE : definiert
```

## Tabellen

| Tabelle | Wesentliche Spalten | Zweck |
|---|---|---|
| `entity` | id, kind, category_id, host_id, effektive Werte (name, hostname, vendor, model, os, location, description, url), status, first_seen, last_seen, archived_at, archived_by, merged_into | Ein Eintrag im Inventar. Die effektiven Spalten sind berechnet und dienen Suche und Sortierung |
| `source_record` | integration_id, record_type, external_key, attrs (JSON), attrs_hash, present, missed, gone_at (seit wann verschwunden), first_seen, last_seen, entity_id, link_level, link_reason | Was genau eine Quelle über ein Objekt sagt |
| `field_override` | entity_id, field, value, set_at | Manuelle Werte |
| `interface` | entity_id, mac, mac_class (global, privat, virtuell), medium, name, uplink_entity_id, uplink_detail, origin, present | Schnittstelle, origin: manual (von Hand) oder sync (bei jeder Änderung aus den Datensätzen neu geschrieben). `present`: mindestens ein Datensatz, der sie meldet, ist noch vorhanden. Angezeigt werden beide zusammengeführt |
| `address` | interface_id, network_id, ip (16 Byte), family, scope (lan, docker_internal, host_shared), assignment (static, dhcp, unknown), state, first_seen, last_seen, record_id | Adresse an einer Schnittstelle. `record_id`: der Datensatz, der sie meldet. Nur er frischt `last_seen` auf |
| `network` | routing_domain, cidr, vlan, name, description, gateway, origin | Subnetz. `routing_domain` erlaubt gleiche Subnetze in verschiedenen Umgebungen |
| `ip_range` | network_id, from, to, type (dhcp, reserved), label, color (0–8 optional), origin | Bereiche, auch Einzeladressen |
| `match_case` | record_id, entity_id, reasons, against, state (open, separate), decided_at | Prüfliste und Entscheidungen. „Getrennt lassen" wird gemerkt und nicht erneut gefragt |
| `change` | entity_id, at, field, old, new, source, operation_id | Verlauf |
| `operation` | type (merge, split, separate, bulk), payload, undone_at | Rückgängig für zusammengesetzte Vorgänge |
| `integration` | kind, name, base_url, secret (verschlüsselt), tls_pin, interval_min, options, report, passed, guard, Zustand | Verbindung |
| `sync_run` | integration_id, started, finished, result, counts, diagnosis | letzte 200 je Integration |
| `backup_job` | integration_id, external_key, observed (JSON), present, manual (JSON) | Sicherungsjob. Beobachtetes und Eigenes bleiben getrennt, ohne Anbindung ist alles eigen |
| `backup_job_entity` | job_id, entity_id | Was ein Job sichert, von Hand verknüpft |
| `backup_run` | job_id, at, ok, duration, message | beobachtete Läufe, letzte 200 je Job |
| `page` | title, body (Markdown), created_at, updated_at | Seite. Verweise auf Einträge stehen als `#/geraet/ID` im Text |
| `category`, `tag`, `custom_field`, `custom_value` | `tag.color` (0–8 optional) | eigene Ordnung |
| `saved_view` | name, filter, columns, sort, group, position, hidden | Ansichten |
| `user`, `session`, `setting`, `module` | – | Betrieb |

## Welcher Wert gilt
1. `field_override`, falls vorhanden.
2. Sonst die Quelle mit dem höchsten Rang für dieses Feld, die einen Wert liefert.
3. Sonst leer.

| Feld | Rang der Quellen |
|---|---|
| Name, Hostname, Art, Betriebssystem | Unraid, Docker, UniFi |
| Image, Ports, Netzmodus, Host | Unraid, Docker |
| Modell, Hersteller | UniFi, Unraid, Docker |
| Kategorie, Standort, Beschreibung | nur von Hand |
| MAC, Adresse | Beobachtung vor Dokumentation, beide bleiben sichtbar |

Zu jedem Feld sind damit abrufbar: automatischer Wert je Quelle, manueller Wert, angezeigter Wert, Herkunft und Zeitpunkt.

## Objektarten
`gateway`, `switch`, `ap`, `server`, `vm`, `container`, `computer`, `mobile`, `iot`, `media`, `printer`, `disk`, `other`, `unknown`. Feinere Gruppen sind Kategorien und frei änderbar.

## Zustände eines Eintrags
| Zustand | Bedeutung |
|---|---|
| online, läuft | in der letzten vollständigen Beobachtung enthalten |
| gestoppt | Quelle meldet ausgeschaltet |
| offline | bekannt, aber derzeit nicht beobachtet |
| nicht beobachtet | seit 30 Tagen nicht gesehen, oder als VM aus der Quelle verschwunden |
| nur dokumentiert | keine automatische Quelle |
| unklar | Zuordnung offen, steht unter „Prüfen" |
| archiviert | ausgeblendet, alle Daten bleiben |

Gelöscht wird nur auf ausdrücklichen Wunsch.

## Adressen
| Zustand | Herkunft | Bedeutung |
|---|---|---|
| `observed` | Quelle | Der meldende Datensatz ist vorhanden, die Quelle sieht die Adresse in Betrieb |
| `historical` | Quelle | Der meldende Datensatz fehlt in der Quelle: zuletzt gesehen, mit Zeitpunkt |
| `configured` | Quelle | Fest eingetragen, aber nicht in Betrieb, etwa bei einem gestoppten Container |
| `documented` | von Hand | Dokumentiert |

Welche Kombinationen ein Konflikt sind: [SYNCHRONIZATION.md](SYNCHRONIZATION.md#ip-konflikte).

Gespeichert wird nur, was bekannt ist. Die Belegung eines IPv4-Netzes wird beim Anzeigen gerechnet, als Karte bis /22, sonst als Liste. Dabei gilt: /31 und /32 ohne Netz- und Broadcast-Adresse, sonst erste und letzte Adresse gesperrt, Gateway und Bereiche gesondert. Eine nie gesehene Adresse heißt „nicht beobachtet" und nie „frei".

## Wachstum
Begrenzt durch Aufbewahrung des Verlaufs (365 Tage), 200 Abgleichprotokolle je Integration, 200 Läufe je Backup-Job, Zeitstempel alle 15 Minuten gesammelt statt je Abgleich.
