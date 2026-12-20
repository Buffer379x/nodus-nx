// Durchläufe im Browser gegen eine leere Instanz (Nodus.nx 1.1.9). Aufruf: node e2e.mjs <url> [ordner für Bilder]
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
const drawer = () => p.locator('.edrawer-slot.open .edrawer');
const drawerOpen = () => p.locator('.edrawer-slot.open').waitFor();
const drawerClosed = () => p.locator('.edrawer-slot.open').waitFor({ state: 'detached' });
const field = (l) => p.locator('[role=dialog] label', { hasText: l }).locator('input,select,textarea').first();
const dlg = (n) => p.locator('[role=dialog]').getByRole('button', { name: n, exact: true });
const gone = () => p.locator('[role=dialog]').waitFor({ state: 'detached' });
const ds = () => p.evaluate(() => ({ ...document.documentElement.dataset }));

await p.goto(url);
await t('Einrichten: Prüfung', async () => { await p.getByLabel('Name').fill(USER); await p.getByLabel('Passwort', { exact: false }).first().fill('kurz'); await p.getByLabel('Passwort wiederholen').fill('kurz'); await p.click('button.pri'); await p.locator('.err').waitFor(); return /Zeichen/.test(await p.textContent('.err')); });
await t('Einrichten', async () => { await p.locator('input[type=password]').nth(0).fill(PASSWORD); await p.locator('input[type=password]').nth(1).fill(PASSWORD); await p.click('button.pri'); await p.locator('.app').waitFor(); await wait(200); return (await p.textContent('h1')) === 'Einstellungen'; });
if (bad) { console.log('Abbruch: Einrichtung gescheitert'); await b.close(); process.exit(1); }
await t('Version in der Statusleiste', async () => /v1\.1\.9/.test(await p.textContent('.status .ver')));
await t('Leeres Dashboard ohne +Netz', async () => {
  await go('dashboard');
  const txt = await main();
  return (await p.textContent('h1')) === 'Dashboard' && /VLANs/.test(txt) && (await p.locator('.acts').getByRole('button', { name: 'Netz' }).count()) === 0;
});
await t('Alt-Routen leiten auf Dashboard', async () => {
  for (const r of ['uebersicht', 'inventar', 'netze']) {
    await go(r);
    if ((await p.textContent('h1')) !== 'Dashboard') throw new Error(r + ' -> ' + await p.textContent('h1'));
  }
});
await t('Navigation schlank (ohne Hosts, Inventar, Alle Netze)', async () => {
  const txt = await p.textContent('#tree');
  return /Dashboard/.test(txt) && !/Statusbericht|Alle Netze|Inventar|Hosts/.test(txt);
});
await t('Netz über Einstellungen → VLANs anlegen', async () => {
  await go('einstellungen');
  const firstTab = await p.locator('.set-tab').first().textContent();
  if (firstTab?.trim() !== 'Allgemein') throw new Error('Erster Tab ' + firstTab);
  // Einstellungen nutzen die volle Seitenbreite.
  const full = await p.evaluate(() => {
    const m = document.querySelector('#main').getBoundingClientRect().width;
    const s = document.querySelector('.set').getBoundingClientRect().width;
    return Math.abs(m - s) < 2;
  });
  if (!full) throw new Error('Einstellungen nicht volle Breite');
  await go('einstellungen/vlans');
  await p.locator('section', { hasText: 'VLANs' }).first().getByRole('button', { name: 'Hinzufügen' }).click();
  await field('Name').fill('Werkstatt');
  await field('Präfix').fill('10.77.50.0/99');
  await dlg('Anlegen').click();
  await p.locator('[role=dialog] .err').waitFor();
  await field('Präfix').fill('10.77.50.0/24');
  await field('VLAN').fill('50');
  await field('Gateway').fill('10.77.50.1');
  await dlg('Anlegen').click();
  await gone();
  await wait(400);
  if (!/VLANs/.test(await p.textContent('#tree'))) throw new Error('VLANs fehlt');
  await p.locator('#tree .tn', { hasText: 'Werkstatt' }).click();
  await wait(300);
  return (await p.locator('.bx10[data-cell]').count()) === 256 && (await p.textContent('h1')) === '50 Werkstatt';
});
await t('VLAN-Seite: Raster & +Eintrag, ohne Details/Verlauf-Button', async () => {
  const acts = await p.locator('.acts').textContent();
  return /Raster/.test(acts) && /Eintrag/.test(acts) && !/Details|Bereich|Bearbeiten/.test(acts) && (await p.locator('.hist-b').count()) === 0 && (await p.locator('.det').count()) === 0 && (await p.locator('.rng-h button').count()) === 0;
});
await t('VLANs in Navigation ohne Aufklappen', async () => (await p.locator('#tree .tn[data-node^="n-"] .tw svg').count()) === 0);
await t('Eintrag an Adresse über Slide-In-Drawer', async () => {
  await p.click('[data-cell="10.77.50.7"]');
  await drawerOpen();
  await drawer().getByRole('button', { name: 'Eintrag', exact: true }).click();
  await field('Name').fill('Bohrwerk');
  await field('Art').selectOption('iot');
  await field('MAC').fill('00:00:5e:00:53:f1');
  await dlg('Anlegen').click();
  await gone();
  await wait(400);
  await drawerOpen();
  return /Bohrwerk/.test(await drawer().textContent()) && /10\.77\.50\.7/.test(await drawer().textContent()) && (await p.textContent('h1')) === '50 Werkstatt';
});
await t('Drawer bearbeiten mit Tag (ohne Kategorie und eigene Felder)', async () => {
  await drawer().getByRole('button', { name: 'Bearbeiten' }).click();
  if ((await p.locator('[role=dialog] label', { hasText: 'Kategorie' }).count()) !== 0) throw new Error('Kategorie noch sichtbar');
  if ((await p.locator('[role=dialog]', { hasText: 'Eigene Felder' }).count()) !== 0) throw new Error('Eigene Felder noch sichtbar');
  await field('Name').fill('Bohrwerk Nord');
  await field('Standort').fill('Werkstatt');
  await field('Tags').fill('laut, alt');
  await dlg('Speichern').click();
  await gone();
  await wait(400);
  const x = await drawer().textContent();
  return /Bohrwerk Nord/.test(x) && /laut/.test(x);
});
await t('Fehler am Feld', async () => { await p.keyboard.press('Escape'); await drawerClosed(); await p.keyboard.press('n'); await dlg('Anlegen').click(); await p.locator('[role=dialog] .err').waitFor(); await p.keyboard.press('Escape'); await gone(); });
await t('Archivieren und zurück im Drawer', async () => {
  await p.click('[data-cell="10.77.50.7"]');
  await drawerOpen();
  await drawer().getByRole('button', { name: 'Archivieren' }).click();
  await drawer().getByRole('button', { name: 'Wiederherstellen' }).waitFor();
  await drawer().getByRole('button', { name: 'Wiederherstellen' }).click();
  await drawer().getByRole('button', { name: 'Archivieren' }).waitFor();
  await p.keyboard.press('Escape');
  await drawerClosed();
});

const api = await client(url), s = await seed(api, 1200);
await wait(1500);
await t('Änderungen erscheinen ohne Neuladen', async () => /IoT/.test(await p.textContent('#tree')));
await t('Dashboard mit VLAN-Karten, Suche und Bereichsstreifen', async () => {
  const iot = (await api('GET', '/meta')).networks.find((n) => n.name === 'IoT');
  const dhcp = iot?.ranges?.[0];
  if (dhcp) await api('PUT', `/networks/${iot.id}/ranges/${dhcp.id}`, { from: dhcp.from, to: dhcp.to !== dhcp.from ? dhcp.to : '', type: dhcp.type, label: dhcp.label ?? '', color: 2 });
  await go('dashboard');
  await p.locator('.nm-card').first().waitFor();
  await p.locator('tr.ip-row[data-c="2"]').first().waitFor();
  const cards = await p.locator('.nm-card').count();
  const stripes = await p.locator('tr.ip-row[data-c]').count();
  const hasTagsCol = await p.locator('thead th', { hasText: 'Tags' }).count();
  const hasLautTag = await p.locator('tbody .tag-chip', { hasText: 'laut' }).count();
  await p.fill('#allNetSearch', '10.77.33.20');
  await wait(100);
  const hits = await p.locator('tbody tr.ip-row').count();
  await p.locator('tbody tr.ip-row').first().click();
  await drawerOpen();
  await drawer().getByText('10.77.33.20').first().waitFor();
  const dTxt = await drawer().textContent();
  await p.keyboard.press('Escape');
  await drawerClosed();
  await p.fill('#allNetSearch', '');
  await p.focus('#main');
  return cards >= 1 && hits >= 1 && /10\.77\.33\.20/.test(dTxt) && stripes >= 1 && hasTagsCol === 1 && hasLautTag >= 1;
});
await t('Palette findet Objekt und öffnet Drawer', async () => {
  await p.keyboard.press('Control+k');
  await p.locator('.pal input').fill('medien');
  await wait(300);
  await p.keyboard.press('Enter');
  await drawerOpen();
  const x = await drawer().textContent();
  await p.keyboard.press('Escape');
  await drawerClosed();
  return /medienserver/.test(x) && /atlas/.test(x);
});
await t('Palette springt zur Adresse', async () => {
  await p.keyboard.press('Control+k');
  await p.locator('.pal input').fill('10.77.33.20');
  await wait(300);
  await p.locator('.pi', { hasText: 'im Raster' }).click();
  await wait(500);
  const x = await main();
  return /10\.77\.33\.20/.test(x) && /doppelt dokumentiert/.test(x);
});
await t('Raster und Tabelle auf gleicher Höhe', async () => {
  const tops = await p.evaluate(() => {
    const g = document.querySelector('.map10').getBoundingClientRect().top;
    const tb = document.querySelector('.tbl10-panel table').getBoundingClientRect().top;
    return [Math.round(g), Math.round(tb)];
  });
  return Math.abs(tops[0] - tops[1]) <= 1;
});
await t('VLAN-Zeile öffnet keine Details, nur Icon/Enter; ohne Kopieren-Button und mit Tags-Spalte', async () => {
  await p.locator('.tbl10-panel tr.ip-row td:nth-child(2)').first().click();
  await wait(200);
  if ((await p.locator('.edrawer-slot.open').count()) !== 0) throw new Error('Zeilenklick hat Details geöffnet');
  const hasTagsCol = await p.locator('.tbl10-panel thead th', { hasText: 'Tags' }).count();
  const copyBtns = await p.locator('.map10-top .tool[aria-label*="kopieren"], .tbl10-panel .tool[aria-label*="kopieren"]').count();
  const plusPills = await p.locator('.tbl10-panel tr.ip-row td .kind-pill').count();
  await p.locator('.tbl10-panel tr.ip-row .acts-td button').first().click();
  await drawerOpen();
  const drawerCopy = await drawer().locator('button', { hasText: 'IP kopieren' }).count();
  await drawer().getByRole('button', { name: 'Details schließen' }).click();
  await drawerClosed();
  return hasTagsCol === 1 && copyBtns === 0 && plusPills === 0 && drawerCopy === 0;
});
await t('Raster mit Tasten (Pfeile, Enter, m, Esc) ohne j/k', async () => {
  await p.focus('#main');
  await p.keyboard.press('ArrowDown');
  await wait(80);
  const firstRow = await p.evaluate(() => document.activeElement?.textContent?.trim() ?? '');
  if (!firstRow) throw new Error('ArrowDown hat keine Zeile gewählt');
  await p.keyboard.press('j');
  await wait(60);
  if ((await p.evaluate(() => document.activeElement?.textContent?.trim() ?? '')) !== firstRow) throw new Error('j sollte nicht mehr navigieren');
  await p.keyboard.press('ArrowDown');
  await wait(80);
  const secondRow = await p.evaluate(() => document.activeElement?.textContent?.trim() ?? '');
  if (!secondRow || secondRow === firstRow) throw new Error('zweites ArrowDown hat Zeile nicht gewechselt');
  await p.keyboard.press('ArrowUp');
  await wait(80);
  await p.keyboard.press('m');
  await wait(80);
  const cellIp = await p.evaluate(() => document.activeElement?.dataset?.cell ?? '');
  if (!cellIp) throw new Error('m hat keine Zelle fokussiert');
  await p.click('[data-cell="10.77.33.20"]');
  await drawerOpen();
  await drawer().getByRole('button', { name: 'Details schließen' }).click();
  await drawerClosed();
  await p.focus('#main');
  await p.keyboard.press('m');
  await p.keyboard.press('ArrowRight');
  await p.keyboard.press('ArrowDown');
  await wait(100);
  if ((await p.evaluate(() => document.activeElement.dataset.cell)) !== '10.77.33.31') throw new Error('Zelle falsch');
  await p.keyboard.press('Enter');
  await drawerOpen();
  const txt = await drawer().textContent();
  await drawer().getByRole('button', { name: 'Details schließen' }).click();
  await drawerClosed();
  // Esc im Adressraster (ohne offenen Drawer) kehrt zur Liste zurück, Raster bleibt offen.
  await p.focus('#main');
  await p.keyboard.press('m');
  await wait(80);
  if (!(await p.evaluate(() => !!document.activeElement?.closest('#hex')))) throw new Error('m hat Raster nicht fokussiert');
  await p.keyboard.press('Escape');
  await wait(80);
  if (await p.evaluate(() => !!document.activeElement?.closest('#hex'))) throw new Error('Esc hängt im Raster fest');
  if ((await p.locator('.ws10.map-hidden').count()) !== 0) throw new Error('Esc sollte Raster offen lassen');
  // m im Adressraster schließt es wieder und Pfeiltasten navigieren danach wieder durch die Liste!
  await p.keyboard.press('m');
  await wait(80);
  await p.keyboard.press('ArrowDown');
  await wait(80);
  await p.keyboard.press('m');
  await wait(200);
  if ((await p.locator('.ws10.map-hidden').count()) !== 1) throw new Error('m im Raster hat nicht geschlossen');
  if (await p.evaluate(() => !!document.activeElement?.closest('#hex'))) throw new Error('m hängt im Raster fest');
  await p.keyboard.press('ArrowDown');
  await wait(80);
  const afterClose1 = await p.evaluate(() => document.activeElement?.textContent?.trim() ?? '');
  await p.keyboard.press('ArrowDown');
  await wait(80);
  const afterClose2 = await p.evaluate(() => document.activeElement?.textContent?.trim() ?? '');
  if (!afterClose1 || !afterClose2 || afterClose1 === afterClose2) throw new Error(`Pfeiltasten nach Schließen per m kaputt: ${afterClose1} -> ${afterClose2}`);
  await p.keyboard.press('m');
  await wait(200);
  if ((await p.locator('.ws10.map-hidden').count()) !== 0) throw new Error('m hat Raster nicht wieder geöffnet');
  return /10\.77\.33\.31/.test(txt) && /nicht beobachtet/.test(txt);
});
await t('Volle IP in VLAN-Tabelle', async () => {
  const row = p.locator('.tbl10-panel tr.ip-row td:first-child .ip').first();
  await row.waitFor();
  const full = (await row.textContent()).trim();
  const hasBold = (await row.locator('b').count()) === 1 && (await row.locator('i').count()) === 1;
  return hasBold && /^\d+\.\d+\.\d+\.\d+$/.test(full);
});
await t('Reservieren mit visueller Farbauswahl im Popup', async () => {
  await p.click('[data-cell="10.77.33.31"]');
  await drawerOpen();
  await drawer().getByRole('button', { name: 'Reservieren' }).click();
  await field('Bezeichnung').fill('Reserve');
  if ((await p.locator('[role=dialog] .color-dots .cdot').count()) !== 9) throw new Error('Farbpunkte fehlen');
  if ((await p.locator('[role=dialog] .cdot-none').count()) !== 0) throw new Error('ohne-Farbe noch vorhanden');
  if ((await p.locator('[role=dialog] .color-dots .cdot[data-c="0"]').getAttribute('aria-pressed')) !== 'true') throw new Error('Grau nicht Standard');
  await p.locator('[role=dialog] .color-dots .cdot[data-c="3"]').click();
  await dlg('Anlegen').click();
  await gone();
  await wait(400);
  const cls = await p.locator('[data-cell="10.77.33.31"]').getAttribute('class');
  const rngBtns = await p.locator('tr.rng-h button').count();
  await p.keyboard.press('Escape');
  await drawerClosed();
  // Auf VLANs- und Tags-Seite steht kein Farbname als Text hinter den Farbpunkten; 9 Punkte passen in eine Zeile.
  const back = await p.evaluate(() => location.hash.slice(2));
  await go('einstellungen/vlans');
  const areaDotText = await p.locator('.area-or .color-dots').first().textContent();
  const addBtns = await p.locator('.sec .h .btn.pri').count();
  await go('einstellungen/felder');
  const tagsTab = await p.locator('.set-tab[aria-current="page"]').textContent();
  const tagTxt = await main();
  const tagDotText = (await p.locator('.tag-card .color-dots').count()) ? (await p.locator('.tag-card .color-dots').first().textContent()).trim() : '';
  const dotsOneRow = await p.evaluate(() => {
    const dots = [...document.querySelectorAll('.tag-card .color-dots')][0]?.querySelectorAll('.cdot');
    if (!dots || dots.length !== 9) return false;
    const ys = [...dots].map((d) => Math.round(d.getBoundingClientRect().top));
    return Math.max(...ys) - Math.min(...ys) <= 1;
  });
  await go('einstellungen/module');
  const hasCore = /Immer dabei/.test(await main());
  await go(back);
  const iot = (await api('GET', '/meta')).networks.find((n) => n.name === 'IoT');
  const res = iot.ranges.find((r) => r.label === 'Reserve');
  if (res) await api('DELETE', `/networks/${iot.id}/ranges/${res.id}`);
  return /reserved/.test(cls) && rngBtns === 0 && areaDotText.trim() === '' && tagDotText === '' && dotsOneRow && tagsTab?.trim() === 'Tags' && !/Kategorien|Eigene Felder/.test(tagTxt) && addBtns >= 2 && !hasCore;
});
await t('Raster-Filter im Dropdown ohne Versatz, Legende in einer Spalte und Variante C', async () => {
  const topText = await p.textContent('.map10-top');
  if (/10\/Zeile/.test(topText)) throw new Error('10/Zeile noch sichtbar');
  const gridBefore = await p.evaluate(() => Math.round(document.querySelector('#hex').getBoundingClientRect().top));
  await p.locator('.map-flt').click();
  await p.locator('.map-flt-pop').waitFor();
  const gridOpen = await p.evaluate(() => Math.round(document.querySelector('#hex').getBoundingClientRect().top));
  if (Math.abs(gridBefore - gridOpen) > 1) throw new Error(`Raster verrutscht: ${gridBefore} -> ${gridOpen}`);
  await p.locator('.map-flt-item').first().click();
  await wait(100);
  const off = await p.locator('.bx10.off').count();
  await p.locator('.map-flt-reset').click();
  await p.keyboard.press('Escape');
  await wait(100);
  if ((await p.locator('.map-flt-pop').count()) !== 0) throw new Error('Filter-Popover schließt nicht mit Esc');
  const rights = await p.evaluate(() => [...document.querySelectorAll('.g10-lg em')].map((el) => Math.round(el.getBoundingClientRect().right)));
  const aligned = rights.length >= 2 && Math.max(...rights) - Math.min(...rights) <= 1;
  const rngSub = await p.locator('.rng-c .rng-c-sub').first().textContent();
  const hasBar = (await p.locator('.rng-c .mini-bar span').count()) >= 1;
  return off > 100 && aligned && /10\.77\.33\.100/.test(rngSub) && /10\.77\.33\.199/.test(rngSub) && hasBar;
});
await t('Legende blendet aus', async () => { await p.locator('.g10-lg button', { hasText: 'DHCP' }).click(); const n = await p.locator('.bx10.dhcp.off').count(); await p.locator('.g10-lg button', { hasText: 'DHCP' }).click(); return n > 80; });
await t('Raster ein- und ausblenden', async () => { await p.getByRole('button', { name: 'Adressraster ausblenden' }).click(); await wait(200); const off = await p.locator('.ws10.map-hidden').count(); await p.getByRole('button', { name: 'Adressraster einblenden' }).click(); await wait(200); return off === 1 && (await p.locator('.ws10.map-hidden').count()) === 0; });
await t('Konflikt prüfen', async () => { await p.focus('#main'); await p.keyboard.press('g'); await p.keyboard.press('p'); await wait(400); const x = await main(); return /10\.77\.33\.20/.test(x) && /Fernseher/.test(x) && /Drucker/.test(x); });
await t('Alles exportieren', async () => { await go('einstellungen/export'); for (const f of ['XLSX', 'CSV', 'JSON']) { const [d] = await Promise.all([p.waitForEvent('download'), p.getByRole('button', { name: 'Gesamte Dokumentation als ' + f }).click()]); if (readFileSync(await d.path()).length < 2000) throw new Error(f); } });
await t('Suchfeld oben rechts', async () => { const x = await p.evaluate(() => { const r = document.querySelector('.path .find').getBoundingClientRect(); return [innerWidth - r.right, r.top, document.querySelectorAll('.exp .find').length]; }); await p.locator('.path .find').click(); await p.locator('.pal input').waitFor(); await p.keyboard.press('Escape'); await wait(100); return x[0] < 40 && x[1] < 40 && x[2] === 0; });
await t('Verlauf filtern und laden', async () => { await go('verlauf'); await wait(300); const a = await p.locator('table.log tr').count(); await p.getByRole('button', { name: 'Ältere laden' }).click(); await wait(400); const c = await p.locator('table.log tr').count(); await p.getByLabel('Verlauf durchsuchen').fill('bohrwerk'); await wait(500); const d = await p.locator('table.log tbody tr').count(); if (!(c > a && d > 0 && d < 30)) throw new Error([a, c, d].join()); });

await t('Footer: Einstellungen zuerst, dann quadratisches Dunkel/Hell', async () => {
  await go('dashboard');
  const info = await p.evaluate(() => {
    const items = [...document.querySelectorAll('.nav-f a, .nav-f button')];
    return items.map((el) => {
      const r = el.getBoundingClientRect();
      const s = getComputedStyle(el);
      return { tag: el.tagName, label: el.getAttribute('aria-label'), text: el.textContent.trim(), w: Math.round(r.width), h: Math.round(r.height), bw: s.borderTopWidth };
    });
  });
  if (info.map((x) => x.label).join() !== 'Einstellungen,Dunkel,Hell') throw new Error(JSON.stringify(info));
  const [set, dark, light] = info;
  return set.text === 'Einstellungen' && set.w > dark.w && set.bw !== '0px' && dark.bw !== '0px' && light.bw !== '0px'
    && Math.abs(dark.w - dark.h) <= 1 && Math.abs(light.w - light.h) <= 1
    && Math.abs(set.h - dark.h) <= 1 && Math.abs(dark.h - light.h) <= 1;
});
await t('Hell und zurück', async () => { await p.click('.nav-f [aria-label=Hell]'); const a = (await ds()).mode; await p.click('.nav-f [aria-label=Dunkel]'); return a === 'light' && (await ds()).mode === 'dark'; });
await t('Standard ist Nodus und Erika', async () => { const d = await ds(); return d.theme === 'nodus' && d.scheme === 'erika'; });
await t('Theme und Schema in den Einstellungen', async () => { await go('einstellungen/darstellung'); await p.click('.thc[data-theme=strang]'); await wait(200); await p.click('.smp[data-scheme=blaupause][data-mode=light]'); await wait(300); const d = await ds(); return d.theme === 'strang' && d.scheme === 'blaupause' && d.mode === 'light' && (await p.evaluate(() => getComputedStyle(document.body).fontFamily)).includes('Atkinson'); });
await t('bleibt nach Neuladen und auf anderem Gerät', async () => { await p.reload(); await p.locator('.app').waitFor(); const d = await ds(); const c2 = await b.newContext(), q = await c2.newPage(); await q.goto(url); await q.locator('.auth').waitFor(); const e = await q.evaluate(() => ({ ...document.documentElement.dataset })); await c2.close(); return d.theme === 'strang' && d.mode === 'light' && e.theme === 'strang' && e.scheme === 'blaupause' && e.mode === 'dark'; });
await t('Logo bleibt in jedem Theme gleich', async () => { const logo = () => p.evaluate(() => { const e = document.querySelector('.nav-h .brand'); return e.innerHTML.replace(/<!--.*?-->/g, '') + [...e.querySelectorAll('span')].map((x) => `${x.offsetWidth}x${x.offsetHeight}`).join(); }); await go('einstellungen/darstellung'); const a = await logo(); await p.click('.thc[data-theme=nodus]'); await wait(300); const c = await logo(); await p.click('.thc[data-theme=strang]'); await wait(300); return a === c && (await p.locator('.thc .mark').count()) === 0; });
await t('Zeilenhöhe wirkt', async () => { await go('einstellungen/darstellung'); await p.getByRole('button', { name: 'weit' }).click(); await wait(300); await go('dashboard'); await p.locator('tbody tr.ip-row').first().waitFor(); const h = await p.locator('tbody tr.ip-row').first().evaluate((x) => x.offsetHeight); await go('einstellungen/darstellung'); await p.getByRole('button', { name: 'normal' }).click(); await wait(200); return h >= 28; });

const M = await mock(process.env.MOCK_HOST);
const itg = (name) => p.locator('section.itg', { has: p.getByRole('heading', { name, exact: true }) });
await t('Anbindung: falscher Schlüssel', async () => { await go('einstellungen/anbindungen'); await p.getByRole('button', { name: 'Unraid', exact: true }).click(); if ((await p.getByLabel('Disks automatisch lesen').count()) !== 0) throw new Error('Disk-Automatik vorhanden'); await field('Name').fill('Werkbank'); await field('Adresse').fill(M.url); await field('API-Schlüssel').fill('falsch'); await dlg('Anlegen und prüfen').click(); await gone(); await itg('Werkbank').getByText('Prüfung nicht bestanden').waitFor(); return /abgelehnt/.test(await itg('Werkbank').textContent()) && (await itg('Werkbank').getByRole('button', { name: 'Jetzt abgleichen' }).count()) === 0; });
await t('Anbindung: Prüfung bestanden', async () => { await itg('Werkbank').getByRole('button', { name: 'Bearbeiten' }).click(); if ((await field('API-Schlüssel').inputValue()) !== '') throw new Error('Schlüssel sichtbar'); await field('API-Schlüssel').fill(KEY); await dlg('Speichern').click(); await gone(); await itg('Werkbank').getByRole('button', { name: 'Jetzt abgleichen' }).waitFor(); await itg('Werkbank').getByRole('button', { name: 'Prüfbericht' }).click(); const x = await itg('Werkbank').textContent(); return /3 gemeldet, 1 gestoppt/.test(x) && !/drehbank/.test(x) && /nie automatisch/.test(x); });
await t('Anbindung: Abgleich ohne Disks', async () => {
  await itg('Werkbank').getByRole('button', { name: 'Jetzt abgleichen' }).click();
  await itg('Werkbank').getByText('5 Datensätze').waitFor({ timeout: 20000 });
  await itg('Werkbank').getByRole('button', { name: 'Protokoll' }).click();
  await itg('Werkbank').getByText(/von Hand|nach Plan/).first().waitFor();
  return (await api('GET', '/entities?q=' + encodeURIComponent('quelle:unraid'))).total === 5;
});
await t('Disks nur manuell nach Bestätigung', async () => {
  await go('einstellungen/module');
  if ((await p.locator('.disk-cfg').count()) !== 0) throw new Error('Datenträger-Einstellungen sichtbar obwohl Modul aus');
  await p.getByRole('switch', { name: 'Datenträger' }).click();
  await p.locator('.tn[data-node="disks-grp"]').waitFor();
  await p.locator('.tn[data-node="m-d"]').waitFor();
  await p.locator('.tn[data-node="m-st"]').waitFor();
  await p.locator('.disk-cfg').waitFor();
  try {
    // Altersstufen validieren und speichern.
    await p.getByLabel('Gelb ab (Jahre)').fill('5');
    await p.getByLabel('Rot ab (Jahre)').fill('3');
    await p.locator('.disk-cfg button[type=submit]').click();
    await p.locator('.disk-cfg .err').waitFor();
    await p.getByLabel('Gelb ab (Jahre)').fill('2');
    await p.getByLabel('Rot ab (Jahre)').fill('4');
    await p.locator('.disk-cfg button[type=submit]').click();
    await wait(300);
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
    if (total !== 6) return false;
    await go('datentraeger');
    await p.locator('table.grp-t tbody tr').first().waitFor();
    if ((await p.getByRole('button', { name: 'Disks abfragen' }).count()) !== 0) throw new Error('Disks abfragen noch auf Datenträger-Seite');
    // Abweichungswahl (Behalten / Übernehmen) an synchronisierter Disk prüfen.
    const disk = (await api('GET', '/entities?q=' + encodeURIComponent('art:disk quelle:unraid'))).rows[0];
    if (!disk) throw new Error('synchronisierte Disk fehlt');
    await api('PATCH', '/entities/' + disk.id, { set: { disk_firmware: '1A-alt', model: 'HD-4000-alt' } });
    await go('geraet/' + disk.id);
    await drawerOpen();
    await drawer().locator('.diff-card[data-diff="disk_firmware"]').waitFor();
    // Schriftarten der Quellen-Zusätze müssen gleich sein (z. B. Anschluss vs. Seriennummer).
    const srcFonts = await drawer().evaluate(() => {
      const f = {};
      for (const dt of document.querySelectorAll('.edrawer .facts dt')) {
        const dd = dt.nextElementSibling;
        const badge = dd?.querySelector('span[title^="Wert aus"], span[title^="Von Hand"]');
        if (badge) f[dt.textContent.trim()] = getComputedStyle(badge).fontFamily;
      }
      return f;
    });
    if (!srcFonts.Anschluss || !srcFonts.Seriennummer || srcFonts.Anschluss !== srcFonts.Seriennummer) throw new Error('Quellen-Schriftarten ungleich: ' + JSON.stringify(srcFonts));
    await drawer().locator('.diff-card[data-diff="disk_firmware"]').getByRole('button', { name: 'Behalten' }).click();
    await drawer().locator('.diff-card[data-diff="disk_firmware"]').waitFor({ state: 'detached' });
    // Im DiskForm ebenfalls Abweichungswahl und Übernehmen prüfen.
    await drawer().getByRole('button', { name: 'Bearbeiten' }).click();
    await p.getByRole('dialog', { name: 'Datenträger bearbeiten' }).waitFor();
    await p.getByRole('dialog').locator('.diff-card[data-diff="model"]').waitFor();
    await p.getByRole('dialog').locator('.diff-card[data-diff="model"]').getByRole('button', { name: 'Übernehmen' }).click();
    await p.getByRole('dialog').locator('.diff-card[data-diff="model"]').waitFor({ state: 'detached' });
    await p.keyboard.press('Escape');
    await gone();
    await p.keyboard.press('Escape');
    await drawerClosed();
    const after = await api('GET', '/entities/' + disk.id);
    return after.entity.disk_firmware === '1A-alt' && after.entity.model === 'HD-4000';
  } finally {
    await go('einstellungen/module');
    if (await p.getByRole('switch', { name: 'Datenträger' }).isChecked()) {
      await p.getByRole('switch', { name: 'Datenträger' }).click();
      await wait(300);
    }
  }
});
await t('Gast im Drawer und Abweichungswahl im VLAN-Eintrag', async () => {
  const id = (await api('GET', '/entities?q=drehbank')).rows[0].id;
  await api('PATCH', '/entities/' + id, { set: { vendor: 'Eigenbau' } });
  await api('PATCH', '/entities/' + id, { set: { name: 'drehbank-eigen' } });
  await go('geraet/' + id);
  await drawerOpen();
  await drawer().locator('.diff-card[data-diff="name"]').waitFor();
  const x = await drawer().textContent();
  await drawer().locator('.diff-card[data-diff="name"]').getByRole('button', { name: 'Übernehmen' }).click();
  await drawer().locator('.diff-card[data-diff="name"]').waitFor({ state: 'detached' });
  // Docker-/Container-Maske ohne Image, Netzmodus, Ports.
  await drawer().getByRole('button', { name: 'Bearbeiten' }).click();
  await p.getByRole('dialog', { name: 'Eintrag bearbeiten' }).waitFor();
  for (const lbl of ['Image', 'Netzmodus', 'Ports']) {
    if ((await p.locator('[role=dialog] label', { hasText: lbl }).count()) !== 0) throw new Error(lbl + ' noch in Maske');
  }
  await p.keyboard.press('Escape');
  await gone();
  await api('PATCH', '/entities/' + id, { set: { vendor: null } });
  await p.keyboard.press('Escape');
  await drawerClosed();
  const after = await api('GET', '/entities/' + id);
  return /Werkbank/.test(x) && /beispiel\/drehbank:1/.test(x) && /10\.77\.50\.31/.test(x) && after.entity.name === 'drehbank';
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
await t('Anbindung gestört steht unter Prüfen', async () => { const id = (await api('GET', '/integrations')).items[0].id, k = world.containers; world.down = true; await api('POST', `/integrations/${id}/sync`, {}); await go('pruefen'); await p.locator('.rv', { hasText: 'Werkbank gleicht nicht ab' }).waitFor(); world.down = false; await api('POST', `/integrations/${id}/sync`, {}); await wait(600); return (await p.locator('.rv', { hasText: 'gleicht nicht ab' }).count()) === 0 && k === world.containers; });
await t('UniFi: Geräte, Clients, Netz und Zuordnung über Quellen', async () => {
  await go('einstellungen/anbindungen'); await p.getByRole('button', { name: 'UniFi', exact: true }).click(); await field('Name').fill('Hausnetz'); await field('Adresse').fill(M.url); await field('API-Schlüssel').fill(KEY); await dlg('Anlegen und prüfen').click(); await gone();
  await itg('Hausnetz').getByRole('button', { name: 'Jetzt abgleichen' }).click(); await itg('Hausnetz').getByText('6 Datensätze').waitFor({ timeout: 20000 });
  const find = async (q) => (await api('GET', '/entities?q=' + q)).rows;
  const d = await find('drehbank'), w = await find('Werkbank'), sc = await find('Handscanner'), g = await find('Haupttor');
  if (d.length !== 1 || !d[0].sources.includes('unifi') || !d[0].sources.includes('unraid')) throw new Error('drehbank ' + JSON.stringify(d));
  if (w.length !== 1 || w[0].sources.length !== 2) throw new Error('Werkbank ' + JSON.stringify(w));
  if (g[0].kind !== 'gateway' || JSON.stringify(g).includes('203.0')) throw new Error('Gateway');
  if (sc[0].up !== 'Funkmast' || sc[0].status !== 'online') throw new Error('Client ' + JSON.stringify(sc));
  return (await api('GET', '/meta')).networks.some((n) => n.vlan === 51 && n.ranges.length === 1);
});
await t('Anbindung entfernen', async () => { await go('einstellungen/anbindungen'); await itg('Hausnetz').getByRole('button', { name: 'Entfernen' }).click(); await field('Einträge und Werte').selectOption('discard'); await dlg('Entfernen').click(); await gone(); await wait(600); await itg('Werkbank').getByRole('button', { name: 'Entfernen' }).click(); await field('Einträge und Werte').selectOption('discard'); await dlg('Entfernen').click(); await gone(); await wait(600); for (const r of (await api('GET', '/entities?q=bohrfutter')).rows) await api('DELETE', '/entities/' + r.id); for (const r of (await api('GET', '/entities?q=drehbank')).rows) await api('DELETE', '/entities/' + r.id); return (await api('GET', '/entities?q=' + encodeURIComponent('quelle:unraid'))).total === 0; });
await t('Docker über Socket-Proxy', async () => {
  await go('einstellungen/anbindungen'); await p.getByRole('button', { name: 'Docker', exact: true }).click(); await field('Name').fill('Schuppen'); if (await p.locator('.dlg input[type=password]').count()) throw new Error('fragt nach Zugang'); await field('Adresse').fill(M.url); await dlg('Anlegen und prüfen').click(); await gone();
  await itg('Schuppen').getByRole('button', { name: 'Jetzt abgleichen' }).click(); await itg('Schuppen').getByText('3 Datensätze').waitFor({ timeout: 20000 });
  const h = (await api('GET', '/entities?q=hobel')).rows[0], sc = (await api('GET', '/entities?q=saege')).rows[0];
  if (h.host_name !== 'schuppen' || h.ip !== '10.77.50.61' || sc.status !== 'online') throw new Error(JSON.stringify([h, sc]));
  await itg('Schuppen').getByRole('button', { name: 'Entfernen' }).click(); await field('Einträge und Werte').selectOption('discard'); await dlg('Entfernen').click(); await gone(); await wait(500);
  return (await api('GET', '/entities?q=' + encodeURIComponent('quelle:docker'))).total === 0;
});
await t('Modul ist aus, bis man es einschaltet', async () => { await go('backup'); if (!/Diese Seite gibt es nicht/.test(await main())) throw new Error('Seite da'); await go('einstellungen/module'); if ((await p.locator('.tn[data-node="disks-grp"]').count()) !== 0) throw new Error('Datenträger-Gruppe sichtbar obwohl aus'); await p.getByRole('switch', { name: 'Datenträger' }).click(); await p.locator('.tn[data-node="disks-grp"]').waitFor(); await p.locator('.tn[data-node="m-st"]').waitFor(); });
await t('Duplicati: Jobs ohne Geheimnisse', async () => {
  await go('einstellungen/anbindungen'); await p.getByRole('button', { name: 'Duplicati', exact: true }).click(); await field('Adresse').fill(M.url); await field('Passwort der Weboberfläche').fill(KEY); await dlg('Anlegen und prüfen').click(); await gone();
  await itg('Duplicati').getByRole('button', { name: 'Jetzt abgleichen' }).click(); await itg('Duplicati').getByText('2 Datensätze').waitFor({ timeout: 20000 });
  const j = await api('GET', '/jobs'), x = JSON.stringify(j) + JSON.stringify(await api('GET', '/export?format=json&scope=all'));
  if (j.length !== 2 || /nie-zeigen|ziel\.invalid|mnt\/ziel/.test(x)) throw new Error('verrät ' + j.length);
  return j.find((y) => y.name === 'Dokumente').failed && !j.find((y) => y.name === 'Fotos').failed;
});
await t('Wochenplan und Ergebnis (flach ohne Boxen, farbiger +Job)', async () => {
  await go('backup');
  await p.locator('table.week tbody tr').first().waitFor();
  const x = await main();
  const hasPriJob = (await p.locator('.acts .btn.pri', { hasText: 'Job' }).count()) === 1;
  const boxes = await p.locator('#main section.sec').count();
  return hasPriJob && boxes === 0 && /Fotos/.test(x) && /täglich/.test(x) && /1 Woche täglich/.test(x) && /WebDAV/.test(x) && (await p.locator('table.week .dan').count()) > 0 && (await p.locator('.tn', { hasText: 'Backup-Jobs' }).locator('.dan').count()) === 1;
});
await t('Eigener Job', async () => { await go('backup'); await p.locator('.acts').getByRole('button', { name: 'Job' }).click(); await field('Name').fill('Schlüsselbund'); await field('Uhrzeit').fill('25:00'); await dlg('Anlegen').click(); await p.locator('.dlg .err').waitFor(); await field('Uhrzeit').fill('04:15'); await field('Sonntag').uncheck(); await dlg('Anlegen').click(); await gone(); await p.locator('h1', { hasText: 'Schlüsselbund' }).waitFor(); const x = await main(); if (!/Mo, Di, Mi, Do, Fr, Sa 04:15/.test(x) || !/ohne Rückmeldung/.test(x)) throw new Error(x.slice(0, 300)); await p.locator('.acts').getByRole('button', { name: 'Löschen' }).click(); await dlg('Löschen').click(); await gone(); await wait(300); return (await api('GET', '/jobs')).length === 2; });
await t('Datenträger über alle Hosts', async () => { await go('datentraeger'); await p.locator('table.grp-t tbody tr').first().waitFor(); const x = await main(); return /Archivplatte/.test(x) && /atlas/.test(x) && (await p.locator('table.grp-t th', { hasText: 'Host' }).count()) === 1; });
await t('Datenträger manuell anlegen und bearbeiten (feste Disk-Maske, Freitext-Datum, i-Button)', async () => {
  await go('datentraeger');
  if ((await p.getByRole('button', { name: 'Disks abfragen' }).count()) !== 0) throw new Error('Disks abfragen vorhanden');
  if ((await p.locator('table.grp-t th').first().textContent())?.trim() !== 'Bezeichnung') throw new Error('Erste Spalte heißt nicht Bezeichnung');
  await p.locator('.acts').getByRole('button', { name: 'Disk anlegen' }).click();
  await p.getByRole('dialog', { name: 'Neuer Datenträger' }).waitFor();
  if ((await p.getByRole('dialog').getByLabel('Hostname').count()) !== 0) throw new Error('Hostname sichtbar');
  if ((await p.getByRole('dialog').getByLabel('Kategorie').count()) !== 0) throw new Error('Kategorie sichtbar');
  await field('Bezeichnung').fill('Reserveplatte');
  await field('Eingebaut in (Host)').selectOption(String(s.atlas.id));
  await field('Bay').fill('Bay 4');
  await field('Modell').fill('HD-8000');
  await field('RPM').fill('7200');
  await field('Puffer').fill('256 MB');
  await field('Seriennummer').fill('S77-9999');
  await field('Firmware-Update').selectOption('ja');
  await field('Herstellungsdatum').fill('05/2020');
  await field('Kaufdatum').fill('ca. 2021');
  await dlg('Anlegen').click();
  await gone();
  await drawerOpen();
  await drawer().getByText('Reserveplatte').first().waitFor();
  await p.keyboard.press('Escape');
  await drawerClosed();
  await go('datentraeger');
  const row = p.locator('table.grp-t tbody tr', { hasText: 'Reserveplatte' });
  if ((await row.locator('td').first().locator('a, button').count()) !== 0) throw new Error('Link in Bezeichnung-Spalte vorhanden');
  if ((await row.locator('.kind-pill').count()) !== 0) throw new Error('Update-Pill noch vorhanden');
  if ((await row.locator('span.warn', { hasText: 'ja' }).count()) !== 1) throw new Error('Update ja nicht gelb/orange');
  if ((await row.locator('.age.age-dan').count()) !== 1) throw new Error('Alterbalken nicht rot eingefärbt');
  // Zeilenklick darf keine Details öffnen, nur der i-Button.
  await row.locator('td').nth(2).click();
  await wait(150);
  if ((await p.locator('.edrawer-slot.open').count()) !== 0) throw new Error('Zeilenklick hat Details geöffnet');
  await row.getByRole('button', { name: 'Details zu Reserveplatte öffnen' }).click();
  await drawerOpen();
  await drawer().getByRole('button', { name: 'Bearbeiten' }).click();
  await p.getByRole('dialog', { name: 'Datenträger bearbeiten' }).waitFor();
  await field('Kommentar').fill('Ersatz im Schrank');
  await dlg('Speichern').click();
  await gone();
  await p.keyboard.press('Escape');
  await drawerClosed();
  await wait(400);
  const txt = await main();
  const ok = /Bay 4/.test(txt) && /HD-8000/.test(txt) && /7200/.test(txt) && /256 MB/.test(txt) && /S77-9999/.test(txt) && /Ersatz im Schrank/.test(txt) && /ca\. 2021/.test(txt);
  const id = (await api('GET', '/entities?q=Reserveplatte')).rows[0]?.id;
  if (id) await api('DELETE', '/entities/' + id);
  return ok;
});
await t('SMART Tests (Gruppe, EU-Datum, Bearbeiten, Archivieren, Löschen) und keine Topologie', async () => {
  await go('topologie');
  if (!/Diese Seite gibt es nicht/.test(await main())) throw new Error('Topologie noch erreichbar');
  const treeTxt = await p.textContent('#tree');
  if (!/SMART Tests/.test(treeTxt) || /Topologie/.test(treeTxt)) throw new Error('Navigation falsch: ' + treeTxt);
  await go('smart-tests');
  await p.locator('table.smart-t').waitFor();
  if ((await p.locator('.acts .btn.pri', { hasText: 'Test' }).count()) !== 1) throw new Error('+Test nicht farbig');
  await p.locator('.acts .btn.pri', { hasText: 'Test' }).click();
  await p.getByRole('dialog', { name: 'Neuer SMART Test' }).waitFor();
  await field('Datum').fill('31.02.2026');
  await dlg('Anlegen').click();
  await p.locator('[role=dialog] .err').waitFor();
  await field('Datum').fill('20.12.2026');
  await field('Testart').selectOption('SMART Extended');
  await field('Kommentar zum Lauf').fill('Quartalsprüfung');
  await dlg('Anlegen').click();
  await gone();
  await drawerOpen();
  if (!/20\.12\.2026/.test(await drawer().textContent())) throw new Error('SMART Test fehlt im Drawer');
  await drawer().getByRole('button', { name: 'Bearbeiten' }).click();
  await p.getByRole('dialog', { name: 'SMART Test bearbeiten' }).waitFor();
  await field('Datum').fill('21.12.2026');
  await dlg('Speichern').click();
  await gone();
  await drawer().getByText('21.12.2026').first().waitFor();
  await drawer().getByRole('button', { name: 'Archivieren' }).click();
  await drawer().getByRole('button', { name: 'Wiederherstellen' }).waitFor();
  await drawer().getByRole('button', { name: 'Wiederherstellen' }).click();
  await drawer().getByRole('button', { name: 'Archivieren' }).waitFor();
  await drawer().getByRole('button', { name: 'Löschen' }).click();
  await dlg('Endgültig löschen').click();
  await gone();
  await drawerClosed();
  // Ein Test bleibt für den Screenshot stehen.
  await p.locator('.acts .btn.pri', { hasText: 'Test' }).click();
  await field('Datum').fill('15.12.2026');
  await field('Testart').selectOption('SMART Extended');
  await dlg('Anlegen').click();
  await gone();
  await drawerOpen();
  await p.keyboard.press('Escape');
  await drawerClosed();
  return /15\.12\.2026/.test(await main());
});
await t('Seite schreiben, verlinken, abhaken', async () => {
  await go('einstellungen/module'); await p.getByRole('switch', { name: 'Seiten' }).click(); await p.locator('.tn', { hasText: 'Seiten' }).waitFor(); await go('seiten'); await p.getByRole('button', { name: 'Seite anlegen' }).click(); await field('Titel').fill('Neustart'); await dlg('Anlegen').click(); await gone();
  const area = p.getByLabel('Text in Markdown'); await area.fill('# Reihenfolge\n\n- [ ] Strom\n- [ ] Netz\n\n<b onclick=x>roh</b> [böse](javascript:alert(1))\n\n| Was | Wo |\n|---|---|\n| Schalter | Keller |\n\nSiehe '); await area.press('Control+End'); await p.getByRole('button', { name: 'Gerät' }).click(); await field('Gerät').fill('atlas'); await dlg('Einfügen').click(); await gone(); await p.locator('.pge-p a', { hasText: 'atlas' }).waitFor();
  await p.locator('.acts').getByRole('button', { name: 'Speichern' }).click(); await p.locator('.pgb .md').waitFor(); const x = await main();
  if (!x.includes('<b onclick=x>roh</b>') || (await p.locator('.md a[href^=javascript]').count()) || (await p.locator('.md table td').count()) !== 2) throw new Error('Darstellung');
  await p.getByRole('checkbox', { name: 'Strom' }).click(); await wait(600); return await p.getByRole('checkbox', { name: 'Strom' }).isChecked();
});
M.close();
await t('Tag anlegen, umbenennen und Farbe auf einer Zeile', async () => {
  await go('einstellungen/felder');
  await p.locator('section', { hasText: 'Tags' }).first().getByRole('button', { name: 'Hinzufügen' }).click();
  if ((await p.locator('[role=dialog] .cdot-none').count()) !== 0) throw new Error('ohne-Farbe im Tag-Dialog');
  if ((await p.locator('[role=dialog] .color-dots .cdot[data-c="0"]').getAttribute('aria-pressed')) !== 'true') throw new Error('Grau nicht Standard im Tag-Dialog');
  await field('Name').fill('Archivprobe');
  await dlg('Speichern').click();
  await gone();
  await wait(300);
  await p.getByRole('button', { name: 'Tag Archivprobe bearbeiten' }).click();
  await field('Name').fill('Archivtest');
  await dlg('Speichern').click();
  await gone();
  await wait(300);
  const oneRow = await p.evaluate(() => {
    const cards = [...document.querySelectorAll('.tag-card')];
    return cards.length > 0 && cards.every((c) => {
      const dots = [...c.querySelectorAll('.cdot')];
      if (dots.length !== 9) return false;
      const ys = dots.map((d) => Math.round(d.getBoundingClientRect().top));
      return Math.max(...ys) - Math.min(...ys) <= 1;
    });
  });
  const txt = await main();
  await p.getByRole('button', { name: 'Tag Archivtest löschen' }).click();
  await dlg('Löschen').click();
  await gone();
  await wait(200);
  return /Archivtest/.test(txt) && !/Kategorien|Eigene Felder/.test(txt) && oneRow;
});
await t('Sichern, ändern, wiederherstellen', async () => {
  await go('einstellungen/sicherung'); await p.getByRole('button', { name: 'Jetzt sichern' }).click(); await p.getByRole('button', { name: 'Herunterladen' }).or(p.getByRole('link', { name: 'Herunterladen' })).first().waitFor();
  const [d] = await Promise.all([p.waitForEvent('download'), p.getByRole('link', { name: 'Herunterladen' }).first().click()]);
  if (!(await d.path())) throw new Error('kein Download');
  await go('geraet/' + s.atlas.id); await drawerOpen(); await drawer().getByText('atlas').first().waitFor(); await drawer().getByRole('button', { name: 'Löschen' }).click(); await dlg('Endgültig löschen').click(); await gone(); await wait(300);
  await go('einstellungen/sicherung'); await wait(300); await p.getByRole('button', { name: 'Wiederherstellen', exact: true }).last().click(); await dlg('Wiederherstellen').click(); await p.locator('.auth').waitFor();
  await p.getByLabel('Name').fill(USER); await p.locator('input[type=password]').fill(PASSWORD); await p.click('button.pri'); await p.locator('.app').waitFor();
  await go('geraet/' + s.atlas.id); await drawerOpen(); await drawer().getByText('atlas').first().waitFor(); await p.keyboard.press('Escape'); await drawerClosed(); return true;
});
await t('Falsches Passwort', async () => { await go('einstellungen/sicherheit'); await p.getByRole('button', { name: 'Abmelden' }).click(); await p.locator('.auth').waitFor(); await p.getByLabel('Name').fill(USER); await p.locator('input[type=password]').fill('falsch-falsch-falsch'); await p.click('button.pri'); await p.locator('.err').waitFor(); await p.locator('input[type=password]').fill(PASSWORD); await p.click('button.pri'); await p.locator('.app').waitFor(); });
await t('Unbekannte Seite', async () => { await go('quatsch'); return /Diese Seite gibt es nicht/.test(await main()); });
await t('Fokus bleibt im Dialog', async () => { await p.keyboard.press('?'); await p.locator('.pal').waitFor(); await p.keyboard.press('Tab'); await p.keyboard.press('Tab'); const a = await p.evaluate(() => !!document.activeElement.closest('.pal')); await p.keyboard.press('Escape'); await wait(80); return a; });

// Breiten, Themes, Schemata, Helligkeit
const ids = await p.evaluate(async () => { const m = await (await fetch('/api/v1/meta')).json(), j = await (await fetch('/api/v1/jobs')).json(); const g = await (await fetch('/api/v1/pages')).json(); return { page: g[0].id, job: j.find((x) => x.name === 'Fotos').id, iot: m.networks.find((n) => n.name === 'IoT').id, v6: m.networks.find((n) => n.name === 'Heim v6').id, g: m.networks.find((n) => n.name === 'Gäste').id }; });
const routes = { dashboard: 'dashboard', netz: 'netz/' + ids.iot + '?ip=10.77.33.20', netz22: 'netz/' + ids.g, v6: 'netz/' + ids.v6, backup: 'backup', job: 'backup/' + ids.job, datentraeger: 'datentraeger', smarttests: 'smart-tests', seiten: 'seiten', seite: 'seiten/' + ids.page, pruefen: 'pruefen', verlauf: 'verlauf', allgemein: 'einstellungen/allgemein', darstellung: 'einstellungen/darstellung', vlans: 'einstellungen/vlans', felder: 'einstellungen/felder', module: 'einstellungen/module', sicherung: 'einstellungen/sicherung', sicherheit: 'einstellungen/sicherheit' };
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
        for (const e of document.querySelectorAll('button, a, input, select')) { const b = e.getBoundingClientRect(); if (b.width && !e.closest('.exp,.seg,.skip,[hidden],.sr,.wide-x,.ox,.edrawer-slot') && !e.classList.contains('skip') && !e.classList.contains('sr') && (b.right > vw + 1 || b.left < -1)) out.push('außen ' + (e.ariaLabel ?? e.textContent.trim()).slice(0, 20)); }
        for (const e of document.querySelectorAll('button')) if (!e.textContent.trim() && !e.ariaLabel && !e.title) out.push('ohne Namen ' + e.className);
        if (vw <= 900) for (const e of document.querySelectorAll('.acts .btn, .tool, .acts2 .btn')) { const b = e.getBoundingClientRect(); if (b.width && b.height < 32 && !e.closest('.exp,.edrawer-slot')) out.push('klein ' + (e.ariaLabel ?? e.textContent.trim()).slice(0, 20) + ' ' + b.height); }
        return [...new Set(out)].slice(0, 4);
      });
      if (o.length) { bad++; console.log('FEHLER', theme, scheme, mode, w, name, o.join('; ')); } else ok++;
      if (shots && (w === 1440 || w === 390)) await p.screenshot({ path: `${shots}/${theme}-${scheme}-${mode}-${w}-${name}.png` });
    }
  }
}
await t('Drawer-Screenshot breit und schmal', async () => {
  await p.setViewportSize({ width: 1440, height: 900 });
  await p.evaluate(() => Object.assign(document.documentElement.dataset, { theme: 'nodus', mode: 'dark', scheme: 'erika' }));
  await go('netz/' + ids.iot);
  await p.click('[data-cell="10.77.33.20"]');
  await drawerOpen();
  await wait(250);
  if (shots) await p.screenshot({ path: shots + '/netz-drawer-1440.png' });
  await p.setViewportSize({ width: 390, height: 844 });
  await wait(250);
  if (shots) await p.screenshot({ path: shots + '/netz-drawer-390.png' });
  await p.keyboard.press('Escape');
  await drawerClosed();
});
await t('Schublade auf schmal', async () => { await p.setViewportSize({ width: 390, height: 844 }); await go('dashboard'); await p.click('.exp-btn'); await wait(300); if (shots) await p.screenshot({ path: shots + '/schublade.png' }); await p.locator('.tn', { hasText: 'Prüfen' }).first().click(); await wait(400); return (await p.textContent('h1')) === 'Prüfen' && !(await p.evaluate(() => document.querySelector('.app').classList.contains('drawer'))); });
await go('einstellungen/darstellung'); await p.click('.thc[data-theme=nodus]'); await wait(80); await p.click('.smp[data-scheme=erika][data-mode=dark]');
if (errs.length) { bad++; console.log('KONSOLE', [...new Set(errs)].slice(0, 6)); }
if (foreign.length) { bad++; console.log('FREMDE ANFRAGEN', foreign.slice(0, 5)); }
console.log(`${ok} in Ordnung, ${bad} Fehler`);
await b.close();
process.exit(bad ? 1 : 0);
