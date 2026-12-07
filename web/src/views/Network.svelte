<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { app, resource } from '../lib/app.svelte';
  import { del } from '../lib/api';
  import { FINDING, ASSIGN, CELL, ip4, isV4, MEDIUM, num4, SCOPE, when } from '../lib/format';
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
  let picked = $state<string | null>(null), hot = $state<string | null>(null);
  const hide = new SvelteSet<string>();
  $effect(() => { const q = app.route.query.get('ip'); if (q) untrack(() => { picked = q; tick().then(() => document.querySelector(`[data-row="a-${CSS.escape(q)}"]`)?.scrollIntoView({ block: 'nearest' })); }); });
  const base = $derived(d && isV4(d.first) ? num4(d.first) : 0);
  const map = $derived(!!d?.cells.length);
  const ip = $derived(picked ?? d?.conflicts[0]?.ip ?? d?.members[0]?.ip ?? n?.gateway ?? d?.first ?? '');
  const cell = $derived(map ? d!.cells[num4(ip) - base] : undefined);
  const here = $derived(d?.members.filter((m) => m.ip === ip) ?? []);
  const range = $derived.by(() => (ip && n && isV4(ip) ? n.ranges.filter((x) => isV4(x.from) && num4(x.from) <= num4(ip) && num4(x.to) >= num4(ip)) : []));
  const tally = $derived.by(() => { const t: Record<string, number> = {}; for (const c of d?.cells ?? []) t[c] = (t[c] ?? 0) + 1; return ['observed', 'documented', 'reserved', 'dhcp', 'gateway', 'conflict', 'archived', 'unknown'].filter((s) => t[s]).map((s): [string, number] => [s, t[s]]); });
  type Line = { key: string; m?: Member; r?: Range; gw?: boolean; at: number };
  const lines = $derived.by((): Line[] => {
    if (!d || !n) return [];
    const at = (x: string) => (isV4(x) ? num4(x) : 0);
    const l: Line[] = d.members.map((m, i) => ({ key: `${m.ip}-${m.entity.id}-${i}`, m, at: at(m.ip) }));
    if (n.gateway && !d.members.some((m) => m.ip === n.gateway)) l.push({ key: 'gw', gw: true, at: at(n.gateway) });
    for (const x of n.ranges) l.push({ key: 'r' + x.id, r: x, at: at(x.from) - 0.5 });
    return isV4(d.first) ? l.sort((a, b) => a.at - b.at) : l.sort((a, b) => +!!b.r - +!!a.r);
  });
  const neighbors = $derived.by(() => { const l = app.tree!.networks, i = l.findIndex((x) => x.id === id); return i < 0 || l.length < 2 ? null : [l[(i + l.length - 1) % l.length].id, l[(i + 1) % l.length].id]; });
  const short = (x: string) => (map ? x.slice(x.split('.').slice(0, +n!.cidr.split('/')[1] >= 24 ? 3 : 2).join('.').length) : x);
  function pick(x: string, focus = false) {
    picked = x;
    tick().then(() => { if (focus) document.querySelector<HTMLElement>(`[data-cell="${x}"]`)?.focus({ preventScroll: true }); document.querySelector(`[data-row^="a-"][data-ip="${CSS.escape(x)}"]`)?.scrollIntoView({ block: 'nearest' }); });
  }
  function gridKey(e: KeyboardEvent) {
    const i = num4(ip) - base, s = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -16, ArrowDown: 16 }[e.key];
    if (s) { e.preventDefault(); e.stopPropagation(); const j = i + s; if (j >= 0 && j < d!.cells.length) pick(ip4(base + j), true); }
    else if (e.key === 'Enter' && here[0]) { e.preventDefault(); app.go('geraet/' + here[0].entity.id); }
    else if (e.key === 'y') { e.preventDefault(); e.stopPropagation(); app.copy(ip); }
  }
  function key(e: KeyboardEvent) { if (e.key === 'm' && map && !e.ctrlKey && !(e.target as HTMLElement).matches('input,textarea,select') && !app.form && !app.entityForm && !app.layer) { e.preventDefault(); document.querySelector<HTMLElement>(`[data-cell="${ip}"]`)?.focus(); } }
  const label = (c: string, x: string) => `${x}, ${CELL[c]}${d!.members.filter((m) => m.ip === x).map((m) => ', ' + m.entity.name).join('')}`;
  const remove = () => app.confirm('Netz löschen', `„${n!.name}“ (${n!.cidr}) wird mit seinen Bereichen gelöscht. Die Einträge und ihre Adressen bleiben.`, 'Löschen', async () => { await del('/networks/' + id); app.go('uebersicht'); });
  const removeRange = (x: Range) => app.run(() => del(`/networks/${id}/ranges/${x.id}`), 'Bereich entfernt');
</script>

<svelte:window onkeydown={key} />

{#snippet acts()}{#if n}
  <button class="btn hide-s" onclick={() => rangeForm(id)}><Icon name="plus" />Bereich</button>
  <button class="btn" onclick={() => networkForm(n)}><Icon name="pencil" />Bearbeiten</button>
  <button class="btn hide-s" onclick={remove} aria-label="Netz löschen" title="Netz löschen"><Icon name="trash" /></button>
  {#if neighbors}<a class="btn" href="#/netz/{neighbors[0]}" aria-label="Voriges Netz" title="Voriges Netz"><Icon name="chevron-up" /></a><a class="btn" href="#/netz/{neighbors[1]}" aria-label="Nächstes Netz" title="Nächstes Netz"><Icon name="chevron-down" /></a>{/if}
{/if}{/snippet}

{#if r.error?.status === 404}<Missing what="Dieses Netz gibt es nicht mehr." />
{:else if d && n}
<Page title={(n.vlan ? n.vlan + ' ' : '') + n.name} icon="grid-dots" crumbs={[['Netze']]} {acts} trail={{ text: n.name, title: n.name }}>
  <div class="kv1"><span><i>Präfix</i>{n.cidr}</span>{#if n.gateway}<span><i>Gateway</i>{n.gateway}</span>{/if}{#if n.vlan}<span><i>VLAN</i>{n.vlan}</span>{/if}{#if n.domain !== 'default'}<span><i>Umgebung</i>{n.domain}</span>{/if}{#if n.description}<span><i>Zweck</i>{n.description}</span>{/if}{#if d.overlaps.length}<span><i>Überschneidet</i>{#each d.overlaps as o, i}{i ? ', ' : ''}<a class="lnk" href="#/netz/{o.id}">{o.name}</a>{/each}</span>{/if}</div>
  <div class="scroll" class:netz={map}>
    {#if map}
      <div class="map-w">
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <div class="hex" id="hex" role="group" aria-label="Adressraster {n.cidr}, mit Pfeiltasten bewegen" onkeydown={gridKey}>
          <span class="ax"></span>{#each { length: 16 } as _, i}<span class="ax c" aria-hidden="true">+{i}</span>{/each}
          {#each d.cells as c, i}
            {@const x = ip4(base + i)}{@const last = (base + i) % 256}
            {#if i % 16 === 0}<span class="ax l" aria-hidden="true">.{last}</span>{/if}
            <button class="cell {c}" class:sel={x === ip} class:hot={x === hot} class:off={hide.has(c)} data-cell={x} tabindex={x === ip ? 0 : -1} aria-current={x === ip ? 'true' : undefined} aria-label={label(c, x)} title={label(c, x)} onclick={() => pick(x)} onmouseenter={() => (hot = x)} onmouseleave={() => (hot = null)}>{c === 'conflict' ? '!' + last : c === 'unknown' ? '.' : c === 'net' ? 'x' : c === 'dhcp' || c === 'reserved' ? '' : last}</button>
          {/each}
        </div>
        <div class="lg" role="group" aria-label="Zustände ein- und ausblenden">{#each tally as [s, k]}<button aria-pressed={!hide.has(s)} onclick={() => (hide.has(s) ? hide.delete(s) : hide.add(s))}><span class="cell {s}" aria-hidden="true">{s === 'conflict' ? '!' : s === 'unknown' ? '.' : ''}</span>{CELL[s]} <em>{k}</em></button>{/each}</div>
        <div class="det" aria-live="polite">
          {#if cell}
            <div class="t"><Ip {ip} /><span class={cell === 'conflict' ? 'dan' : 'mut'}>{CELL[cell]}</span></div>
            {#each here as m}
              <dl><dt>Objekt</dt><dd><a class="lnk" href="#/geraet/{m.entity.id}">{m.entity.name}</a></dd><dt>MAC</dt><dd>{#if m.mac}{m.mac}{:else}<span class="mut">nicht bekannt</span>{/if}</dd><dt>Zuweisung</dt><dd>{ASSIGN[m.assignment]}{#each range as x}<span class="mut">, im {x.type === 'dhcp' ? 'DHCP-Bereich' : 'reservierten Bereich'}{x.label ? ` ${x.label}` : ''}</span>{/each}</dd>{#if m.up}<dt>Uplink</dt><dd>{m.up}</dd>{/if}<dt>Gesehen</dt><dd>{when(m.seen)}</dd></dl>
            {:else}<p>{cell === 'gateway' ? 'Gateway dieses Netzes.' : cell === 'dhcp' || cell === 'reserved' ? range.map((x) => `${x.type === 'dhcp' ? 'DHCP-Bereich' : 'Reserviert'}${x.label ? ': ' + x.label : ''}`).join(', ') + ', bisher nicht beobachtet.' : cell === 'net' ? 'Netz- oder Broadcast-Adresse, nicht vergebbar.' : 'Bisher nicht beobachtet. Das heißt nicht, dass die Adresse frei ist.'}</p>{/each}
            <div class="acts2">{#if here[0]}<a class="btn pri" href="#/geraet/{here[0].entity.id}">Öffnen</a>{:else if cell !== 'net'}<button class="btn" onclick={() => (app.entityForm = { preset: { ip } })}><Icon name="plus" />Eintrag</button>{/if}<button class="btn" onclick={() => app.copy(ip)}>IP kopieren</button>{#if cell === 'unknown' || cell === 'dhcp'}<button class="btn" onclick={() => rangeForm(id, undefined, { from: ip, type: 'reserved' })}>Reservieren</button>{/if}</div>
          {/if}
        </div>
      </div>
    {/if}
    <div class="lst" class:few={!map}>
      {#each d.conflicts as c}<div class="note {c.error ? 'dan-b' : 'warn-b'}">{#if c.error}<b class="dan"><Glyph name="err" />{c.ip} {FINDING[c.kind]?.[0]}</b>{:else}<b class="warn">? {c.ip} {FINDING[c.kind]?.[0]}</b>{/if}<br />{c.entities.map((x) => x.name).join(' und ')} beanspruchen dieselbe Adresse. <a class="lnk" href="#/pruefen">{c.error ? 'Konflikt' : 'Hinweis'} prüfen</a></div>{/each}
      {#if !map}<div class="note">{isV4(d.first) ? 'Ein Raster gibt es bis /22.' : 'Für IPv6 gibt es kein Raster.'} Gezeigt werden die bekannten Adressen.</div>{/if}
      {#if lines.length}
        <table><colgroup><col style:width="30px" /><col style:width={map ? '9ch' : '20ch'} /><col /><col class={map ? '' : 'w-m'} style:width="18ch" /><col style:width="5ch" /><col class="w-m" style:width="9ch" /></colgroup>
          <thead><tr><th class="gut"><span class="sr">Zelle</span></th><th class:n={map}>{map ? 'IP' : 'Adresse'}</th><th>Objekt</th><th class:w-m={!map}>Zustand</th><th><span class="sr">Status</span></th><th class="w-m">Quelle</th></tr></thead>
          <tbody>{#each lines as l (l.key)}
            {#if l.r}<tr class="rng"><td></td><td colspan="5">{short(l.r.from)}{l.r.to !== l.r.from ? ' bis ' + short(l.r.to) : ''}&ensp;{l.r.type === 'dhcp' ? 'DHCP-Bereich' : 'reserviert'}{l.r.label ? `: ${l.r.label}` : ''}&ensp;<button class="lnk" onclick={() => rangeForm(id, l.r)}>ändern</button>&ensp;<button class="lnk" onclick={() => removeRange(l.r!)}>entfernen</button></td></tr>
            {:else if l.gw}<tr data-row="a-{n.gateway}" data-ip={n.gateway} use:row><td class="gut"><span class="sw cell gateway"></span></td><td class:n={map}>{short(n.gateway!)}</td><td>Gateway</td><td class="mut" class:w-m={!map}>Gateway</td><td></td><td class="w-m"></td></tr>
            {:else if l.m}{@const m = l.m}
              <tr class:hot={m.ip === hot} data-row="a-{m.ip}" data-ip={m.ip} data-href="geraet/{m.entity.id}" use:row onclick={() => (picked = m.ip)} onfocus={() => (picked = m.ip)} onmouseenter={() => (hot = m.ip)} onmouseleave={() => (hot = null)}><td class="gut"><span class="sw cell {m.cell}"></span></td><td class:n={map}>{#if map}{short(m.ip)}{:else}<Ip ip={m.ip} />{/if}</td><td title={m.entity.name}><a href="#/geraet/{m.entity.id}" tabindex="-1">{m.entity.name}</a>{#if m.interfaces > 1}<span class="mut">{' ' + (m.interface ?? MEDIUM[m.medium])}</span>{/if}</td><td class={m.cell === 'conflict' ? 'dan' : 'mut'} class:w-m={!map}>{m.scope !== 'lan' ? SCOPE[m.scope] : ['conflict', 'gateway', 'archived'].includes(m.cell) ? CELL[m.cell] : (CELL[m.state] ?? CELL[m.cell])}</td><td class="st-s" title={m.entity.status_name}><Status status={m.entity.status} name={m.entity.status_name} archived={m.entity.archived} /></td><td class="w-m"><Sources sources={m.entity.sources} /></td></tr>{/if}
          {/each}</tbody></table>
      {:else}<p class="empty">In diesem Netz ist noch nichts eingetragen. <button class="lnk" onclick={() => (app.entityForm = {})}>Eintrag anlegen</button></p>{/if}
    </div>
  </div>
</Page>
{:else}<Page title="…" icon="grid-dots"><p class="load">{r.error?.message ?? 'Wird geladen …'}</p></Page>{/if}
