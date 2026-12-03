# Review und Empfehlung

Stand 03.12.2026. Grundlage sind die Auswertung der Quelldateien, die offiziellen Schnittstellen und die Designentwürfe. Kein echtes System wurde abgefragt. Dies ist die Bewertung vor der Umsetzung, sie wurde am 03.12.2026 freigegeben. Stand der Umsetzung: [ROADMAP.md](../ROADMAP.md). Abweichend von der Empfehlung sind Adapter und Module auf Wunsch des Auftraggebers vor dem Lauf gegen die echten Systeme gebaut worden, siehe [ARCHITECTURE.md](ARCHITECTURE.md#entscheidungen), Entscheidung 17.

## Empfehlung: GO WITH CONDITIONS

Das Vorhaben ist machbar und sinnvoll abgegrenzt. Die Bedingungen:

1. **M0 vor den Adaptern.** Lesende Prüfung an deinem UniFi-Gateway und Unraid-Server, bevor ein Adapter entsteht. M1 bis M3 hängen nicht davon ab.
2. **Keine ältere UniFi-API im MVP.** DHCP-Reservierungen kommen einmalig aus dem Import und bleiben danach manuell.
3. **Entscheidung über den UniFi-Key**, weil er nicht auf Lesen beschränkbar ist.
4. **Umfang bleibt beim MVP.** Backup-Jobs und Datenträger erst in 1.1.
5. **Designrichtung freigegeben** (erfüllt am 03.12.2026).

Aus GO wird NO GO, wenn M0 zeigt, dass die Unraid-API Container-Netzdaten nicht vollständig liefert und auch der Docker-Adapter ausscheidet. Dafür gibt es derzeit kein Anzeichen.

## Antworten auf die Review-Fragen

**Technisch sinnvoll?** Ja. Zwei gut dokumentierte, lokale, lesende Schnittstellen und eine überschaubare Datenmenge. Der schwierige Teil ist nicht die Abfrage, sondern die Zuordnung. Deshalb Regeln mit Begründung statt Punktwerten und die Verknüpfung statt Verschmelzung.

**Ersetzt es die Dokumentation?** Den Adressplan vollständig, einschließlich Kommentaren, Markierungen und durchgestrichenen Einträgen. Festplattenliste und Backup-Zeitplan mit den Modulen in 1.1, bis dahin bleiben diese beiden Dateien in Gebrauch. Ein dauerhaft vollständig pflegefreier Ersatz ist nicht möglich, siehe unten.

**Automatisch:** Server, Container mit Adressen, MAC, Netzen, Ports und Oberfläche, VM-Namen und Status, Netzwerkgeräte, verbundene Clients mit Adresse und MAC, angeschlossener Switch oder Access Point, Netze, VLANs, DHCP-Bereiche, online und offline, zuletzt gesehen ab dem ersten Abgleich.

**Manuell:** Kategorie der meisten Clients, Beschreibung, Standort, DHCP-Reservierungen, Switch-Port und WLAN-Name, Adresse nie verbundener Geräte, Betriebssystem und MAC der VMs, Kaufdaten. Der größte Teil davon steht bereits in deiner Tabelle und kommt mit dem Import.

**Grenzen der APIs, nach Wirkung:**
| Grenze | Folge | Umgang |
|---|---|---|
| UniFi nennt keine DHCP-Reservierungen | feste Adressen nicht automatisch | Import, danach von Hand |
| UniFi zeigt nur verbundene Clients | Offline-Geräte erst ab der ersten Sichtung bekannt | Nodus.nx merkt sie sich, Import füllt auf |
| Kein Port, kein WLAN-Name | Spalte „Connection" bleibt dokumentiert | Import, Gerät automatisch |
| Unraid nennt bei VMs nur Name und Status | Adresse nur über Zuordnung | Vorschlag, einmal bestätigen |
| UniFi-Key nicht einschränkbar | Risiko bei Diebstahl | feste GET-Liste, Verschlüsselung, eigenes Konto |
| Duplicati ohne Nur-Lese-Zugang | Passwort gibt vollen Zugriff | feste Anfrageliste, Modul standardmäßig aus |

**Überflüssig:** Topologie ohne Ports bringt wenig, deshalb zuletzt. Hardware-Inventar über Datenträger hinaus nicht. Eigener Netzscan nicht. Hersteller aus der MAC nur als Hinweis: In deinen Daten ist er bei Containern nachweislich unzuverlässig.

**Zu ergänzen:** Schutz der Ersteinrichtung vor fremden Geräten im LAN. Vorsicht bei plötzlichem Massenverschwinden. Positivliste für Container-Labels. Kein Abruf von WLAN-Details, weil sie Passwörter enthalten. Feste MAC für Container in Unraid 7.3. Abweichung zwischen Dokumentation und Beobachtung als eigener Zustand neben dem Konflikt.

**Langfristige Architektur:** Ein Prozess, eine Datei, austauschbare Adapter. Siehe [ARCHITECTURE.md](ARCHITECTURE.md).

**Schlank halten:** acht Bereiche, Module standardmäßig aus, sechs Fragen vor jeder Funktion, keine neue Laufzeitabhängigkeit ohne Eintrag.

**Vorher zu klären:** die Liste in [API_CAPABILITIES.md](API_CAPABILITIES.md#noch-nicht-verifiziert) und die Entscheidungen unten.

## Kritische Sicht je Rolle

| Rolle | Einwand | Antwort |
|---|---|---|
| Architektur | Quelldatensatz plus berechnete Werte ist aufwendiger als ein einfaches Gerät | Ja, aber ohne das sind Trennen und Zurücksetzen nicht verlässlich |
| Rust | Längere Entwicklung als mit Go | Bewusst, siehe Stack-Prüfung. XLSX-Formate sind das größte technische Einzelrisiko und werden vor M3 geklärt |
| Netzwerk | Mit ipvlan ist die Container-Zuordnung in UniFi wertlos | Richtig, dann gilt allein Unraid. M0 stellt fest, was bei dir läuft |
| DevOps | Start als Root für PUID und PGID | Nur bis zum Benutzerwechsel, Alternative mit `--user` ohne jede Capability |
| Sicherheit | Ein Ort für den Plan des Netzes und zwei mächtige Keys | Größtes Restrisiko. Schlüssel lässt sich auslagern, HTTPS wird empfohlen, Grenzen sind benannt |
| QA | Zuordnungsregeln werden sich an echten Daten verändern | Regeln sind rein und einzeln testbar, Prüffälle stehen fest |
| Design | Durchgehende Mono-Schrift braucht mehr Breite, geschriebene Filter muss man lernen | Bewusst gewählt. Notizen und Seiten sind auf 78 Zeichen begrenzt, Filter haben Vorschläge, gespeicherte Ansichten ersetzen das Tippen |
| Produkt | Nutzen hängt an der Erstzuordnung | Deshalb Übernahme der Tabellen vor den Integrationen und eine kurze Prüfliste statt vieler Rückfragen |
| Endanwender | „Ich will nichts mehr pflegen" | Realistisch: einmalig rund eine Stunde prüfen (Schätzung), danach nur neue Geräte benennen |

## Offene Entscheidungen

| Nr. | Frage | Empfehlung |
|---|---|---|
| 1 | Farbschema A oder B für Richtung D? | entschieden: beide wählbar, Standard Theme Nodus (D) mit Erika (A), dazu Theme Strang (A), siehe [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md#themes-und-farbschemata) |
| 2 | Ältere UniFi-API für Reservierungen? | Nein im MVP |
| 3 | UniFi-Key: eigenes Konto? | Ja, mit der kleinsten Rolle, die einen Key anlegen darf (M0) |
| 4 | Duplicati und Zeitplan | Modul in 1.1, Passwort mit fester Anfrageliste; übrige Jobs als eigene Einträge |
| 5 | Festplattenliste | Modul in 1.1 |
| 6 | Ausgeblendete Altblätter | Nicht als Geräte übernehmen |
| 7 | Sprache | Deutsch, Texte so angelegt, dass Englisch folgen kann |
| 8 | Öffentliches Repository und Lizenz? | entschieden: öffentlich auf GitHub, MIT |
| 9 | Name | entschieden: Nodus.nx ([Schreibweise](DESIGN_SYSTEM.md#marke)) |
| 10 | PUID/PGID mit Root-Start oder festes `--user`? | PUID/PGID, `--user` als Alternative |
| 11 | Versionen von Unraid, UniFi Network, Duplicati | bitte nennen |
| 12 | Fachliche Rückfragen zu einzelnen Einträgen | stehen in `work/analysis/SOURCE_ANALYSIS.md` |

## Nächster Schritt
Anbindungen einrichten und die Prüfung laufen lassen (M0), danach die Abnahmen der [ROADMAP](../ROADMAP.md).
