# Nodus.nx

Selbst gehostete Dokumentation für Heimnetz und Homelab. Nodus.nx führt Geräte, Container, virtuelle Maschinen, Adressen und Netze aus Unraid, UniFi und eigenen Angaben zu einem Inventar zusammen und hält es aktuell. Es liest ausschließlich und ändert nichts an angebundenen Systemen.

**Stand: 1.0.2, M1 bis M6 sind gebaut, die Abnahmen an echten Systemen stehen aus.** Was wann kommt, steht in der [ROADMAP](ROADMAP.md). Dokumente kennzeichnen Geplantes als geplant.

## Ausprobieren

Fertige Images: [docs/INSTALLATION.md](docs/INSTALLATION.md). Selbst bauen:

```sh
docker build -t nodus-nx .
docker run -d --name nodus-nx -p 8420:8420 -e PUID=1000 -e PGID=1000 -v "$PWD/data:/data" nodus-nx
```

Danach `http://HOST:8420` öffnen. Gehärteter Start: [docs/INSTALLATION.md](docs/INSTALLATION.md).

## Entwickeln

| Teil | Befehl |
|---|---|
| Oberfläche | `cd web && npm ci && npm run check && npm run build` |
| Server | `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo build --release` (braucht `web/dist`) |
| Browserabläufe | leere Instanz starten, dann `node web/e2e/e2e.mjs http://127.0.0.1:8420`. Braucht `playwright-core` mit Chromium, gehört nicht zum Produkt |
| Beispieldaten | `node web/e2e/seed.mjs http://127.0.0.1:8420`, nur für leere Testinstanzen |

## Dokumente

| Frage | Dokument |
|---|---|
| Was soll Nodus.nx können, was nicht? | [docs/REQUIREMENTS.md](docs/REQUIREMENTS.md) |
| Was liefern die Schnittstellen wirklich? | [docs/API_CAPABILITIES.md](docs/API_CAPABILITIES.md) |
| Wie ist es aufgebaut? | [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) |
| Welche Daten werden wie gespeichert? | [docs/DATA_MODEL.md](docs/DATA_MODEL.md) |
| Wie werden Quellen zusammengeführt? | [docs/SYNCHRONIZATION.md](docs/SYNCHRONIZATION.md) |
| Wie kommen die Daten wieder heraus? | [docs/EXPORT.md](docs/EXPORT.md) |
| Wie ist es abgesichert? | [docs/SECURITY.md](docs/SECURITY.md) |
| Wie sieht es aus? | [docs/DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md) |
| Wie wird es installiert? | [docs/INSTALLATION.md](docs/INSTALLATION.md), [docs/UNRAID.md](docs/UNRAID.md) |
| Soll gebaut werden? | [docs/REVIEW.md](docs/REVIEW.md) |
| Wann kommt was? | [ROADMAP.md](ROADMAP.md) |

## Lizenz

MIT, siehe [LICENSE](LICENSE). Enthaltene Teile anderer stehen unter ihren eigenen Lizenzen: [LICENSES](LICENSES). Nodus.nx ist ein eigenständiges Projekt ohne Verbindung zu Ubiquiti, Lime Technology, Docker oder Duplicati, deren Namen nur die angebundenen Systeme bezeichnen.
