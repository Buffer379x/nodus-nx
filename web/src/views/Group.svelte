<script lang="ts">
  import { untrack } from 'svelte';
  import { app, resource } from '../lib/app.svelte';
  import { extra, GROUP, plural } from '../lib/format';
  import { ageLevel, ageText, ageThresholds, bad, fmtDate, room, total, years } from '../lib/disks';
  import { row } from '../lib/rows.svelte';
  import type { GroupData, GroupItem } from '../lib/types';
  import Icon from '../components/Icon.svelte';
  import Ip from '../components/Ip.svelte';
  import Page from '../components/Page.svelte';
  import Sources from '../components/Sources.svelte';
  import Status from '../components/Status.svelte';
  import Missing from './Missing.svelte';

  let { host, kind }: { host: number | null; kind: string } = $props();
  const r = resource<GroupData>(() => (host === null ? `/group/${kind}` : `/entities/${host}/group/${kind}`));
  const g = $derived(GROUP[kind]);
  let sort = $state(untrack(() => (host === null ? 'host' : 'name'))), desc = $state(false), q = $state('');
  type Col = { id: string; t: string; css?: string; get: (x: GroupItem) => string | null | undefined; num?: (x: GroupItem) => number | null };
  const net = (n: number | null) => {
    const x = app.meta!.networks.find((y) => y.id === n);
    return x ? (x.vlan ? x.vlan + ' ' : '') + x.name : '';
  };

  const cols = $derived.by((): Col[] => {
    const l = r.data?.items ?? [];
    if (kind === 'disk') {
      const diskCols: Col[] = [
        { id: 'name', t: 'Bezeichnung', get: (x) => x.row.name },
        ...(host === null ? [{ id: 'host', t: 'Host', get: (x: GroupItem) => x.row.host_name }] : []),
        { id: 'bay', t: 'Bay', get: (x) => x.entity.bay },
        { id: 'vendor', t: 'Hersteller', get: (x) => x.entity.vendor },
        { id: 'media', t: 'Typ', get: (x) => x.entity.disk_media ?? x.extra.media },
        { id: 'size', t: 'Größe', get: (x) => x.entity.disk_size ?? (x.extra.size ? extra('size', x.extra.size) : null), num: room },
        { id: 'rpm', t: 'RPM', get: (x) => x.entity.disk_rpm },
        { id: 'cache', t: 'Puffer', get: (x) => x.entity.disk_cache },
        { id: 'iface', t: 'Anschluss', get: (x) => x.entity.disk_interface ?? x.extra.interface },
        { id: 'model', t: 'Modell', get: (x) => x.entity.model },
        { id: 'serial', t: 'Seriennummer', get: (x) => x.entity.disk_serial ?? x.extra.serial },
        { id: 'firmware', t: 'Firmware', get: (x) => x.entity.disk_firmware ?? x.extra.firmware },
        { id: 'update', t: 'Update', get: (x) => x.entity.disk_fw_update },
        { id: 'made', t: 'Herstellung', get: (x) => fmtDate(x.entity.disk_made) },
        { id: 'bought', t: 'Kaufdatum', get: (x) => fmtDate(x.entity.disk_bought) },
        { id: 'age', t: 'Alter', get: (x) => { const y = years(x); return y === null ? '' : ageText(y); }, num: years },
        { id: 'smart', t: 'SMART', get: (x) => x.extra.smart },
        { id: 'desc', t: 'Kommentar', css: 'disk-cmt', get: (x) => x.entity.description ?? x.extra.comment },
      ];
      return diskCols.filter((c) => c.id === 'name' || c.id === 'host' || l.some((x) => c.get(x)));
    }
    const base: Col[] = [{ id: 'name', t: 'Name', get: (x) => x.row.name }];
    if (kind === 'weitere') base.push({ id: 'kind', t: 'Art', get: (x) => app.meta!.kinds.find((k) => k.id === x.row.kind)?.name });
    if (host === null) base.push({ id: 'host', t: 'Host', get: (x) => x.row.host_name });
    const rest: Col[] = [
      { id: 'ip', t: 'Adresse', get: (x) => x.row.ip },
      { id: 'net', t: 'Netz', get: (x) => net(x.row.network) },
      { id: 'status', t: 'Status', get: (x) => x.row.status_name },
      { id: 'image', t: 'Image', get: (x) => x.entity.image },
      { id: 'netmode', t: 'Netzmodus', get: (x) => x.entity.netmode },
      { id: 'ports', t: 'Ports', get: (x) => x.entity.ports },
      { id: 'os', t: 'System', get: (x) => x.entity.os },
      { id: 'model', t: 'Modell', get: (x) => [x.entity.vendor, x.entity.model].filter(Boolean).join(' ') },
      { id: 'location', t: 'Standort', get: (x) => x.row.location },
      { id: 'desc', t: 'Beschreibung', get: (x) => x.entity.description },
      { id: 'source', t: 'Quelle', get: (x) => x.row.sources.join() },
    ];
    return [...base, ...rest.filter((c) => c.id === 'source' || c.id === 'status' || l.some((x) => c.get(x)))];
  });

  const items = $derived.by(() => {
    const words = q.trim().toLowerCase().split(/\s+/).filter(Boolean),
      c = cols.find((x) => x.id === sort) ?? cols[0],
      cmp = new Intl.Collator('de', { numeric: true });
    const l = (r.data?.items ?? []).filter((x) => {
      const h = cols.map((k) => k.get(x) ?? '').join(' ').toLowerCase();
      return words.every((w) => h.includes(w));
    });
    if (c.num) return l.sort((a, b) => {
      const x = c.num!(a), y = c.num!(b);
      return x === null || y === null ? Number(x === null) - Number(y === null) : (desc ? -1 : 1) * (x - y);
    });
    return l.sort((a, b) => {
      const x = c.get(a) ?? '', y = c.get(b) ?? '';
      return !x !== !y ? (x ? -1 : 1) : (desc ? -1 : 1) * cmp.compare(x, y);
    });
  });

  const states = $derived.by(() => {
    const t = new Map<string, number>();
    for (const x of r.data?.items ?? []) t.set(x.row.status_name, (t.get(x.row.status_name) ?? 0) + 1);
    return [...t].sort((a, b) => b[1] - a[1]);
  });

  function by(id: string) {
    if (sort === id) desc = !desc;
    else { sort = id; desc = false; }
  }
  const preset = $derived(kind === 'weitere' ? 'other' : kind);
  const updatesOpen = $derived((r.data?.items ?? []).filter((x) => x.entity.disk_fw_update === 'ja').length);
  const thresholds = $derived(ageThresholds(app.settings));
</script>

{#snippet acts()}
  <button class="btn" class:pri={kind === 'disk'} onclick={() => (app.entityForm = { preset: { host: host ?? undefined, kind: preset } })} title="{g.one} manuell anlegen" aria-label="{g.one} anlegen"><Icon name="plus" /><span class="w-m">{g.one}</span></button>
{/snippet}

{#if !g || r.error?.status === 404}
  <Missing what="Diesen Host gibt es nicht mehr." />
{:else if r.data}
  <Page title={host === null ? 'Datenträger' : g.many} icon={g.icon} crumbs={r.data.host ? [['Hosts'], [r.data.host.name]] : [['Datenträger']]} {acts} trail={r.data.host ? { entity: r.data.host.id, children: true, title: r.data.host.name } : null}>
    <div class="kv1">
      <span><b>{plural(r.data.items.length, g.one, g.many)}</b>{#if r.data.host}{' auf '}<button class="lnk" onclick={() => app.openEntity(host!)}>{r.data.host.name}</button>{/if}</span>
      {#if kind === 'disk'}
        {#if total(r.data.items)}<span><i>zusammen</i>{total(r.data.items)}</span>{/if}
        {@const old = r.data.items.map(years).filter((y) => y !== null)}
        {#if old.length}<span><i>älteste</i>{ageText(Math.max(...old))}</span>{/if}
        {#if r.data.items.length > old.length}<span><i>ohne Datum</i>{r.data.items.length - old.length}</span>{/if}
        {#if updatesOpen}<span class="warn"><i>Update offen</i>{updatesOpen}</span>{/if}
        {#if r.data.items.some(bad)}<span class="dan">{plural(r.data.items.filter(bad).length, 'auffällige Disk', 'auffällige Disks')}</span>{/if}
      {:else}
        {#each states as [s, n]}<span><i>{s}</i>{n}</span>{/each}
      {/if}
      <span class="kv-r"><input class="inp" type="search" placeholder="In der Liste suchen" aria-label="In der Liste suchen" bind:value={q} /></span>
    </div>
    <div class="scroll wide-x">
      {#if items.length}
        <table class="grp-t" class:disk-t={kind === 'disk'} aria-label={r.data.host ? `${g.many} auf ${r.data.host.name}` : 'Datenträger'}>
          <thead>
            <tr>
              {#each cols as c (c.id)}
                <th aria-sort={sort === c.id ? (desc ? 'descending' : 'ascending') : 'none'}>
                  <button onclick={() => by(c.id)}>{c.t}{#if sort === c.id}<Icon name={desc ? 'chevron-down' : 'chevron-up'} />{/if}</button>
                </th>
              {/each}
              {#if kind === 'disk'}<th class="n"><span class="sr">Details</span></th>{/if}
            </tr>
          </thead>
          <tbody>
            {#each items as x (x.row.id)}
              <tr data-row="g-{x.row.id}" data-ip={x.row.ip} use:row
                onclick={(e) => { if (kind !== 'disk' && !(e.target as Element).closest('a,button')) app.openEntity(x.row.id); }}
                onkeydown={(e) => { if (e.key === 'Enter' && e.target === e.currentTarget) { e.stopPropagation(); app.openEntity(x.row.id); } }}>
                {#each cols as c (c.id)}
                  {@const v = c.get(x) ?? ''}
                  <td class={c.css} class:tx2={!['name', 'ip', 'status', 'update', 'age'].includes(c.id)} title={v}>
                    {#if c.id === 'name'}
                      {#if kind === 'disk'}{x.row.name}{:else}<button class="lnk" onclick={() => app.openEntity(x.row.id)}>{x.row.name}</button>{/if}{#if x.row.url}<a class="ext" href={x.row.url} target="_blank" rel="noopener noreferrer" tabindex="-1" aria-label="Weboberfläche von {x.row.name}"><Icon name="external-link" /></a>{/if}
                    {:else if c.id === 'ip'}
                      <Ip ip={x.row.ip} />
                    {:else if c.id === 'status'}
                      <Status status={x.row.status} name={x.row.status_name} archived={x.row.archived} />
                    {:else if c.id === 'source'}
                      <Sources sources={x.row.sources} />
                    {:else if c.id === 'host' && x.row.host}
                      <button class="lnk" onclick={() => app.openEntity(x.row.host!)}>{v}</button>
                    {:else if c.id === 'update'}
                      {#if v === 'ja'}<span class="warn">ja</span>{:else if v === 'nein'}<span class="ok">nein</span>{:else}<span class="mut">–</span>{/if}
                    {:else if c.id === 'age'}
                      {@const y = years(x)}
                      {#if y !== null}<span class="age age-{ageLevel(y, thresholds)}"><svg viewBox="0 0 100 6" preserveAspectRatio="none" aria-hidden="true"><rect class="r" width="100" height="6" /><rect class="v" width={Math.min(100, (y / Math.max(10, thresholds.red + 2)) * 100)} height="6" /></svg><span>{v}</span></span>{/if}
                    {:else}
                      {v || '–'}
                    {/if}
                  </td>
                {/each}
                {#if kind === 'disk'}
                  <td class="n acts-td">
                    <span class="row-acts">
                      <button class="tool" onclick={() => app.openEntity(x.row.id)} aria-label="Details zu {x.row.name} öffnen" title="Details öffnen"><Icon name="info-circle" /></button>
                    </span>
                  </td>
                {/if}
              </tr>
            {/each}
          </tbody>
        </table>
      {:else}
        <div class="empty">
          <p>{q ? 'Nichts passt auf die Suche.' : host === null ? 'Noch ist keine Disk eingetragen.' : 'Auf diesem Host ist noch nichts eingetragen.'}</p>
          {#if !q && kind === 'disk'}
            <div class="acts2">
              <button class="btn pri" onclick={() => (app.entityForm = { preset: { host: host ?? undefined, kind: 'disk' } })}><Icon name="plus" />Disk anlegen</button>
            </div>
          {/if}
        </div>
      {/if}
    </div>
  </Page>
{:else}
  <Page title={g.many} icon={g.icon}><p class="load">{r.error?.message ?? 'Wird geladen …'}</p></Page>
{/if}
