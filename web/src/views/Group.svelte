<script lang="ts">
  import { untrack } from 'svelte';
  import { app, resource } from '../lib/app.svelte';
  import { get, post } from '../lib/api';
  import { filterLink, quote } from '../lib/filter';
  import { EXTRA, extra, GROUP, plural } from '../lib/format';
  import { addFields, ageText, bad, missing, room, total, years } from '../lib/disks';
  import { row } from '../lib/rows.svelte';
  import type { GroupData, GroupItem, Integration, Run } from '../lib/types';
  import Icon from '../components/Icon.svelte';
  import Ip from '../components/Ip.svelte';
  import Page from '../components/Page.svelte';
  import Sources from '../components/Sources.svelte';
  import Status from '../components/Status.svelte';
  import Missing from './Missing.svelte';

  let { host, kind }: { host: number | null; kind: string } = $props();
  const r = resource<GroupData>(() => host === null ? `/group/${kind}` : `/entities/${host}/group/${kind}`);
  const g = $derived(GROUP[kind]);
  let sort = $state(untrack(() => (host === null ? 'host' : 'name'))), desc = $state(false), q = $state('');
  type Col = { id: string; t: string; w: string; css?: string; get: (x: GroupItem) => string | null | undefined; num?: (x: GroupItem) => number | null };
  const net = (n: number | null) => { const x = app.meta!.networks.find((y) => y.id === n); return x ? (x.vlan ? x.vlan + ' ' : '') + x.name : ''; };
  const date = (v: string) => v.split('-').reverse().join('.');
  const cols = $derived.by((): Col[] => {
    const l = r.data?.items ?? [];
    const base: Col[] = [{ id: 'name', t: 'Name', w: '24ch', get: (x) => x.row.name }];
    if (kind === 'weitere') base.push({ id: 'kind', t: 'Art', w: '14ch', get: (x) => app.meta!.kinds.find((k) => k.id === x.row.kind)?.name });
    if (host === null) base.push({ id: 'host', t: 'Host', w: '18ch', get: (x) => x.row.host_name });
    const same = (t: string) => Object.keys(EXTRA).find((k) => EXTRA[k].toLowerCase() === t.toLowerCase() && !k.startsWith('smart'));
    const rest: Col[] = [
      ...(kind === 'disk' ? [{ id: 'age', t: 'Alter', w: '16ch', get: (x: GroupItem) => { const y = years(x); return y === null ? '' : ageText(y); }, num: years }] : []),
      { id: 'ip', t: 'Adresse', w: '17ch', get: (x) => x.row.ip }, { id: 'net', t: 'Netz', w: '16ch', get: (x) => net(x.row.network) }, { id: 'status', t: 'Status', w: '18ch', get: (x) => x.row.status_name },
      { id: 'image', t: 'Image', w: '30ch', get: (x) => x.entity.image }, { id: 'netmode', t: 'Netzmodus', w: '14ch', get: (x) => x.entity.netmode }, { id: 'ports', t: 'Ports', w: '22ch', get: (x) => x.entity.ports },
      { id: 'os', t: 'System', w: '18ch', get: (x) => x.entity.os }, { id: 'model', t: 'Modell', w: '26ch', get: (x) => [x.entity.vendor, x.entity.model].filter(Boolean).join(' ') }, { id: 'category', t: 'Kategorie', w: '16ch', get: (x) => app.meta!.categories.find((c) => c.id === x.row.category)?.name },
      { id: 'location', t: 'Standort', w: '16ch', get: (x) => x.row.location },
      ...app.meta!.fields.map((f): Col => ({ id: 'f' + f.id, t: f.name, w: Math.min(26, Math.max(10, f.name.length + 3)) + 'ch', get: (x) => { const k = same(f.name); return x.entity.custom[f.id] ?? (k && x.extra[k] ? extra(k, x.extra[k]) : null); }, ...(kind === 'disk' && same(f.name) === 'size' ? { num: room } : {}) })),
      ...Object.keys(EXTRA).filter((k) => !app.meta!.fields.some((f) => same(f.name) === k)).map((k): Col => ({ id: 'x' + k, t: EXTRA[k], w: '18ch', get: (x) => x.extra[k] && extra(k, x.extra[k]), ...(kind === 'disk' && k === 'size' ? { num: room } : {}) })),
      { id: 'desc', t: 'Beschreibung', w: '30ch', get: (x) => x.entity.description }, { id: 'source', t: 'Quelle', w: '9ch', get: (x) => x.row.sources.join() },
    ];
    // Nur Spalten, die hier etwas sagen.
    return [...base, ...rest.filter((c) => c.id === 'source' || (c.id === 'status' && kind !== 'disk') || (c.id !== 'status' && l.some((x) => c.get(x))))];
  });
  const items = $derived.by(() => {
    const words = q.trim().toLowerCase().split(/\s+/).filter(Boolean), c = cols.find((x) => x.id === sort) ?? cols[0], cmp = new Intl.Collator('de', { numeric: true });
    const l = (r.data?.items ?? []).filter((x) => { const h = cols.map((k) => k.get(x) ?? '').join(' ').toLowerCase(); return words.every((w) => h.includes(w)); });
    if (c.num) return l.sort((a, b) => { const x = c.num!(a), y = c.num!(b); return x === null || y === null ? Number(x === null) - Number(y === null) : (desc ? -1 : 1) * (x - y); });
    return l.sort((a, b) => { const x = c.get(a) ?? '', y = c.get(b) ?? ''; return !x !== !y ? (x ? -1 : 1) : (desc ? -1 : 1) * cmp.compare(x, y); });
  });
  const states = $derived.by(() => { const t = new Map<string, number>(); for (const x of r.data?.items ?? []) t.set(x.row.status_name, (t.get(x.row.status_name) ?? 0) + 1); return [...t].sort((a, b) => b[1] - a[1]); });
  function by(id: string) { if (sort === id) desc = !desc; else { sort = id; desc = false; } }
  const preset = $derived(kind === 'weitere' ? 'other' : kind);
  let unraids = $state.raw<Integration[]>([]), reading = $state(false);
  $effect(() => {
    if (kind !== 'disk') { unraids = []; return; }
    get<{ items: Integration[] }>('/integrations').then((res) => {
      unraids = res.items.filter((i) => i.kind === 'unraid' && i.passed);
    }, () => { unraids = []; });
  });
  async function runDiskRead(i: Integration) {
    reading = true;
    const x = await app.run(() => post<Run | null>(`/integrations/${i.id}/disks`));
    reading = false;
    if (x) {
      const c = x.counts ?? {};
      app.say(x.result === 'error' ? `${i.name}: ${x.message}` : `${i.name}: ${plural(c.records ?? 0, 'Datensatz', 'Datensätze')} gelesen`, x.result === 'error' ? 'warn' : '');
      await r.reload();
    }
  }
  function askReadDisks() {
    if (!unraids.length || reading) return;
    if (unraids.length === 1) {
      const i = unraids[0];
      app.confirm(
        `Disks von „${i.name}“ abfragen`,
        'Disks und SMART-Werte werden jetzt einmalig gelesen. Das kann schlafende Festplatten aus dem Ruhemodus wecken. Manuelle Einträge und geänderte Werte bleiben unverändert.',
        'Einmalig abfragen',
        () => runDiskRead(i),
      );
      return;
    }
    app.form = {
      title: 'Disks einmalig abfragen',
      text: 'Das Auslesen kann schlafende Festplatten aus dem Ruhemodus wecken. Manuelle Einträge und geänderte Werte bleiben unverändert.',
      fields: [{ key: 'id', label: 'Unraid-System', type: 'select', value: String(unraids[0].id), options: unraids.map((i): [string, string] => [String(i.id), i.name]) }],
      ok: 'Einmalig abfragen',
      submit: async (v) => {
        const i = unraids.find((x) => String(x.id) === v.id);
        if (i) await runDiskRead(i);
      },
    };
  }
</script>

{#snippet acts()}
  {#if r.data}<a class="btn hide-s" href="{r.data.host ? filterLink('host', r.data.host.name) : '#/inventar?q='}{kind === 'weitere' ? '' : encodeURIComponent(`${r.data.host ? ' ' : ''}art:${quote(app.meta!.kinds.find((k) => k.id === kind)?.name ?? kind)}`)}" title="Im Inventar öffnen"><Icon name="table" /><span class="w-m">Im Inventar</span></a>{/if}
  {#if kind === 'disk' && unraids.length}<button class="btn" disabled={reading} onclick={askReadDisks} title="Disks einmalig von Unraid abfragen" aria-label="Disks abfragen"><Icon name="database" /><span class="w-m">Disks abfragen</span></button>{/if}
  <button class="btn" class:pri={kind === 'disk'} onclick={() => (app.entityForm = { preset: { host: host ?? undefined, kind: preset } })} title="{g.one} manuell anlegen" aria-label="{g.one} anlegen"><Icon name="plus" /><span class="w-m">{g.one}</span></button>
{/snippet}

{#if !g || r.error?.status === 404}<Missing what="Diesen Host gibt es nicht mehr." />
{:else if r.data}
<Page title={host === null ? 'Datenträger' : g.many} icon={g.icon} crumbs={r.data.host ? [['Hosts'], [r.data.host.name, 'geraet/' + host]] : [['Module']]} {acts} trail={r.data.host ? { entity: r.data.host.id, children: true, title: r.data.host.name } : null}>
  <div class="kv1"><span><b>{plural(r.data.items.length, g.one, g.many)}</b>{#if r.data.host}{' auf '}<a class="lnk" href="#/geraet/{host}">{r.data.host.name}</a>{/if}</span>{#if kind === 'disk'}{#if total(r.data.items)}<span><i>zusammen</i>{total(r.data.items)}</span>{/if}{@const old = r.data.items.map(years).filter((y) => y !== null)}{#if old.length}<span><i>älteste</i>{ageText(Math.max(...old))}</span>{/if}{#if r.data.items.length > old.length}<span><i>ohne Datum</i>{r.data.items.length - old.length}</span>{/if}{#if r.data.items.some(bad)}<span class="dan">{plural(r.data.items.filter(bad).length, 'auffällige Disk', 'auffällige Disks')}</span>{/if}{#if host === null && missing().length}<span><button class="lnk" onclick={addFields}>Felder {missing().map((x) => x[1]).join(', ')} anlegen</button></span>{/if}{/if}{#if kind !== 'disk'}{#each states as [s, n]}<span><i>{s}</i>{n}</span>{/each}{/if}<span class="kv-r"><input class="inp" type="search" placeholder="In der Liste suchen" aria-label="In der Liste suchen" bind:value={q} /></span></div>
  <div class="scroll wide-x">
    {#if items.length}
      <table class="grp-t" aria-label={r.data.host ? `${g.many} auf ${r.data.host.name}` : 'Datenträger'}><colgroup>{#each cols as c (c.id)}<col style:width={c.w} />{/each}{#if kind === 'disk'}<col style:width="50px" />{/if}</colgroup>
        <thead><tr>{#each cols as c (c.id)}<th aria-sort={sort === c.id ? (desc ? 'descending' : 'ascending') : 'none'}><button onclick={() => by(c.id)}>{c.t}{#if sort === c.id}<Icon name={desc ? 'chevron-down' : 'chevron-up'} />{/if}</button></th>{/each}{#if kind === 'disk'}<th class="n"><span class="sr">Bearbeiten</span></th>{/if}</tr></thead>
        <tbody>{#each items as x (x.row.id)}<tr data-row="g-{x.row.id}" data-href="geraet/{x.row.id}" data-ip={x.row.ip} use:row>
          {#each cols as c (c.id)}{@const v = c.get(x) ?? ''}<td class:tx2={!['name', 'ip', 'status'].includes(c.id)} title={v}>
            {#if c.id === 'name'}<a href="#/geraet/{x.row.id}" tabindex="-1">{x.row.name}</a>{#if x.row.url}<a class="ext" href={x.row.url} target="_blank" rel="noopener noreferrer" tabindex="-1" aria-label="Weboberfläche von {x.row.name}"><Icon name="external-link" /></a>{/if}
            {:else if c.id === 'ip'}<Ip ip={x.row.ip} />
            {:else if c.id === 'status'}<Status status={x.row.status} name={x.row.status_name} archived={x.row.archived} />
            {:else if c.id === 'source'}<Sources sources={x.row.sources} />
            {:else if c.id === 'host' && x.row.host}<a class="lnk" href="#/geraet/{x.row.host}" tabindex="-1">{v}</a>
            {:else if c.id === 'age'}{@const y = years(x)}{#if y !== null}<span class="age"><svg viewBox="0 0 100 6" preserveAspectRatio="none" aria-hidden="true"><rect class="r" width="100" height="6" /><rect class="v" width={Math.min(100, y * 10)} height="6" /></svg>{v}</span>{/if}
            {:else if c.id[0] === 'f' && app.meta!.fields.find((f) => 'f' + f.id === c.id)?.type === 'date'}{date(v)}
            {:else}{v}{/if}</td>{/each}{#if kind === 'disk'}<td class="n acts-td"><button class="tool" onclick={(e) => { e.stopPropagation(); app.entityForm = { id: x.row.id }; }} aria-label="Disk {x.row.name} bearbeiten" title="Bearbeiten"><Icon name="pencil" /></button></td>{/if}
        </tr>{/each}</tbody></table>
    {:else}<div class="empty"><p>{q ? 'Nichts passt auf die Suche.' : host === null ? 'Noch ist keine Disk eingetragen.' : 'Auf diesem Host ist noch nichts eingetragen.'}</p>{#if !q && kind === 'disk'}<div class="acts2"><button class="btn pri" onclick={() => (app.entityForm = { preset: { host: host ?? undefined, kind: 'disk' } })}><Icon name="plus" />Disk anlegen</button>{#if unraids.length}<button class="btn" disabled={reading} onclick={askReadDisks}><Icon name="database" />Disks abfragen</button>{/if}</div>{/if}</div>{/if}
  </div>
</Page>
{:else}<Page title={g.many} icon={g.icon}><p class="load">{r.error?.message ?? 'Wird geladen …'}</p></Page>{/if}
