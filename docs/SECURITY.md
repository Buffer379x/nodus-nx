# Sicherheit und Datenschutz

Schutzgut ist ein vollständiger Plan des Heimnetzes samt Zugangsdaten zu Gateway und Server.

Alles hier Beschriebene ist gebaut, soweit nicht als geplant bezeichnet.

## Grundsätze
Lokal, ohne Telemetrie, ohne Cloud, ohne Nachladen aus dem Internet. Schriften und Icons liegen im Binary. Ausgehende Verbindungen gibt es nur zu eingerichteten Integrationen.

## Bedrohungen und Maßnahmen

| Bedrohung | Maßnahme |
|---|---|
| Fremdes Gerät im LAN richtet Nodus.nx vor dem Besitzer ein | Ersteinrichtung nur aus privaten Adressen, nur 60 Minuten nach dem Start und nur, solange kein Konto existiert. Danach Neustart nötig. Nur über IP-Adresse oder lokalen Namen, damit keine Webseite mit umgebogenem DNS-Namen sie auslöst. Nicht über Proxys, die nicht eingetragen sind oder den Absender verschweigen. Eine vor der Einrichtung begonnene Übertragung ersetzt danach nichts mehr, je Zeitpunkt läuft nur eine |
| Passwort raten | Argon2id, mindestens 12 Zeichen. Begrenzung je Adresse (IPv6 je /64) und je Konto mit wachsender Wartezeit, auch bei gleichzeitigen Versuchen. Die Grenze je Konto gilt nicht für Adressen mit bestehender Sitzung, damit niemand die Person aussperrt. Höchstens 16 Passwörter warten auf ihre Prüfung |
| Sitzung stehlen | zufällige Sitzungskennung, nur als Hash gespeichert, Cookie HttpOnly und SameSite=Strict, Secure bei HTTPS, Ablauf 30 Tage, Übersicht und Widerruf |
| CSRF | SameSite, Prüfung von `Origin` und `Sec-Fetch-Site`, Token im Kopf `x-nodus-token` bei jeder Änderung |
| XSS über Gerätenamen und Labels | Ausgabe nur als Text, CSP ohne Inline-Skripte, Links nur `http` und `https` mit `rel="noopener noreferrer"`. Markdown (Seiten) ohne HTML, dort zusätzlich `mailto` und interne Verweise |
| SQL-Injection | nur parametrisierte Abfragen. Tabellennamen im Export stammen aus dem Schema, das jede Wiederherstellung prüft |
| Integrations-URL als Sprungbrett (SSRF) | Ausgangswächter, siehe unten |
| Schreibzugriff auf angebundene Systeme | je Adapter feste Liste aus Methode und Pfad, siehe unten |
| Key in Log, Export oder Antwort | eigener Typ ohne Ausgabe, nie an die Oberfläche zurückgegeben, Tests suchen nach Testschlüsseln in Logs und Exporten |
| Formeln in Exporten | Zellen als Text. In CSV steht jeder Text in Anführungszeichen, vor `=`, `+`, `-`, `@` (auch nach Leerzeichen), Tab oder Zeilenumbruch am Anfang steht ein Apostroph |
| Mitlesen im LAN | HTTPS über Reverse Proxy empfohlen, deutlicher Hinweis bei HTTP. `X-Forwarded-*` nur von eingetragenen Proxys, gelesen von rechts bis zum ersten fremden oder unlesbaren Eintrag |
| Angebundenes System liefert zu viel | höchstens 20 MB je Antwort, 5.000 Datensätze, 64 Schnittstellen je Datensatz, 200 Zeichen je Schlüssel. Mehr wird abgelehnt, nicht gekürzt übernommen |

## Ausgangswächter
- Ziele: private Adressen (RFC 1918, ULA). Weitere Bereiche nur über `NODUS_ALLOWED_TARGETS`. Gesperrt: Loopback, Link-Local, Multicast, Metadatenadressen.
- Der Name wird einmal aufgelöst, geprüft und genau diese Adresse verbunden. Damit hilft auch kein wechselnder DNS-Eintrag.
- **Weiterleitungen werden nicht verfolgt**, Zugangsdaten gehen nur an Schema, Host und Port der Integration.
- Antworten höchstens 20 MB, Fehlertexte und Namen der Gegenstelle erscheinen gekürzt und nie als HTML.

| Adapter | Erlaubt |
|---|---|
| UniFi | `GET` auf `info`, `sites`, `devices`, `devices/{id}`, `clients`, `networks`, `networks/{id}`. Ausdrücklich nicht: WLAN-Details (enthalten Passwörter) |
| Unraid | `POST /graphql` mit fest im Programm hinterlegten Abfragen. Das Wort `mutation` kommt nicht vor, ein Test erzwingt das |
| Duplicati | `POST auth/login`, `GET backups`, `GET systeminfo`. Angemeldet wird je Abgleich neu, der Schlüssel bleibt nur im Arbeitsspeicher. Vom Ziel bleibt die Art, von den Einstellungen nur die Aufbewahrung, in Fehlertexten fällt ab einer URL der Rest der Zeile weg, dazu IP-Adressen, Name mit Port, E-Mail-Adressen und Paare wie `key=wert` |
| Docker | `GET` auf `info`, `containers/json`, `networks`, nur über einen Socket-Proxy, der nichts anderes freigibt |

## TLS
Geprüft wird immer. Bei selbst signierten Zertifikaten zeigt die Prüfung den Fingerabdruck (SHA-256), die Person vergleicht und hinterlegt ihn. Ändert er sich, pausiert der Abgleich mit Hinweis. HTTP ist möglich, wird aber dauerhaft gekennzeichnet. Einen Schalter „nicht prüfen" gibt es nicht.

## Zugangsdaten
XChaCha20-Poly1305, gebunden an Integration, Art, Adresse und Fingerabdruck: wer diese in der Datenbank oder einer Sicherung ändert, macht den Zugang unbrauchbar, statt ihn umzuleiten. Schlüssel: beim ersten Start erzeugt in `/data/secret.key` (Rechte 0600) oder aus `NODUS_SECRET_KEY_FILE`. Beim Start wird geprüft, ob er zu den gespeicherten Daten passt. Passt er nicht, läuft Nodus.nx weiter, meldet es deutlich und bittet um neue Keys. Eine Anbindung mit neuer Adresse verlangt den Zugang erneut, er geht nie ungefragt an ein anderes System.

**Grenze:** Liegen Schlüssel und Datenbank im selben Verzeichnis, schützt das vor versehentlicher Weitergabe der Datenbank, nicht vor jemandem mit Zugriff auf das ganze Verzeichnis oder Root auf dem Host. Wer mehr will, legt den Schlüssel außerhalb ab.

## Sicherungen

| | Inhalt | Integrationen nach Wiederherstellung |
|---|---|---|
| Standard | Datenbank mit Bestand, Einstellungen und Konto (Passwort als Argon2id-Hash), ohne Sitzungen und ohne Zugangsdaten | Keys neu eingeben und prüfen |
| Mit Passwort | zusätzlich Zugangsdaten, verschlüsselt mit einem Schlüssel aus dem Passwort (Argon2id) | nach einer bestandenen Prüfung nutzbar, auch auf neuem Host |

Erstellt mit `VACUUM INTO` im laufenden Betrieb, danach `integrity_check` und Prüfsumme. Automatisch vor jeder Migration und jeder Wiederherstellung. Wiederherstellung prüft Format, Version, Unversehrtheit, bei eigenen Dateien die Prüfsumme, dass es genau ein Konto gibt und dass Tabellen und Auslöser genau denen von Nodus.nx entsprechen, bevor etwas ersetzt wird. Der Schlüssel selbst ist nie Teil einer Sicherung.

## Container
Kein Privileged, kein Docker-Socket, `cap-drop ALL`, schreibgeschütztes Dateisystem außer `/data`, `no-new-privileges`. Rechtewechsel: [UNRAID.md](UNRAID.md#benutzer-und-rechte).

## Offen gelegte Restrisiken
1. Ein UniFi-Key kann mehr als lesen, und ein Duplicati-Passwort gibt vollen Zugriff. Nodus.nx nutzt das nicht, ein Angreifer mit Schlüssel und Datenbank könnte es.
2. Labels werden gefiltert, ein Geheimnis in einem erlaubten Label wäre sichtbar.
3. Ohne HTTPS ist das Anmeldepasswort im LAN mitlesbar.
