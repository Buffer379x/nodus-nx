// Durchläufe im Browser gegen eine leere Instanz. Aufruf: node e2e.mjs <url> [ordner für Bilder]
// MOCK_HOST: private Adresse, unter der die Instanz diesen Rechner erreicht, etwa das Gateway des Docker-Netzes.
import { mkdirSync, readFileSync } from 'node:fs';
import { KEY, mock, state as world } from './mock.mjs';
import { client, seed, USER, PASSWORD } from './seed.mjs';
const { chromium } = await import(process.env.PLAYWRIGHT ?? 'playwright-core');
const [url, shots] = [process.argv[2], process.argv[3]];
if (shots) mkdirSync(shots, { recursive: true });
const b = await chromium.launch(), ctx = await b.newContext({ viewport: { width: 1440, height: 900 }, locale: 'de-DE', acceptDownloads: true });
const p = await ctx.newPage();
p.setDefaultTimeout(4000);
const errs = [], foreign = [];
p.on('pageerror', (e) => errs.push('pageerror ' + e.message));
p.on('console', (m) => { if (m.type() === 'error' && !/status of 4\d\d/.test(m.text())) errs.push('console ' + m.text()); });
p.on('request', (r) => { if (!r.url().startsWith(url) && !r.url().startsWith('data:')) foreign.push(r.url()); });
let ok = 0, bad = 0;
const t = async (name, f) => { try { if ((await f()) === false) throw new Error('falsch'); ok++; } catch (e) { bad++; console.log('FEHLER', name, e.message.split('\n').slice(0, 3).join(' | ')); if (shots) await p.screenshot({ path: `${shots}/fehler-${bad}.png` }); await p.keyboard.press('Escape'); await p.keyboard.press('Escape'); } };
const wait = (ms) => p.waitForTimeout(ms);
const go = async (r) => { await p.evaluate((r) => { location.hash = '#/' + r; }, r); await wait(250); };
const main = () => p.textContent('#main');
const field = (l) => p.locator('[role=dialog] label', { hasText: l }).locator('input,select,textarea').first();
const dlg = (n) => p.locator('[role=dialog]').getByRole('button', { name: n, exact: true });
const gone = () => p.locator('[role=dialog]').waitFor({ state: 'detached' });
const rowOf = (name) => p.locator('tr.er', { has: p.locator(`td.c-name a`, { hasText: new RegExp(`^${name}$`) }) });
const ds = () => p.evaluate(() => ({ ...document.documentElement.dataset }));

await p.goto(url);
await t('Einrichten: Prüfung', async () => { await p.getByLabel('Name').fill(USER); await p.getByLabel('Passwort', { exact: false }).first().fill('kurz'); await p.getByLabel('Passwort wiederholen').fill('kurz'); await p.click('button.pri'); await p.locator('.err').waitFor(); return /Zeichen/.test(await p.textContent('.err')); });
await t('Einrichten', async () => { await p.locator('input[type=password]').nth(0).fill(PASSWORD); await p.locator('input[type=password]').nth(1).fill(PASSWORD); await p.click('button.pri'); await p.locator('.app').waitFor(); await wait(200); return (await p.textContent('h1')) === 'Einstellungen'; });
if (bad) { console.log('Abbruch: Einrichtung gescheitert'); await b.close(); process.exit(1); }
await t('leerer Bericht lädt ein', async () => { await go('uebersicht'); return /Noch ist nichts eingetragen/.test(await main()); });
await t('Netz anlegen', async () => { await p.click('#main button.pri'); await field('Name').fill('Werkstatt'); await field('Präfix').fill('10.77.50.0/99'); await dlg('Anlegen').click(); await p.locator('[role=dialog] .err').waitFor(); await field('Präfix').fill('10.77.50.0/24'); await field('VLAN').fill('50'); await field('Gateway').fill('10.77.50.1'); await dlg('Anlegen').click(); await gone(); await wait(400); return (await p.locator('.bx10[data-cell]').count()) === 256 && (await p.textContent('h1')) === '50 Werkstatt'; });
await t('Eintrag an Adresse', async () => { await p.click('[data-cell="10.77.50.7"]'); await p.locator('.det').getByRole('button', { name: 'Eintrag' }).click(); await field('Name').fill('Bohrwerk'); await field('Art').selectOption('iot'); await field('MAC').fill('00:00:5e:00:53:f1'); await dlg('Anlegen').click(); await gone(); await wait(400); return (await p.textContent('h1')) === 'Bohrwerk' && /10\.77\.50\.7/.test(await main()); });
await t('Wert festlegen', async () => { const r = p.locator('[data-row="f-name"]'); await r.click(); await p.keyboard.press('o'); await p.keyboard.type('Bohrwerk Nord'); await p.keyboard.press('Enter'); await wait(400); return (await p.textContent('h1')) === 'Bohrwerk Nord'; });
await t('Bearbeiten mit Schlagwort und Feld', async () => { await p.locator('.acts').getByRole('button', { name: 'Bearbeiten' }).click(); await field('Standort').fill('Werkstatt'); await field('Schlagwörter').fill('laut, alt'); await field('Kategorie').fill('Maschinen'); await dlg('Speichern').click(); await gone(); await wait(400); const x = await main(); return /laut/.test(x) && /Maschinen/.test(x); });
await t('Fehler am Feld', async () => { await p.keyboard.press('n'); await dlg('Anlegen').click(); await p.locator('[role=dialog] .err').waitFor(); await p.keyboard.press('Escape'); await gone(); });
await t('Archivieren und zurück', async () => { await p.locator('.acts').getByRole('button', { name: 'Archivieren' }).click(); await p.locator('.acts').getByRole('button', { name: 'Löschen' }).waitFor(); await p.locator('.acts').getByRole('button', { name: 'Aus dem Archiv' }).click(); await p.locator('.acts').getByRole('button', { name: 'Archivieren' }).waitFor(); });

const api = await client(url), s = await seed(api, 1200);
await wait(1500);
await t('Änderungen erscheinen ohne Neuladen', async () => /IoT/.test(await p.textContent('#tree')));
await t('Inventar', async () => { await go('inventar'); await p.locator('tr.er').first().waitFor(); await wait(400); return /1\.2\d\d Objekte/.test(await p.textContent('#invCount')) && (await p.locator('tr.er').count()) < 120; });
await t('Alle Zeilen erreichbar', async () => { await p.keyboard.press('End'); await wait(300); const a = await p.evaluate(() => { const s = document.querySelector('#main .scroll'), r = document.querySelector('tr.sel'); return r && Math.abs(s.scrollHeight - s.scrollTop - s.clientHeight) < 3 && r.getBoundingClientRect().bottom <= s.getBoundingClientRect().bottom + 1; }); await p.keyboard.press('Home'); await wait(200); return a && (await p.evaluate(() => document.querySelector('#main .scroll').scrollTop)) === 0; });
await t('Filter mit Vorschlag', async () => { await p.keyboard.press('f'); await p.keyboard.type('ar'); await p.locator('.op').first().waitFor(); await p.keyboard.press('Tab'); await p.keyboard.type('cont'); await wait(200); await p.keyboard.press('Tab'); await wait(400); return (await p.inputValue('#fx')) === 'art:container ' && (await p.textContent('#invCount')).startsWith('8 von'); });
await t('Filterspiegel gefärbt', async () => (await p.locator('.fx-m .tk-k').count()) === 1);
await t('Unbekannter Schlüssel', async () => { await p.fill('#fx', 'quark:1'); await p.locator('.ferr').waitFor(); return /quark/.test(await p.textContent('.ferr')); });
await t('Filter in der Adresse', async () => { await p.fill('#fx', 'standort:keller'); await wait(300); await p.reload(); await p.locator('tr.er').first().waitFor(); return (await p.inputValue('#fx')) === 'standort:keller'; });
await t('Tag-Verweis wechselt Filter', async () => { await go('inventar?q=tag:kritisch'); await wait(300); return (await p.inputValue('#fx')) === 'tag:kritisch' && (await p.locator('tr.er').count()) === 3; });
await t('Sortieren', async () => { await p.locator('th.c-name button').click(); await wait(250); await p.locator('.seg button', { hasText: 'keine' }).click(); await wait(250); const a = await p.locator('tr.er td.c-name').allTextContents(); await p.locator('th.c-name button').click(); await wait(250); const c = await p.locator('tr.er td.c-name').allTextContents(); return a.join() === [...c].reverse().join(); });
await t('Gruppe zuklappen', async () => { await p.fill('#fx', 'art:container'); await p.locator('.seg button', { hasText: 'Host' }).click(); await wait(300); const a = await p.locator('tr.er').count(); await p.locator('tr.grp').first().click(); await wait(150); const c = await p.locator('tr.er').count(); await p.locator('tr.grp').first().click(); return a === 8 && c < 8; });
await t('Ansicht merken', async () => { await p.getByRole('button', { name: 'Merken' }).click(); await field('Name').fill('Container'); await dlg('Speichern').click(); await gone(); await wait(500); return (await p.textContent('h1')) === 'Container' && /Container/.test(await p.textContent('#tree')); });
await t('Ansicht kennt ihre Einstellungen', async () => { await go('inventar'); await go('inventar/' + (await p.evaluate(async () => (await (await fetch('/api/v1/meta')).json()).views.find((v) => v.name === 'Container').id))); await wait(400); return (await p.inputValue('#fx')) === 'art:container' && (await p.getByRole('button', { name: 'Aktualisieren' }).count()) === 0; });
await t('Ansichten ordnen', async () => {
  const at = await p.evaluate(() => location.hash.slice(2)), x = await api('POST', '/views', { name: 'Zuletzt angelegt', config: { q: '' } }); await wait(500);
  const names = async () => (await api('GET', '/meta')).views.map((v) => v.id), a = await names();
  await go('inventar/' + x.id); await p.getByRole('button', { name: 'Ansichten ordnen' }).click(); await p.getByRole('button', { name: 'Zuletzt angelegt nach oben' }).click(); await wait(400); await dlg('Fertig').click(); await gone();
  const c = await names(); await p.locator(`#tree [data-node="v-${x.id}"]`).focus(); await p.keyboard.press('Alt+ArrowDown'); await wait(400); const d = await names();
  await p.locator(`#tree [data-node="v-${x.id}"]`).dragTo(p.locator(`#tree [data-node="v-${a[0]}"]`)); await wait(400); const f = await names();
  await api('DELETE', '/views/' + x.id); await go(at); await wait(400);
  if (!(a.at(-1) === x.id && c.at(-2) === x.id && d.at(-1) === x.id && f[0] === x.id)) throw new Error(x.id + JSON.stringify([a, c, d, f]));
});
await t('Ansicht exportieren', async () => { await p.getByRole('button', { name: 'Export', exact: true }).click(); await field('Format').selectOption('csv'); const [d] = await Promise.all([p.waitForEvent('download'), dlg('Exportieren').click()]); const x = readFileSync(await d.path(), 'utf8'); return /ansicht.*\.csv$/.test(d.suggestedFilename()) && x.startsWith('\ufeff"Name";"Art";"Adressen"') && x.trim().split('\r\n').length === 9; });
await t('Alles exportieren', async () => { await go('einstellungen/export'); for (const f of ['XLSX', 'CSV', 'JSON']) { const [d] = await Promise.all([p.waitForEvent('download'), p.getByRole('button', { name: 'Gesamte Dokumentation als ' + f }).click()]); if (readFileSync(await d.path()).length < 2000) throw new Error(f); } await go('inventar'); });
await t('Spalten wählen', async () => { await p.getByRole('button', { name: 'Spalten' }).click(); await p.getByLabel('Schlagwörter', { exact: true }).click(); await dlg('Fertig').click(); await wait(150); return (await p.locator('th.c-tg').count()) === 1; });
await t('Sammelbearbeitung und rückgängig', async () => {
  await go('inventar?q=kategorie:smarthome'); await wait(400);
  await p.locator('tr.er').first().click(); await p.keyboard.press('x'); await p.keyboard.press('j'); await p.keyboard.press('x'); await wait(100);
  if (!/2 ausgewählt/.test(await p.textContent('.bulk'))) throw new Error(await p.textContent('.bulk'));
  await p.locator('.bulk').getByRole('button', { name: 'Standort' }).click(); await field('Standort').fill('Lager'); await dlg('Setzen').click(); await gone(); await wait(400);
  await p.fill('#fx', 'standort:lager'); await wait(400); const a = await p.locator('tr.er').count();
  await p.locator('.status .msg button').click(); await wait(500); const c = await p.locator('tr.er').count();
  return a === 2 && c === 0;
});
await t('Bereich mit Umschalt', async () => { await go('inventar?q=kategorie:smarthome'); await wait(400); await p.locator('tr.er').nth(0).click({ modifiers: ['Control'] }); await p.locator('tr.er').nth(3).click({ modifiers: ['Shift'] }); const x = await p.textContent('.bulk'); await p.locator('.bulk').getByRole('button', { name: 'Auswahl aufheben' }).click(); return /4 ausgewählt/.test(x); });
await t('Inspektor folgt', async () => { await p.locator('tr.er').nth(1).click(); await wait(300); return (await p.textContent('.insp .hd b')) === (await p.locator('tr.er').nth(1).locator('td.c-name').textContent()).trim(); });
await t('IP kopieren', async () => { await p.keyboard.press('y'); await wait(100); return /kopiert|gesperrt/.test(await p.textContent('.status .msg')); });
await t('Enter öffnet', async () => { await p.keyboard.press('Enter'); await wait(400); return (await p.evaluate(() => location.hash)).startsWith('#/geraet/'); });
await t('Palette findet Objekt', async () => { await p.keyboard.press('Control+k'); await p.locator('.pal input').fill('medien'); await wait(300); await p.keyboard.press('Enter'); await wait(400); return (await p.textContent('h1')) === 'medienserver' && /atlas/.test(await p.textContent('.path')); });
await t('Palette springt zur Adresse', async () => { await p.keyboard.press('/'); await p.locator('.pal input').fill('10.77.33.20'); await wait(300); await p.locator('.pi', { hasText: 'im Raster' }).click(); await wait(500); return /10\.77\.33\.20/.test(await p.textContent('.det')) && /Konflikt/.test(await p.textContent('.det')); });
await t('Raster mit Tasten', async () => { await p.focus('#main'); await p.keyboard.press('m'); await p.keyboard.press('ArrowRight'); await p.keyboard.press('ArrowDown'); await wait(100); return /10\.77\.33\.31/.test(await p.textContent('.det .t')) && (await p.evaluate(() => document.activeElement.dataset.cell)) === '10.77.33.31'; });
await t('Reservieren und entfernen', async () => { await p.locator('.det').getByRole('button', { name: 'Reservieren' }).click(); await field('Bezeichnung').fill('Reserve'); await dlg('Anlegen').click(); await gone(); await wait(400); const a = await p.locator('[data-cell="10.77.33.31"]').getAttribute('class'); await p.locator('tr.rng', { hasText: 'Reserve' }).getByRole('button', { name: 'entfernen' }).click(); await wait(400); return /reserved/.test(a) && !/reserved/.test(await p.locator('[data-cell="10.77.33.31"]').getAttribute('class')); });
await t('Legende blendet aus', async () => { await p.locator('.g10-lg button', { hasText: 'DHCP' }).click(); const n = await p.locator('.bx10.dhcp.off').count(); await p.locator('.g10-lg button', { hasText: 'DHCP' }).click(); return n > 80; });
await t('Raster ein- und ausblenden', async () => { await p.getByRole('button', { name: 'Adressraster ausblenden' }).click(); await wait(200); const off = await p.locator('.ws10.map-hidden').count(); await p.getByRole('button', { name: 'Adressraster einblenden' }).click(); await wait(200); return off === 1 && (await p.locator('.ws10.map-hidden').count()) === 0; });
await t('Alle Netze Übersicht', async () => { await go('netze'); await p.locator('.nm-card').first().waitFor(); const cards = await p.locator('.nm-card').count(); await p.fill('#allNetSearch', '10.77.33.20'); await wait(100); const hits = await p.locator('tbody tr').count(); await p.fill('#allNetSearch', ''); await p.focus('#main'); return cards >= 1 && hits >= 1; });
await t('Konflikt prüfen', async () => { await p.keyboard.press('g'); await p.keyboard.press('p'); await wait(400); const x = await main(); return /10\.77\.33\.20/.test(x) && /Fernseher/.test(x) && /Drucker/.test(x); });
await t('Navigation per Tastatur', async () => { await p.focus('#main'); await p.keyboard.press('e'); await wait(100); await p.keyboard.press('Home'); for (let i = 0; i < 40; i++) { await p.keyboard.press('ArrowDown'); if ((await p.evaluate(() => document.activeElement.dataset.node)) === 'h-' + s.atlas.id) break; } await p.keyboard.press('ArrowRight'); await wait(400); const x = await p.textContent('#tree'); await p.keyboard.press('Enter'); await wait(400); return /Container/.test(x) && (await p.textContent('h1')) === 'atlas'; });
await t('Gerät: Kinder, Angeschlossenes', async () => { const x = await main(); await go('inventar'); return /Läuft hier/.test(x) && /medienserver/.test(x) && /Verteiler/.test(x); });
await t('Disks unter dem Host', async () => { await go('geraet/' + s.atlas.id); await wait(300); const x = await main(); return /Disks/.test(x) && /Archivplatte/.test(x) && /Eingebaut in/.test(await (async () => { await p.locator('#main a', { hasText: 'Archivplatte' }).first().click(); await wait(400); return main(); })()); });
await t('Übersicht je Bereich eines Hosts', async () => {
  for (const [k, w] of [['container', 'Image'], ['disk', 'Name']]) { await go(`geraet/${s.atlas.id}/${k}`); await p.locator('table.grp-t tbody tr').first().waitFor(); if (!(await p.locator('table.grp-t thead').textContent()).includes(w)) throw new Error(k); }
  await go(`geraet/${s.atlas.id}/container`); await p.locator('table.grp-t tbody tr').first().waitFor();
  const n = await p.locator('table.grp-t tbody tr').count(), name = (await p.locator('table.grp-t tbody tr td a').first().textContent()).trim();
  await p.getByLabel('In der Liste suchen').fill(name); await wait(100); const m = await p.locator('table.grp-t tbody tr').count();
  await p.getByLabel('In der Liste suchen').fill(''); await p.locator('.grp-t th button').first().click(); await wait(100); const last = (await p.locator('table.grp-t tbody tr td a').last().textContent()).trim();
  await p.focus('#main'); await p.keyboard.press('j'); await p.keyboard.press('Enter'); await wait(300);
  return m >= 1 && m <= n && last === name && /^#\/geraet\/\d+$/.test(await p.evaluate(() => location.hash));
});
await t('Bereich in der Navigation öffnet die Übersicht', async () => { const n = p.locator(`#tree [data-node="h-${s.atlas.id}"]`); if ((await n.getAttribute('aria-expanded')) !== 'true') await n.locator('.tw').click(); await p.locator(`#tree [data-node="h-${s.atlas.id}-ct"]`).click(); await wait(300); return new RegExp(`geraet/${s.atlas.id}/container$`).test(await p.evaluate(() => location.hash)); });
await t('Verlauf ein- und ausblenden', async () => {
  await go('geraet/' + s.atlas.id); const a = await p.locator('.hist').count(); await p.focus('#main'); await p.keyboard.press('h'); await p.locator('.hist .trl li').first().waitFor(); await go('uebersicht'); const c = await p.locator('.hist').count(); await p.reload(); await p.locator('.hist').waitFor(); await p.getByRole('button', { name: 'Verlauf ausblenden' }).click(); return a === 0 && c === 1 && (await p.locator('.hist').count()) === 0;
});
await t('Suchfeld oben rechts', async () => { const x = await p.evaluate(() => { const r = document.querySelector('.path .find').getBoundingClientRect(); return [innerWidth - r.right, r.top, document.querySelectorAll('.exp .find').length]; }); await p.locator('.path .find').click(); await p.locator('.pal input').waitFor(); await p.keyboard.press('Escape'); await wait(100); return x[0] < 40 && x[1] < 40 && x[2] === 0; });
await t('Verlauf filtern und laden', async () => { await go('verlauf'); await wait(300); const a = await p.locator('table.log tr').count(); await p.getByRole('button', { name: 'Ältere laden' }).click(); await wait(400); const c = await p.locator('table.log tr').count(); await p.getByLabel('Verlauf durchsuchen').fill('bohrwerk'); await wait(500); const d = await p.locator('table.log tbody tr').count(); if (!(c > a && d > 0 && d < 30)) throw new Error([a, c, d].join()); });

await t('Hauptseite nur Hell und Dunkel', async () => { await go('uebersicht'); const n = await p.locator('.nav-f button').allTextContents(); const l = await p.locator('.nav-f button[aria-label]').evaluateAll((x) => x.map((y) => y.ariaLabel)); return l.join() === 'Dunkel,Hell' && n.length === 3; });
await t('Hell und zurück', async () => { await p.click('.nav-f [aria-label=Hell]'); const a = (await ds()).mode; await p.click('.nav-f [aria-label=Dunkel]'); return a === 'light' && (await ds()).mode === 'dark'; });
await t('Standard ist Nodus und Erika', async () => { const d = await ds(); return d.theme === 'nodus' && d.scheme === 'erika'; });
await t('Theme und Schema in den Einstellungen', async () => { await go('einstellungen/darstellung'); await p.click('.thc[data-theme=strang]'); await wait(200); await p.click('.smp[data-scheme=blaupause][data-mode=light]'); await wait(300); const d = await ds(); return d.theme === 'strang' && d.scheme === 'blaupause' && d.mode === 'light' && (await p.evaluate(() => getComputedStyle(document.body).fontFamily)).includes('Atkinson'); });
await t('bleibt nach Neuladen und auf anderem Gerät', async () => { await p.reload(); await p.locator('.app').waitFor(); const d = await ds(); const c2 = await b.newContext(), q = await c2.newPage(); await q.goto(url); await q.locator('.auth').waitFor(); const e = await q.evaluate(() => ({ ...document.documentElement.dataset })); await c2.close(); return d.theme === 'strang' && d.mode === 'light' && e.theme === 'strang' && e.scheme === 'blaupause' && e.mode === 'dark'; });
await t('Logo bleibt in jedem Theme gleich', async () => { const logo = () => p.evaluate(() => { const e = document.querySelector('.nav-h .brand'); return e.innerHTML.replace(/<!--.*?-->/g, '') + [...e.querySelectorAll('span')].map((x) => `${x.offsetWidth}x${x.offsetHeight}`).join(); }); await go('einstellungen/darstellung'); const a = await logo(); await p.click('.thc[data-theme=nodus]'); await wait(300); const c = await logo(); await p.click('.thc[data-theme=strang]'); await wait(300); return a === c && (await p.locator('.thc .mark').count()) === 0; });
await t('Zeilenhöhe wirkt', async () => { await go('einstellungen/darstellung'); await p.getByRole('button', { name: 'weit' }).click(); await wait(300); await go('inventar'); await p.locator('tr.er').first().waitFor(); const h = await p.locator('tr.er').first().evaluate((x) => x.offsetHeight); await go('einstellungen/darstellung'); await p.getByRole('button', { name: 'normal' }).click(); await wait(200); if (h !== 34) throw new Error('Höhe ' + h); });
await t('Abschnitt ausblenden', async () => { await go('einstellungen/allgemein'); await p.getByRole('switch', { name: 'Bestand' }).click(); await wait(300); await go('uebersicht'); await wait(300); const x = await main(); await go('einstellungen/allgemein'); await p.getByRole('switch', { name: 'Bestand' }).click(); await wait(300); return !/nach Kategorie/.test(x); });
const M = await mock(process.env.MOCK_HOST);
const itg = (name) => p.locator('section.itg', { has: p.getByRole('heading', { name, exact: true }) });
await t('Anbindung: falscher Schlüssel', async () => { await go('einstellungen/anbindungen'); await p.getByRole('button', { name: 'Unraid', exact: true }).click(); if ((await p.getByLabel('Disks automatisch lesen').count()) !== 0) throw new Error('Disk-Automatik vorhanden'); await field('Name').fill('Werkbank'); await field('Adresse').fill(M.url); await field('API-Schlüssel').fill('falsch'); await dlg('Anlegen und prüfen').click(); await gone(); await itg('Werkbank').getByText('Prüfung nicht bestanden').waitFor(); return /abgelehnt/.test(await itg('Werkbank').textContent()) && (await itg('Werkbank').getByRole('button', { name: 'Jetzt abgleichen' }).count()) === 0; });
await t('Anbindung: Prüfung bestanden', async () => { await itg('Werkbank').getByRole('button', { name: 'Bearbeiten' }).click(); if ((await field('API-Schlüssel').inputValue()) !== '') throw new Error('Schlüssel sichtbar'); await field('API-Schlüssel').fill(KEY); await dlg('Speichern').click(); await gone(); await itg('Werkbank').getByRole('button', { name: 'Jetzt abgleichen' }).waitFor(); await itg('Werkbank').getByRole('button', { name: 'Prüfbericht' }).click(); const x = await itg('Werkbank').textContent(); return /3 gemeldet, 1 gestoppt/.test(x) && !/drehbank/.test(x) && /nie automatisch/.test(x); });
await t('Anbindung: Abgleich ohne Disks', async () => { await itg('Werkbank').getByRole('button', { name: 'Jetzt abgleichen' }).click(); await itg('Werkbank').getByText('5 Datensätze').waitFor({ timeout: 20000 }); await itg('Werkbank').getByRole('button', { name: 'Protokoll' }).click(); await itg('Werkbank').getByText(/von Hand|nach Plan/).first().waitFor(); await go('inventar?q=quelle:unraid'); await wait(500); return (await p.locator('tr.er').count()) === 5; });
await t('Disks nur manuell nach Bestätigung', async () => {
  await go('einstellungen/module');
  await p.getByRole('switch', { name: 'Datenträger' }).click();
  await p.locator('.tn', { hasText: 'Datenträger' }).waitFor();
  try {
    await go('einstellungen/anbindungen');
    await itg('Werkbank').getByRole('button', { name: 'Disks abfragen' }).waitFor();
    await itg('Werkbank').getByRole('button', { name: 'Disks abfragen' }).click();
    const dialog = await p.getByRole('dialog').textContent();
    if (!/Ruhemodus/.test(dialog) || !/Manuelle Einträge/.test(dialog)) throw new Error('Warnhinweis fehlt');
    await dlg('Einmalig abfragen').click();
    await gone();
    await wait(400);
    await itg('Werkbank').getByRole('button', { name: 'Protokoll' }).click();
    await itg('Werkbank').getByText('Disks (einmalig)').first().waitFor({ timeout: 10000 });
    const total = (await api('GET', '/entities?q=' + encodeURIComponent('quelle:unraid'))).total;
    return total === 6;
  } finally {
    await go('einstellungen/module');
    if (await p.getByRole('switch', { name: 'Datenträger' }).isChecked()) {
      await p.getByRole('switch', { name: 'Datenträger' }).click();
      await wait(300);
    }
  }
});
await t('Gast am Host, Disk eingebaut', async () => { await go('geraet/' + (await p.evaluate(async () => (await (await fetch('/api/v1/entities?q=drehbank')).json()).rows[0].id))); const x = await main(); return /Werkbank/.test(x) && /beispiel\/drehbank:1/.test(x) && /10\.77\.50\.31/.test(x) && /Datensätze/.test(x); });
await t('Manueller Wert verdeckt die Quelle', async () => { await p.locator('[data-row="f-image"]').click(); await p.keyboard.press('o'); await p.keyboard.type('eigenes/bild'); await p.keyboard.press('Enter'); await p.locator('.sh.dif').waitFor(); const a = await p.locator('.sh.dif').textContent(); await p.locator('[data-row="f-image"]').getByRole('button', { name: 'aufheben' }).click(); await wait(400); return /drehbank:1/.test(a) && (await p.locator('.sh.dif').count()) === 0; });
await t('Zusammenführen mit Wahl', async () => {
  const x = await api('POST', '/entities', { set: { name: 'Drehbank alt', kind: 'container', location: 'Halle' }, tags: ['alt'], interfaces: [] });
  await p.locator('[data-row="f-name"]').click();
  await p.getByRole('button', { name: 'Leere Felder zeigen' }).click(); await p.locator('[data-row="f-location"]').click(); await p.keyboard.press('o'); await p.keyboard.type('Keller'); await p.keyboard.press('Enter'); await wait(400);
  await p.locator('.acts').getByRole('button', { name: 'Zusammenführen' }).click(); await field('Gehört zu demselben').fill('Drehbank alt'); await dlg('Weiter').click(); await p.getByRole('dialog', { name: 'Welcher Wert gilt?' }).waitFor(); await field('Standort').selectOption('from'); await dlg('Zusammenführen').click(); await gone(); await wait(500);
  const a = await main();
  await p.locator('.status .msg button').click(); await wait(600);
  const b = await main(), back = await api('GET', '/entities/' + x.id);
  await api('DELETE', '/entities/' + x.id);
  return /Halle/.test(a) && /Keller/.test(b) && back.entity.location === 'Halle';
});
await t('Container verschwindet und kommt wieder', async () => {
  const id = (await api('GET', '/integrations')).items[0].id, gone2 = world.containers.pop();
  for (let i = 0; i < 3; i++) await api('POST', `/integrations/${id}/sync`, {});
  const q = '/entities?q=messuhr', a = (await api('GET', q + encodeURIComponent(' ist:archiviert'))).total;
  world.containers.push(gone2); await api('POST', `/integrations/${id}/sync`, {});
  return a === 1 && (await api('GET', q)).rows[0].status === 'online';
});
await t('Vorschlag entscheiden', async () => {
  const x = await api('POST', '/entities', { set: { name: 'bohrfutter', kind: 'container', location: 'Regal' }, interfaces: [] }), id = (await api('GET', '/integrations')).items[0].id;
  world.containers.push({ ...world.containers[2], id: 's:b', names: ['/bohrfutter'] }); await api('POST', `/integrations/${id}/sync`, {});
  await go('pruefen'); await wait(400);
  const n = await p.locator('.rv', { hasText: 'bohrfutter' }).count();
  if (n) { await p.locator('.rv', { hasText: 'bohrfutter' }).getByRole('button', { name: 'Zusammenführen' }).click(); await wait(600); }
  const r = await api('GET', '/entities?q=bohrfutter');
  world.containers.pop();
  return r.total === 1 && r.rows[0].id === x.id && r.rows[0].sources.includes('unraid');
});
await t('Datensatz lösen', async () => { await go('geraet/' + (await api('GET', '/entities?q=bohrfutter')).rows[0].id); await p.getByRole('button', { name: 'Lösen' }).click(); await dlg('Lösen').click(); await gone(); await wait(500); return (await api('GET', '/entities?q=bohrfutter')).total === 2; });
await t('Anbindung gestört steht unter Prüfen', async () => { const id = (await api('GET', '/integrations')).items[0].id, k = world.containers; world.down = true; await api('POST', `/integrations/${id}/sync`, {}); await go('pruefen'); await p.locator('.rv', { hasText: 'Werkbank gleicht nicht ab' }).waitFor(); world.down = false; await api('POST', `/integrations/${id}/sync`, {}); await wait(600); return (await p.locator('.rv', { hasText: 'gleicht nicht ab' }).count()) === 0 && k === world.containers; });
await t('UniFi: Geräte, Clients, Netz und Zuordnung über Quellen', async () => {
  await go('einstellungen/anbindungen'); await p.getByRole('button', { name: 'UniFi', exact: true }).click(); await field('Name').fill('Hausnetz'); await field('Adresse').fill(M.url); await field('API-Schlüssel').fill(KEY); await dlg('Anlegen und prüfen').click(); await gone();
  await itg('Hausnetz').getByRole('button', { name: 'Jetzt abgleichen' }).click(); await itg('Hausnetz').getByText('6 Datensätze').waitFor({ timeout: 20000 });
  const find = async (q) => (await api('GET', '/entities?q=' + q)).rows;
  const d = await find('drehbank'), w = await find('Werkbank'), s = await find('Handscanner'), g = await find('Haupttor');
  if (d.length !== 1 || !d[0].sources.includes('unifi') || !d[0].sources.includes('unraid')) throw new Error('drehbank ' + JSON.stringify(d));
  if (w.length !== 1 || w[0].sources.length !== 2) throw new Error('Werkbank ' + JSON.stringify(w));
  if (g[0].kind !== 'gateway' || JSON.stringify(g).includes('203.0')) throw new Error('Gateway');
  if (s[0].up !== 'Funkmast' || s[0].status !== 'online') throw new Error('Client ' + JSON.stringify(s));
  return (await api('GET', '/meta')).networks.some((n) => n.vlan === 51 && n.ranges.length === 1);
});
for (const w of shots ? [1440, 390] : []) for (const th of ['nodus', 'strang']) for (const mo of ['dark', 'light']) { await p.setViewportSize({ width: w, height: 900 }); await p.evaluate(([th, mo]) => Object.assign(document.documentElement.dataset, { theme: th, mode: mo }), [th, mo]); await go('einstellungen/anbindungen'); await wait(200); await p.screenshot({ path: `${shots}/anbindungen-${th}-${mo}-${w}.png` }); await go('geraet/' + (await api('GET', '/entities?q=drehbank')).rows[0].id); await wait(200); await p.screenshot({ path: `${shots}/quelle-${th}-${mo}-${w}.png` }); }
await p.setViewportSize({ width: 1440, height: 900 }); await p.evaluate(() => Object.assign(document.documentElement.dataset, { theme: 'nodus', mode: 'dark' }));
await t('Anbindung entfernen', async () => { await go('einstellungen/anbindungen'); await itg('Hausnetz').getByRole('button', { name: 'Entfernen' }).click(); await field('Einträge und Werte').selectOption('discard'); await dlg('Entfernen').click(); await gone(); await wait(600); await itg('Werkbank').getByRole('button', { name: 'Entfernen' }).click(); await field('Einträge und Werte').selectOption('discard'); await dlg('Entfernen').click(); await gone(); await wait(600); for (const r of (await api('GET', '/entities?q=bohrfutter')).rows) await api('DELETE', '/entities/' + r.id); for (const r of (await api('GET', '/entities?q=drehbank')).rows) await api('DELETE', '/entities/' + r.id); return (await api('GET', '/entities?q=' + encodeURIComponent('quelle:unraid'))).total === 0; });
await t('Docker über Socket-Proxy', async () => {
  await go('einstellungen/anbindungen'); await p.getByRole('button', { name: 'Docker', exact: true }).click(); await field('Name').fill('Schuppen'); if (await p.locator('.dlg input[type=password]').count()) throw new Error('fragt nach Zugang'); await field('Adresse').fill(M.url); await dlg('Anlegen und prüfen').click(); await gone();
  await itg('Schuppen').getByRole('button', { name: 'Jetzt abgleichen' }).click(); await itg('Schuppen').getByText('3 Datensätze').waitFor({ timeout: 20000 });
  const h = (await api('GET', '/entities?q=hobel')).rows[0], s = (await api('GET', '/entities?q=saege')).rows[0];
  if (h.host_name !== 'schuppen' || h.ip !== '10.77.50.61' || s.status !== 'online') throw new Error(JSON.stringify([h, s]));
  await itg('Schuppen').getByRole('button', { name: 'Entfernen' }).click(); await field('Einträge und Werte').selectOption('discard'); await dlg('Entfernen').click(); await gone(); await wait(500);
  return (await api('GET', '/entities?q=' + encodeURIComponent('quelle:docker'))).total === 0;
});
await t('Modul ist aus, bis man es einschaltet', async () => { await go('backup'); if (!/Diese Seite gibt es nicht/.test(await main())) throw new Error('Seite da'); await go('einstellungen/module'); await p.getByRole('switch', { name: 'Datenträger' }).click(); await p.locator('.tn', { hasText: 'Datenträger' }).waitFor(); });
await t('Duplicati: Jobs ohne Geheimnisse', async () => {
  await go('einstellungen/anbindungen'); await p.getByRole('button', { name: 'Duplicati', exact: true }).click(); await field('Adresse').fill(M.url); await field('Passwort der Weboberfläche').fill(KEY); await dlg('Anlegen und prüfen').click(); await gone();
  await itg('Duplicati').getByRole('button', { name: 'Jetzt abgleichen' }).click(); await itg('Duplicati').getByText('2 Datensätze').waitFor({ timeout: 20000 });
  const j = await api('GET', '/jobs'), x = JSON.stringify(j) + JSON.stringify(await api('GET', '/export?format=json&scope=all'));
  if (j.length !== 2 || /nie-zeigen|ziel\.invalid|mnt\/ziel/.test(x)) throw new Error('verrät ' + j.length);
  return j.find((y) => y.name === 'Dokumente').failed && !j.find((y) => y.name === 'Fotos').failed;
});
await t('Wochenplan und Ergebnis', async () => { await go('backup'); await p.locator('table.week tbody tr').first().waitFor(); const x = await main(); return /Fotos/.test(x) && /täglich/.test(x) && /1 Woche täglich/.test(x) && /WebDAV/.test(x) && (await p.locator('table.week .dan').count()) > 0 && (await p.locator('.tn', { hasText: 'Backup-Jobs' }).locator('.dan').count()) === 1; });
await t('Job ergänzen und verknüpfen', async () => { await p.locator('table.jobs tr[data-row]', { hasText: 'Fotos' }).locator('a').click(); await p.locator('h1', { hasText: 'Fotos' }).waitFor(); if (await p.getByRole('button', { name: 'Löschen' }).count()) throw new Error('löschbar'); await p.locator('.acts').getByRole('button', { name: 'Bearbeiten' }).click(); await field('Zweitkopie').fill('Schrank im Büro'); await field('Zuletzt zurückgespielt').fill('2026-10-04'); await dlg('Speichern').click(); await gone(); await p.getByText('Schrank im Büro').waitFor(); await p.getByRole('button', { name: 'Gerät verknüpfen' }).click(); await field('Was der Job sichert').fill('atlas'); await dlg('Verknüpfen').click(); await gone(); await p.locator('.rt a', { hasText: 'atlas' }).click(); await p.locator('h2', { hasText: 'Backup' }).waitFor(); return /Fotos/.test(await main()); });
await t('Eigener Job', async () => { await go('backup'); await p.locator('.acts').getByRole('button', { name: 'Job' }).click(); await field('Name').fill('Schlüsselbund'); await field('Uhrzeit').fill('25:00'); await dlg('Anlegen').click(); await p.locator('.dlg .err').waitFor(); await field('Uhrzeit').fill('04:15'); await field('Sonntag').uncheck(); await dlg('Anlegen').click(); await gone(); await p.locator('h1', { hasText: 'Schlüsselbund' }).waitFor(); const x = await main(); if (!/Mo, Di, Mi, Do, Fr, Sa 04:15/.test(x) || !/ohne Rückmeldung/.test(x)) throw new Error(x.slice(0, 300)); await p.locator('.acts').getByRole('button', { name: 'Löschen' }).click(); await dlg('Löschen').click(); await gone(); await wait(300); return (await api('GET', '/jobs')).length === 2; });
await t('Bericht nennt fehlgeschlagenen Job', async () => { await go('uebersicht'); await wait(300); return /Backup-Job.*zuletzt fehlgeschlagen/s.test(await main()); });
await t('Datenträger über alle Hosts', async () => { await go('datentraeger'); await p.locator('table.grp-t tbody tr').first().waitFor(); const x = await main(); return /Archivplatte/.test(x) && /atlas/.test(x) && (await p.locator('table.grp-t th', { hasText: 'Host' }).count()) === 1; });
await t('Datenträger manuell anlegen und bearbeiten', async () => {
  await go('datentraeger');
  await p.locator('.acts').getByRole('button', { name: 'Disk anlegen' }).click();
  await p.getByRole('dialog', { name: 'Neuer Datenträger' }).waitFor();
  if ((await p.getByRole('dialog').getByLabel('Hostname').count()) !== 0) throw new Error('Hostname sichtbar');
  await field('Name').fill('Reserveplatte');
  await field('Eingebaut in').selectOption(String(s.atlas.id));
  await field('Modell').fill('HD-8000');
  await dlg('Anlegen').click();
  await gone();
  await p.locator('h1', { hasText: 'Reserveplatte' }).waitFor();
  await go('datentraeger');
  await p.getByRole('button', { name: 'Disk Reserveplatte bearbeiten' }).click();
  await p.getByRole('dialog', { name: 'Datenträger bearbeiten' }).waitFor();
  await field('Standort').fill('Schrank');
  await dlg('Speichern').click();
  await gone();
  await wait(400);
  const ok = /Schrank/.test(await main()) && /HD-8000/.test(await main());
  const id = (await api('GET', '/entities?q=Reserveplatte')).rows[0]?.id;
  if (id) await api('DELETE', '/entities/' + id);
  return ok;
});
await t('Topologie', async () => { await go('einstellungen/module'); await p.getByRole('switch', { name: 'Topologie' }).click(); await p.locator('.tn', { hasText: 'Topologie' }).click(); await p.locator('svg.topo a').first().waitFor(); const a = await p.locator('table[aria-label=Baum] tbody tr').count(); await p.getByRole('button', { name: 'alles', exact: true }).click(); await wait(200); const c = await p.locator('table[aria-label=Baum] tbody tr').count(); if (!(c > a)) throw new Error(a + ' ' + c); await p.locator('svg.topo a[aria-label="atlas"]').click(); await p.locator('h1', { hasText: /^atlas$/ }).waitFor(); });
await t('Seite schreiben, verlinken, abhaken', async () => {
  await go('einstellungen/module'); await p.getByRole('switch', { name: 'Seiten' }).click(); await p.locator('.tn', { hasText: 'Seiten' }).waitFor(); await go('seiten'); await p.getByRole('button', { name: 'Seite anlegen' }).click(); await field('Titel').fill('Neustart'); await dlg('Anlegen').click(); await gone();
  const area = p.getByLabel('Text in Markdown'); await area.fill('# Reihenfolge\n\n- [ ] Strom\n- [ ] Netz\n\n<b onclick=x>roh</b> [böse](javascript:alert(1))\n\n| Was | Wo |\n|---|---|\n| Schalter | Keller |\n\nSiehe '); await area.press('Control+End'); await p.getByRole('button', { name: 'Gerät' }).click(); await field('Gerät').fill('atlas'); await dlg('Einfügen').click(); await gone(); await p.locator('.pge-p a', { hasText: 'atlas' }).waitFor();
  await p.locator('.acts').getByRole('button', { name: 'Speichern' }).click(); await p.locator('.pgb .md').waitFor(); const x = await main();
  if (!x.includes('<b onclick=x>roh</b>') || (await p.locator('.md a[href^=javascript]').count()) || (await p.locator('.md table td').count()) !== 2) throw new Error('Darstellung');
  await p.getByRole('checkbox', { name: 'Strom' }).click(); await wait(600); if (!(await p.getByRole('checkbox', { name: 'Strom' }).isChecked())) throw new Error('Häkchen'); await p.locator('.rt a', { hasText: 'atlas' }).click(); await p.locator('h1', { hasText: 'atlas' }).waitFor(); await p.locator('h2', { hasText: 'Seiten' }).waitFor(); return /Neustart/.test(await main());
});
await t('Angefangener Text geht nicht verloren', async () => { const id = (await api('GET', '/pages'))[0].id; await go('seiten/' + id); await p.locator('.acts').getByRole('button', { name: 'Bearbeiten' }).click(); await p.getByLabel('Text in Markdown').fill('angefangen'); await go('inventar'); await go('seiten/' + id); if (!/Reihenfolge/.test(await main())) throw new Error('gespeichert?'); await p.locator('.acts').getByRole('button', { name: 'Bearbeiten' }).click(); if ((await p.getByLabel('Text in Markdown').inputValue()) !== 'angefangen') throw new Error('Entwurf fehlt'); await p.locator('.acts').getByRole('button', { name: 'Abbrechen' }).click(); await dlg('Verwerfen').click(); await gone(); return /Reihenfolge/.test(await main()); });
await t('Gleichzeitig geändert', async () => { const l = (await api('GET', '/pages'))[0], f = await api('GET', '/pages/' + l.id); await go('seiten/' + l.id); await p.locator('.acts').getByRole('button', { name: 'Bearbeiten' }).click(); await api('PUT', '/pages/' + l.id, { title: f.title, body: f.body + '\n\nvon woanders', updated_at: f.updated_at }); await p.getByLabel('Text in Markdown').fill('meins'); await p.locator('.acts').getByRole('button', { name: 'Speichern' }).click(); await p.locator('.pge-h .err').waitFor(); const y = await p.locator('.pge-h .err').textContent(); await p.locator('.acts').getByRole('button', { name: 'Abbrechen' }).click(); await dlg('Verwerfen').click(); await gone(); return /woanders geändert/.test(y) && (await api('GET', '/pages/' + l.id)).body.includes('von woanders'); });
await t('Suche findet Seiten und Jobs', async () => { await p.keyboard.press('/'); await p.locator('.pal input').fill('reihenfolge'); await p.locator('.pi', { hasText: 'Neustart' }).waitFor(); await p.locator('.pal input').fill('fotos'); await p.locator('.pi', { hasText: 'Fotos' }).first().waitFor(); await p.keyboard.press('Escape'); });
M.close();
await t('Eigenes Feld', async () => { await go('einstellungen/felder'); await p.locator('section', { hasText: 'Eigene Felder' }).last().getByRole('button', { name: 'Hinzufügen' }).click(); await field('Name').fill('Garantie bis'); await field('Art').selectOption('date'); await dlg('Speichern').click(); await gone(); await wait(400); await go('geraet/' + s.atlas.id); await p.locator('.acts').getByRole('button', { name: 'Bearbeiten' }).click(); await field('Garantie bis').fill('2027-05-01'); await dlg('Speichern').click(); await gone(); await wait(400); return /01\.05\.2027/.test(await main()); });
await t('Eigenes Feld als Spalte', async () => { await go('inventar?q=art:server'); await wait(400); await p.getByRole('button', { name: 'Spalten' }).click(); await p.getByLabel('Garantie bis', { exact: true }).click(); await dlg('Fertig').click(); await p.locator('th.c-fd button').click(); await wait(400); return (await p.locator('tr.er').first().locator('td.c-fd').textContent()).trim() === '01.05.2027'; });
await t('Kategorie umbenennen', async () => { await go('einstellungen/felder'); await p.getByRole('button', { name: 'Smarthome umbenennen' }).click(); await field('Name').fill('Hausautomatik'); await dlg('Speichern').click(); await gone(); await wait(400); return /Hausautomatik/.test(await main()); });
await t('Sichern, ändern, wiederherstellen', async () => {
  await go('einstellungen/sicherung'); await p.getByRole('button', { name: 'Jetzt sichern' }).click(); await p.getByRole('button', { name: 'Herunterladen' }).or(p.getByRole('link', { name: 'Herunterladen' })).first().waitFor();
  const [d] = await Promise.all([p.waitForEvent('download'), p.getByRole('link', { name: 'Herunterladen' }).first().click()]);
  if (!(await d.path())) throw new Error('kein Download');
  await go('geraet/' + s.atlas.id); await p.locator('.acts').getByRole('button', { name: 'Archivieren' }).click(); await wait(300); await p.locator('.acts').getByRole('button', { name: 'Löschen' }).click(); await dlg('Endgültig löschen').click(); await gone(); await wait(300);
  await go('geraet/' + s.atlas.id); if (!/gibt es nicht mehr/.test(await main())) throw new Error('nicht gelöscht');
  await go('einstellungen/sicherung'); await wait(300); await p.getByRole('button', { name: 'Wiederherstellen', exact: true }).last().click(); await dlg('Wiederherstellen').click(); await p.locator('.auth').waitFor();
  await p.getByLabel('Name').fill(USER); await p.locator('input[type=password]').fill(PASSWORD); await p.click('button.pri'); await p.locator('.app').waitFor();
  await go('geraet/' + s.atlas.id); await wait(300); return (await p.textContent('h1')) === 'atlas';
});
await t('Falsches Passwort', async () => { await go('einstellungen/sicherheit'); await p.getByRole('button', { name: 'Abmelden' }).click(); await p.locator('.auth').waitFor(); await p.getByLabel('Name').fill(USER); await p.locator('input[type=password]').fill('falsch-falsch-falsch'); await p.click('button.pri'); await p.locator('.err').waitFor(); await p.locator('input[type=password]').fill(PASSWORD); await p.click('button.pri'); await p.locator('.app').waitFor(); });
await t('Passwort ändern prüft', async () => { await go('einstellungen/sicherheit'); await p.getByRole('button', { name: 'Passwort ändern' }).click(); await field('Jetziges').fill('x'); await field('Neues Passwort').fill('abcdefghijklmn'); await field('wiederholen').fill('anders'); await dlg('Ändern').click(); await p.locator('[role=dialog] .err').waitFor(); await p.keyboard.press('Escape'); await gone(); });
await t('Unbekannte Seite', async () => { await go('quatsch'); return /Diese Seite gibt es nicht/.test(await main()); });
await t('Fokus bleibt im Dialog', async () => { await p.keyboard.press('?'); await p.locator('.pal').waitFor(); await p.keyboard.press('Tab'); await p.keyboard.press('Tab'); const a = await p.evaluate(() => !!document.activeElement.closest('.pal')); await p.keyboard.press('Escape'); await wait(80); return a; });

// Breiten, Themes, Schemata, Helligkeit
const ids = await p.evaluate(async () => { const m = await (await fetch('/api/v1/meta')).json(), j = await (await fetch('/api/v1/jobs')).json(); const g = await (await fetch('/api/v1/pages')).json(); return { page: g[0].id, job: j.find((x) => x.name === 'Fotos').id, iot: m.networks.find((n) => n.name === 'IoT').id, v6: m.networks.find((n) => n.name === 'Heim v6').id, g: m.networks.find((n) => n.name === 'Gäste').id }; });
const routes = { uebersicht: 'uebersicht', inventar: 'inventar', netze: 'netze', netz: 'netz/' + ids.iot + '?ip=10.77.33.20', netz22: 'netz/' + ids.g, v6: 'netz/' + ids.v6, geraet: 'geraet/' + s.atlas.id, container: `geraet/${s.atlas.id}/container`, disks: `geraet/${s.atlas.id}/disk`, backup: 'backup', job: 'backup/' + ids.job, datentraeger: 'datentraeger', topologie: 'topologie', seiten: 'seiten', seite: 'seiten/' + ids.page, schreiben: 'seiten/' + ids.page + '?bearbeiten=1', pruefen: 'pruefen', verlauf: 'verlauf', allgemein: 'einstellungen/allgemein', darstellung: 'einstellungen/darstellung', module: 'einstellungen/module', felder: 'einstellungen/felder', sicherung: 'einstellungen/sicherung', sicherheit: 'einstellungen/sicherheit' };
for (const theme of ['nodus', 'strang']) for (const scheme of ['erika', 'blaupause']) for (const mode of ['dark', 'light']) {
  const reduced = scheme === 'blaupause' || mode === 'light';
  await go('einstellungen/darstellung'); await p.setViewportSize({ width: 1440, height: 900 });
  await p.click(`.thc[data-theme=${theme}]`); await wait(80); await p.click(`.smp[data-scheme=${scheme}][data-mode=${mode}]`); await wait(150);
  for (const w of reduced ? [390, 1440] : [320, 390, 640, 768, 901, 1024, 1240, 1440, 1920]) {
    await p.setViewportSize({ width: w, height: w < 700 ? 844 : 900 });
    for (const [name, r] of Object.entries(routes)) {
      await go(r);
      const o = await p.evaluate(() => {
        const out = [], vw = document.documentElement.clientWidth;
        if (document.documentElement.scrollWidth > vw) out.push('Seite breiter');
        for (const s of document.querySelectorAll('#main, #main .scroll, .insp')) if (s.scrollWidth > s.clientWidth + 1 && !s.classList.contains('wide-x')) out.push('Überlauf ' + s.className + ' ' + s.scrollWidth + '>' + s.clientWidth);
        for (const e of document.querySelectorAll('button, a, input, select')) { const b = e.getBoundingClientRect(); if (b.width && !e.closest('.exp,.seg,.skip,[hidden],.sr,.wide-x,.ox') && !e.classList.contains('skip') && !e.classList.contains('sr') && (b.right > vw + 1 || b.left < -1)) out.push('außen ' + (e.ariaLabel ?? e.textContent.trim()).slice(0, 20)); }
        for (const e of document.querySelectorAll('button')) if (!e.textContent.trim() && !e.ariaLabel && !e.title) out.push('ohne Namen ' + e.className);
        if (vw <= 900) for (const e of document.querySelectorAll('.acts .btn, .tool, .acts2 .btn')) { const b = e.getBoundingClientRect(); if (b.width && b.height < 32 && !e.closest('.exp')) out.push('klein ' + (e.ariaLabel ?? e.textContent.trim()).slice(0, 20) + ' ' + b.height); }
        return [...new Set(out)].slice(0, 4);
      });
      if (o.length) { bad++; console.log('FEHLER', theme, scheme, mode, w, name, o.join('; ')); } else ok++;
      if (shots && (w === 1440 || w === 390)) await p.screenshot({ path: `${shots}/${theme}-${scheme}-${mode}-${w}-${name}.png` });
    }
  }
}
await t('Schublade auf schmal', async () => { await p.setViewportSize({ width: 390, height: 844 }); await go('uebersicht'); await p.click('.exp-btn'); await wait(300); if (shots) await p.screenshot({ path: shots + '/schublade.png' }); await p.locator('.tn', { hasText: 'Inventar' }).first().click(); await wait(400); return (await p.textContent('h1')) === 'Inventar' && !(await p.evaluate(() => document.querySelector('.app').classList.contains('drawer'))); });
await t('Dialog auf schmal', async () => { await go('inventar'); await go('geraet/' + s.atlas.id); await p.locator('.acts').getByRole('button', { name: 'Bearbeiten' }).click(); await wait(400); if (shots) await p.screenshot({ path: shots + '/dialog-390.png' }); const x = await p.evaluate(() => { const d = document.querySelector('.pal'); return d.scrollWidth <= d.clientWidth + 1 && d.getBoundingClientRect().right <= 391; }); await p.keyboard.press('Escape'); await gone(); return x; });
await t('Dialog breit', async () => { await p.setViewportSize({ width: 1440, height: 900 }); await p.locator('.acts').getByRole('button', { name: 'Bearbeiten' }).click(); await wait(400); if (shots) await p.screenshot({ path: shots + '/dialog-1440.png' }); await p.keyboard.press('Escape'); await gone(); await p.keyboard.press('Control+k'); await wait(200); if (shots) await p.screenshot({ path: shots + '/palette.png' }); await p.keyboard.press('Escape'); });
await go('einstellungen/darstellung'); await p.click('.thc[data-theme=nodus]'); await wait(80); await p.click('.smp[data-scheme=erika][data-mode=dark]');
if (errs.length) { bad++; console.log('KONSOLE', [...new Set(errs)].slice(0, 6)); }
if (foreign.length) { bad++; console.log('FREMDE ANFRAGEN', foreign.slice(0, 5)); }
console.log(`${ok} in Ordnung, ${bad} Fehler`);
await b.close();
process.exit(bad ? 1 : 0);
