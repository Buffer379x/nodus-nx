# Änderungen

Format nach [Keep a Changelog](https://keepachangelog.com/de/1.1.0/). Versionen ab der ersten installierbaren Ausgabe nach SemVer.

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
