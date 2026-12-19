# Architektur

Ein modularer Monolith: ein Rust-Binary liefert API und Oberfläche, eine SQLite-Datei hält alle Daten.

## Überblick

```mermaid
flowchart LR
  subgraph Browser
    UI[Svelte-Oberfläche]
  end
  subgraph Container["Nodus.nx-Container, ein Prozess"]
    HTTP[HTTP: Axum<br/>Sitzung, CSRF, statische Dateien]
    APP[Anwendungsdienste<br/>Inventar, Netze, Verlauf, Sicherung]
    SYNC[Abgleich<br/>Zeitplan, Vollständigkeit, Backoff]
    MATCH[Zuordnung und Auflösung<br/>Regeln, Herkunft, Konflikte]
    subgraph Adapter
      U[Unraid]
      N[UniFi]
      D[Docker]
      B[Duplicati]
    end
    NET[Ausgangswächter<br/>Ziele, Pfade, TLS, Grenzen]
    DB[(SQLite, WAL<br/>/data/nodus.db)]
    SEC[Tresor<br/>/data/secret.key]
  end
  UI <-->|JSON, SSE| HTTP --> APP --> DB
  SYNC --> Adapter --> NET
  SYNC --> MATCH --> DB
  APP --> MATCH
  Adapter -.-> SEC
  NET -->|nur lesend| Q1[Unraid-Host]
  NET -->|nur lesend| Q2[UniFi-Gateway]
  NET -->|nur lesend| Q3[Docker, Duplicati]
```

## Bausteine

| Crate oder Verzeichnis | Aufgabe | Kennt nicht |
|---|---|---|
| `core` | Fachmodell, Zuordnung, Auflösung, IP-Rechnung. Rein, ohne Ein- und Ausgabe | Datenbank, HTTP |
| `store` | SQLx, Migrationen, Abfragen, Sicherung | HTTP, Adapter |
| `adapters` | Unraid, UniFi, Docker, Duplicati. Übersetzen Antworten in normalisierte Beobachtungen | Datenbank |
| `server/sync` | Zeitplan, Ausführung, Protokoll | Antwortformate |
| `server` | Axum, Anmeldung, API, eingebettete Oberfläche, Start, Rechteprüfung | – |
| `web` | Svelte 5, TypeScript, Vite, Designsystem | – |

## Adapter

Ein Adapter ist ein Modul mit zwei Funktionen: `check` liefert einen Prüfbericht ohne Namen und Adressen, `fetch` eine Momentaufnahme (`Snapshot`).

- Ein `Snapshot` enthält Datensätze mit stabilem Schlüssel und die Teilbereiche, die vollständig gelesen wurden. Nur dort darf etwas als verschwunden gelten.
- `Diagnosis` ist eine Aufzählung der Ursachen mit Handlungshinweis. Freitext allein gibt es nicht.
- `Client` ist der einzige Weg nach außen. Er kennt nur die Pfade und Methoden, die der Adapter als Konstante mitgibt.
- Ein neuer Adapter braucht: Übersetzung, Einrichtungstext, Liste der Anfragen, erfundene Testdaten. Kern und Oberfläche bleiben unverändert.

## Schnittstelle zur Oberfläche
JSON unter `/api/v1`, Listen mit Filter und Sortierung auf dem Server, blätterbar. Jede Änderung am Bestand erhöht eine Revision, die ein Server-Sent-Events-Kanal meldet. Die Oberfläche fragt deshalb nicht regelmäßig ab. Die Tabelle zeichnet nur sichtbare Zeilen. Der Server rechnet Listen, Karten und Suche auf einem vollständigen Abbild im Arbeitsspeicher, das nach jedem Schreibvorgang neu entsteht.

## Betrieb
- Start: Rechte prüfen, Sicherung falls eine Migration ansteht, Migration, tägliche Pflege, HTTP. Mit M4 kommt das Laden des Schlüssels dazu.
- Ende (Abgleiche ab M4): keine neuen Abgleiche, laufende bis 10 s beenden oder verwerfen, WAL abschließen. Ein abgebrochener Abgleich hinterlässt nichts, weil er in einer Transaktion schreibt.
- Hintergrundaufgaben sind benannt und begrenzt: je Integration ein Abgleich, eine tägliche Pflege (Aufbewahrung, Sicherung), ein Sammelschreiber für Zeitstempel.
- Image: mehrstufig, statisches Binary (musl), Grundlage `scratch` mit Zertifikaten und Zeitzonen. Gebaut für amd64, arm64 ist noch nicht gebaut. Benutzer und Rechte: [UNRAID.md](UNRAID.md#benutzer-und-rechte).

## Prüfung des vorgeschlagenen Stacks

| Wahl | Alternative | Ergebnis |
|---|---|---|
| Rust, Axum, Tokio | Go: schneller gebaut, etwas mehr Speicher | **Rust bleibt.** Strenges Typsystem hilft bei Zuordnung und Herkunft, geringer Speicher. Preis: längere Entwicklungszeit |
| SQLx | rusqlite: kleiner, direkte Backup-Schnittstelle | **SQLx bleibt**, mit Abfragen zur Laufzeit statt zur Bauzeit: der Build braucht so keine Datenbank, die Abfragen prüfen Tests. Werte werden immer gebunden. Konsistente Sicherung über `VACUUM INTO` |
| Reqwest mit rustls | – | **bleibt**, eigener Prüfer für Fingerabdrücke |
| Svelte 5, Vite | – | **bleibt**, ohne SvelteKit: ein kleiner Router genügt, kein Server-Rendering |
| XLSX schreiben | – | `rust_xlsxwriter`, nur Werte, keine Formeln |
| SQLite im WAL-Modus | – | gut auf lokalen Dateisystemen. Unter Unraid Appdata auf dem Cache-Pool ablegen; auf Netzlaufwerken lehnt Nodus.nx den Start mit Hinweis ab, wenn Sperren nicht funktionieren |

### Laufzeitabhängigkeiten im Server
| Paket | Wofür |
|---|---|
| axum, tokio, tower-http, futures-util, tokio-stream | HTTP, Kompression, Ereigniskanal |
| sqlx (SQLite eingebaut) | Datenbank und Migrationen |
| serde, serde_json | JSON |
| argon2, sha2, subtle, getrandom | Passwort, Sitzung, Prüfsumme, Vergleich ohne Zeitleck, Zufall |
| nix | Benutzerwechsel beim Start |
| rust-embed | Oberfläche im Binary |
| tracing, tracing-subscriber | Protokoll |

Die Oberfläche hat keine Laufzeitabhängigkeit außer Svelte selbst.

## Entscheidungen

| Nr. | Entscheidung | Begründung |
|---|---|---|
| 1 | Quelldatensätze bleiben getrennt, das Gerät ist ihre Verknüpfung | Zusammenführen und Trennen ändern nur Verknüpfungen und sind dadurch immer umkehrbar |
| 2 | Automatische Werte werden berechnet, manuelle gespeichert | Ein Override kann nicht überschrieben werden, Zurücksetzen heißt löschen |
| 3 | Regeln mit Stufen statt Punktesumme | Jede Zuordnung ist in einem Satz erklärbar und testbar |
| 4 | Kein Netzscan | braucht Rechte, bringt neben UniFi wenig |
| 5 | Keine ältere UniFi-API im MVP | siehe [API_CAPABILITIES](API_CAPABILITIES.md#ergänzende-schnittstellen) |
| 6 | IP-Belegung wird gerechnet, nicht gespeichert | IPv6 und große Netze bleiben unproblematisch |
| 7 | Verlauf nur bei Änderung, Zeitstempel gesammelt schreiben | kein Wachstum durch unveränderte Abgleiche |
| 8 | VLANs ohne Farbcodierung | mehr als sieben unterscheidbare Farben sind nicht barrierefrei, Nummer und Name sind eindeutig |
| 9 | Ein Konto im MVP | Zielgruppe ist eine Person, OIDC bleibt möglich |
| 10 | Name Nodus.nx, technisch `nodus-nx` | Namensraum `nodus` ist belegt, siehe [DESIGN_SYSTEM](DESIGN_SYSTEM.md#marke) |
| 11 | Module melden Navigation, Statusbericht, Geräteansicht, Suche und Export an einer Stelle an | Ein Schalter wirkt überall, in der Vorschau D erprobt |
| 12 | Theme, Farbschema und Helligkeit sind drei unabhängige Achsen | Jedes Theme funktioniert mit jedem Schema. Theme und Schema gelten für alle Geräte und stehen in den Einstellungen, die Helligkeit gilt je Gerät und steht auf der Hauptseite. Vorgabe des Auftraggebers vom 03.12.2026 |
| 13 | Bestand als Abbild im Arbeitsspeicher | Filter, Gruppen, Belegung und Suche sind reine Funktionen ohne SQL je Ansicht. Trägt bei der Größe eines Heimnetzes, gemessen bis 5.000 Einträge, siehe [REQUIREMENTS](REQUIREMENTS.md#nichtfunktionale-ziele) |
| 14 | Tresor und `secret.key` erst mit M4 (0.3.0) | vorher gab es keine Zugangsdaten zu schützen |
| 15 | Kein Import im Produkt | Die Tabellen werden genau einmal übernommen, dafür genügt ein lokales Skript außerhalb des Produkts. Die Werte gelten als manuell. Vorgabe des Auftraggebers vom 03.12.2026 |
| 16 | Logo gehört zur Marke, nicht zum Theme | Zeichen und Schriftzug bleiben in jedem Theme gleich, nur Farben folgen dem Schema. Vorgabe des Auftraggebers vom 03.12.2026 |
| 17 | M0 als eingebaute Prüfung je Anbindung, Abgleich bis dahin gesperrt | Der Auftrag vom 03.12.2026, alles in einem Gang fertigzustellen, lässt keinen Halt vor den Adaptern zu. Sie entstehen nach den veröffentlichten Spezifikationen mit erfundenen Testdaten. Gegen ein echtes System läuft zuerst nur die Prüfung, lesend und anonymisiert, und erst nach ihrem Bestehen der Abgleich. Damit bleibt der Zweck von M0 erhalten |
| 18 | Dokumentierte Adressen bleiben neben beobachteten bestehen | Abweichungen sollen sichtbar sein. Gleiche MAC oder gleiche Adresse führt beide Angaben zu einer Schnittstelle zusammen |
| 19 | Verlauf als einblendbarer Rand statt als Abschnitt der Seite | Er wird selten gebraucht und nahm auf jeder Seite Platz. Vorgabe des Auftraggebers vom 03.12.2026, Form von uns gewählt |
| 20 | Backup-Jobs sind keine Einträge des Inventars | Sie haben weder Adresse noch Schnittstelle. Eigene Tabelle, Verknüpfung zu Einträgen von Hand |
| 21 | Läufe werden gesammelt, nicht abgefragt | Duplicatis Protokolle enthalten Pfade und Adressen. Letzter Lauf und letzter Fehler je Abruf reichen für die Woche |
| 22 | Datenträger sind dieselbe Liste wie die Disks eines Hosts | Kein zweites Modell. Alter und Größe liest die Seite aus eigenen Feldern, erkannt am Namen |
| 23 | Markdown mit eigenem Leser ohne HTML | Der Text wird zu Bausteinen, die Svelte als Text ausgibt. Damit kann eine Seite kein Skript enthalten, und es gibt keine weitere Abhängigkeit. Unterstützt wird, was Notizen brauchen: Überschriften, Listen, Häkchen, Tabellen, Zitate, Code, Links. Bilder nicht, sie müssten von fremden Adressen geladen oder als Dateien verwaltet werden |
| 24 | Seiten ohne Versionen, aber mit Stand | Wer auf einem veralteten Stand speichert, wird gewarnt statt zu überschreiben. Frühere Fassungen liegen in den Sicherungen |
| 25 | Zugänge sind an ihr Ziel gebunden | Befund der Sicherheitsprüfung. Wer Adresse oder Fingerabdruck an der Oberfläche vorbei ändert, kann den Zugang nicht umleiten |
| 26 | Wiederherstellung nimmt nur das eigene Schema an | Befund der Sicherheitsprüfung. Auslöser oder fremde Tabellen in einer Datei wären sonst dauerhaft im System |
| 27 | Selten gebrauchte Ansichten laden beim Öffnen | Hält die erste Auslieferung unter dem Ziel aus [REQUIREMENTS](REQUIREMENTS.md#nichtfunktionale-ziele), ohne eine Funktion wegzulassen |
| 28 | Veröffentlicht wird über GitHub: ein Tag prüft, baut das Image und legt den Release an | Ort vom Auftraggeber am 03.12.2026 festgelegt. Nur Bausteine von GitHub selbst, keine fremden Actions. Die Browserabläufe laufen vorher lokal |
| 29 | Öffentlich unter MIT, Designentwürfe nicht im Repository | Vorgabe des Auftraggebers vom 03.12.2026. Die Entwürfe sind überholt |
| 30 | Jede beobachtete Adresse kennt ihren Datensatz, ein Konflikt braucht gleichzeitige Bestätigung | Befund aus dem Betrieb mit 1.0.0: Vergangene Beobachtungen galten als aktuell, und ein Zeitstempel einer Quelle frischte Adressen einer anderen auf. Das ergab Konflikte, die es nicht gab. Das Fenster richtet sich nach dem Abgleichintervall statt nach festen 24 Stunden |
| 31 | Für die MAC eines Gasts gilt, was sein Host meldet | Ab Docker 28 sind Container-MACs zufällig und wechseln bei jedem Update. Unraid und Docker wissen sie sicher, UniFi sieht nur die MAC. So hängt die Zuordnung nicht davon ab, welche Quelle zuerst abgleicht |
| 32 | Verschwundene Clients mit zufälliger MAC werden nach einem Tag gelöscht | Befund aus dem Betrieb mit 1.0.1: Jeder neu erstellte macvlan-Container hinterließ seinen alten UniFi-Client als Zeile, ältere als eigene Einträge. Eine zufällige MAC ist nach dem Verschwinden kein Merkmal mehr, der Datensatz trägt nichts bei. Der Auftraggeber will nichts regelmäßig prüfen müssen. Ein Eintrag mit eigenen Angaben behält seinen letzten Datensatz, damit ein Gerät mit privater WLAN-Adresse sich wiederfindet |
| 33 | Kuratierte 9-Farben-Auswahl für Adressbereiche und Tags sowie 10er-Adressraster neben der Tabelle | Vorgabe des Auftraggebers vom 18.12.2026 (ersetzt die strikte Auslegung von Nr. 8 für Adressbereiche und Tags). Es werden nur Indizes `0..=8` gespeichert, die Farbwerte liegen vollständig in den Schemata (`erika`, `blaupause`) und werden von `check-themes.mjs` auf Kontrast geprüft. Farben stehen immer zusammen mit Textnamen |
| 34 | Unraid-Datenträger werden nie automatisch gelesen, nur einmalig nach Bestätigung | Vorgabe des Auftraggebers vom 18.12.2026, damit schlafende Festplatten im Ruhemodus bleiben. Regulärer Abgleich, „Jetzt abgleichen“ und die Prüfung M0 fragen `disks`/`array` nie ab (auch nicht bei früherem `options.disks: true`). Die manuelle Abfrage läuft über einen eigenen Endpunkt (`POST /api/v1/integrations/{id}/disks`) mit `origin = "disks"`, ohne den Plan-Abgleich oder manuelle Werte zu beeinflussen. Ob übrige Unraid-Abfragen Platten wecken, ist noch nicht am echten Server verifiziert |
| 35 | Dashboard, schlankere Navigation und Slide-In-Detailfenster statt Geräteseite | Vorgabe des Auftraggebers vom 19.12.2026 für 1.1.1: `Statusbericht` und `Alle Netze` werden zu `Dashboard` zusammengelegt; `Inventar`, `Hosts` und aufklappbare IP-Zweige entfallen in der Navigation. Netze und Bereiche werden nur noch in den Einstellungen gepflegt; Details zu Geräten/IPs öffnen sich als Slide-In-Fenster gegenüber vom `Adressraster`, sodass Raster und Tabelle immer auf derselben Höhe starten. APIs und Datenmodell bleiben unberührt |

## Schlank bleiben
Kein Plugin-System, keine Rollen, keine Vorlagen, keine frei baubaren Dashboards, keine Benachrichtigungen. Grenze für neue Laufzeitabhängigkeiten: nur mit Eintrag in der Tabelle oben. Eine Integration, die nach zwei Versionen niemand nutzt, wird entfernt.
