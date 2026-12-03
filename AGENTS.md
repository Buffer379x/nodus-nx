# Regeln für die Arbeit an Nodus.nx

## Freigaben
- Die Umsetzung ist seit dem 03.12.2026 freigegeben. Reihenfolge und Abnahmen: [ROADMAP.md](ROADMAP.md).
- Adapter entstehen nach veröffentlichten Spezifikationen mit erfundenen Testdaten. Jede Anbindung bleibt gesperrt, bis die eingebaute Prüfung (M0) gegen das vom Auftraggeber eingerichtete System bestanden ist.
- Undokumentierte Schnittstellen (etwa die ältere UniFi-API) werden nur nach ausdrücklicher Zustimmung angebunden.
- Name und Design legt der Auftraggeber fest.

## Daten
- `work/` enthält private Quelldateien und Arbeitsdaten und wird nie versioniert oder veröffentlicht.
- `work/source files/` ist ausschließlich lesend zu behandeln.
- Keine echten Adressen, Hostnamen, MAC-Adressen, Seriennummern oder Zugangsdaten in Code, Dokumenten, Testdaten, Commits oder Anfragen an externe Dienste. Beispieldaten verwenden 10.77.0.0/16, MAC-Adressen aus 00:00:5e:00:53:xx und erfundene Namen.
- Tests gegen echte Systeme nur lesend und nur nach Konfiguration durch den Auftraggeber.

## Fachliche Regeln
- Angebundene Systeme werden nur gelesen. Jeder Adapter hat eine feste Liste erlaubter Anfragen, siehe [docs/SECURITY.md](docs/SECURITY.md).
- Kein Feld und kein Endpunkt wird vorausgesetzt, der nicht in [docs/API_CAPABILITIES.md](docs/API_CAPABILITIES.md) belegt ist. Nicht Verifiziertes bleibt als solches markiert.
- Eine IP-Adresse ist nie eine Geräteidentität.
- Manuelle Werte werden von keiner Quelle überschrieben. Unvollständige Abfragen entfernen nichts.
- Performance-Werte werden nur genannt, wenn sie gemessen wurden. Ziele heißen Ziele.
- Neue Funktionen müssen die sechs Fragen in [docs/REQUIREMENTS.md](docs/REQUIREMENTS.md#produktgrundsatz) bestehen.

## Sprache und Dokumente
- Dokumente und Oberfläche auf Deutsch, Bezeichner im Code auf Englisch.
- Jede Aussage steht an genau einer Stelle, andere Dokumente verweisen. Geplantes wird als geplant bezeichnet.
- Entscheidungen werden in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md#entscheidungen) fortgeschrieben, Änderungen in [CHANGELOG.md](CHANGELOG.md).

## Design
- Bauen und prüfen: [README.md](README.md#entwickeln). Vor jeder Abgabe laufen `cargo test`, `cargo clippy`, `npm run check` und `web/e2e`.
- Werte kommen aus den Tokens, siehe [docs/DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md). Keine Einzelfarben, keine zweite Button-Definition.
- Themes und Farbschemata kennen einander nicht. Ein Theme enthält keine festen Farben, ein Schema keine Maße. `npm run check` erzwingt das.
- Keine `style`-Attribute im Markup (CSP), nur `style:`-Direktiven.
- Nach Änderungen an der Oberfläche: in beiden Themes, Dunkel, Hell und bei 390 px Breite ansehen.
