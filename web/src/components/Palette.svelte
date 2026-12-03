<script lang="ts">
  import { app } from '../lib/app.svelte';
  import { get, qs } from '../lib/api';
  import { KIND_ICON, ip4, num4, isV4 } from '../lib/format';
  import { networkForm } from '../lib/forms';
  import type { Ref } from '../lib/types';
  import { SETTINGS } from '../views/settings/pages';
  import Icon from './Icon.svelte';
  import Layer from './Layer.svelte';

  interface Item { g: string; t: string; i: string; s: string; run: () => void; hay?: string }
  let q = $state(app.query), at = $state(0);
  let found = $state.raw<{ entities: Ref[]; networks: { id: number; name: string; cidr: string; vlan: number | null }[]; jobs: { id: number; name: string }[]; pages: { id: number; title: string }[] }>({ entities: [], networks: [], jobs: [], pages: [] });
  let list: HTMLElement;
  const close = () => (app.layer = '');
  const go = (p: string) => () => app.go(p);
  const cmd = $derived(q.trim().startsWith('>'));
  const text = $derived(q.trim().replace(/^>\s*/, '').toLowerCase());
  $effect(() => {
    const t = text;
    if (!t || cmd) { found = { entities: [], networks: [], jobs: [], pages: [] }; return; }
    const c = new AbortController();
    const w = setTimeout(() => get<typeof found>('/search' + qs({ q: t }), c.signal).then((r) => (found = r), () => {}), 60);
    return () => { clearTimeout(w); c.abort(); };
  });
  const views: Item[] = [
    ['Statusbericht', 'list-details', 'uebersicht', 'g u', 'übersicht dashboard'], ['Inventar', 'table', 'inventar', 'g i', 'liste geräte'], ['Prüfen', 'git-compare', 'pruefen', 'g p', 'konflikte'], ['Verlauf', 'history', 'verlauf', 'g v', 'änderungen log'],
    ...(app.module('backup') ? [['Backup-Jobs', 'calendar-week', 'backup', '', 'duplicati sicherung woche']] : []), ...(app.module('disks') ? [['Datenträger', 'database', 'datentraeger', '', 'disks platten smart alter']] : []),
    ...(app.module('topology') ? [['Topologie', 'topology-star-3', 'topologie', '', 'uplink netzplan baum']] : []), ...(app.module('pages') ? [['Seiten', 'note', 'seiten', '', 'notizen anleitungen markdown']] : []),
    ...app.tree!.views.map((v) => [v.name, 'bookmark', 'inventar/' + v.id, '', 'ansicht']), ...SETTINGS.map((s) => [`Einstellungen: ${s.name}`, s.icon, 'einstellungen/' + s.id, '', s.words]),
  ].map(([t, i, p, s, h]) => ({ g: 'Ansichten', t, i, s, run: go(p), hay: `${t} ${h}`.toLowerCase() }));
  const actions: Item[] = ([
    ['Neuer Eintrag', 'plus', 'n', () => (app.entityForm = {}), 'gerät anlegen'],
    ['Neues Netz', 'network', '', () => networkForm(), 'vlan subnetz anlegen'],
    ['Hell oder dunkel', 'sun', 't', () => app.setMode(app.dark ? 'light' : 'dark'), 'modus'],
    ['Navigation ein- oder ausblenden', 'menu-2', 'b', () => app.toggleNav(), ''],
    ['Inspektor ein- oder ausblenden', 'info-circle', 'i', () => app.toggleInsp(), ''],
    ['Tastenübersicht zeigen', 'keyboard', '?', () => (app.layer = 'keys'), ''],
    ['Abmelden', 'logout', '', () => app.logout(), ''],
  ] as [string, string, string, () => void, string][]).map(([t, i, s, run, h]) => ({ g: 'Aktionen', t, i, s, run, hay: `${t} ${h}`.toLowerCase() }));
  const items = $derived.by((): Item[] => {
    const ws = text.split(/\s+/).filter(Boolean), f = (l: Item[]) => l.filter((x) => ws.every((w) => x.hay!.includes(w)));
    if (cmd) return f(actions);
    if (!text) return [...app.recent.filter((r) => r.path !== app.route.path).slice(0, 5).map((r) => ({ g: 'Zuletzt', t: r.title, i: r.icon, s: '', run: go(r.path) })), ...views, ...actions];
    const out: Item[] = [
      ...found.entities.map((e) => ({ g: 'Objekte', t: e.name, i: KIND_ICON[e.kind] ?? 'puzzle', s: e.archived ? 'archiviert' : (e.ip ?? ''), run: go('geraet/' + e.id) })),
      ...found.networks.map((n) => ({ g: 'Netze', t: (n.vlan ? n.vlan + ' ' : '') + n.name, i: 'grid-dots', s: n.cidr, run: go('netz/' + n.id) })),
      ...found.jobs.map((j) => ({ g: 'Backup-Jobs', t: j.name, i: 'calendar-week', s: '', run: go('backup/' + j.id) })),
      ...found.pages.map((p) => ({ g: 'Seiten', t: p.title, i: 'note', s: '', run: go('seiten/' + p.id) })),
      ...f(views), ...f(actions),
    ];
    if (/^\d+\.\d+\.\d+\.\d+$/.test(text)) {
      const n = app.meta!.networks.filter((n) => isV4(n.cidr)).find((n) => { const [a, p] = n.cidr.split('/'), s = 2 ** (32 - +p); return +p >= 22 && ip4(Math.floor(num4(text) / s) * s) === a; });
      if (n) out.unshift({ g: 'Adresse', t: `${text} im Raster zeigen`, i: 'grid-dots', s: n.name, run: go(`netz/${n.id}?ip=${text}`) });
    }
    return out;
  });
  $effect(() => { void items; at = 0; });
  $effect(() => { list.querySelector(`[data-i="${at}"]`)?.scrollIntoView({ block: 'nearest' }); });
  function take(i: number) { const x = items[i]; if (!x) return; close(); x.run(); }
  function key(e: KeyboardEvent) {
    const n = items.length;
    if (e.key === 'ArrowDown') { e.preventDefault(); at = (at + 1) % (n || 1); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); at = (at + n - 1) % (n || 1); }
    else if (e.key === 'Enter') { e.preventDefault(); take(at); }
    else if (e.key === 'k' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); close(); }
  }
  const mark = (t: string) => { const w = text.split(/\s+/)[0], p = w ? t.toLowerCase().indexOf(w) : -1; return p < 0 ? [t, '', ''] : [t.slice(0, p), t.slice(p, p + w.length), t.slice(p + w.length)]; };
</script>

<Layer label="Suchen oder Befehl" {close}>
  <div class="q"><Icon name="search" /><input data-focus type="text" spellcheck="false" autocomplete="off" role="combobox" aria-expanded="true" aria-controls="palL" aria-activedescendant={items.length ? 'pi-' + at : undefined} aria-label="Suchen oder Befehl" placeholder="Name, IP, MAC, Netz oder Befehl" bind:value={q} onkeydown={key} /></div>
  <div class="ls" id="palL" role="listbox" aria-label="Treffer" bind:this={list}>
    {#each items as x, i}
      {@const m = mark(x.t)}
      {#if x.g !== items[i - 1]?.g}<div class="gh" role="presentation">{x.g}</div>{/if}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div class="pi" class:on={i === at} role="option" tabindex="-1" id="pi-{i}" data-i={i} aria-selected={i === at} onclick={() => take(i)}><Icon name={x.i} /><span class="cut">{m[0]}<mark>{m[1]}</mark>{m[2]}</span><span class="s">{x.s}</span></div>
    {:else}<p class="empty">Nichts gefunden. Die Suche kennt Namen, Hostnamen, IP- und MAC-Adressen, Images und Netze.</p>{/each}
  </div>
  <div class="ft"><span><kbd>↑ ↓</kbd>wählen</span><span><kbd>Enter</kbd>öffnen</span><span><kbd>&gt;</kbd>nur Aktionen</span><span><kbd>Esc</kbd>schließen</span></div>
</Layer>
