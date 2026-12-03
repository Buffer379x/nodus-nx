<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { app, narrow, resource } from '../lib/app.svelte';
  import { del, get, post, put, qs } from '../lib/api';
  import { FIELD, FLAG, flagOf, plural, when } from '../lib/format';
  import { exportForm } from '../lib/export';
  import { filterLink } from '../lib/filter';
  import { rows as keyRows } from '../lib/rows.svelte';
  import type { CustomField, Detail, Row, ViewConfig } from '../lib/types';
  import EntityInspector from '../components/EntityInspector.svelte';
  import FilterBox from '../components/FilterBox.svelte';
  import Icon from '../components/Icon.svelte';
  import Ip from '../components/Ip.svelte';
  import Layer from '../components/Layer.svelte';
  import Page from '../components/Page.svelte';
  import Sources from '../components/Sources.svelte';
  import Status from '../components/Status.svelte';

  let { view }: { view: number | null } = $props();
  type Col = { t: string; css: string; w: string; min?: number; field?: CustomField };
  const BASE: Record<string, Col> = {
    name: { t: 'Name', css: 'c-name', w: '24ch' }, kind: { t: 'Art', css: 'c-kind', w: '14ch', min: 770 }, ip: { t: 'Adresse', css: 'c-ip', w: '17ch' }, vlan: { t: 'VLAN', css: 'c-vl n', w: '7ch' }, status: { t: 'Status', css: 'c-st', w: '20ch' },
    source: { t: 'Quelle', css: 'c-src', w: '9ch', min: 860 }, up: { t: 'Host oder Uplink', css: 'c-up', w: '', min: 960 }, category: { t: 'Kategorie', css: 'c-cat', w: '16ch', min: 1000 }, location: { t: 'Standort', css: 'c-loc', w: '16ch', min: 1120 },
    mac: { t: 'MAC', css: 'c-mc', w: '20ch', min: 1260 }, detail: { t: 'Image oder Modell', css: 'c-dt', w: '22ch', min: 1420 }, seen: { t: 'Gesehen', css: 'c-sn', w: '14ch', min: 9999 }, tags: { t: 'Schlagwörter', css: 'c-tg', w: '22ch', min: 9999 },
  };
  /** Eingebaute Spalten und je eigenem Feld eine. */
  const COLS = $derived<Record<string, Col>>({ ...BASE, ...Object.fromEntries(app.meta!.fields.map((f) => ['feld-' + f.id, { t: f.name, css: 'c-fd', w: Math.min(24, Math.max(11, f.name.length + 3)) + 'ch', min: 9999, field: f }])) });
  const GROUPS: [string, string][] = [['network', 'Netz'], ['host', 'Host'], ['kind', 'Art'], ['category', 'Kategorie'], ['', 'keine']];
  const saved = $derived(view ? app.meta!.views.find((v) => v.id === view) : null);
  const base = (): ViewConfig => saved?.config ?? { q: '' };
  const first = untrack(() => ({ ...base(), ...(app.route.query.has('q') ? { q: app.route.query.get('q')! } : {}) }));
  let q = $state(first.q ?? ''), sort = $state(first.sort ?? 'ip'), desc = $state(first.desc ?? false), group = $state(first.group ?? 'network'), columns = $state<string[] | null>(first.columns ?? null);
  let data = $state.raw<{ total: number; all: number; unknown: string[]; rows: Row[] } | null>(null), error = $state('');
  let sel = $state<number | string | null>(null), width = $state(1200), top = $state(0), height = $state(600), shut = new SvelteSet<string>(), picked = new SvelteSet<number>(), picking = $state(false), colDlg = $state(false), ordDlg = $state(false);
  let box = $state<HTMLElement>(), filter = $state<{ focus: () => void }>();
  let anchor: number | null = null;

  // Anderer Filter in der Adresse, während die Ansicht offen ist (Verweise, Zurück-Taste).
  $effect(() => { const r = app.route.query.get('q'); untrack(() => { if (r !== null && r !== q) q = r; }); });
  function setQ(v: string) { q = v; history.replaceState(null, '', '#/' + app.route.path + (v && v !== (base().q ?? '') ? '?q=' + encodeURIComponent(v) : '')); }
  $effect(() => {
    void app.revision;
    const p = { q, sort, desc, group }, c = new AbortController();
    const w = setTimeout(async () => {
      try {
        const d = await get<NonNullable<typeof data>>('/entities' + qs({ ...p, limit: 1000 }), c.signal);
        data = d; error = '';
        // Große Bestände in Abschnitten nachladen.
        while (data.rows.length < d.total) {
          const m: NonNullable<typeof data> = await get('/entities' + qs({ ...p, limit: 1000, offset: data.rows.length }), c.signal);
          if (!m.rows.length) break;
          data = { ...d, rows: [...data.rows, ...m.rows] };
        }
      } catch (e) { if ((e as Error).name !== 'AbortError') error = (e as Error).message; }
    }, data ? 70 : 0);
    return () => { clearTimeout(w); c.abort(); };
  });

  const small = $derived(width <= 640);
  const cols = $derived(columns?.filter((k) => COLS[k]) ?? Object.keys(COLS).filter((k) => width >= (COLS[k].min ?? 0)));
  const rowH = $derived.by(() => { void app.theme; void app.row; return small ? 51 : parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--row')) || 24; });
  const grpH = $derived(small ? 34 : rowH);
  const cat = (id: number | null) => app.meta!.categories.find((c) => c.id === id)?.name;
  const tag = (id: number) => app.meta!.tags.find((c) => c.id === id)?.name;
  function groupOf(r: Row): [string, string, string] {
    switch (group) {
      case 'network': { const n = app.meta!.networks.find((x) => x.id === r.network); return n ? [String(n.id), (n.vlan ? n.vlan + ' ' : '') + n.name, n.cidr] : ['-', 'ohne Netz', '']; }
      case 'host': return r.host ? [String(r.host), r.host_name ?? '', ''] : ['-', 'eigenständig', ''];
      case 'kind': return [r.kind, app.meta!.kinds.find((k) => k.id === r.kind)?.name ?? r.kind, ''];
      default: return [String(r.category ?? '-'), cat(r.category) ?? 'ohne', ''];
    }
  }
  type Line = { key: string; r?: Row; g?: string; label?: string; sub?: string; n?: number; open?: boolean; y: number };
  const lines = $derived.by((): Line[] => {
    const out: Line[] = []; let y = 0, cur: Line | undefined;
    for (const r of data?.rows ?? []) {
      if (group) {
        const [k, label, sub] = groupOf(r);
        if (!cur || cur.g !== k) { cur = { key: 'g' + k, g: k, label, sub, n: 0, open: !shut.has(group + k), y }; out.push(cur); y += grpH; }
        cur.n!++;
        if (!cur.open) continue;
      }
      out.push({ key: 'r' + r.id, r, y }); y += rowH;
    }
    return out;
  });
  const total = $derived(lines.length ? lines[lines.length - 1].y + (lines[lines.length - 1].r ? rowH : grpH) : 0);
  const at = (y: number) => { let a = 0, b = lines.length; while (a < b) { const m = (a + b) >> 1; if (lines[m].y <= y) a = m + 1; else b = m; } return Math.max(0, a - 1); };
  const from = $derived(Math.max(0, at(top) - 12)), to = $derived(Math.min(lines.length, at(top + height) + 13));
  const shown = $derived(lines.slice(from, to));
  const idx = $derived(lines.findIndex((l) => (l.r ? l.r.id : l.key) === sel));
  $effect(() => { if (idx < 0 && lines.length) untrack(() => (sel = (lines.find((l) => l.r) ?? lines[0]).r?.id ?? lines[0].key)); });
  const current = $derived(idx >= 0 ? lines[idx] : null);
  const insp = resource<Detail>(() => (app.insp && current?.r ? '/entities/' + current.r.id : null));

  function choose(l: Line, focus = true) {
    sel = l.r ? l.r.id : l.key;
    if (!box) return;
    const h = l.r ? rowH : grpH, head = small ? 0 : rowH;
    if (l.y < box.scrollTop) box.scrollTop = l.y; else if (l.y + h + head > box.scrollTop + box.clientHeight) box.scrollTop = l.y + h + head - box.clientHeight;
    if (focus) tick().then(() => box?.querySelector<HTMLElement>(`[data-row="${sel}"]`)?.focus({ preventScroll: true }));
  }
  const toggleGroup = (l: Line) => { const k = group + l.g; if (shut.has(k)) shut.delete(k); else shut.add(k); };
  const open = (l: Line | null) => { if (l?.r) app.go('geraet/' + l.r.id); else if (l) toggleGroup(l); };
  function pick(id: number, range = false) {
    picking = true;
    if (range && anchor !== null) {
      const ids = lines.filter((l) => l.r).map((l) => l.r!.id), a = ids.indexOf(anchor), b = ids.indexOf(id);
      if (a >= 0 && b >= 0) for (const x of ids.slice(Math.min(a, b), Math.max(a, b) + 1)) picked.add(x);
    } else if (picked.has(id)) picked.delete(id); else picked.add(id);
    anchor = id;
  }
  function click(e: MouseEvent, l: Line) {
    if ((e.target as HTMLElement).closest('a,input,button')) return;
    if (l.r && (e.ctrlKey || e.metaKey || e.shiftKey)) { e.preventDefault(); pick(l.r.id, e.shiftKey); choose(l); return; }
    choose(l);
    if (!l.r) toggleGroup(l); else if (narrow()) open(l);
  }
  $effect(() => {
    keyRows.control = {
      move: (d) => { const n = lines.length; if (n) choose(lines[d === 'first' ? 0 : d === 'last' ? n - 1 : Math.max(0, Math.min(n - 1, idx + d))]); },
      open: () => open(current), ip: () => current?.r?.ip ?? null, toggle: () => current?.r && pick(current.r.id),
    };
    return () => (keyRows.control = null);
  });
  function key(e: KeyboardEvent) { if (e.key === 'f' && !e.ctrlKey && !e.metaKey && !(e.target as HTMLElement).matches('input,textarea,select') && !app.form && !app.entityForm && !app.layer) { e.preventDefault(); filter?.focus(); } }
  function sortBy(k: string) { if (k === 'tags') return; if (sort === k) desc = !desc; else { sort = k; desc = false; } }

  const config = (): ViewConfig => ({ q, sort, desc, group, ...(columns ? { columns } : {}) });
  const changed = $derived(!!saved && JSON.stringify({ q: saved.config.q ?? '', sort: saved.config.sort ?? 'ip', desc: saved.config.desc ?? false, group: saved.config.group ?? 'network', columns: saved.config.columns ?? null }) !== JSON.stringify({ q, sort, desc, group, columns }));
  function saveView() {
    app.form = { title: 'Ansicht speichern', text: 'Filter, Sortierung, Gruppierung und Spalten werden gemerkt.', fields: [{ key: 'name', label: 'Name', required: true }], ok: 'Speichern', submit: async (v) => { const r = await post<{ id: number }>('/views', { name: v.name, config: config() }); app.say('Ansicht gespeichert'); app.go('inventar/' + r.id); } };
  }
  const updateView = () => app.run(() => put('/views/' + view, { name: saved!.name, config: config() }), 'Ansicht aktualisiert');
  function renameView() { app.form = { title: 'Ansicht umbenennen', fields: [{ key: 'name', label: 'Name', value: saved!.name }], ok: 'Speichern', submit: (v) => put('/views/' + view, { name: v.name, config: saved!.config }) }; }
  const removeView = () => app.confirm('Ansicht löschen', `„${saved!.name}“ wird entfernt. Die Einträge bleiben.`, 'Löschen', async () => { await del('/views/' + view); app.go('inventar'); });

  async function bulk(body: Record<string, any>, text: string) {
    const ids = [...picked], r = await post<{ operation: number }>('/entities/bulk', { ids, ...body });
    picked.clear(); picking = false;
    app.say(`${plural(ids.length, 'Eintrag', 'Einträge')}: ${text}`, '', () => app.run(() => post(`/operations/${r.operation}/undo`), 'Rückgängig gemacht'));
  }
  function bulkSet(field: 'category' | 'location' | 'kind') {
    const m = app.meta!;
    app.form = { title: `${FIELD[field]} für ${plural(picked.size, 'Eintrag', 'Einträge')}`, fields: [field === 'kind' ? { key: 'v', label: FIELD.kind, type: 'select', options: m.kinds.map((k) => [k.id, k.name]), value: 'other' } : { key: 'v', label: FIELD[field], list: field === 'category' ? m.categories.map((c) => c.name) : [], hint: 'Leer hebt den Wert auf' }], ok: 'Setzen', submit: (v) => bulk({ set: { [field]: v.v || null } }, FIELD[field] + ' gesetzt') };
  }
  function bulkTags() {
    app.form = { title: `Schlagwörter für ${plural(picked.size, 'Eintrag', 'Einträge')}`, fields: [{ key: 'add', label: 'Hinzufügen', hint: 'Mit Komma getrennt', list: app.meta!.tags.map((t) => t.name) }, { key: 'del', label: 'Entfernen', list: app.meta!.tags.map((t) => t.name) }], ok: 'Anwenden', submit: (v) => { const l = (s: string) => s.split(',').map((x) => x.trim()).filter(Boolean); return bulk({ add_tags: l(v.add), remove_tags: l(v.del) }, 'Schlagwörter geändert'); } };
  }
  const anyArchived = $derived((data?.rows ?? []).some((r) => picked.has(r.id) && r.archived));
  function moveCol(k: string, d: number) { const l = [...cols], i = l.indexOf(k), j = i + d; if (j < 0 || j >= l.length) return; [l[i], l[j]] = [l[j], l[i]]; columns = l; }
  function toggleCol(k: string) { const l = cols.includes(k) ? cols.filter((x) => x !== k) : [...cols, k]; if (l.length) columns = l; }
</script>

<svelte:window onkeydown={key} />

{#snippet acts()}
  <span class="mut" id="invCount">{#if data}{data.total === data.all ? plural(data.total, 'Objekt', 'Objekte') : `${data.total} von ${data.all}`}{/if}</span>
  {#if saved}{#if changed}<button class="btn" onclick={updateView}><Icon name="check" />Aktualisieren</button>{/if}{#if app.meta!.views.length > 1}<button class="btn hide-s" onclick={() => (ordDlg = true)} aria-label="Ansichten ordnen" title="Ansichten ordnen"><Icon name="selector" /></button>{/if}<button class="btn hide-s" onclick={renameView} aria-label="Ansicht umbenennen" title="Ansicht umbenennen"><Icon name="pencil" /></button><button class="btn hide-s" onclick={removeView} aria-label="Ansicht löschen" title="Ansicht löschen"><Icon name="trash" /></button>{/if}
  <button class="btn hide-s" onclick={saveView} title="Als Ansicht speichern"><Icon name="bookmark" /><span class="w-m">Merken</span></button>
  <button class="btn hide-s" onclick={() => (colDlg = true)} title="Spalten wählen"><Icon name="columns-3" /><span class="w-m">Spalten</span></button>
  <button class="btn hide-s" onclick={() => exportForm({ q, sort, desc, group }, cols, data?.total ?? 0)} title="Ansicht exportieren"><Icon name="download" /><span class="w-m">Export</span></button>
  <button class="btn" aria-pressed={picking} onclick={() => { picking = !picking; if (!picking) picked.clear(); }} title="Mehrere auswählen"><Icon name="square-check" /><span class="w-m">Auswählen</span></button>
{/snippet}
{#snippet inspector()}{#if insp.data}<EntityInspector d={insp.data} />{/if}{/snippet}

{#if view && !saved}<Page title="Nicht gefunden" icon="help-circle"><p class="empty">Diese Ansicht gibt es nicht mehr. <a class="lnk" href="#/inventar">Zum Inventar</a></p></Page>
{:else}
<Page title={saved?.name ?? 'Inventar'} icon={saved ? 'bookmark' : 'table'} crumbs={saved ? [['Ansichten'], ['Inventar', 'inventar']] : [['Ansichten']]} {acts} {inspector} hasInspector trail={current?.r ? { entity: current.r.id, title: current.r.name } : {}}>
  <div class="fbar"><FilterBox bind:this={filter} value={q} change={setQ} /><div class="seg" role="group" aria-label="Gruppieren nach">{#each GROUPS as [k, t]}<button aria-pressed={group === k} onclick={() => (group = k)}>{t}</button>{/each}</div></div>
  {#if data?.unknown.length}<div class="ferr" role="alert">Unbekannter Schlüssel „{data.unknown[0]}“, wird ignoriert. Möglich: {app.meta!.keys.map((k) => k.key).join(', ')}.</div>{/if}
  {#if error}<div class="ferr" role="alert">{error}</div>{/if}
  <div class="scroll" class:wide-x={!!columns && !small} bind:this={box} bind:clientWidth={width} bind:clientHeight={height} onscroll={() => (top = box!.scrollTop)}>
    {#if data && !data.rows.length}
      <p class="empty">{#if q}Kein Objekt passt auf <b>{q}</b>. <button class="lnk" onclick={() => setQ('')}>Filter leeren</button> oder einen Teil des Ausdrucks entfernen.{:else}Noch keine Einträge. <button class="lnk" onclick={() => (app.entityForm = {})}>Ersten Eintrag anlegen</button>{/if}</p>
    {:else if data}
      <table class="grid virt" role="grid" aria-label="Inventar" aria-rowcount={lines.length}>
        <colgroup>{#if picking}<col style:width="28px" />{/if}<col style:width="26px" />{#each cols as c (c)}<col style:width={COLS[c].w || (columns ? '26ch' : '')} />{/each}</colgroup>
        <thead><tr>{#if picking}<th class="c-ck"><input class="cbx" type="checkbox" aria-label="Alle auswählen" checked={picked.size > 0 && picked.size === data.rows.length} onchange={(e) => { if (e.currentTarget.checked) data!.rows.forEach((r) => picked.add(r.id)); else picked.clear(); }} /></th>{/if}<th class="gut"><span class="sr">Merkmal</span></th>{#each cols as c (c)}<th class={COLS[c].css} aria-sort={sort === c ? (desc ? 'descending' : 'ascending') : 'none'}><button onclick={() => sortBy(c)}>{COLS[c].t}{#if sort === c}<Icon name={desc ? 'chevron-down' : 'chevron-up'} />{/if}</button></th>{/each}</tr></thead>
        <tbody>
          <tr class="spc"><td colspan={cols.length + (picking ? 2 : 1)} style:height="{shown[0]?.y ?? 0}px"></td></tr>
          {#each shown as l, i (l.key)}
            {#if l.r}
              {@const r = l.r}{@const f = FLAG[flagOf(r.flags) ?? '']}
              <tr class="er" class:sel={sel === r.id} class:picked={picked.has(r.id)} data-row={r.id} aria-rowindex={from + i + 1} aria-selected={picking ? picked.has(r.id) : sel === r.id} tabindex={sel === r.id ? 0 : -1} style:height="{rowH}px" onclick={(e) => click(e, l)} ondblclick={() => open(l)}>
                {#if picking}<td class="c-ck"><input class="cbx" type="checkbox" aria-label="{r.name} auswählen" checked={picked.has(r.id)} onclick={(e) => { e.preventDefault(); pick(r.id, e.shiftKey); }} /></td>{/if}
                <td class="gut {f?.[1]}" title={f?.[2]}><span aria-hidden="true">{f?.[0]}</span><span class="sr">{f?.[2]}</span></td>
                {#each cols as c (c)}
                  <td class={COLS[c].css} class:tx2={c === 'kind' || c === 'up' || c === 'category' || c === 'location'} class:mut={c === 'mac' || c === 'detail' || c === 'seen'}>
                    {#if c === 'name'}<a href="#/geraet/{r.id}" tabindex="-1">{r.name}</a>
                    {:else if c === 'kind'}{app.meta!.kinds.find((k) => k.id === r.kind)?.name}
                    {:else if c === 'ip'}<Ip ip={r.ip} />{#if r.more}<span class="more">+{r.more}</span>{/if}
                    {:else if c === 'vlan'}{r.vlan ?? ''}
                    {:else if c === 'status'}<Status status={r.status} name={r.status_name} archived={r.archived} />
                    {:else if c === 'source'}<Sources sources={r.sources} />
                    {:else if c === 'up'}<span title={r.up}>{#if r.up}{r.up}{:else}<span class="zero">–</span>{/if}</span>
                    {:else if c === 'category'}{cat(r.category) ?? ''}
                    {:else if c === 'location'}{r.location ?? ''}
                    {:else if c === 'mac'}{#if r.mac}{r.mac}{:else}<span class="zero">–</span>{/if}
                    {:else if c === 'detail'}{r.detail ?? ''}
                    {:else if c === 'seen'}{when(r.seen)}
                    {:else if COLS[c].field}{@const v = r.custom?.[COLS[c].field!.id] ?? ''}{#if COLS[c].field!.type === 'date'}{v.split('-').reverse().join('.')}{:else if COLS[c].field!.type === 'url' && v}<a class="lnk" href={v} target="_blank" rel="noopener noreferrer" tabindex="-1">{v}</a>{:else}<span title={v}>{v}</span>{/if}
                    {:else if c === 'tags'}{#each r.tags as t}<a class="tag" href={filterLink('tag', tag(t) ?? '')} tabindex="-1">{tag(t)}</a>{' '}{/each}{/if}
                  </td>
                {/each}
              </tr>
            {:else}
              <tr class="grp" class:sel={sel === l.key} data-row={l.key} aria-rowindex={from + i + 1} aria-expanded={l.open} tabindex={sel === l.key ? 0 : -1} style:height="{grpH}px" onclick={(e) => click(e, l)}><td colspan={cols.length + (picking ? 2 : 1)}><Icon name="chevron-right" /> <b>{l.label}</b>{#if l.sub}<span class="gc cd">{l.sub}</span>{/if}<span class="gc">{l.n}</span></td></tr>
            {/if}
          {/each}
          <tr class="spc"><td colspan={cols.length + (picking ? 2 : 1)} style:height="{Math.max(0, total - ((shown[shown.length - 1]?.y ?? 0) + (shown.length ? (shown[shown.length - 1].r ? rowH : grpH) : 0)))}px"></td></tr>
        </tbody>
      </table>
    {:else}<p class="load">Wird geladen …</p>{/if}
  </div>
  {#if picked.size}<div class="bulk" role="group" aria-label="Sammelbearbeitung"><b>{picked.size} ausgewählt</b><button class="btn" onclick={() => bulkSet('category')}>Kategorie</button><button class="btn" onclick={() => bulkSet('location')}>Standort</button><button class="btn" onclick={() => bulkSet('kind')}>Art</button><button class="btn" onclick={bulkTags}>Schlagwörter</button>{#if anyArchived}<button class="btn" onclick={() => app.run(() => bulk({ archived: false }, 'aus dem Archiv geholt'))}>Aus dem Archiv</button>{:else}<button class="btn" onclick={() => app.run(() => bulk({ archived: true }, 'archiviert'))}><Icon name="archive" />Archivieren</button>{/if}<button class="btn" onclick={() => { picked.clear(); picking = false; }}>Auswahl aufheben</button></div>{/if}
</Page>
{/if}

{#if ordDlg}
  <Layer label="Ansichten ordnen" close={() => (ordDlg = false)} css="dlg">
    <div class="q"><b class="cut">Ansichten ordnen</b><button class="tool" onclick={() => (ordDlg = false)} aria-label="Schließen"><Icon name="x" /></button></div>
    <div class="dl"><ul class="colp ord">{#each app.meta!.views as v, i (v.id)}<li><span class="mut n">{i + 1}</span><span class="cut">{v.name}</span><button class="tool" disabled={i === 0} onclick={() => app.moveView(v.id, i - 1)} aria-label="{v.name} nach oben"><Icon name="chevron-up" /></button><button class="tool" disabled={i === app.meta!.views.length - 1} onclick={() => app.moveView(v.id, i + 1)} aria-label="{v.name} nach unten"><Icon name="chevron-down" /></button></li>{/each}</ul><p class="mut">In der Navigation lassen sie sich auch ziehen.</p></div>
    <div class="dlf"><button class="btn pri" onclick={() => (ordDlg = false)}>Fertig</button></div>
  </Layer>
{/if}

{#if colDlg}
  <Layer label="Spalten" close={() => (colDlg = false)} css="dlg">
    <div class="q"><b class="cut">Spalten</b><button class="tool" onclick={() => (colDlg = false)} aria-label="Schließen"><Icon name="x" /></button></div>
    <div class="dl"><ul class="colp">{#each [...cols, ...Object.keys(COLS).filter((k) => !cols.includes(k))] as k (k)}<li><input class="cbx" type="checkbox" id="col-{k}" checked={cols.includes(k)} onchange={() => toggleCol(k)} /><label for="col-{k}">{COLS[k].t}</label>{#if cols.includes(k)}<button class="tool" onclick={() => moveCol(k, -1)} aria-label="{COLS[k].t} nach vorn"><Icon name="chevron-up" /></button><button class="tool" onclick={() => moveCol(k, 1)} aria-label="{COLS[k].t} nach hinten"><Icon name="chevron-down" /></button>{/if}</li>{/each}</ul></div>
    <div class="dlf"><button class="btn pri" onclick={() => (colDlg = false)}>Fertig</button><button class="btn" onclick={() => (columns = null)}>Automatisch nach Breite</button></div>
  </Layer>
{/if}
