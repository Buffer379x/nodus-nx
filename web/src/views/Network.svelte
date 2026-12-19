<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { app, resource, type DetailTarget } from '../lib/app.svelte';
  import { CELL, FINDING, ip4, isV4, MEDIUM, num4, SCOPE } from '../lib/format';
  import { row, rows } from '../lib/rows.svelte';
  import type { Member, NetDetail, Range } from '../lib/types';
  import Glyph from '../components/Glyph.svelte';
  import Icon from '../components/Icon.svelte';
  import Ip from '../components/Ip.svelte';
  import Page from '../components/Page.svelte';
  import Sources from '../components/Sources.svelte';
  import Status from '../components/Status.svelte';
  import Missing from './Missing.svelte';

  let { id }: { id: number } = $props();
  const r = resource<NetDetail>(() => '/networks/' + id);
  const d = $derived(r.data), n = $derived(r.data?.network);
  let picked = $state<string | null>(null), pickedRow = $state<string | null>(null), hot = $state<string | null>(null);
  let areaMenuOpen = $state(false);
  const hide = new SvelteSet<string>();
  const activeRanges = new SvelteSet<number>();

  const loadedNetworkId = $derived(d?.network.id);
  $effect(() => {
    const q = app.route.query.get('ip');
    if (loadedNetworkId === id && q && isV4(q)) untrack(() => {
      picked = q;
      pickedRow = null;
      tick().then(() => document.querySelector(`[data-row="a-${CSS.escape(q)}"]`)?.scrollIntoView({ block: 'nearest' }));
    });
  });

  const base = $derived(d && isV4(d.first) ? num4(d.first) : 0);
  const map = $derived(!!d?.cells.length);
  const ip = $derived(picked ?? d?.conflicts[0]?.ip ?? d?.members[0]?.ip ?? n?.gateway ?? d?.first ?? '');
  const membersByIp = $derived.by(() => {
    const m = new Map<string, Member[]>();
    for (const x of d?.members ?? []) {
      const list = m.get(x.ip);
      if (list) list.push(x);
      else m.set(x.ip, [x]);
    }
    return m;
  });

  const rangeAt = (addr: string): Range | null => {
    if (!n || !isV4(addr)) return null;
    const v = num4(addr);
    // Reservierte Bereiche haben Vorrang vor DHCP, schmalere vor breiteren.
    const hits = n.ranges.filter((x) => isV4(x.from) && num4(x.from) <= v && num4(x.to) >= v);
    hits.sort((a, b) => +(a.type !== 'reserved') - +(b.type !== 'reserved') || (num4(a.to) - num4(a.from)) - (num4(b.to) - num4(b.from)));
    return hits[0] ?? null;
  };

  const cellClass = (raw: string, addr: string) => {
    const list = membersByIp.get(addr) ?? [];
    if (raw === 'conflict') return 'conflict';
    if (raw === 'gateway') return 'gateway';
    if (raw === 'archived') return 'archived';
    if (list.some((m) => m.deviates)) return 'sugg';
    if (list.length && list.every((m) => m.state === 'historical')) return 'historical';
    if (list.length && list.every((m) => m.state === 'configured')) return 'configured';
    return raw;
  };

  const memberClass = (m: Member) => {
    if (m.cell === 'conflict') return 'conflict';
    if (m.cell === 'gateway') return 'gateway';
    if (m.cell === 'archived') return 'archived';
    if (m.deviates) return 'sugg';
    if (m.state === 'historical') return 'historical';
    if (m.state === 'configured') return 'configured';
    return m.cell;
  };

  const tally = $derived.by(() => {
    const t: Record<string, number> = {};
    for (let i = 0; i < (d?.cells.length ?? 0); i++) {
      const x = ip4(base + i);
      const c = cellClass(d!.cells[i], x);
      t[c] = (t[c] ?? 0) + 1;
    }
    return ['observed', 'documented', 'sugg', 'historical', 'reserved', 'dhcp', 'gateway', 'conflict', 'archived', 'unknown']
      .filter((s) => t[s])
      .map((s): [string, number] => [s, t[s]]);
  });

  const gridRows = $derived.by(() => {
    if (!map || !d) return [];
    const wide = d.cells.length > 256;
    const out: { start: string; items: { ip: string; last: number; raw: string; cls: string; color: number | null; rangeId: number | null }[] }[] = [];
    for (let i = 0; i < d.cells.length; i += 10) {
      const items = [];
      for (let j = 0; j < 10 && i + j < d.cells.length; j++) {
        const x = ip4(base + i + j);
        const raw = d.cells[i + j];
        const rg = rangeAt(x);
        items.push({ ip: x, last: (base + i + j) % 256, raw, cls: cellClass(raw, x), color: rg?.color ?? null, rangeId: rg?.id ?? null });
      }
      const o3 = Math.floor((base + i) / 256) % 256;
      const o4 = (base + i) % 256;
      out.push({ start: wide ? `${o3}.${o4}` : String(o4), items });
    }
    return out;
  });

  function isRangeDim(addr: string): boolean {
    if (!activeRanges.size || !n || !isV4(addr)) return false;
    const v = num4(addr);
    return !n.ranges.some((rg) => activeRanges.has(rg.id) && isV4(rg.from) && num4(rg.from) <= v && num4(rg.to) >= v);
  }

  function toggleRangeFilter(rg: Range) {
    if (activeRanges.has(rg.id)) {
      activeRanges.delete(rg.id);
    } else {
      activeRanges.add(rg.id);
      pick(rg.from);
    }
  }

  function rangeStats(rg: Range): { used: number; total: number | null; pct: number } {
    if (!d || !isV4(rg.from) || !isV4(rg.to)) return { used: 0, total: null, pct: 0 };
    const from = num4(rg.from);
    const to = num4(rg.to);
    const total = Math.max(1, to - from + 1);
    const ips = new Set<string>();
    for (const m of d.members) {
      if (m.entity.archived || m.state === 'historical' || !isV4(m.ip)) continue;
      const v = num4(m.ip);
      if (v >= from && v <= to) ips.add(m.ip);
    }
    const used = ips.size;
    return { used, total, pct: Math.min(100, Math.round((used / total) * 100)) };
  }

  type Line = { key: string; m?: Member; r?: Range; gw?: boolean; at: number };
  const lines = $derived.by((): Line[] => {
    if (!d || !n) return [];
    const at = (x: string) => (isV4(x) ? num4(x) : 0);
    const l: Line[] = d.members.map((m, i) => ({ key: `${m.ip}-${m.entity.id}-${i}`, m, at: at(m.ip) }));
    if (n.gateway && !d.members.some((m) => m.ip === n.gateway)) l.push({ key: 'gw', gw: true, at: at(n.gateway) });
    for (const x of n.ranges) l.push({ key: 'r' + x.id, r: x, at: at(x.from) - 0.5 });
    return isV4(d.first) ? l.sort((a, b) => a.at - b.at) : l.sort((a, b) => +!!b.r - +!!a.r);
  });

  const short = (x: string) => (map ? x.slice(x.split('.').slice(0, +n!.cidr.split('/')[1] >= 24 ? 3 : 2).join('.').length) : x);

  function detailFor(addr: string, entityId?: number): DetailTarget {
    const target = entityId ?? membersByIp.get(addr)?.[0]?.entity.id ?? (addr === n?.gateway ? d?.gateway_entity?.id : undefined);
    if (target != null) return { kind: 'entity', id: target, ip: addr, networkId: id };
    const range = rangeAt(addr);
    return {
      kind: 'ip', ip: addr, networkId: id,
      cell: map ? d!.cells[num4(addr) - base] : addr === n?.gateway ? 'gateway' : undefined,
      rangeLabel: range?.label ?? undefined, rangeType: range?.type,
    };
  }

  function syncDetail(addr: string) {
    const member = pickedRow ? lines.find((line) => line.key === pickedRow)?.m : undefined;
    app.setDetail(detailFor(addr, member?.entity.id));
  }

  $effect(() => {
    if (d && ip) syncDetail(ip);
  });

  function openForIp(addr: string, entityId?: number) {
    const target = detailFor(addr, entityId);
    if (target.kind === 'entity') app.openEntity(target.id, { ip: addr, networkId: id });
    else app.openIp(addr, target);
  }

  function pick(x: string, focus = false, line?: Line, open = false) {
    picked = x;
    pickedRow = line?.key ?? null;
    if (open) openForIp(x, line?.m?.entity.id);
    tick().then(() => {
      if (focus && isV4(x)) document.querySelector<HTMLElement>(`[data-cell="${CSS.escape(x)}"]`)?.focus({ preventScroll: true });
      if (!line) document.querySelector(`[data-row^="a-"][data-ip="${CSS.escape(x)}"]`)?.scrollIntoView({ block: 'nearest' });
    });
  }

  const tagMap = $derived(new Map((app.meta?.tags ?? []).map((t) => [t.id, t])));

  const rowsByEntity = $derived.by(() => {
    const c = new Map<number, number>();
    for (const m of d?.members ?? []) c.set(m.entity.id, (c.get(m.entity.id) ?? 0) + 1);
    return c;
  });

  function focusTable(addr = ip) {
    tick().then(() => {
      const el = document.querySelector<HTMLElement>(`.tbl10-panel [data-ip="${CSS.escape(addr)}"]`);
      if (el) {
        rows.select(el);
      } else {
        pickedRow = null;
        document.getElementById('main')?.focus({ preventScroll: true });
      }
    });
  }

  function gridKey(e: KeyboardEvent) {
    const i = num4(ip) - base;
    const step = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -10, ArrowDown: 10 }[e.key];
    if (step) {
      e.preventDefault();
      e.stopPropagation();
      const j = i + step;
      if (j >= 0 && j < d!.cells.length) pick(ip4(base + j), true);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      e.stopPropagation();
      openForIp(ip, membersByIp.get(ip)?.[0]?.entity.id);
    } else if (e.key === 'y') {
      e.preventDefault();
      e.stopPropagation();
      app.copy(ip);
    } else if (e.key === 'm' && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      e.stopPropagation();
      if (app.mapOpen) app.toggleMap();
      focusTable(ip);
    } else if (e.key === 'Escape' && !app.detailOpen && !app.form && !app.entityForm && !app.layer) {
      e.preventDefault();
      e.stopPropagation();
      focusTable(ip);
    }
  }

  function key(e: KeyboardEvent) {
    if (e.key === 'Escape' && areaMenuOpen && !app.form && !app.entityForm && !app.layer) {
      e.preventDefault();
      e.stopPropagation();
      areaMenuOpen = false;
      return;
    }
    if (e.key === 'm' && map && !e.ctrlKey && !e.metaKey && !e.altKey && !(e.target as HTMLElement).matches('input,textarea,select') && !app.form && !app.entityForm && !app.layer && isV4(ip)) {
      if ((e.target as HTMLElement).closest('#hex')) return;
      e.preventDefault();
      if (!app.mapOpen) app.toggleMap();
      tick().then(() => {
        const el = document.querySelector<HTMLElement>(`[data-cell="${CSS.escape(ip)}"]`);
        el?.focus({ preventScroll: true });
        el?.scrollIntoView({ block: 'nearest' });
      });
    }
  }

  function closeAreaOnOutside(e: MouseEvent) {
    if (areaMenuOpen && !(e.target as Element)?.closest?.('.map-flt-wrap')) areaMenuOpen = false;
  }

  const stateLbl = (c: string) => (c === 'sugg' ? 'abweichend' : CELL[c] ?? c);
  const label = (c: string, x: string) => `${x}, ${stateLbl(c)}${d!.members.filter((m) => m.ip === x).map((m) => ', ' + m.entity.name).join('')}`;
</script>

<svelte:window onkeydown={key} onclick={closeAreaOnOutside} />

{#snippet acts()}{#if n}
  {#if map}
    <button class="btn" aria-pressed={app.mapOpen} onclick={() => app.toggleMap()} title="Adressraster ein- oder ausblenden (Position unter Einstellungen → Darstellung)" aria-label="Adressraster {app.mapOpen ? 'ausblenden' : 'einblenden'}">
      <Icon name="grid-dots" />Raster
    </button>
  {/if}
  <button class="btn pri" onclick={() => (app.entityForm = {})} aria-keyshortcuts="n" aria-label="Eintrag anlegen" title="Eintrag anlegen (n)">
    <Icon name="plus" />Eintrag
  </button>
{/if}{/snippet}

{#if r.error?.status === 404}
  <Missing what="Dieses Netz gibt es nicht mehr." />
{:else if d && n}
  <Page title={(n.vlan ? n.vlan + ' ' : '') + n.name} icon="grid-dots" crumbs={[['Dashboard', 'dashboard']]} {acts} trail={{ text: n.name, title: n.name }}>
    <div class="kv1">
      <span><i>Präfix</i>{n.cidr}</span>
      {#if n.gateway}<span><i>Gateway</i>{n.gateway}</span>{/if}
      {#if n.vlan}<span><i>VLAN</i>{n.vlan}</span>{/if}
      {#if n.domain !== 'default'}<span><i>Umgebung</i>{n.domain}</span>{/if}
      {#if n.description}<span><i>Zweck</i>{n.description}</span>{/if}
      {#if d.overlaps.length}<span><i>Überschneidet</i>{#each d.overlaps as o, i}{i ? ', ' : ''}<a class="lnk" href="#/netz/{o.id}">{o.name}</a>{/each}</span>{/if}
    </div>

    <div class="scroll">
      {#each d.conflicts as c}
        <div class="note {c.error ? 'dan-b' : 'warn-b'}">
          {#if c.error}<b class="dan"><Glyph name="err" />{c.ip} {FINDING[c.kind]?.[0]}</b>{:else}<b class="warn">? {c.ip} {FINDING[c.kind]?.[0]}</b>{/if}<br />
          {c.entities.map((x) => x.name).join(' und ')} beanspruchen dieselbe Adresse. <a class="lnk" href="#/pruefen">{c.error ? 'Konflikt' : 'Hinweis'} prüfen</a>
        </div>
      {/each}
      {#if !map}
        <div class="note">{isV4(d.first) ? 'Ein Raster gibt es bis /22.' : 'Für IPv6 gibt es kein Raster.'} Gezeigt werden die bekannten Adressen.</div>
      {/if}
      <div class="ws10" class:right={app.mapPos === 'right'} class:map-hidden={!app.mapOpen || !map}>
        {#if map}
          <div class="map10-slot" inert={!app.mapOpen}>
            <aside class="map10" aria-label="Adressraster">
              <div class="map10-top">
                <h2>Adressraster</h2>
                {#if n.ranges.length}
                  <div class="map-flt-wrap">
                    <button
                      class="btn map-flt"
                      class:active={activeRanges.size > 0}
                      aria-expanded={areaMenuOpen}
                      aria-haspopup="true"
                      onclick={() => (areaMenuOpen = !areaMenuOpen)}
                      title="Adressbereiche filtern"
                    >
                      <Icon name="filter" />Bereiche{#if activeRanges.size}<em>{activeRanges.size}</em>{/if}
                    </button>
                    {#if areaMenuOpen}
                      <div class="map-flt-pop" role="menu" aria-label="Adressbereiche filtern">
                        {#each n.ranges as rg (rg.id)}
                          <button
                            class="map-flt-item"
                            role="menuitemcheckbox"
                            aria-checked={activeRanges.has(rg.id)}
                            data-c={rg.color != null ? String(rg.color) : undefined}
                            onclick={() => toggleRangeFilter(rg)}
                            title="{rg.from}{rg.to !== rg.from ? ' – ' + rg.to : ''}"
                          >
                            <i class="dot"></i>
                            <span class="lb">{rg.label || (rg.type === 'dhcp' ? 'DHCP' : 'Bereich')}</span>
                            <span class="mono mut">{short(rg.from)}{rg.to !== rg.from ? '–' + short(rg.to) : ''}</span>
                          </button>
                        {/each}
                        {#if activeRanges.size}
                          <button class="map-flt-reset" onclick={() => activeRanges.clear()}>Filter zurücksetzen</button>
                        {/if}
                      </div>
                    {/if}
                  </div>
                {/if}
              </div>
              <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
              <div class="grid10" id="hex" role="group" aria-label="Adressraster {n.cidr}, mit Pfeiltasten bewegen" onkeydown={gridKey}>
                {#each gridRows as gr (gr.start)}
                  <div class="g10-row">
                    <span class="g10-lbl" aria-hidden="true">{gr.start}</span>
                    {#each gr.items as it (it.ip)}
                      <button
                        class="bx10 {it.cls}"
                        class:sel={it.ip === ip}
                        class:off={hide.has(it.cls) || isRangeDim(it.ip)}
                        data-c={it.color != null ? String(it.color) : undefined}
                        data-cell={it.ip}
                        tabindex={it.ip === ip ? 0 : -1}
                        aria-current={it.ip === ip ? 'true' : undefined}
                        aria-label={label(it.cls, it.ip)}
                        title={label(it.cls, it.ip)}
                        onclick={() => pick(it.ip, false, undefined, true)}
                        onmouseenter={() => (hot = it.ip)}
                        onmouseleave={() => (hot = null)}
                      >{it.cls === 'conflict' ? '!' + it.last : it.last}</button>
                    {/each}
                  </div>
                {/each}
              </div>
              <div class="g10-lg" role="group" aria-label="Zustände ein- und ausblenden">
                {#each tally as [s, k]}
                  <button aria-pressed={!hide.has(s)} onclick={() => (hide.has(s) ? hide.delete(s) : hide.add(s))}>
                    <span class="sw10 bx10 {s}" aria-hidden="true"></span>
                    <span>{stateLbl(s)}</span>
                    <em>{k}</em>
                  </button>
                {/each}
              </div>
            </aside>
          </div>
        {/if}

        <div class="tbl10-panel">
          {#if lines.length}
            <div class="net-tbl">
            <table>
              <colgroup>
                <col style:width={map ? '15.5ch' : '19ch'} />
                <col />
                <col class="w-m" style:width="14ch" />
                <col class="w-m" style:width="9.5ch" />
                <col class="w-m" style:width="18.5ch" />
                <col style:width={map ? '22ch' : '22ch'} />
                <col class="w-m" style:width="6.5ch" />
                <col style:width="2.5rem" />
              </colgroup>
              <thead>
                <tr>
                  <th>{map ? 'IP' : 'Adresse'}</th>
                  <th>Objekt</th>
                  <th class="w-m">Tags</th>
                  <th class="w-m">Hostname</th>
                  <th class="w-m">MAC</th>
                  <th>Status</th>
                  <th class="w-m">Quelle</th>
                  <th><span class="sr">Details</span></th>
                </tr>
              </thead>
              <tbody>
                {#each lines as l (l.key)}
                  {#if l.r}
                    {@const st = rangeStats(l.r)}
                    <tr class="rng rng-h rng-c" data-c={l.r.color != null ? String(l.r.color) : undefined}>
                      <td colspan="8">
                        <div class="rng-c-wrap">
                          <div class="rng-c-left">
                            <div class="rng-c-title">
                              {l.r.label || (l.r.type === 'dhcp' ? 'DHCP-Bereich' : 'Adressbereich')}
                              <span class="kind-pill">{l.r.type === 'dhcp' ? 'DHCP' : 'reserviert'}</span>
                            </div>
                            <div class="rng-c-sub mono">
                              {l.r.from}{l.r.to !== l.r.from ? ' – ' + l.r.to : ''}{st.total !== null ? ` · ${st.total} ${st.total === 1 ? 'Adresse' : 'Adressen'}` : ''}
                            </div>
                          </div>
                          {#if st.total !== null}
                            <div class="rng-c-right" title="{st.used} beobachtet oder eingetragen, {st.total - st.used} nicht beobachtet">
                              <span class="mono">{st.used} / {st.total}</span>
                              <span class="mini-bar" aria-hidden="true"><span style:width="{st.pct}%"></span></span>
                            </div>
                          {/if}
                        </div>
                      </td>
                    </tr>
                  {:else if l.gw || l.m}
                    {@const addr = l.m?.ip ?? n.gateway!}
                    {@const m = l.m}
                    {@const isSel = pickedRow ? pickedRow === l.key : addr === ip && membersByIp.get(addr)?.[0] === m}
                    <tr class="ip-row" class:sel={isSel} class:hot={addr === hot} data-c={m?.area_color != null ? String(m.area_color) : undefined}
                      data-row="a-{addr}" data-ip={addr} use:row
                      onclick={(e) => { if (!(e.target as Element).closest('button')) pick(addr, false, l, false); }}
                      onkeydown={(e) => { if (e.key === 'Enter' && e.target === e.currentTarget) { e.stopPropagation(); pick(addr, false, l, true); } }}
                      onfocus={() => pick(addr, false, l)} onmouseenter={() => (hot = addr)} onmouseleave={() => (hot = null)}>
                      {#if !m}
                        <td><Ip ip={n.gateway!} /></td>
                        <td>Gateway</td>
                        <td class="w-m mut">–</td>
                        <td class="w-m mut">–</td>
                        <td class="w-m mut">–</td>
                        <td class="mut">Gateway</td>
                        <td class="w-m"></td>
                      {:else}
                        {@const c = memberClass(m)}
                        {@const showIface = (rowsByEntity.get(m.entity.id) ?? 0) > 1}
                        {@const tags = (m.tags ?? []).map((id) => tagMap.get(id)).filter((x) => !!x)}
                        <td><Ip ip={m.ip} /></td>
                        <td title={m.entity.name}>{#if c === 'conflict'}<span class="m-st dan" title="Konflikt">!</span>{:else if c === 'sugg'}<span class="m-st warn" title="abweichend">?</span>{/if}{m.entity.name}{#if showIface}<span class="mut">{' ' + (m.interface ?? MEDIUM[m.medium])}</span>{/if}</td>
                        <td class="w-m tag-td">{#if tags.length}<span class="tag-cell">{#each tags as t (t.id)}<span class="tag-chip" data-c={t.color != null ? String(t.color) : undefined}><i></i>{t.name}</span>{/each}</span>{:else}<span class="mut">–</span>{/if}</td>
                        <td class="w-m mono mut">{m.hostname ?? '–'}</td>
                        <td class="w-m mono mut">{m.mac ?? '–'}</td>
                        <td class={c === 'conflict' ? 'dan' : c === 'sugg' ? 'warn' : 'mut'} title={m.entity.status_name}>
                          <Status status={m.entity.status} name={m.entity.status_name} archived={m.entity.archived} />
                          {#if m.scope !== 'lan'} <span class="mut">{SCOPE[m.scope]}</span>{:else if c === 'conflict' || c === 'sugg'} <span>{stateLbl(c)}</span>{/if}
                        </td>
                        <td class="w-m"><Sources sources={m.entity.sources} /></td>
                      {/if}
                      <td class="acts-td">
                        <span class="row-acts">
                          <button class="tool" aria-label="Details zu {addr} öffnen" title="Details öffnen" onclick={() => pick(addr, false, l, true)}><Icon name="info-circle" /></button>
                        </span>
                      </td>
                    </tr>
                  {/if}
                {/each}
              </tbody>
            </table>
            </div>
          {:else}
            <p class="empty">In diesem Netz ist noch nichts eingetragen. <button class="lnk" onclick={() => (app.entityForm = {})}>Eintrag anlegen</button></p>
          {/if}
        </div>
      </div>
    </div>
  </Page>
{:else}
  <Page title="…" icon="grid-dots"><p class="load">{r.error?.message ?? 'Wird geladen …'}</p></Page>
{/if}

<style>
  .m-st { display: none; font-weight: 700; margin-right: 4px; }
  @container main (max-width: 640px) {
    .m-st { display: inline; }
    .ws10 { padding-left: 8px; padding-right: 8px; }
    .tbl10-panel .net-tbl table { table-layout: auto; width: 100%; }
    .tbl10-panel .net-tbl col:nth-child(6),
    .tbl10-panel .net-tbl th:nth-child(6),
    .tbl10-panel .net-tbl td:nth-child(6) { display: none; }
    .tbl10-panel .net-tbl col { width: auto !important; }
    th:first-child { width: 1%; white-space: nowrap; padding-left: 6px; padding-right: 8px; }
    th:last-child { width: 1%; white-space: nowrap; padding-right: 4px; }
    .ip-row td:first-child { white-space: nowrap; padding-left: 6px; padding-right: 8px; font-size: var(--fs-s); }
    .ip-row td:nth-child(2) { overflow: hidden; text-overflow: ellipsis; padding-right: 6px; }
    .ip-row td.acts-td { padding-right: 4px; text-align: right; }
    .ip-row .row-acts { gap: 2px; }
    .rng-h td { white-space: normal; overflow-wrap: anywhere; }
  }
  @container main (max-width: 360px) {
    th:first-child, .ip-row td:first-child { padding-left: 4px; padding-right: 5px; }
    .ip-row td:nth-child(2) { max-width: 0; width: 100%; padding-right: 4px; }
    th:last-child, .ip-row td.acts-td { padding-right: 0; }
    .ip-row .row-acts { gap: 0; }
  }
</style>
