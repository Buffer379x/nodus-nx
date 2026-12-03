# Installation

Image: `ghcr.io/buffer379x/nodus-nx` (amd64), mit den Tags `latest` und je Version. Solange es privat ist, braucht es vorher `docker login ghcr.io` mit einem Token, der nur `read:packages` darf, oder die Datei aus dem [Release](https://github.com/Buffer379x/nodus-nx/releases) mit `docker load`. Selbst bauen: `docker build -t nodus-nx .` Für Unraid: [UNRAID.md](UNRAID.md).

## Docker Compose

```yaml
services:
  nodus-nx:
    image: ghcr.io/buffer379x/nodus-nx:latest
    container_name: nodus-nx
    restart: unless-stopped
    ports: ["8420:8420"]
    environment:
      TZ: Europe/Berlin
      PUID: 1000
      PGID: 1000
    volumes: ["./data:/data"]
    read_only: true
    cap_drop: [ALL]
    cap_add: [SETUID, SETGID, CHOWN, DAC_OVERRIDE]
    security_opt: ["no-new-privileges:true"]
```

## Docker CLI

```sh
docker run -d --name nodus-nx --restart unless-stopped -p 8420:8420 \
  -e TZ=Europe/Berlin -e PUID=1000 -e PGID=1000 -v "$PWD/data:/data" \
  --read-only --cap-drop ALL --cap-add SETUID --cap-add SETGID --cap-add CHOWN --cap-add DAC_OVERRIDE \
  --security-opt no-new-privileges ghcr.io/buffer379x/nodus-nx:latest
```

Danach `http://HOST:8420` öffnen, der Assistent führt durch die Einrichtung. Dafür die IP-Adresse oder den lokalen Namen des Servers verwenden, [warum](SECURITY.md#bedrohungen-und-maßnahmen). Mit `--user UID:GID` entfallen die vier Capabilities, `PUID` und `PGID` werden dann nicht ausgewertet und das Log sagt das.

## Umgebungsvariablen
Keine ist Pflicht.

| Variable | Standard | Wirkung |
|---|---|---|
| `PUID`, `PGID` | `99`, `100` | Benutzer und Gruppe des Prozesses und aller Dateien in `/data` |
| `TZ` | `UTC` | Zeitzone. Die Anzeige folgt dem Browser |
| `NODUS_PORT` | `8420` | Port im Container |
| `NODUS_DATA_DIR` | `/data` | Datenverzeichnis |
| `NODUS_TRUSTED_PROXIES` | leer | Reverse Proxys, deren `X-Forwarded-*` gilt |
| `NODUS_ALLOWED_TARGETS` | leer | Weitere Zielnetze für Anbindungen, siehe [SECURITY.md](SECURITY.md#ausgangswächter) |
| `NODUS_SECRET_KEY_FILE` | `/data/secret.key` | Schlüssel für Zugangsdaten |
| `NODUS_LOG` | `info` | `error`, `warn`, `info`, `debug` |
| `NODUS_LOG_FORMAT` | `text` | `text` oder `json` |

## Datenverzeichnis
`nodus.db` (Datenbank), `secret.key` (Schlüssel der Zugangsdaten) und `backups/`. Sichern: [SECURITY.md](SECURITY.md#sicherungen).

## Aktualisieren und umziehen
Aktualisieren heißt: neues Image starten. Vor einer Migration entsteht eine Sicherung, ein Rückschritt auf eine ältere Version geht nur mit ihr. Umzug: Sicherung erstellen und herunterladen, auf dem neuen Host starten, im Assistenten „Wiederherstellen" wählen.

## Healthcheck
`nodus-nx healthcheck` prüft HTTP und Datenbank, nicht die Integrationen. Eine ausgefallene Quelle macht den Container nicht krank.
