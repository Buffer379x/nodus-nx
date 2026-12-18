# Design

Freigegeben am 03.12.2026. Grundlage des Standards ist Richtung D, dazu kommt Richtung A als zweites Theme. Maßgeblich sind die Dateien in `web/src`.

## Themes und Farbschemata
Drei unabhängige Achsen, jede Kombination ist zulässig:

| Achse | Auswahl | Wo gewählt | Gilt für | Dateien |
|---|---|---|---|---|
| Theme | **Nodus** (Standard, Richtung D), **Strang** (Richtung A) | Einstellungen, Darstellung | alle Geräte | `web/src/themes/<id>/` |
| Farbschema | **Erika** (Standard, Farben A), **Blaupause** (Farben B) | Einstellungen, Darstellung | alle Geräte | `web/src/schemes/<id>.css`, `.ts` |
| Helligkeit | Dunkel (Standard), Hell, wie das System | Navigation unten (Dunkel, Hell), Taste `t`, Einstellungen | dieses Gerät | Block je Helligkeit im Schema |

`web/src/styles/base.css` enthält Aufbau und Bausteine. Ein Theme ändert Schrift, Maße, Flächen und Markierung, aber weder Farben noch Logo. Ein Schema ändert nur Farben.

**Neues Theme:** Ordner `web/src/themes/<id>/` mit `theme.ts` (Name, Text, Darstellung der Herkunft) und `theme.css`, alle Regeln unter `[data-theme="<id>"]`. **Neues Schema:** `web/src/schemes/<id>.ts` und `.css` mit allen Tokens für Dunkel und Hell. Beide erscheinen ohne weitere Änderung in den Einstellungen. `npm run check` prüft Vollständigkeit, Kontraste, Geltungsbereich und dass Themes keine festen Farben enthalten. Wird ein Theme entfernt, gilt der Standard.

## Leitsätze
1. **Farbe bedeutet Zustand, Herkunft oder Handlung.** Alles andere ist neutral.
2. **Nie Farbe allein.** Status hat Form und Text, Belegung hat Form und Muster, VLANs haben Nummer und Name.
3. **Herkunft ist sichtbar.** Das Kürzel `URIM` (UniFi, Unraid, Import, Manuell), in Strang vier Striche, steht in jeder Zeile, je Feld gibt es einen Zeilenvergleich mit Plus und Minus.
4. **Eine Markierung je Theme.** In Nodus heißen eckige Klammern „gewählt", in Strang eine getönte Fläche mit Kante.
5. **Dicht, aber ruhig.** Zeilen in drei Höhen (Nodus 22, 24, 28, Strang 27, 30, 34 px), keine Schatten außer bei Überlagerungen.
6. **Die Oberfläche sagt, was sie nicht weiß.** „Nicht beobachtet" statt „frei", „ohne Rückmeldung" statt eines erfundenen Ergebnisses.

## Aufbau (Stand 1.1.0)
- **Navigation links, sonst keine.** Ansichten, Netze (mit **Alle Netze** an erster Stelle, ohne freie IP-Zahlen; Konflikt-/Hinweis-Zähler als Badge), Hosts, Module als ein Baum. Unten in der Fußzeile steht ein einzelner Zahnrad-Button für die **Einstellungen** (dort oben als Tabs gegliedert: Darstellung, Bereiche & Tags, Anbindungen, Allgemein, Module, Export, Sicherung, Sicherheit). Einklappbar mit `b`.
- **Adressraster:** 10 Adressen je Zeile seitlich neben der Netztabelle (Position `links` / `rechts` in `Einstellungen → Darstellung`). Ein Button in der Kopfzeile blendet das Raster mit 160-ms-Slide-Animation ein und aus.
- **Kuratierte Bereichs- und Tagfarben:** Neun kontrastgeprüfte Farben (`p0` bis `p8` mit `-bg`, `-bd`, `-tx`) liegen vollständig in den Farbschemata (`erika`, `blaupause`) und werden von `npm run check` auf Kontrast geprüft. Farbe steht immer neben einem Textnamen.
- **Pfadzeile** mit Ort und Aktionen der Ansicht.
- **Suchfeld oben rechts**, auf schmalen Fenstern als Lupe.
- **Verlauf rechts**, ausgeblendet bis `h` oder das Uhr-Symbol ihn öffnet. Er zeigt, was zur Seite gehört, und teilt sich den Platz mit dem Inspektor.
- **Inspektor rechts** beim Inventar. Enter oder Doppelklick öffnet die ganze Seite.
- **Statuszeile** mit Verbindung, Konflikten, Meldungen und Tasten der Ansicht. Gestörte Anbindungen zählen unter „Prüfen“.
- **Strg K** durchsucht Objekte, Netze, Ansichten und Befehle.
- **Schmal**, unter 900 px: Schublade statt Baum, Zeilen öffnen direkt die Seite.

## Einstellungen und Module
Allgemein, Darstellung, Module, Felder und Kategorien, Anbindungen, Sicherung, Export, Sicherheit. Optionale Module haben einen Schalter. Verhalten beim Abschalten: [REQUIREMENTS.md](REQUIREMENTS.md#module).

## Farben

Übersicht der wichtigsten Werte, vollständig in `web/src/schemes`.

| Rolle | Erika dunkel | Erika hell | Blaupause dunkel | Blaupause hell |
|---|---|---|---|---|
| Fläche, Rahmen, erhöht | `#1b2127` `#171c21` `#2b343c` | `#ffffff` `#eceff1` `#f3f5f7` | `#10303a` `#0a242d` `#1d4551` | `#f8fbf9` `#e4edea` `#edf4f1` |
| Text 1, 2, 3 | `#e8edf0` `#b9c4cc` `#93a1ac` | `#182028` `#3f4c57` `#5b6873` | `#e6f0ee` `#c3d7d5` `#9cbcba` | `#0f3038` `#2c4e56` `#46656b` |
| Akzent | `#dd94cd` | `#93277d` | `#f2c94c` | `#755200` |
| In Ordnung, Warnung, Fehler | `#6cc596` `#e2b659` `#f0857c` | `#17734a` `#835a00` `#b3332a` | `#86d9a8` `#f7ab76` `#ffa299` | `#1b6a43` `#95460a` `#b1261d` |
| UniFi, Unraid, Import, Manuell | `#86b7e6` `#7fcfc4` `#c9b48f` `#dd94cd` | `#1f5f9e` `#0f6b62` `#735619` `#93277d` | `#93c5f2` `#e6b3d3` `#b9cfae` `#f2c94c` | `#1f5a94` `#8a2d63` `#4d5f1c` `#755200` |
| Belegt | `#7fa9cf` | `#3f78ad` | `#8fb8b5` | `#3f7379` |

Standard ist Erika: Der Akzent ist dort von allen Zustandsfarben klar getrennt. In Blaupause liegt das Gelb nah am Orange der Warnung, und im hellen Schema muss es zu Ocker werden, um lesbar zu sein.

## Schrift
Schriftzug: Barlow Semi Condensed, in Pfade gewandelt. Nodus: Commit Mono, 12, 13 und 15 px. Strang: Atkinson Hyperlegible Next und Mono. Alle OFL, lokal ausgeliefert, Hinweise in `LICENSES/fonts-and-icons.txt`. Icons: Tabler (MIT).

## Maße
Maße stehen als Tokens im Kopf jeder `theme.css`. Bewegung höchstens 160 ms, nur als Antwort auf eine Handlung, abgeschaltet bei reduzierter Bewegung.

## Belegung
Eine Grundfarbe. Voll: beobachtet. Umriss: nur dokumentiert. Punkte: DHCP-Bereich. Leer: nicht beobachtet. Hell: Gateway. Rot mit Ausrufezeichen: Konflikt. Gestrichelt: archiviert. Dieselben Angaben gibt es als Liste.

## Marke
**Name: Nodus.nx**, festgelegt vom Auftraggeber am 03.12.2026, weil der Namensraum `nodus` belegt ist. Schreibweise in Texten immer „Nodus.nx". Wo ein Punkt nicht zulässig oder unpraktisch ist (Image, Container, Paket, Dateinamen): `nodus-nx`. Umgebungsvariablen behalten den Vorsatz `NODUS_`, weil sie nur im eigenen Container gelten. Vor einer Veröffentlichung ist zu prüfen, ob `nodus-nx` in den vorgesehenen Registern frei ist. „Nx" heißt auch ein verbreitetes Build-Werkzeug und „NX" eine CAD-Software von Siemens. Das ist für den eigenen Betrieb unerheblich.

**Zeichen:** Plansymbol N mit Grenzpunkt in der Mitte, aus Richtung B. Der Schriftzug steht daneben, die Endung trägt die Farbe des Punkts. Beides liegt in `web/src/brand` und ist in jedem Theme gleich. `design/brand/` enthält Logo, App-Icon, Favicon und Unraid-Icon mit dem Zeichen aus B in den Farben Erika.

## Geprüft
Produkt, 03.12.2026, automatisch in Chromium gegen den gehärteten Container (`web/e2e`): 56 Abläufe und 420 Aufrufe (14 Seiten, beide Themes, beide Schemata, hell und dunkel, 390 und 1440 px, Erika dunkel zusätzlich 320 bis 1920 px). Keine Konsolenfehler, keine Verletzung der CSP, kein seitliches Überlaufen, keine Anfragen nach außen. Textkontraste der Schemata prüft `npm run check`.

Nicht geprüft: Firefox, Safari, Screenreader. Zustände aus Quellen (online, Widerspruch zwischen Quellen) sind gebaut und im Server getestet, aber in der Oberfläche erst mit M4 an echten Beobachtungen zu sehen.

Bekannt: Zellen des Adressrasters sind auf dem Telefon schmaler als 24 px, dort ist die Liste der bessere Weg.
