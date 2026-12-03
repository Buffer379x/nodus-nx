# Produktkonzept und Anforderungen

## Produkt
Nodus.nx ist ein Infrastructure Inventory mit schlankem IPAM für eine Person, die ihr Heimnetz dokumentiert. Einmal eingerichtet, bleibt die Übersicht ohne regelmäßige Pflege aktuell. Manuelle Eingaben sind dort nötig, wo keine Quelle die Information kennt oder eine persönliche Beschreibung gewünscht ist.

Was Nodus.nx von vorhandenen Werkzeugen unterscheidet:
1. **Herkunft je Feld.** Zu jedem Wert ist sichtbar, welche Quelle ihn liefert, was die anderen sagen und ob er manuell gesetzt wurde.
2. **Ein Gerät, ein Eintrag.** Container, VM, UniFi-Client und Tabellenzeile werden zusammengeführt, unsichere Fälle zur Prüfung vorgelegt, jede Zusammenführung ist umkehrbar.
3. **Vorhandene Tabelle als Ausgangspunkt.** Sie wird einmalig übernommen, ein Import im Produkt ist nicht nötig.

## Produktgrundsatz
Jede Funktion muss diese Fragen bestehen: Verbessert sie die Dokumentation? Verringert sie Handarbeit? Verbessert sie die Übersicht? Ist sie zuverlässig? Ist sie einfach? Ist die Pflege auf Dauer gerechtfertigt? Sonst wird sie nicht gebaut.

## MVP

| Bereich | Umfang |
|---|---|
| Zugang | Ein lokales Konto, Einrichtungsassistent in sieben Schritten (Schritte 2 bis 5 überspringbar) |
| Inventar | Alle Objektarten in einer Liste. Spalten wählen und ordnen, sortieren, filtern, gruppieren, suchen, Ansichten speichern, Mehrfachauswahl, Sammelbearbeitung, IP kopieren, geprüfte Links, Kategorien, Tags, eigene Felder, archivieren |
| Netze | IPv4 und IPv6, CIDR, VLAN, Gateway, Bereiche, Belegungskarte bis /22, Liste für alles andere, Konflikte |
| Integrationen | Unraid und UniFi Network, jeweils mehrere, Verbindungstest mit genauer Diagnose, Einrichtungshilfe |
| Zusammenführung | Stufen, Prüfliste, Trennen, Herkunft und manuelle Werte je Feld |
| Export | XLSX, CSV, JSON, gefiltert und vollständig |
| Verlauf | Nur relevante Änderungen, filterbar, begrenzte Aufbewahrung |
| Übersicht | Kennzahlen, offene Entscheidungen, Netze, neu Erkanntes, Integrationen, letzte Änderungen, einzeln ausblendbar |
| Betrieb | Ein Container, Sicherung und Wiederherstellung, Unraid-Template |

## Module

| Modul | Art | Standard |
|---|---|---|
| Übersicht, Inventar, Netze, Prüfen, Integrationen, Export, Verlauf, Einstellungen, Sicherung | Kern | an |
| Backup-Jobs (Duplicati) | optional, ab 0.5 | aus, beim Anbinden von Duplicati an |
| Datenträger | optional, ab 0.5 | aus |
| Topologie | optional, ab 0.6 | aus |
| Seiten (Markdown) | optional, ab 0.6 | aus |

Ein deaktiviertes Modul verschwindet aus Navigation und Übersicht, startet keine Hintergrundarbeit und keine Abfragen und behält seine Daten. Technisch: Jedes Modul meldet Navigation, Übersichtsbereiche, Aufgaben und API-Pfade zentral an, der Schalter wirkt an dieser einen Stelle.

„Zusätzliche Discovery-Mechanismen" wurde geprüft und zurückgestellt: Ein Netzscan bringt gegenüber UniFi kaum neue Information, braucht aber erweiterte Rechte im Container.

## Abgrenzung
Nicht enthalten: Racks, Verkabelung, Patchpanels, Lizenzen, Tickets, Lebenszyklusverwaltung, Konfiguration von Netz, DHCP, Containern oder VMs, Leistungswerte, SNMP, Alarmierung, Benachrichtigungen, Cloud, KI. Status (online, gestoppt) ist eine dokumentierte Eigenschaft und keine Überwachung.

## Feldzuordnung der vorhandenen Dokumentation
Vollständige Auswertung mit privaten Details: `work/analysis/SOURCE_ANALYSIS.md` (nicht versioniert).

| Feld der Tabelle | Bedeutung | Automatisch | Manuell | Ableitbar | Darstellung | Bei Änderungen |
|---|---|---|---|---|---|---|
| Kategorie | Fachliche Gruppe, nach unten fortgeführt | teils: Container, VM, Server, Netzwerkgerät | ja, frei erweiterbar | aus Objektart | Spalte, Gruppierung | manueller Wert bleibt |
| IP | Adresse oder Bereich | ja | für nie gesehene Geräte | Bereich wird DHCP- oder Reservierungsbereich | Spalte, Karte | neue Adresse wird ergänzt, alte bleibt im Verlauf |
| MAC | Hardwareadresse | ja, für verbundene Geräte und Container, nicht für VMs | wenn unbekannt | Typ (global, privat, virtuell) aus Bits und Präfix | Spalte, Schnittstellen | Wechsel wird geprüft |
| Hostname | Netzname, Endung zeigt LAN oder WLAN | Server ja, Container und Clients nur eingeschränkt | ja | aus Containernamen | Spalte | manueller Wert bleibt |
| Device | Anzeigename | UniFi-Name, Container, VM | ja | – | erste Spalte | manueller Wert bleibt |
| Kommentar | Notiz, teils System oder Version | System nur beim Host | ja | – | Detail, Suche | nie überschrieben |
| VLAN ID, VLAN Name | Netz | ja | ohne UniFi | aus Adresse und Netz | Spalte mit Nummer und Name | folgt dem Netz |
| Connection | Switch-Port oder WLAN-Name | nur das Gerät, nicht Port oder WLAN | ja | – | Schnittstellen | manueller Wert bleibt |
| Durchgestrichen | außer Betrieb | nein | ja | – | archiviert | – |
| Zellfarbe | LAN, WLAN, Bereich | ja | – | Art der Schnittstelle | Schnittstellen | – |
| Alte IP | leer | – | – | künftig aus dem Verlauf | Verlauf | – |
| Frühere Blätter | alter Adressplan | nein | nein | – | optional als Verlaufsnotiz | einmalig |
| Clientliste aus UniFi | Momentaufnahme | ja | nein | – | entfällt, wird laufend ersetzt | – |
| Festplatten | Einbauort, Modell, Serie, Firmware, Kauf, Alter | Modell, Serie, Firmware, Größe, SMART-Status | Kauf- und Herstelldatum, Drehzahl, Puffer, Kommentar | Alter | Modul Datenträger | manueller Wert bleibt |
| Backup-Zeitplan | Job, Zeit, Versionen, Ziele | Duplicati-Jobs | übrige Jobs | – | Modul Backup-Jobs | folgt Duplicati |

Durchsatz, Kanal und Signal aus der Clientliste sind Überwachungswerte und werden nicht übernommen. Links enthielt keine der Dateien.

## Referenz Rackpad
Untersucht wurde Version 1.9.0 (MIT). Es wurde kein Code, Logo oder Bild übernommen.

**Sinnvoll und übernommen als Prinzip:** dichte Tabellen, Status immer mit Text, feste Seitenleiste, Netzliste mit Detail, einheitliche MAC-Schreibweise, Prüfung vor Übernahme unsicherer Funde.

**Bewusst anders:** 17 Navigationspunkte (Nodus.nx: 8), Racks, Ports, Kabel und Überwachung, dauerhaft offene Formulare, Wände aus Filterplättchen, große Kacheln, Großbuchstaben-Etiketten, Lab-Auswahl, Beispieldaten beim ersten Start.

## Nichtfunktionale Ziele
Gemessen am 03.12.2026 mit 1.0.0 auf dem Entwicklungsrechner: amd64, gehärteter Container, erfundene Einträge und Gegenstellen, Zeiten einschließlich HTTP im selben Rechner. Der Datenordner lag dabei im Arbeitsspeicher, auf einem Datenträger sind schreibende Werte langsamer. Auf Unraid ist nicht gemessen.

| Größe | Ziel | Gemessen |
|---|---|---|
| CPU im Leerlauf, Abgleich alle 5 min | unter 0,5 % eines Kerns im Mittel | 0,40 % über 1 h (cgroup), UniFi mit 455 und Unraid mit 46 Datensätzen, einschließlich Healthcheck und täglicher Sicherung |
| Arbeitsspeicher, 500 / 5.000 Einträge | unter 50 / 100 MB nach 24 h | 11 / 24 MB nach dem Befüllen und Abfragen, 13 MB nach 4.032 Abgleichen mit 500 Einträgen. Unverändert 11,5 MB nach 1 h Leerlauf. Nach 24 h nicht gemessen |
| Image, komprimiert | unter 30 MB | 5,8 MB (`docker save`, gzip) |
| Start bis bereit | unter 1 s | 83 bis 128 ms bis Healthcheck, fünf Starts, leere Datenbank |
| Verarbeitung eines Abgleichs mit 500 Datensätzen | unter 1 s | 455 Datensätze von UniFi einschließlich der Antworten der Gegenstelle: 740 bis 856 ms beim ersten Mal, danach in dichter Folge Median 281 ms, p95 438 ms, alle 5 min aus der Ruhe 224 bis 737 ms |
| Liste, 5.000 Einträge, p95 | unter 100 ms Server | 50 bis 61 ms, Blätter zu 1.000 Zeilen. Statusbericht 75 ms |
| Erste Auslieferung der Oberfläche | unter 200 KB gzip | 190 KB einschließlich beider Schriftschnitte, Theme Nodus |
| Datenbank bei 500 Geräten | unter 50 MB im Jahr | 14 Tage nachgestellt (4.032 Abgleiche, je 5 Clients im Wechsel da und weg, 1 neue Adresse): 30 KB je Tag, hochgerechnet rund 11 MB im Jahr |
| Nicht erreichbare Quelle | keine spürbare Verzögerung der Oberfläche | Liste p95 71 ms, während eine stumme Gegenstelle geprüft wird, ohne sie 60 ms. Die Prüfung endet nach 10 s mit Zeitüberschreitung |
