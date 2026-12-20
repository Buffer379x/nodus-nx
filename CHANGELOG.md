# Änderungen

Format nach [Keep a Changelog](https://keepachangelog.com/de/1.1.0/). Versionen ab der ersten installierbaren Ausgabe nach SemVer.

## 1.1.9 (20.12.2026)

### Hinzugefügt
- **Neue Navigationsgruppe „Datenträger“ und Seite „SMART Tests“:** Ist das Modul *Datenträger* aktiv, zeigt die Seitenleiste eine eigene Gruppe **Datenträger** mit den Unterseiten **Datenträger** (verschoben aus *Module*) und **SMART Tests**. Die Matrix-Tabelle zeigt alle Disks als Spalten mit festen Kopfzeilen (`Typ`, `Bezeichnung`, `Größe`, farbigem `Alter`) und je dokumentiertem Testlauf (`+ Test`) Datum (`dd.mm.yyyy`), Testart, Ergebnis (`OK`, `Warnung`, `Fehler`, `–`) und optionalem Kommentar. Über das **`i`**-Symbol öffnen sich Details mit **Bearbeiten**, **Archivieren / Wiederherstellen** und **Löschen** (Migration `0010_smart_tests.sql`).

### Geändert
- **Seite „Backup-Jobs“:** Die beiden Boxen (`.sec`) entfallen; *Wochenplan* und *Jobs* werden wie bei *VLAN* und *Datenträger* als flache Tabellen über die volle Breite dargestellt. Der Button **`+ Job`** ist jetzt farbig (`btn pri`).
- **EU-Datumsformat `dd.mm.yyyy`:** Im SMART-Test-Dialog, in den Platzhaltern für Datenträger sowie im Feld *Zuletzt zurückgespielt* von Backup-Jobs wird `dd.mm.yyyy` verwendet (das Backend nimmt für Backup-Jobs `dd.mm.yyyy` und weiterhin ISO `JJJJ-MM-TT` entgegen).

### Entfernt
- **Modul „Topologie“:** Seite, Route (`/topology`), Navigation, Paletteneintrag, Modulschalter und ungenutztes Icon entfernt.

## 1.1.8 (20.12.2026)

### Geändert
- **Seite „Datenträger“:** Erste Spalte heißt jetzt **Bezeichnung** (ohne Link zur Detailseite). Ein Zeilenklick öffnet keine Details mehr; statt des Bearbeiten-Symbols öffnet rechts ein **`i`**-Symbol das Detailfenster wie in den VLAN-Tabellen. Bei **Update = ja** steht schlichter gelb/oranger Text statt einer Pill.
- **Freitext-Datum bei Datenträgern:** `Herstellungsdatum` und `Kaufdatum` akzeptieren jetzt freien Text (z. B. `15.05.2023`, `06/2024`, `ca. 2021`). Wenn ein Jahr erkennbar ist, wird das Alter weiter automatisch berechnet; ISO-Daten (`JJJJ-MM-TT`) werden als `TT.MM.JJJJ` angezeigt.
- **Schriftarten im Detailfenster angeglichen:** Technische Werte (`Hostname`, `Seriennummer`, `Firmware`, `Image`, `MAC`) nutzen weiter Monospace, während Quellen-Zusätze (`· Unraid`, `· manuell` usw.) und Texte wie `(privat)` / `ohne MAC` einheitlich die normale Oberflächenschrift nutzen.
- **Farbe „ohne“ entfernt:** Im Farbwähler von Tags und Adressbereichen entfällt „ohne“; Standard ist immer die erste Farbe (**Grau**). Bestehende Einträge ohne Farbe werden per Migration [0009_default_color.sql](crates/store/migrations/0009_default_color.sql) auf Grau (`0`) gesetzt.
- **Docker-/Container-Maske angeglichen:** Die Felder `Image`, `Netzmodus` und `Ports` entfallen in der Bearbeiten-Maske, sodass sie den übrigen VLAN-Einträgen entspricht (Anzeige in den Details bleibt erhalten).

### Hinzugefügt
- **Farbige Altersstufen und Datenträger-Einstellungen:** Auf *Einstellungen → Module* öffnet sich direkt unterhalb von **Datenträger** (nur wenn das Modul aktiv ist) ein eigener Einstellungsbereich für die drei Altersstufen (**Grün**, **Gelb ab**, **Rot ab** in Jahren, Standard 3 / 5 Jahre). Text und Balken auf der Seite *Datenträger* sowie die Altersangabe im Detailfenster färben sich entsprechend ein.

## 1.1.7 (19.12.2026)

### Geändert
- **Eigene Felder & Kategorie aus der Oberfläche entfernt:** Der Einstellungs-Tab heißt jetzt nur noch **Tags** (ohne Kategorien und eigene Felder). Die Tag-Kacheln sind auf `minmax(254px, 1fr)` verbreitert, sodass alle 9 Farben sauber auf einer Zeile stehen. Bestehende Datenbankwerte bleiben beim Upgrade erhalten (gleichnamige Disk-Felder werden migriert).
- **Eigene Eingabemaske für Datenträger:** Getrennt von der VLAN-Gerätemaske (`DiskForm.svelte`) mit allen festen Feldern der Festplatten-Vorlage (`Slot / Name`, `Host`, `Bay`, `Tags`, `Hersteller`, `Modell`, `Typ`, `Größe`, `Anschluss`, `RPM`, `Puffer`, `Seriennummer`, `Firmware`, `Firmware-Update`, `Herstellungsdatum`, `Kaufdatum`, `Kommentar`).
- **Seite „Datenträger“ aufgeräumt:** Der Button **„Disks abfragen“** entfällt dort (bleibt in *Einstellungen → Anbindungen*). Die Tabelle nutzt kompakte Spaltenabstände (`table-layout: auto`) und die festen Disk-Felder.

### Hinzugefügt
- **Wahl bei abweichenden Quellwerten („Behalten“ / „Übernehmen“):** Meldet eine Abfrage (z. B. Unraid-Disk-Abfrage, UniFi, Docker) einen anderen Wert als den manuell gepflegten, wird nichts automatisch überschrieben. Im Detailfenster und im Bearbeiten-Dialog (sowohl für **Datenträger** als auch für **VLAN-Einträge**) lässt sich je Feld wählen: **Behalten** (manueller Wert bleibt, Abweichung wird für diesen Quellwert bestätigt) oder **Übernehmen** (Quellwert gilt fortan).

### Behoben
- **Theme „Strang“ (hell) auf Tabellen mit fixierter erster Spalte:** Kopfzeile und erste Spalte von `.grp-t` (z. B. Datenträger) nutzen jetzt `var(--page)` statt `var(--bg)`, sodass keine weiße Fläche mehr entsteht.

## 1.1.6 (19.12.2026)

### Geändert
- **Adressraster-Filter im Dropdown:** Der Hinweis `10/Zeile` und die Bereichsleiste über den IP-Blöcken entfallen; ein **`Bereiche`**-Button im Rasterkopf öffnet die Filterung als Popover. Die IP-Blöcke beginnen dadurch in jedem VLAN unabhängig von der Anzahl der Bereiche an derselben Position.
- **Raster-Legende sauber tabellarisch:** Alle Einträge (inkl. `nicht beobachtet`) sitzen in einer einheitlichen Spaltenstruktur mit rechtsbündigen Zahlen untereinander statt über die ganze Zeilenbreite gestreckt.
- **Adressbereichs-Köpfe in VLAN-Tabellen (Variante C mit Farbverlauf):** Jeder Bereich zeigt einen ruhigen Gruppenkopf mit Art-Pill, vollem IP-Bereich, Adressanzahl, Zählung und Mini-Belegungsbalken. Der linke Bereich des Gruppenkopfs und der zugehörigen IP-Zellen trägt einen weichen Farbverlauf in der Bereichsfarbe ins neutrale Grau.

## 1.1.5 (19.12.2026)

### Geändert
- **VLAN-Tabellen:** Ein Klick auf eine Zeile wählt sie nur noch aus; das Detailfenster öffnet sich über das kleine Info-Symbol (`i`) oder per **`Enter`**.
- **„IP kopieren“ entfernt:** Die Kopieren-Buttons in VLAN-Tabellenzeilen, am Kopf des `Adressraster` und im Detailfenster entfallen.
- **Spalte „Tags“ ergänzt:** Sowohl VLAN-Tabellen als auch das **Dashboard** zeigen die Tags eines Eintrags als farbige Chips (im Dashboard auch durchsuchbar). Beim Anlegen und Bearbeiten von Einträgen heißt das Feld jetzt **Tags** statt „Schlagwörter“ (ebenso im Export und in der Filterbeschreibung).
- **Kompaktere MAC-Spalte:** Der Hinweis `+1` hinter MAC-Adressen bei mehreren Schnittstellen auf derselben IP entfällt in den VLAN-Tabellen; zusätzliche MACs stehen weiterhin vollständig in den Details.

### Behoben
- **Tastaturnavigation mit Pfeiltasten (`↑` / `↓`):** `j` und `k` sind entfernt. In Listen navigieren jetzt durchgehend **`↑`** / **`↓`**, im geöffneten `Adressraster` alle vier Pfeiltasten. Nach dem Schließen des Rasters per **`m`** (oder Verlassen per **`Esc`**) funktioniert das Navigieren in der Liste wieder sofort.

## 1.1.4 (19.12.2026)

### Behoben
- **Fokusfalle im Adressraster (`m` / `Esc`):** Innerhalb des `Adressraster` schließt **`m`** das Raster wieder und setzt den Fokus zurück auf die zugehörige Tabellenzeile (bzw. `#main`); **`Esc`** kehrt bei geschlossenem Detailfenster ebenfalls zurück zur Liste.
- **Doppelte macvlan-Zeilen auf derselben IP:** Melden Unraid/Docker (z. B. `br0.x`) und UniFi (`LAN`) für denselben Container zwei unterschiedliche MACs auf derselben Adresse, fassen VLAN-Tabellen und Dashboard sie zu einer Zeile zusammen (bevorzugt die spezifische Schnittstelle). Zusätzliche MACs erscheinen als dezentes `+1` mit Tooltip und bleiben im Detailfenster vollständig einsehbar; Konflikte zwischen verschiedenen Einträgen und manuelle Schnittstellen bleiben unangetastet.

### Geändert
- **Seitenleiste-Fußbereich:** **`Einstellungen`** steht als breiter gerahmter Button mit Icon und Beschriftung links vor den beiden quadratisch gerahmten Schaltern **`Dunkel`** und **`Hell`** in gleicher Höhe; der aktive Zustand ist farblich hervorgehoben.
- **Vollständige IP in VLAN-Tabellen:** Die Spalte **IP** zeigt auch bei geöffnetem `Adressraster` die komplette IP-Adresse (gedämpftes Präfix, betontes letztes Oktett) wie im Dashboard.

## 1.1.3 (19.12.2026)

### Geändert
- **Einstellungen in voller Breite:** Inhalte unter den Einstellungs-Tabs nutzen jetzt die gesamte Seitenbreite wie die Hauptseiten.
- **Einstellungen neu aufgeteilt:** Der bisherige Tab „Bereiche & Tags“ ist getrennt in **VLANs** (VLANs und Adressbereiche) und **Felder & Tags** (Tags, Kategorien, eigene Felder). Im Tab **Module** entfällt die Tabelle „Immer dabei“.
- **Einheitliche Hinzufügen-Buttons:** Alle Hinzufügen-Aktionen für VLANs, Adressbereiche, Tags, Kategorien und eigene Felder nutzen denselben primären Button **`+ Hinzufügen`**.
- **Tags ohne Farbtext:** In den Einstellungen entfällt der Farbname als Text hinter den Farbpunkten auch bei den Tags.
- **Tastenkürzel bereinigt und repariert:** Redundantes `/` entfällt (Suche ausschließlich per **`Strg K`**), ebenso nicht mehr genutzte Kürzel (`g u`, `x`). `Enter` auf gewählten Zeilen öffnet überall das Detailfenster, `m` auf VLAN-Seiten öffnet bei Bedarf das `Adressraster` und fokussiert die gewählte Zelle.

## 1.1.2 (19.12.2026)

### Geändert
- **VLAN-Seiten aufgeräumt:** Der Button `Details` oben rechts entfällt (Details öffnen sich weiter über das Icon je Zeile sowie beim Klick auf eine Adresse/Zeile). Der entfernte Button „Verlauf ein- und ausblenden“ entfällt ebenfalls.
- **Umbenennung „Netze“ → „VLANs“:** Seitenleiste, Modulübersicht, Palette, Tastenübersicht, Dashboard-Spalte und `Einstellungen → Bereiche & Tags` verwenden durchgängig **VLANs**.
- **`+ Eintrag` verschoben und vereinheitlicht:** Der Button `+ Eintrag` wandert aus dem Menü-Fußbereich in die Kopfzeile der VLAN-Seiten (dort, wo vorher `Details` saß). Im IP-Detailfenster heißt der Button ebenfalls kurz `+ Eintrag`.
- **Einstellungen:** Der Tab **Allgemein** steht an erster Stelle (und ist Standard beim Öffnen von `#/einstellungen`).
- **Visuelle Farbauswahl im Dialog:** Beim Anlegen und Bearbeiten von Adressbereichen und Tags wählt man die Farbe direkt über sichtbare Farbpunkte (inkl. `ohne`) statt per Textliste. In der Bereichsliste entfällt der Farbname als Text hinter den Farbpunkten.

## 1.1.1 (19.12.2026)

### Geändert
- **Dashboard ersetzt Statusbericht & Alle Netze:** Der bisherige „Statusbericht“ heißt jetzt **Dashboard** (`#/dashboard`) und zeigt die VLAN-Karten sowie die kompakte Übersichtstabelle der vergebenen IP-Adressen mit seitlicher Bereichs-Farbmarkierung (`3px` links wie auf den Netzseiten). Der Button `+ Netz` entfällt auf der Hauptseite; Netze und Adressbereiche werden ausschließlich über **Einstellungen → Bereiche & Tags** gepflegt.
- **Schlankere Navigation:** Die Seiten „Alle Netze“ und „Inventar“, der Menüpunkt „Hosts“ (samt Server-Untereinträgen) sowie das Aufklappen einzelner Einträge/IPs unter „Netze“ entfallen.
- **Slide-In-Detailfenster statt einzelner Geräteseite:** Ein Klick auf ein Gerät oder einen IP-Eintrag öffnet die Details als Slide-In-Fenster auf der gegenüberliegenden Seite des `Adressraster` (gleiche 160-ms-Animation). Auf Netzseiten entfallen `+ Bereich`, `Bearbeiten`, `Löschen` sowie `Hoch`/`Runter`; stattdessen schaltet der Button **Details** neben **Raster** das Fenster um.
- **Raster und Tabelle auf gleicher Höhe:** Die bisherige Box über der Netztabelle entfällt; Schnellaktionen stehen als kompakte Icons direkt in der Zeile bzw. am Rasterkopf. `Adressraster` und Tabelle beginnen immer auf exakt derselben Höhe.
- **Bereiche auf Netzseiten nur lesend:** DHCP- und eigene Adressbereiche lassen sich auf Netzseiten nicht mehr direkt ändern oder entfernen; die Pflege erfolgt einheitlich in **Einstellungen → Bereiche & Tags**.
- **Versionsnummer in der Statusleiste:** Ganz unten in der Statusleiste steht die laufende Version (z. B. `v1.1.1`).

## 1.1.0 (18.12.2026)

### Hinzugefügt
- **Seite „Alle Netze“ (`#/netze`):** steht als erster Eintrag unter „Netze“ und zeigt alle VLANs als Karten sowie darunter eine kompakte, durchsuchbare Übersichtstabelle aller aktuell vergebenen IP-Adressen (`IP`, `Netz`, `Gerät`, `Hostname`, `Status`).
- **10er-Adressraster neben der Netztabelle:** zeigt 10 Adressen je Zeile, wahlweise links oder rechts neben der Tabelle (`Einstellungen → Darstellung`). Ein Button in der Kopfzeile blendet das Raster mit einer 160-ms-Slide-Animation ein und aus. Abweichende und zuletzt gesehene Adressen haben eine eigene schraffierte Darstellung mit Punktmarkierung (getrennt vom gestrichelten Archiv-Zustand).
- **Kuratierte Farben für Adressbereiche und Tags:** feste, kontrastgeprüfte 9-Farben-Auswahl in beiden Farbschemata (`Erika` und `Blaupause`, jeweils dunkel und hell). Auswahl über Farbpunkte (mit Textname) direkt unter `Einstellungen → Bereiche & Tags`.
- **Vollständige Strukturverwaltung unter `Einstellungen → Bereiche & Tags`:** Netze (VLANs), Adressbereiche (Einteilungen je Netz) und Tags lassen sich anlegen, bearbeiten und entfernen, ohne eingetragene Geräte zu löschen. Kategorien und eigene Felder bleiben darunter erhalten.
- **Einstellungen als Tabs über Zahnrad-Button:** Ein einzelnes Zahnrad-Symbol unten in der Seitenleiste öffnet `Einstellungen` mit einer übersichtlichen Tab-Leiste (`Darstellung`, `Bereiche & Tags`, `Anbindungen`, `Allgemein`, `Module`, `Export`, `Sicherung`, `Sicherheit`).

### Geändert
- **Schlankere Seitenleiste:** Keine freien IP-Zahlen neben den Netzen (nur noch Zähler bei offenen Konflikten/Hinweisen). Der Zusatz „manuell“ hinter „Datenträger“ entfällt; das Modul erscheint weiterhin nur, wenn es aktiviert ist.
- **Klarere Netztabelle:** Spalte „Verbindung / Uplink“ entfällt in der Standard-Netztabelle zugunsten von `IP`, `Objekt`, `Hostname`, `MAC`, `Status` und `Quelle`. Tastaturnavigation im 10er-Raster nutzt `±1` / `±10`.
- **Unraid-Datenträger nur manuell nach Bestätigung:** Das automatische und regelmäßige Lesen von Disks und SMART-Werten entfällt vollständig (auch bei „Jetzt abgleichen“, in der Prüfung M0 und bei Altlasten in den Optionen), damit schlafende Festplatten im Ruhemodus bleiben. Abfragen laufen ausschließlich über den eigenen Endpunkt `POST /api/v1/integrations/{id}/disks` nach expliziter Bestätigung mit Warnhinweis (in `Anbindungen` und unter `Datenträger`).
- **Direkte Pflege von Datenträgern:** Disks lassen sich unter `Datenträger` direkt manuell anlegen (`+ Disk`) und zeilenweise bearbeiten (Stift-Symbol). Manuelle Werte werden durch spätere einmalige Abfragen nie überschrieben. Das Dialogformular blendet für Disks leere netz- und containerbezogene Felder aus und nennt `Host` eindeutig „Eingebaut in“.
- **Einheitliche Begriffe:** „Adressraster“, „Adressbereiche“, „nur eingetragen“, „nicht beobachtet“ (nie „frei“) gemäß [docs/DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md).

### Update
Migration 0007 ergänzt eine optionale Spalte `color` (Index `0` bis `8`) an `ip_range` und `tag`. Nodus.nx sichert die Datenbank vorher automatisch; bestehende Daten bleiben unverändert.

## 1.0.2 (10.12.2026)

### Behoben
- Neu erstellte Container mit zufälliger MAC sammelten ihre früheren UniFi-Clients als zusätzliche Zeilen derselben Adresse. Aus der Zeit vor 1.0.1 blieben solche Clients außerdem als eigene Einträge stehen.
- Ein von Hand archivierter Eintrag, den vorher die Quelle archiviert hatte, galt weiter als von der Quelle archiviert und kam mit ihr zurück.

### Geändert
- Clients mit zufälliger MAC, die seit mehr als einem Tag fehlen, werden gelöscht, automatisch angelegte Einträge, die dadurch leer werden, ebenso. Es bleiben von Hand verbundene oder getrennte Clients, globale MACs, und Einträge mit eigenen Angaben, von Hand archiviert oder auf einer Seite verlinkt. Regel: [SYNCHRONIZATION.md](docs/SYNCHRONIZATION.md#verschwinden).

### Update
Migration 0006 merkt sich, seit wann ein Datensatz fehlt; Nodus.nx sichert vorher die Datenbank. Direkt nach dem Start räumt es einmal auf. Nichts einzurichten.

## 1.0.1 (07.12.2026)

### Behoben
- Falsche Adresskonflikte, vor allem bei macvlan-Containern: Was eine Quelle nicht mehr meldet, gilt jetzt als zuletzt gesehen und löst keinen Konflikt mehr aus.
- Zeitstempel werden nur noch für Datensätze nachgetragen, die ein Lauf tatsächlich enthielt, und nur an den Adressen, die dieser Datensatz meldet. Bisher hielt etwa Unraid eine alte UniFi-Beobachtung desselben Containers künstlich aktuell, und ein unvollständiger Lauf frischte auch Fehlendes auf.
- Ein Konflikt braucht zwei Beobachtungen, die im selben Zeitraum bestätigt wurden. Der Zeitraum richtet sich nach dem Abgleichintervall statt nach festen 24 Stunden.
- Container, deren MAC sich bei einem Update ändert (zufällige MACs ab Docker 28), bekommen ihren neuen UniFi-Client unabhängig davon, welche Quelle zuerst abgleicht. Bisher konnte dabei ein doppelter Eintrag entstehen.
- Neue Zeitstempel aktualisieren die Anzeige.

### Geändert
- Unter „Prüfen" stehen zu jeder Adresse alle Ansprüche mit Zustand, MAC, Quelle, letzter Bestätigung und Grund. Rot sind nur noch gleichzeitige Konflikte und doppelte Dokumentation. Gelbe Hinweise: möglicher Konflikt, etwa mit der festen Adresse eines gestoppten Containers, und doppelt erfasste Geräte.
- Adressen haben vier Zustände: beobachtet, zuletzt gesehen, fest eingetragen, dokumentiert.

### Update
Beim ersten Start sichert Nodus.nx die Datenbank und berechnet Schnittstellen und Adressen aller Einträge einmal neu. Manuelle Angaben bleiben, eine neue Einrichtung ist nicht nötig. Spätestens nach je einem vollständigen Lauf jeder Anbindung sind falsche Konflikte verschwunden. Ablauf: [SYNCHRONIZATION.md](docs/SYNCHRONIZATION.md#nach-einem-update).

## 1.0.0 (03.12.2026)

### Hinzugefügt
- Vorlage für Unraid (`unraid/nodus-nx.xml`).
- Image auf GitHub (`ghcr.io/buffer379x/nodus-nx`) und Release mit Image, Vorlage und Prüfsummen.
- Lizenz MIT. Lizenztexte aller enthaltenen Teile liegen unter `LICENSES/` und im Image unter `/licenses`.

### Sicherheit
Ergebnis der Sicherheitsprüfung, jeder Punkt mit Test, soweit prüfbar:
- Eine vor der Einrichtung begonnene Wiederherstellung kann eine inzwischen eingerichtete Instanz nicht mehr ersetzen. Übertragungen haben eine Frist und getrennte Dateien.
- Einrichtung nur über IP-Adresse oder lokalen Namen und nicht über unbekannte Proxys.
- Gleichzeitige Anmeldeversuche umgehen die Wartezeit nicht mehr, und Fremde können ein Konto nicht mehr aussperren.
- Zugänge sind an Art, Adresse und Fingerabdruck der Anbindung gebunden. Vorhandene werden beim Start umgestellt.
- Wiederherstellung lehnt fremde Tabellen, Auslöser, weitere Konten und eine falsche Prüfsumme ab. Hoch- und Herunterladen brauchen keinen Arbeitsspeicher in Dateigröße mehr.
- Grenzen für das, was ein angebundenes System liefern darf.
- Fehlertexte von Duplicati werden strenger bereinigt, Texte in CSV stehen immer in Anführungszeichen.
- Beim Start wird gemeldet, wenn der Schlüssel nicht zu den Zugängen passt. `X-Forwarded-For` wird strenger gelesen.

### Geändert
- Die Adressen eines Netzes werden schneller berechnet.

## 0.6.0 (03.12.2026)

### Hinzugefügt
- Modul Topologie: Uplinks vom Gateway bis zu Containern und VMs als Plan und als Baum, dazu alles ohne bekannten Uplink.
- Modul Seiten: Anleitungen in Markdown mit Vorschau, Häkchen und Links auf Geräte. Verlinkte Seiten erscheinen auf der Geräteseite, in der Suche und im Export.
- Angefangener Text einer Seite bleibt erhalten, bis er gespeichert oder verworfen wird. Wurde die Seite inzwischen woanders geändert, wird nichts überschrieben.

## 0.5.0 (03.12.2026)

### Hinzugefügt
- Modul Backup-Jobs: Wochenplan, Ergebnisse und Läufe aus Duplicati, dazu eigene Jobs, Zweitkopie, Rückspielprobe und Verknüpfung mit Geräten. Auch im Statusbericht, auf der Geräteseite, in der Suche und im Export.
- Modul Datenträger: alle Disks aller Hosts mit Größe, Alter und SMART. Alter und Summe erscheinen auch unter den Disks eines Hosts.
- Anbindungen Duplicati und Docker (über Socket-Proxy), nur lesend.

### Geändert
- In breiten Listen bleibt die Spalte mit dem Namen beim Scrollen stehen.

## 0.4.0 (03.12.2026)

Enthält den Stand 0.3, der nicht einzeln ausgegeben wurde.

### Hinzugefügt
- Anbindungen mit Prüfung vor dem ersten Abgleich, verschlüsselten Zugangsdaten, Ausgangswächter und Fingerabdruck für eigene Zertifikate.
- Unraid: Host, Container, VMs, Docker-Netze und auf Wunsch Disks, nur lesend.
- UniFi: Netzwerkgeräte, Clients, Netze und DHCP-Bereiche, nur lesend über die offizielle Integration API.
- Abgleich mit Zuordnung zu vorhandenen Einträgen, Abweichungen, Archivieren verschwundener Container und Protokoll.
- Zusammenführen und Trennen von Einträgen, umkehrbar. Vorschläge und gestörte Anbindungen unter „Prüfen“.
- Sicherung mit Zugangsdaten, geschützt durch ein eigenes Passwort.
- Datensätze je Quelle auf der Geräteseite.
- Eigene Übersicht für Container, VMs, Disks und Weitere eines Hosts, sortierbar und durchsuchbar.
- Reihenfolge der gespeicherten Ansichten: ziehen, Alt und Pfeil oder über „Ansichten ordnen“.

### Geändert
- Verlauf ist ausgeblendet und öffnet sich mit `h` oder dem Uhr-Symbol am rechten Rand, jeweils zum Inhalt der Seite. Geräteseite, Inspektor und Statusbericht zeigen ihn nicht mehr dauerhaft.
- Suchfeld steht oben rechts statt in der Navigation.
- Der Reiter im Browser heißt immer „Nodus.nx“.
- Disks finden ihren Datensatz auch, wenn nur das Ende der Seriennummer dokumentiert ist.
- Quelle „Docker“ statt der nicht gebauten Quelle „Import“.

### Behoben
- Löschen von Einträgen mit vielen Verknüpfungen scheiterte im schreibgeschützten Container.
- Aktionen in der Kopfzeile laufen bei schmalem Arbeitsbereich nicht mehr über den Rand.

## 0.2.0 (03.12.2026)

### Hinzugefügt
- Export nach XLSX, CSV und JSON: die aktuelle Ansicht aus dem Inventar, die gesamte Dokumentation und der Verlauf aus den Einstellungen.
- Art „Disk“ mit eigener Gruppe „Disks“ unter dem Host, auf der Geräteseite und im Statusbericht.

## 0.1.0 (03.12.2026)

### Hinzugefügt
- Analyse der vorhandenen Dokumentation, der Unraid-, UniFi- und Duplicati-Schnittstellen und von Rackpad als Referenz.
- Produktkonzept, Architektur, Datenmodell, Abgleich-, Import- und Sicherheitskonzept.
- Drei Designrichtungen, eine davon als vollständig klickbare Vorschau.
- Logo, App-Icon, Favicon und Unraid-Icon als Entwurf zu Richtung A.
- Designrichtung D: Aufbau und Schrift aus C ohne Reiter, Zeichen aus B, Farbschemata A und B mit Vergleichsansicht, Einstellungen mit Modulschaltern, gefüllte Module Backup-Jobs, Datenträger, Topologie und Seiten, dazu Verlauf, Import und Export.

- M1: Server in Rust mit eingebetteter Oberfläche, Ersteinrichtung, Anmeldung mit Sitzungen, Rechteprüfung beim Start, Datenbank mit Migrationen, Sicherung und Wiederherstellung, Containerbild.
- M2: Inventar mit geschriebenem Filter, Gruppen, Ansichten, Spaltenwahl, Mehrfachauswahl und Rücknahme, Netze mit Adressraster und Bereichen, Geräteseite mit Wert je Quelle, eigene Felder, Adresskonflikte, Verlauf, Suche mit Strg K.
- Themes Nodus (Standard) und Strang, Farbschemata Erika (Standard) und Blaupause, wählbar in den Einstellungen. Auf der Hauptseite nur Hell und Dunkel. Weitere Themes und Schemata sind ohne Änderung an anderer Stelle möglich.
- Eigene Felder als Spalten im Inventar und im Inspektor.

### Geändert
- Logo und Schriftzug sind in jedem Theme gleich.
- Import als Produktfunktion entfällt, M3 umfasst nur noch den Export.
- Icons und Logo mit dem Zeichen aus Richtung B.
- Name: Nodus.nx statt NODUS, technisch `nodus-nx`.
