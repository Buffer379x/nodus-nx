# Roadmap

Nach jedem Meilenstein steht etwas Benutzbares, und es gibt eine Abnahme. Was das MVP enthält, steht in [docs/REQUIREMENTS.md](docs/REQUIREMENTS.md#mvp).

| Meilenstein | Ergebnis | Abnahme | Stand 03.12.2026 |
|---|---|---|---|
| **M0 Verifikation** | Kleines Prüfwerkzeug, das nur lesend gegen die echten Systeme läuft und die offenen Punkte aus [API_CAPABILITIES](docs/API_CAPABILITIES.md#noch-nicht-verifiziert) klärt. Ausgabe ist anonymisiert. | Jeder Punkt beantwortet, Annahmen bestätigt oder Konzept angepasst | als Prüfung je Anbindung in 0.4.0, Lauf gegen die echten Systeme offen |
| **M1 Fundament** | Ein Binary, ein Container: Anmeldung, Einrichtung, Datenbank mit Migrationen, Rechteprüfung, Designsystem in Svelte, Sicherung | Startet auf Unraid mit leerem Appdata ohne Terminal | gebaut, Abnahme auf Unraid offen |
| **M2 Inventar und Netze** | Manuelle Pflege, Ansichten, Filter, Sammelbearbeitung, eigene Felder, IPAM, Verlauf | Ohne jede Integration voll nutzbar | gebaut, Abnahme offen |
| **M3 Export** | XLSX, CSV, JSON | Export enthält jeden Wert der Instanz | in 0.2.0 enthalten, Abnahme offen |
| **M4 Unraid** | Adapter, Abgleich, Container, VMs, Docker-Netze, Verbindungstest | Container-Update erzeugt kein Duplikat | in 0.4.0 enthalten, Abnahme offen |
| **M5 UniFi und Zusammenführung** | Adapter, Zuordnung, Prüfliste, Konflikte, Trennen | Prüffälle aus [SYNCHRONIZATION](docs/SYNCHRONIZATION.md#prüffälle) bestanden | in 0.4.0 enthalten, Abnahme offen |
| **M6 Version 1.0** | Unraid-Template, Messungen, Sicherheitsprüfung, Dokumentation | Neuinstallation und Wiederherstellung auf zweitem Host erfolgreich | in 1.0.0 enthalten. Wiederherstellung in einem zweiten Container geprüft, Abnahme auf Unraid offen |

Die vorhandenen Tabellen sind einmalig übernommen (03.12.2026). Damit trifft der Abgleich auf echte, bekannte Daten.

## Module

Die ersten fünf sind am 03.12.2026 vorgezogen worden, damit alles bis 1.0 in einem Gang entsteht.

| Version | Modul | Nutzen | Aufwand und Pflege |
|---|---|---|---|
| 0.5 | Backup-Jobs mit Duplicati (enthalten) | Ersetzt den gepflegten Zeitplan | mittel, gering |
| 0.5 | Datenträger (enthalten) | Ersetzt die Festplattenliste | gering, gering |
| 0.5 | Docker-Adapter über Socket-Proxy (enthalten) | Docker-Hosts ohne Unraid | gering, gering |
| 0.6 | Seiten in Markdown (enthalten) | Anleitungen neben dem Gerät | gering, mittel |
| 0.6 | Topologie (enthalten) | Uplink-Baum, ohne Ports | mittel, gering |
| später | OIDC, weitere Adapter | Bei konkretem Bedarf | mittel, mittel |

Nicht vorgesehen: Racks, Verkabelung, Monitoring, Alarmierung, Verwaltung von Geräten, Cloud, Mehrmandantenfähigkeit.
