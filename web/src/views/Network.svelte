<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { app, resource } from '../lib/app.svelte';
  import { del } from '../lib/api';
  import { ASSIGN, CELL, FINDING, ip4, isV4, MEDIUM, num4, SCOPE, when } from '../lib/format';
  import { networkForm, rangeForm } from '../lib/forms';
  import { row } from '../lib/rows.svelte';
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
  const hide = new SvelteSet<string>();

  $effect(() => {
    const q = app.route.query.get('ip');
    if (q && isV4(q)) untrack(() => {
      picked = q;
      pickedRow = null;
      tick().then(() => document.querySelector(`[data-row="a-${CSS.escape(q)}"]`)?.scrollIntoView({ block: 'nearest' }));
    });
  });

  const base = $derived(d && isV4(d.first) ? num4(d.first) : 0);
  const map = $derived(!!d?.cells.length);
  const ip = $derived(picked ?? d?.conflicts[0]?.ip ?? d?.members[0]?.ip ?? n?.gateway ?? d?.first ?? '');
  const cell = $derived(map ? d!.cells[num4(ip) - base] : undefined);
  const here = $derived(d?.members.filter((m) => m.ip === ip) ?? []);
  const range = $derived.by(() =>
    ip && n && isV4(ip) ? n.ranges.filter((x) => isV4(x.from) && num4(x.from) <= num4(ip) && num4(x.to) >= num4(ip)) : [],
  );
  const membersByIp = $derived.by(() => {
    const m = new Map<string, Member[]>();
    for (const x of d?.members ?? []) {
      const list = m.get(x.ip);
      if (list) list.push(x);
      else m.set(x.ip, [x]);
    }
    return m;
  });

  const rangeColorAt = (addr: string): number | null => {
    if (!n || !isV4(addr)) return null;
    const v = num4(addr);
    // Reservierte Bereiche haben Vorrang vor DHCP, schmalere vor breiteren.
    const hits = n.ranges.filter((x) => isV4(x.from) && num4(x.from) <= v && num4(x.to) >= v);
    hits.sort((a, b) => +(a.type !== 'reserved') - +(b.type !== 'reserved') || (num4(a.to) - num4(a.from)) - (num4(b.to) - num4(b.from)));
    return hits[0]?.color ?? null;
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
    const out: { start: string; items: { ip: string; last: number; raw: string; cls: string; color: number | null }[] }[] = [];
    for (let i = 0; i < d.cells.length; i += 10) {
      const items = [];
      for (let j = 0; j < 10 && i + j < d.cells.length; j++) {
        const x = ip4(base + i + j);
        const raw = d.cells[i + j];
        items.push({ ip: x, last: (base + i + j) % 256, raw, cls: cellClass(raw, x), color: rangeColorAt(x) });
      }
      const o3 = Math.floor((base + i) / 256) % 256;
      const o4 = (base + i) % 256;
      out.push({ start: wide ? `${o3}.${o4}` : String(o4), items });
    }
    return out;
  });

  type Line = { key: string; m?: Member; r?: Range; gw?: boolean; at: number };
  const lines = $derived.by((): Line[] => {
    if (!d || !n) return [];
    const at = (x: string) => (isV4(x) ? num4(x) : 0);
    const l: Line[] = d.members.map((m, i) => ({ key: `${m.ip}-${m.entity.id}-${i}`, m, at: at(m.ip) }));
    if (n.gateway && !d.members.some((m) => m.ip === n.gateway)) l.push({ key: 'gw', gw: true, at: at(n.gateway) });
    for (const x of n.ranges) l.push({ key: 'r' + x.id, r: x, at: at(x.from) - 0.5 });
    return isV4(d.first) ? l.sort((a, b) => a.at - b.at) : l.sort((a, b) => +!!b.r - +!!a.r);
  });

  const neighbors = $derived.by(() => {
    const l = app.tree!.networks, i = l.findIndex((x) => x.id === id);
    return i < 0 || l.length < 2 ? null : [l[(i + l.length - 1) % l.length].id, l[(i + 1) % l.length].id];
  });
  const short = (x: string) => (map ? x.slice(x.split('.').slice(0, +n!.cidr.split('/')[1] >= 24 ? 3 : 2).join('.').length) : x);

  function pick(x: string, focus = false, rowKey?: string) {
    picked = x;
    pickedRow = rowKey ?? null;
    tick().then(() => {
      if (focus && isV4(x)) document.querySelector<HTMLElement>(`[data-cell="${CSS.escape(x)}"]`)?.focus({ preventScroll: true });
      document.querySelector(`[data-row^="a-"][data-ip="${CSS.escape(x)}"]`)?.scrollIntoView({ block: 'nearest' });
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
    } else if (e.key === 'Enter' && here[0]) {
      e.preventDefault();
      app.go('geraet/' + here[0].entity.id);
    } else if (e.key === 'y') {
      e.preventDefault();
      e.stopPropagation();
      app.copy(ip);
    }
  }

  function key(e: KeyboardEvent) {
    if (e.key === 'm' && map && app.mapOpen && !e.ctrlKey && !(e.target as HTMLElement).matches('input,textarea,select') && !app.form && !app.entityForm && !app.layer && isV4(ip)) {
      e.preventDefault();
      document.querySelector<HTMLElement>(`[data-cell="${CSS.escape(ip)}"]`)?.focus();
    }
  }

  const stateLbl = (c: string) => (c === 'sugg' ? 'abweichend' : CELL[c] ?? c);
  const label = (c: string, x: string) => `${x}, ${stateLbl(c)}${d!.members.filter((m) => m.ip === x).map((m) => ', ' + m.entity.name).join('')}`;
  const remove = () =>
    app.confirm(
      'Netz löschen',
      `„${n!.name}“ (${n!.cidr}) wird mit seinen Adressbereichen gelöscht. Die Einträge und ihre Adressen bleiben erhalten.`,
      'Löschen',
      async () => { await del('/networks/' + id); app.go('netze'); },
    );
  const removeRange = (x: Range) => app.run(() => del(`/networks/${id}/ranges/${x.id}`), 'Adressbereich entfernt');
</script>

<svelte:window onkeydown={key} />

{#snippet acts()}{#if n}
  {#if map}
    <button class="btn" aria-pressed={app.mapOpen} onclick={() => app.toggleMap()} title="Adressraster ein- oder ausblenden (Position unter Einstellungen → Darstellung)" aria-label="Adressraster {app.mapOpen ? 'ausblenden' : 'einblenden'}">
      <Icon name="grid-dots" />Raster
    </button>
  {/if}
  <button class="btn hide-s" onclick={() => rangeForm(id)}><Icon name="plus" />Bereich</button>
  <button class="btn" onclick={() => networkForm(n)}><Icon name="pencil" />Bearbeiten</button>
  <button class="btn hide-s" onclick={remove} aria-label="Netz löschen" title="Netz löschen"><Icon name="trash" /></button>
  {#if neighbors}
    <a class="btn hide-s" href="#/netz/{neighbors[0]}" aria-label="Voriges Netz" title="Voriges Netz"><Icon name="chevron-up" /></a>
    <a class="btn hide-s" href="#/netz/{neighbors[1]}" aria-label="Nächstes Netz" title="Nächstes Netz"><Icon name="chevron-down" /></a>
  {/if}
{/if}{/snippet}

{#if r.error?.status === 404}
  <Missing what="Dieses Netz gibt es nicht mehr." />
{:else if d && n}
  <Page title={(n.vlan ? n.vlan + ' ' : '') + n.name} icon="grid-dots" crumbs={[['Netze', 'netze']]} {acts} trail={{ text: n.name, title: n.name }}>
    <div class="kv1">
      <span><i>Präfix</i>{n.cidr}</span>
      {#if n.gateway}<span><i>Gateway</i>{n.gateway}</span>{/if}
      {#if n.vlan}<span><i>VLAN</i>{n.vlan}</span>{/if}
      {#if n.domain !== 'default'}<span><i>Umgebung</i>{n.domain}</span>{/if}
      {#if n.description}<span><i>Zweck</i>{n.description}</span>{/if}
      {#if d.overlaps.length}<span><i>Überschneidet</i>{#each d.overlaps as o, i}{i ? ', ' : ''}<a class="lnk" href="#/netz/{o.id}">{o.name}</a>{/each}</span>{/if}
    </div>

    <div class="scroll">
      <div class="ws10" class:right={app.mapPos === 'right'} class:map-hidden={!app.mapOpen || !map}>
        {#if map}
          <div class="map10-slot" inert={!app.mapOpen}>
            <aside class="map10" aria-label="Adressraster">
              <div class="map10-top">
                <h2>Adressraster</h2>
                <span class="mut">10/Zeile</span>
              </div>
              {#if n.ranges.length}
                <div class="area-pills">
                  {#each n.ranges as rg (rg.id)}
                    <button class="apill" data-c={rg.color != null ? String(rg.color) : undefined} onclick={() => pick(rg.from)} title="{rg.label || rg.type}: {rg.from}–{rg.to}">
                      <i></i>{rg.label || (rg.type === 'dhcp' ? 'DHCP' : 'Bereich')}
                    </button>
                  {/each}
                </div>
              {/if}
              <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
              <div class="grid10" id="hex" role="group" aria-label="Adressraster {n.cidr}, mit Pfeiltasten bewegen" onkeydown={gridKey}>
                {#each gridRows as gr (gr.start)}
                  <div class="g10-row">
                    <span class="g10-lbl" aria-hidden="true">{gr.start}</span>
                    {#each gr.items as it (it.ip)}
                      <button
                        class="bx10 {it.cls}"
                        class:sel={it.ip === ip}
                        class:off={hide.has(it.cls)}
                        data-c={it.color != null ? String(it.color) : undefined}
                        data-cell={it.ip}
                        tabindex={it.ip === ip ? 0 : -1}
                        aria-current={it.ip === ip ? 'true' : undefined}
                        aria-label={label(it.cls, it.ip)}
                        title={label(it.cls, it.ip)}
                        onclick={() => pick(it.ip)}
                        onmouseenter={() => (hot = it.ip)}
                        onmouseleave={() => (hot = null)}
                      >{it.cls === 'conflict' ? '!' + it.last : it.last}</button>
                    {/each}
                  </div>
                {/each}
              </div>
              <div class="g10-lg" role="group" aria-label="Zustände ein- und ausblenden">
                {#each tally as [s, k]}
                  <button class:wide={s === 'unknown' || s === 'documented'} aria-pressed={!hide.has(s)} onclick={() => (hide.has(s) ? hide.delete(s) : hide.add(s))}>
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
          {#if map && cell}
            {@const disp = cellClass(cell, ip)}
            <div class="det" aria-live="polite">
              <div class="t"><Ip {ip} /><span class={disp === 'conflict' ? 'dan' : 'mut'}>{stateLbl(disp)}</span></div>
              {#each here as m}
                <dl>
                  <dt>Objekt</dt><dd><a class="lnk" href="#/geraet/{m.entity.id}">{m.entity.name}</a></dd>
                  {#if m.hostname}<dt>Hostname</dt><dd class="mono">{m.hostname}</dd>{/if}
                  <dt>MAC</dt><dd>{#if m.mac}{m.mac}{:else}<span class="mut">nicht bekannt</span>{/if}</dd>
                  <dt>Zuweisung</dt><dd>{ASSIGN[m.assignment]}{#each range as x}<span class="mut">, im {x.type === 'dhcp' ? 'DHCP-Bereich' : 'Adressbereich'}{x.label ? ` ${x.label}` : ''}</span>{/each}</dd>
                  <dt>Gesehen</dt><dd>{when(m.seen)}</dd>
                </dl>
              {:else}
                <p>{cell === 'gateway' ? 'Gateway dieses Netzes.' : cell === 'dhcp' || cell === 'reserved' ? range.map((x) => `${x.type === 'dhcp' ? 'DHCP-Bereich' : 'Adressbereich'}${x.label ? ': ' + x.label : ''}`).join(', ') + ', bisher nicht beobachtet.' : cell === 'net' ? 'Netz- oder Broadcast-Adresse, nicht vergebbar.' : 'Bisher nicht beobachtet. Das heißt nicht, dass die Adresse frei ist.'}</p>
              {/each}
              <div class="acts2">
                {#if here[0]}<a class="btn pri" href="#/geraet/{here[0].entity.id}">Öffnen</a>{:else if cell !== 'net'}<button class="btn" onclick={() => (app.entityForm = { preset: { ip } })}><Icon name="plus" />Eintrag</button>{/if}
                <button class="btn" onclick={() => app.copy(ip)}>IP kopieren</button>
                {#if cell === 'unknown' || cell === 'dhcp'}<button class="btn" onclick={() => rangeForm(id, undefined, { from: ip, type: 'reserved' })}>Reservieren</button>{/if}
              </div>
            </div>
          {/if}

          {#each d.conflicts as c}
            <div class="note {c.error ? 'dan-b' : 'warn-b'}">
              {#if c.error}<b class="dan"><Glyph name="err" />{c.ip} {FINDING[c.kind]?.[0]}</b>{:else}<b class="warn">? {c.ip} {FINDING[c.kind]?.[0]}</b>{/if}<br />
              {c.entities.map((x) => x.name).join(' und ')} beanspruchen dieselbe Adresse. <a class="lnk" href="#/pruefen">{c.error ? 'Konflikt' : 'Hinweis'} prüfen</a>
            </div>
          {/each}
          {#if !map}
            <div class="note">{isV4(d.first) ? 'Ein Raster gibt es bis /22.' : 'Für IPv6 gibt es kein Raster.'} Gezeigt werden die bekannten Adressen.</div>
          {/if}

          {#if lines.length}
            <div class="net-tbl">
            <table>
              <colgroup>
                <col style:width={map ? '9ch' : '20ch'} />
                <col />
                <col class="w-m" style:width="15ch" />
                <col class="w-m" style:width="19ch" />
                <col style:width={map ? '26ch' : '20ch'} />
                <col class="w-m" style:width="7ch" />
              </colgroup>
              <thead>
                <tr>
                  <th class:n={map}>{map ? 'IP' : 'Adresse'}</th>
                  <th>Objekt</th>
                  <th class="w-m">Hostname</th>
                  <th class="w-m">MAC</th>
                  <th>Status</th>
                  <th class="w-m">Quelle</th>
                </tr>
              </thead>
              <tbody>
                {#each lines as l (l.key)}
                  {#if l.r}
                    <tr class="rng rng-h" data-c={l.r.color != null ? String(l.r.color) : undefined}>
                      <td colspan="6">
                        <span class="tag-chip" data-c={l.r.color != null ? String(l.r.color) : undefined}><i></i>{l.r.label || (l.r.type === 'dhcp' ? 'DHCP-Bereich' : 'Adressbereich')}</span>
                        &ensp;<span class="mono mut">{short(l.r.from)}{l.r.to !== l.r.from ? ' – ' + short(l.r.to) : ''}</span>
                        {#if l.r.type === 'dhcp'}<span class="kind-pill">DHCP</span>{/if}
                        &ensp;<button class="lnk" onclick={() => rangeForm(id, l.r)}>ändern</button>
                        &ensp;<button class="lnk" onclick={() => removeRange(l.r!)}>entfernen</button>
                      </td>
                    </tr>
                  {:else if l.gw}
                    <tr class="ip-row" data-row="a-{n.gateway}" data-ip={n.gateway} use:row>
                      <td class:n={map}>{short(n.gateway!)}</td>
                      <td>Gateway</td>
                      <td class="w-m mut">–</td>
                      <td class="w-m mut">–</td>
                      <td class="mut">Gateway</td>
                      <td class="w-m"></td>
                    </tr>
                  {:else if l.m}
                    {@const m = l.m}
                    {@const c = memberClass(m)}
                    {@const isSel = pickedRow ? pickedRow === l.key : m.ip === ip && d.members.find((x) => x.ip === m.ip) === m}
                    <tr class="ip-row" class:sel={isSel} class:hot={m.ip === hot} data-c={m.area_color != null ? String(m.area_color) : undefined} data-row="a-{m.ip}" data-ip={m.ip} data-href="geraet/{m.entity.id}" use:row onclick={() => pick(m.ip, false, l.key)} onfocus={() => pick(m.ip, false, l.key)} onmouseenter={() => (hot = m.ip)} onmouseleave={() => (hot = null)}>
                      <td class:n={map}>{#if map}{short(m.ip)}{:else}<Ip ip={m.ip} />{/if}</td>
                      <td title={m.entity.name}><a href="#/geraet/{m.entity.id}" tabindex="-1">{m.entity.name}</a>{#if m.interfaces > 1}<span class="mut">{' ' + (m.interface ?? MEDIUM[m.medium])}</span>{/if}</td>
                      <td class="w-m mono mut">{m.hostname ?? '–'}</td>
                      <td class="w-m mono mut">{m.mac ?? '–'}</td>
                      <td class={c === 'conflict' ? 'dan' : c === 'sugg' ? 'warn' : 'mut'} title={m.entity.status_name}>
                        <Status status={m.entity.status} name={m.entity.status_name} archived={m.entity.archived} />
                        {#if m.scope !== 'lan'} <span class="mut">{SCOPE[m.scope]}</span>{:else if c === 'conflict' || c === 'sugg'} <span>{stateLbl(c)}</span>{/if}
                      </td>
                      <td class="w-m"><Sources sources={m.entity.sources} /></td>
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
