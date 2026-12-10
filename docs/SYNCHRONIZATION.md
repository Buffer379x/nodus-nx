# Abgleich und Zusammenführung

Gebaut in `crates/adapters` (Lesen), `crates/core` (Zuordnung) und `crates/store/src/sync.rs` (Übernehmen). Datenstrukturen: [DATA_MODEL.md](DATA_MODEL.md). Verfügbare Felder: [API_CAPABILITIES.md](API_CAPABILITIES.md).

## Prüfung vor dem ersten Abgleich
Eine Anbindung gleicht erst ab, wenn ihre Prüfung bestanden ist (Entscheidung 17 in [ARCHITECTURE.md](ARCHITECTURE.md#entscheidungen)). Die Prüfung liest mit denselben erlaubten Anfragen, legt nichts an und meldet nur Versionen, Anzahlen und Ja-Nein-Aussagen. Neue Adresse, neuer Zugang oder neues Zertifikat machen sie ungültig, ebenso eine Wiederherstellung.

## Ablauf eines Abgleichs
1. **Sperre:** je Integration höchstens ein Lauf, insgesamt höchstens zwei gleichzeitig. Ein fälliger Lauf während eines laufenden entfällt.
2. **Lesen:** alle Seiten vollständig. Weicht die gelieferte Anzahl von der gemeldeten Gesamtzahl ab, wird einmal neu begonnen, danach gilt der Teilbereich als unvollständig.
3. **Normalisieren:** MAC, Adressen und Namen in einheitliche Form, Positivliste der Felder.
4. **Vergleichen:** Hash je Datensatz. Unverändert heißt: nichts schreiben, nur der Zeitstempel wird höchstens alle 15 Minuten gesammelt nachgetragen. Er gilt nur für Datensätze, die dieser Lauf tatsächlich enthielt, und nur für die Adressen, die dieser Datensatz meldet. Was eine andere Quelle oder ein verschwundener Datensatz zuletzt sah, bleibt so alt, wie es ist.
5. **Zuordnen:** Regeln unten.
6. **Auflösen:** effektive Werte nur für betroffene Einträge neu berechnen.
7. **Schreiben:** eine Transaktion, Verlauf nur für relevante Felder.

| Einstellung | Wert |
|---|---|
| Intervall | 5 min je Integration, 1 min bis 24 h |
| Beim Start | ja, abschaltbar |
| Von Hand | jederzeit, je Integration oder alle |
| Zeitgrenze | 15 s je Anfrage, 60 s je Lauf, 90 s bei UniFi (bekannte Hänger vor 11.1.58), 10 s und 45 s bei der Prüfung |
| Wiederholung | 1, 2, 4, 8 … min bis 60 min, mit Streuung. Bei 401 und 403 sofort 60 min, damit kein Konto gesperrt wird |

Fünf Minuten sind ein guter Standard: Im Heimnetz ändert sich selten etwas, und keine der beiden Quellen bietet verwertbare Ereignisse.

## Verschwinden
| Objekt | Verhalten |
|---|---|
| UniFi-Client | fehlt in zwei vollständigen Läufen: offline. Nach 30 Tagen: nicht beobachtet. Nie automatisch archiviert. Mit zufälliger MAC: nach einem Tag gelöscht, siehe unten |
| UniFi-Gerät | Status der Quelle, sonst wie Client |
| Container | fehlt in drei vollständigen Läufen: wird archiviert (abschaltbar). Taucht er wieder auf, kommt er aus dem Archiv zurück |
| VM | fehlt in drei vollständigen Läufen: nicht beobachtet |

Unvollständige oder fehlgeschlagene Läufe ändern daran nichts und frischen keinen Zeitstempel auf. Fehlen auf einmal mehr als 30 % der Datensätze und mindestens fünf, wartet Nodus.nx zwei weitere Läufe ab und weist darauf hin.

Was ein verschwundener Datensatz meldete, bleibt am Eintrag sichtbar, gilt aber nur noch als **zuletzt gesehen**: Adressen und MACs mit dem Zeitpunkt der letzten Meldung. Sie lösen keinen Konflikt aus und taugen nur als globale MAC noch als Merkmal für die Zuordnung. Taucht der Datensatz wieder auf, ist alles wieder aktuell.

**Aufräumen.** Ein Client mit zufälliger (lokal verwalteter) MAC, der seit mehr als einem Tag fehlt, wird gelöscht. Gezählt wird ab dem Verschwinden, nicht ab der letzten Meldung, ein stehender Abgleich verkürzt die Frist also nicht. Solche MACs vergeben Docker, VMs und Handys neu; nach dem Verschwinden erkennt Nodus.nx daran nichts mehr wieder, und jeder neu erstellte Container hinterließe sonst eine weitere Zeile. Ein automatisch angelegter Eintrag, der dadurch keinen Datensatz mehr hat, wird mit gelöscht, mit Eintrag im Verlauf. Es bleiben: von Hand verbundene oder getrennte Clients, Clients mit globaler MAC, und bei einem Eintrag mit eigenen Angaben, von Hand archiviert oder auf einer Seite verlinkt, der jüngste Datensatz, solange sonst nichts Aktuelles da ist. So erkennt er sein Gerät wieder, wenn es zurückkommt. Das läuft in der stündlichen Pflege. Vor der ersten Bereinigung legt Nodus.nx eine Sicherung an (Art „migration“).

## Zuordnung

### Merkmale

| Merkmal | Stärke |
|---|---|
| Schlüssel derselben Quelle (Geräte-ID, VM-UUID) | eindeutig |
| Containername auf demselben Host | eindeutig, Docker erzwingt Einmaligkeit. Die Container-ID wechselt bei Updates und ist nur Versionsmerkmal |
| Globale MAC | eindeutig, außer sie kommt bei mehreren Geräten vor |
| MAC, die Unraid für genau diesen Container meldet | eindeutig, solange der Container läuft und die Anbindung aktiv ist. Ein Client mit dieser MAC gehört zu diesem Container, auch wenn er vorher woanders verbunden war. Ausnahmen: von Hand verbunden oder getrennt, die MAC ist am bisherigen Eintrag von Hand dokumentiert, mehrere Gäste melden sie, oder ein Host oder Netzwerkgerät meldet sie (ipvlan) |
| Private MAC (zufällig) | schwach. Nicht mehr gemeldet: kein Merkmal, Docker vergibt sie neu |
| MAC der Host-Elternschnittstelle | für Container wertlos (ipvlan) |
| Hostname im selben Netz | mittel |
| Seriennummer einer Disk | eindeutig. Stimmt nur das Ende ab sechs Zeichen überein: hoch |
| Name ohne weiteres | schwach |
| Feste Adresse im selben Netz zusammen mit Namen | hoch |
| Adresse allein | **nie** |

### Stufen

| Stufe | Beispiel | Folge |
|---|---|---|
| eindeutig | gleiche globale MAC | automatisch |
| hoch | Containername und feste Adresse stimmen mit einem dokumentierten Eintrag überein, kein Widerspruch | automatisch, wenn genau ein Kandidat; erscheint im Verlauf |
| mittel | Hostname ähnlich, Virtualisierungs-MAC, gleicher Uplink | Vorschlag unter „Prüfen" |
| schwach | nur Name | kein Vorschlag, außer bei Containern ohne dokumentierten Host |

Ein Widerspruch senkt die Stufe: verschiedene globale MACs am selben Anschluss, verschiedene VLANs, verschiedene Hosts. Zwei Kandidaten auf gleicher Stufe ergeben immer einen Vorschlag.

### Sonderfälle

| Fall | Behandlung |
|---|---|
| Host-Netz | Container zeigt Adresse des Hosts als gemeinsam genutzt, kein eigener Anspruch, kein Konflikt |
| Bridge | interne Adresse, zählt nicht zum LAN. Erreichbar über Host und Port |
| macvlan | eigene MAC und Adresse, Treffer mit UniFi-Client über MAC |
| ipvlan | teilt die Host-MAC. UniFi-Meldungen mit dieser MAC gehören zum Host, Adressen seiner Container werden dabei nicht dem Host zugerechnet |
| Mehrere Netze | eine Schnittstelle je Netz |
| Kein Netz oder `container:x` | ohne Adresse, Verweis auf den anderen Container |
| Gestoppt | feste Adresse bleibt belegt (dokumentiert), dynamische nur als letzter Stand |
| Update | gleicher Name, neues Image, neue ID, ab Docker 28 auch eine neue zufällige MAC: derselbe Eintrag, Änderung im Verlauf. Die Identität ist der Containername auf dem Host, nie die MAC. Der Client mit der neuen MAC kommt zum Container, gleich ob UniFi oder Unraid zuerst abgleicht. Der alte Client bleibt als zuletzt gesehen |
| LAN und WLAN eines Geräts | zwei Schnittstellen. Beide MACs an einem Eintrag dokumentiert: automatisch. Sonst Vorschlag oder von Hand zusammenführen |
| MAC-Wechsel, private MAC | Vorschlag „dasselbe Gerät?" über Name und Netz |
| Neuinstallation | gleiche MAC: derselbe Eintrag, Namensänderung im Verlauf |
| Zwei Hosts, gleicher Containername | getrennt. Umzug: alter verschwindet, neuer erscheint, gleiches Image und gleiche Adresse ergibt Vorschlag |
| Gleiche Subnetze | getrennt durch Routing-Domäne |

### Umkehrbarkeit
Jede Zusammenführung ist eine geänderte Verknüpfung mit Protokoll. Trennen stellt die alten Verknüpfungen her. Manuelle Werte bleiben beim ursprünglichen Eintrag; bei Widerspruch entscheidet die Person vor dem Zusammenführen.

### Einträge aus Beobachtung
Was niemand von Hand ergänzt hat, bleibt beweglich: Findet ein späterer Lauf den richtigen Eintrag, geht der beobachtete darin auf. Sobald etwas von Hand gesetzt ist, bleibt er eigenständig. Getrennt lassen und Lösen werden gemerkt und nicht erneut vorgeschlagen.

### Netze
Gefunden über das Subnetz, wenn es genau einmal vorkommt. Die Quelle füllt nur Lücken (VLAN, Gateway, DHCP-Bereich), fehlende Netze legt sie an.

### Anbindung entfernen
Entweder werden ihre Werte zu manuellen Angaben, oder Einträge, die nur aus ihr bestehen, verschwinden mit ihr.

## IP-Konflikte
Beanspruchen verschiedene Einträge dieselbe Adresse im selben Netz derselben Routing-Domäne, entscheidet der Zustand der Adressen:

| Zustand | Bedeutung |
|---|---|
| beobachtet | Der Datensatz steht im letzten vollständigen Lauf seiner Quelle |
| zuletzt gesehen | Der Datensatz fehlt im letzten vollständigen Lauf, auch schon während der Geduld vor dem Verschwinden. Nur Zusammenhang, nie Konflikt |
| fest eingetragen | Die Quelle nennt eine feste Adresse, die gerade nicht in Betrieb ist, etwa bei einem gestoppten Container |
| dokumentiert | Von Hand eingetragen |

**Gleichzeitig** heißt: Beide Beobachtungen wurden innerhalb des letzten Fensters bestätigt, also höchstens ein Abgleichintervall plus 15 Minuten (Schreibverzögerung der Zeitstempel) plus eine Minute vor jetzt. Maßgeblich ist das längste Intervall der aktiven Anbindungen. Bei fünf Minuten sind das 21 Minuten. Scheitert der Abgleich einer Quelle, altern ihre Bestätigungen, und aus dem Konflikt wird ein Hinweis. Die Anzeige rechnet das spätestens alle fünf Minuten neu.

| Befund | Wann | Anzeige |
|---|---|---|
| Adresskonflikt | Zwei Geräte mit verschiedenen MACs, beide beobachtet und gleichzeitig bestätigt | rot, an Gerät, Netzkarte und unter „Prüfen" |
| Doppelt dokumentiert | Von Hand bei zwei Einträgen eingetragen, nicht dieselbe MAC | rot |
| Möglicher Konflikt | Beide beobachtet, aber nicht gleichzeitig bestätigt. Fest eingetragen bei einem Gerät und beobachtet oder fest eingetragen bei einem anderen. Von Hand als feste Adresse dokumentiert und bei einem anderen Gerät beobachtet | gelb, unter „Prüfen" |
| Doppelter Eintrag | Dieselbe MAC mit derselben Adresse an zwei Einträgen, beide beobachtet: ein Gerät ist zweimal erfasst | gelb, unter „Prüfen". Zusammenführen hilft |

Kein Befund sind: Host-Netz, interne Docker-Adressen, LAN und WLAN desselben Geräts, ipvlan mit Host-MAC, Beobachtungen ohne MAC auf einer Seite, eine dokumentierte DHCP-Adresse, die jetzt ein anderes Gerät hat, und alles, was nur zuletzt gesehen ist: der reguläre Wechsel einer Adresse oder MAC und eine Adresse, die nacheinander an verschiedene Geräte ging. Weicht eine dokumentierte von der beobachteten Adresse desselben Geräts ab, heißt das „Abweichung" und steht am Gerät. Offene Zuordnungen stehen als Frage unter „Prüfen".

Unter „Prüfen" stehen zu jeder Adresse alle Ansprüche, auch vergangene: Gerät, Zustand, MAC, Quelle, letzte Bestätigung und seit wann.

## Nach einem Update
Ändert sich, wie Schnittstellen und Adressen aus den Datensätzen berechnet werden, baut Nodus.nx sie beim ersten Start einmal für alle Einträge neu auf. Vorher legt es eine Sicherung an (Art „migration"). Manuelle Angaben, Notizen, Schlagwörter, eigene Felder und Entscheidungen unter „Prüfen" bleiben unberührt, der Verlauf erhält dafür keine Einträge. Clients, die Unraid oder Docker einem anderen Container zuschreiben, kommen dabei zu diesem, mit Eintrag im Verlauf. Zusammengeführt wird dabei nur, was aus nichts als diesem Client bestand und weder manuelle Angaben noch verknüpfte Sicherungsjobs oder Entscheidungen unter „Prüfen" hatte. Der Neuaufbau ist wiederholbar und läuft auch nach dem Wiederherstellen einer älteren Sicherung.

## Was in den Verlauf kommt
Ja: neu erkannt, zusammengeführt, getrennt, archiviert, beim Aufräumen gelöscht, Name, Adresse, MAC, Netz, Image, Host, Statuswechsel von Servern, VMs, Containern und Netzwerkgeräten, manuelle Änderungen, Angaben zu Netzen, Fehler einer Integration (Beginn und Ende).
Nein: unveränderte Läufe, Zeitstempel, Kommen und Gehen von Clients, Wechsel des Access Points.

## Prüffälle
Automatisierte Tests mit synthetischen Antworten, Grundlage der Abnahme in M4 und M5 (`crates/store/tests/sync.rs`, `crates/adapters`):

Container-Update mit neuer ID und MAC; 44 macvlan-Container mit zufälligen MACs, zehn davon neu erstellt, in beiden Reihenfolgen der Quellen, mit manuellen Angaben; Zeitstempel je Quelle, unvollständiger Lauf; Aufräumen verschwundener Clients mit zufälliger MAC, feste MAC und Eintrag mit eigenen Angaben bleiben; echte Konflikte bleiben, nacheinander vergebene Adresse nicht; Container in zwei Netzen; Neuaufbau einer Datenbank aus 1.0.0; gleicher Containername auf zwei Hosts; Host-Netz mit fünf Containern ohne Konflikt; ipvlan-Netz mit zehn Containern und einer MAC; macvlan-Container in UniFi; gestoppter Container mit fester Adresse; DHCP-Wechsel; zwei Geräte tauschen Adressen; Gerät mit LAN und WLAN; private MAC wechselt dreimal; dokumentierte Doppelzeile mit gleicher MAC; abgeschnittene zweite Seite; Gesamtzahl ändert sich während des Lesens; 401, 403, 429, 500, HTML statt JSON, leere Liste; 60 % der Clients fehlen; Zusammenführen, manueller Wert, Trennen; Fingerabdruck geändert; Neustart mitten im Abgleich.
