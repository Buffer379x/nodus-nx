# Unraid

Grundlagen und Variablen: [INSTALLATION.md](INSTALLATION.md). Auf einem Unraid-Server ist beides noch nicht abgenommen.

## Vorlage
[`unraid/nodus-nx.xml`](../unraid/nodus-nx.xml) mit Port, Datenpfad, `PUID`, `PGID`, WebUI und den Extra Parameters für den gehärteten Start. Es gibt keine Pflichtfelder.

1. Vorlage aus dem [Release](https://github.com/Buffer379x/nodus-nx/releases) (`my-nodus-nx.xml`) nach `/boot/config/plugins/dockerMan/templates-user/` kopieren.
2. Docker, Add Container, Vorlage `nodus-nx` wählen, Apply.

Solange Repository und Image privat sind, lädt Unraid weder Image noch Symbol ohne Anmeldung. Dann entweder vorher `docker login ghcr.io` mit einem Token, der nur `read:packages` darf, oder das Image aus dem Release einspielen: `docker load -i nodus-nx-VERSION-amd64.tar.gz`.

## Benutzer und Rechte
1. Der Container startet als Root, ausschließlich um Rechte zu setzen. Nodus.nx liest `PUID` und `PGID`, prüft `/data`, wechselt endgültig den Benutzer (damit verfallen auch die vier Capabilities) und überprüft den Wechsel. Erst dann werden Datenbank und Netz geöffnet.
2. Ist `/data` leer, wird es übernommen. Ist es von Nodus.nx angelegt, werden nur eigene Dateien angepasst. Fremde Dateien werden nie verändert.
3. Dateien entstehen mit 0660, Verzeichnisse mit 0770, der Schlüssel mit 0600. `chmod 777` kommt nicht vor.
4. Schlägt etwas fehl, beendet sich Nodus.nx mit einer Meldung, zum Beispiel:

```
Nodus.nx kann nicht starten: /data ist nicht beschreibbar.
  Gefunden:  Besitzer 0:0, Rechte 0755
  Benötigt:  schreibbar für 99:100 (PUID/PGID)
  Lösung:    Unraid, Tools, New Permissions auf appdata/nodus-nx anwenden
             oder PUID/PGID auf den Besitzer des Ordners setzen.
```

Ein Test startet den Container mit leerem, fremdem, schreibgeschütztem und von Root angelegtem Verzeichnis und mit `--user`.

## Netz des Containers
**Bridge ist die empfohlene Einstellung.** In einem eigenen macvlan-Netz (br0.x) erreicht ein Container seinen eigenen Host standardmäßig nicht, der Abgleich mit Unraid schlüge dann mit Zeitüberschreitung fehl. Wer eine eigene Adresse möchte, schaltet in den Docker-Einstellungen „Host access to custom networks" ein. Zwischen VLANs muss die Firewall den Weg zum Gateway und zum Server erlauben.

## Ablage
Appdata auf einen Cache-Pool legen, nicht auf das Array. SQLite im WAL-Modus braucht ein lokales Dateisystem.

## API-Key
Einstellungen, Management Access, API Keys, neuer Key **ohne Rolle** mit `DOCKER:READ_ANY`, `VMS:READ_ANY`, `INFO:READ_ANY`. Nodus.nx zeigt beim Verbindungstest, welches Recht fehlt, und warnt, wenn der Key mehr darf als nötig.

## Feste MAC für Container
Seit Unraid 7.3 kann die Vorlage eines Containers eine feste MAC tragen. Für Container mit eigener Adresse ist das empfehlenswert: UniFi erkennt sie nach Updates wieder.
