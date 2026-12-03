# Was die Schnittstellen liefern

Grundlage: offizielle Dokumentation, veröffentlichte Schemata und Quelltext der Hersteller, Stand 03.12.2026. Es wurde **noch kein echtes System abgefragt**. Ob eine Anlage liefert, was hier steht, stellt die Prüfung jeder Anbindung fest, siehe [SYNCHRONIZATION.md](SYNCHRONIZATION.md#prüfung-vor-dem-ersten-abgleich).

| Zeichen | Bedeutung |
|---|---|
| **A** | offiziell automatisch lesbar |
| **V** | nur unter Voraussetzungen |
| **E** | über eine ergänzende Schnittstelle |
| **M** | manuell zu pflegen |
| **?** | noch nicht verifiziert |

## Voraussetzungen

| Quelle | Mindestens | Empfohlen | Warum |
|---|---|---|---|
| Unraid | 7.2 (API 4.25) | 7.3 oder neuer (API 4.34) | Host-Schnittstellen ab API 4.32, VLAN-ID ab 4.36 |
| UniFi Network | 9.0 | 10.1 oder neuer | Netze und VLANs ab 10.0.160, DNS-Einträge ab 10.1.84, Hänger in der API behoben ab 11.1.58 |
| Duplicati (optional) | 2.1 | 2.4 | REST-API v1 |
| Docker Engine (optional) | 20.10 | 28 oder neuer | Socket-Proxy davor nötig |

## Matrix

### Host (Unraid)
| Feld | Stand | Quelle und Hinweis |
|---|---|---|
| Servername | A | `info.os.hostname`, `vars.name` |
| Unraid- und API-Version | A | `info.versions.core` |
| Mainboard, System | A | `info.baseboard`, `info.system` |
| Primäre LAN-Adresse | A | `server.lanip` |
| Schnittstellen mit MAC und Adresse | V | `info.networkInterfaces` ab API 4.32, nur die jeweils erste IPv4 und IPv6 |
| VLAN einer Schnittstelle | V | ab API 4.36 |
| Gateway des Hosts | M | liefert fest „unknown", UniFi kennt das Gateway des Netzes |

### Docker-Container (Unraid)
| Feld | Stand | Quelle und Hinweis |
|---|---|---|
| Name, ID, Image, Status, Autostart | A | `docker.containers`, auch gestoppte |
| Netzmodus | A | `hostConfig.networkMode` |
| Netze je Container mit IPv4, IPv6, MAC | A | `networkSettings` (JSON wie Docker) |
| Feste Adresse gestoppter Container | A | `IPAMConfig` im selben JSON |
| Dynamische Adresse gestoppter Container | – | existiert technisch nicht, letzter Stand bleibt sichtbar |
| Ports innen und außen | A | `ports` |
| Labels | A | `labels`, siehe Datenschutz unten |
| Oberfläche | A | aus dem Label `net.unraid.docker.webui`, Platzhalter löst Nodus.nx selbst auf. Das API-Feld `webUiUrl` ist in ausgelieferten Systemen abgeschaltet und setzt bei eigener Adresse die falsche ein |
| Icon, Projekt, Update verfügbar | – | hinter einem Entwicklerschalter, wird nicht verwendet |
| Hostname im Container | E | nur über Docker-Inspect |
| Docker-Netze: Treiber, Subnetz, Elternschnittstelle | A | `docker.networks` |
| macvlan oder ipvlan | A | Treiber des Netzes |

### Virtuelle Maschinen (Unraid)
| Feld | Stand | Quelle und Hinweis |
|---|---|---|
| Name, UUID, Status, Host | A | `vms.domains` |
| MAC, Schnittstellen | M | die API liefert sie nicht |
| IP-Adresse | V | über UniFi, sobald die VM zugeordnet ist. Zuordnung über Namen, Virtualisierungs-Präfix der MAC und gemeinsamen Uplink, immer als Vorschlag |
| Betriebssystem | M | nicht verfügbar |

### Netzwerkgeräte (UniFi)
| Feld | Stand | Quelle und Hinweis |
|---|---|---|
| Sites | A | `/sites` |
| Gateway, Switch, Access Point mit Name, Modell, MAC, IP, Status | A | `/devices` |
| Firmware | V | in der Liste ab 10.0.160, sonst im Detail |
| Uplink zum nächsten Gerät | A | Detailabfrage je Gerät |
| Eigene Ports mit Geschwindigkeit und PoE | A | Liste, ohne Portname und VLAN |
| Seriennummer | M | nicht verfügbar |

### Clients (UniFi)
| Feld | Stand | Quelle und Hinweis |
|---|---|---|
| Verbundene Clients mit MAC und Art (LAN, WLAN, VPN) | A | `/clients` |
| IPv4 | V | Feld ist optional |
| Name | A | ein Feld. Ob Alias oder Hostname, ist nicht dokumentiert: **?** |
| Eigener Alias und Hostname getrennt | E | nur ältere API |
| IPv6 | E | nur ältere API |
| Verbunden mit (Switch oder AP) | A | `uplinkDeviceId` |
| Switch-Port, WLAN-Name | M | E über ältere API |
| VLAN, Netz | A | abgeleitet aus Adresse und Subnetz, ohne Adresse unbekannt |
| Hersteller | V | Ableitung aus dem MAC-Präfix, bei Containern, VMs und privaten MACs unbrauchbar und dann leer |
| Gerätetyp | M | Vorschläge aus Namen möglich, keine verlässliche Quelle |
| Online | A | enthalten in der Liste |
| Offline und bekannt | A | leitet Nodus.nx selbst ab, ab dem ersten Abgleich |
| Zuletzt gesehen | A | eigene Beobachtung von Nodus.nx, nicht rückwirkend |
| Feste IP, DHCP-Reservierung | M | **in keiner untersuchten Version der offiziellen API enthalten**, E über ältere API |

### Netze (UniFi)
| Feld | Stand | Quelle und Hinweis |
|---|---|---|
| Name, VLAN-ID | V | ab 10.0.160 |
| Subnetz, Gateway, DHCP-Bereich, Lease | V | ab 10.0.160, eine Detailabfrage je Netz |
| IPv6-Konfiguration | V | ab 10.0.160 |
| Netze ohne UniFi-Verwaltung | V | nur Name und VLAN |
| Lokale DNS-Einträge | V | ab 10.1.84, als Hinweis auf Hostnamen nutzbar |

### Nur manuell
Kategorie (soweit nicht aus der Objektart), Beschreibung, Standort, Tags, eigene Felder, Geräte ohne Verbindung zu UniFi, Kauf- und Herstelldaten.

### Datenträger (optional, Unraid)
Host, Einbauort, Modell, Serie, Firmware, Größe, Typ, SMART-Status: A. Alter: aus Kauf- oder Herstelldatum berechnet. Drehzahl, Puffer, Kauf- und Herstelldatum, Kommentar: M. Bewusst nicht gelesen wird die Temperatur.

### Backup-Jobs (optional, Duplicati)
| Feld | Stand | Quelle |
|---|---|---|
| Name, Beschreibung, aktiv | A | `GET /api/v1/backups` |
| Zeitplan, Wochentage, letzter Lauf | A | `Schedule` |
| Letztes Ergebnis, Dauer, Größe, Fehler | A | `Metadata` |
| Aufbewahrung | A | erlaubte Einstellungen `keep-versions`, `keep-time`, `retention-policy` |
| Zielart | A | nur das Schema der Ziel-URL, der Rest wird sofort verworfen |
| Läufe davor | – | Duplicati nennt den letzten Lauf und den letzten Fehler. Nodus.nx sammelt sie bei jedem Abgleich, frühere fehlen |
| Jobs außerhalb von Duplicati | M | eigene Einträge im selben Wochenplan |

## Berechtigungen

| Quelle | Benötigt | Einschränkung |
|---|---|---|
| Unraid | `DOCKER:READ_ANY`, `VMS:READ_ANY`, `INFO:READ_ANY`. Nur für Datenträger zusätzlich `ARRAY` und `DISK` lesend | echte Nur-Lese-Keys möglich |
| UniFi | lokaler API-Key aus Network, Integrationen | **Keys sind nicht einschränkbar** und haben die Rechte des anlegenden Kontos. Ob ein Konto mit Nur-Lese-Rolle Keys anlegen kann, ist widersprüchlich dokumentiert: **?** Nodus.nx sendet technisch nur GET |
| Duplicati | Passwort der Oberfläche | **kein Nur-Lese-Zugang vorhanden**. Erlaubte Anfragen: [SECURITY.md](SECURITY.md#ausgangswächter) |
| Docker | Socket-Proxy mit `CONTAINERS`, `NETWORKS`, `INFO`, sonst nichts | kein Zugang nötig, deshalb darf der Proxy nur Nodus.nx antworten |

## Grenzen der Schnittstellen
- **Unraid:** Schemaabfrage ist im Betrieb gesperrt, Nodus.nx erkennt Funktionen durch Probieren einzelner Abfragen. Grenzen: 1.000 Felder, 100 Aliase, Tiefe 20.
- **UniFi:** Seiten mit höchstens 200 Einträgen, größere Angaben werden stillschweigend gekürzt. Keine Ereignisse, nur Abfragen. Die Detailabfrage eines WLANs enthält das Passwort im Klartext, **Nodus.nx ruft sie nie auf**.
- **UniFi TLS:** selbst signiert, der Fingerabdruck kann sich bei Updates ändern. Dann pausiert der Abgleich, bis der neue Fingerabdruck bestätigt ist.
- **Labels und Umgebungsvariablen:** Labels können Geheimnisse enthalten. Nodus.nx speichert nur eine Positivliste (`net.unraid.docker.*`, `com.docker.compose.project`, `com.docker.compose.service`, `org.opencontainers.image.*`). Umgebungsvariablen werden nicht abgefragt.

## Ergänzende Schnittstellen

**Docker-API über Socket-Proxy.** Für Unraid nicht nötig, weil die Unraid-API alle wesentlichen Daten liefert. Für Docker-Hosts ohne Unraid. Gelesen werden Name und System des Hosts, Container mit Image, Status, Ports, Netzen und Adressen sowie Netze mit Treiber, Subnetz und Elternschnittstelle (`GET /info`, `/containers/json`, `/networks`). Ein nur lesend eingehängter Socket ist kein Schutz und wird nicht empfohlen.

**Ältere UniFi-API (undokumentiert).** Liefert DHCP-Reservierungen, getrennte Namen, bekannte Offline-Clients, Port und WLAN.

| | |
|---|---|
| Risiko | nicht unterstützt, gleiche Adresse kann auch schreiben, Antworten enthalten weit mehr als benötigt |
| Kompatibilität | funktioniert nach Berichten mit API-Key bis mindestens 11.0, kann ohne Ankündigung brechen |
| Pflege | mittel, Prüfung nach jedem größeren UniFi-Update |
| Empfehlung | **nicht im MVP.** Reservierungen werden von Hand gepflegt. Nur nach Zustimmung als eigener, standardmäßig ausgeschalteter Adapter mit genau einem GET-Pfad |

## Noch nicht verifiziert
Klärt die eingebaute Prüfung am echten System, bevor dort abgeglichen wird:

1. Installierte Versionen von Unraid, Unraid-API und UniFi Network.
2. UniFi: Enthält `name` eines Clients den Alias oder den Hostnamen? Ändert sich die Client-ID?
3. UniFi: Kann ein Konto mit Nur-Lese-Rolle einen Key anlegen, und wirkt die Einschränkung?
4. UniFi: Erscheinen Container mit eigener Adresse als einzelne Clients (macvlan) oder unter der Host-MAC (ipvlan)?
5. Unraid: Genügen die drei genannten Rechte für alle Abfragen? Vollständigkeit von `networkSettings` bei gestoppten Containern.
6. Unraid: Welche Schnittstellen meldet `networkInterfaces` bei Bond, Bridge und VLAN?
7. Duplicati: Version, und ob alle Jobs über einen Server laufen.
8. Die Hilfeseite von Ubiquiti war beim Abruf gesperrt (403). Grundlage sind daher die veröffentlichten Spezifikationen der Versionen 9.0 bis 11.1.

## Quellen
[Unraid API](https://docs.unraid.net/API/), [unraid/api](https://github.com/unraid/api), [unraid/webgui](https://github.com/unraid/webgui), [UniFi Developer](https://developer.ui.com/), [duplicati/duplicati](https://github.com/duplicati/duplicati), [moby/moby](https://github.com/moby/moby).
