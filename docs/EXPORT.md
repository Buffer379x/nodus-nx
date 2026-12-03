# Export

Ein Import gehört nicht zum Produkt: Die vorhandenen Tabellen wurden am 03.12.2026 einmalig übernommen, siehe Entscheidung 15 in [ARCHITECTURE.md](ARCHITECTURE.md#entscheidungen).

| Umfang | Wo | XLSX | CSV | JSON |
|---|---|---|---|---|
| Aktuelle Ansicht mit Filter, Sortierung und Spalten | Inventar, Export | ja | ja | ja |
| Gesamte Dokumentation mit Verlauf | Einstellungen, Export | ein Blatt je Bereich | ZIP mit einer Datei je Bereich | alle Tabellen |
| Verlauf | Einstellungen, Export | ja | ja | ja |

- **XLSX:** nur Werte, nie Formeln. Zeiten stehen in UTC.
- **CSV:** Semikolon, UTF-8 mit Kennung, Dezimalkomma. Schutz vor Formeln: [SECURITY.md](SECURITY.md#bedrohungen-und-maßnahmen).
- **JSON:** `format` `nodus-nx`, `version` 1. Beim Umfang „Gesamte Dokumentation“ jede Tabelle der Datenbank mit ihren Spaltennamen, sonst die Zeilen mit den Spaltentiteln.

Konto, Sitzungen und Zugangsdaten sind nie enthalten. Zum Wiederherstellen ist die Sicherung da, nicht der Export.
