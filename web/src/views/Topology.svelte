<script lang="ts">
  import { quote } from '../lib/filter';
  import { KIND_ICON, MEDIUM, num4, plural } from '../lib/format';
  import { app, resource } from '../lib/app.svelte';
  import { row } from '../lib/rows.svelte';
  import type { Ref } from '../lib/types';
  import Icon from '../components/Icon.svelte';
  import Ip from '../components/Ip.svelte';
  import Page from '../components/Page.svelte';
  import Status from '../components/Status.svelte';

  interface L { entity: Ref; parent: number | null; medium: 'host' | 'wifi' | 'lan'; detail: string | null }
  interface N { l: L; kids: N[] }
  interface Box { id: string; x: number; y: number; href: string; icon?: string; t1: string; t2: string; name: string; group: boolean }
  const r = resource<L[]>(() => '/topology');
  let depth = $state<'netz' | 'geraete' | 'alles'>('netz');
  const INFRA = ['gateway', 'switch', 'ap', 'server'];
  const order = (a: L, b: L) => (INFRA.indexOf(a.entity.kind) + 1 || 9) - (INFRA.indexOf(b.entity.kind) + 1 || 9) || (a.entity.ip?.includes('.') && b.entity.ip?.includes('.') ? num4(a.entity.ip) - num4(b.entity.ip) : 0) || a.entity.name.localeCompare(b.entity.name, 'de');
  const tree = $derived.by(() => {
    const kids = new Map<number, L[]>();
    for (const l of r.data ?? []) if (l.parent) kids.set(l.parent, [...(kids.get(l.parent) ?? []), l]);
    const node = (l: L): N => ({ l, kids: (kids.get(l.entity.id) ?? []).sort(order).map(node) });
    const top = (r.data ?? []).filter((l) => !l.parent).sort(order);
    return { roots: top.filter((l) => kids.has(l.entity.id)).map(node), lost: top.filter((l) => !kids.has(l.entity.id)) };
  });
  const guest = (n: N) => n.l.medium === 'host';
  /** Eigener Kasten: Netzgeräte und alles, woran etwas außer Gästen hängt. */
  const infra = (n: N): boolean => !guest(n) && (INFRA.includes(n.l.entity.kind) || n.kids.length > 0);
  const W = 190, H = 38, GX = 48, GY = 8;
  const cut = (s: string, n: number) => (s.length > n ? s.slice(0, n - 1) + '…' : s);
  const inv = (q: string) => '#/inventar?q=' + encodeURIComponent(q);
  const draw = $derived.by(() => {
    const boxes: Box[] = [], lines: { d: string; m: string; id: string }[] = [];
    let y = 0, wide = 0;
    const place = (n: N, d: number): number => {
      const x = d * (W + GX), e = n.l.entity, q = quote(e.name), online = (l: N[]) => l.filter((k) => k.l.entity.status === 'online').length;
      wide = Math.max(wide, x + W);
      const below: { at: number; m: string; id: string }[] = n.kids.filter(infra).map((k) => ({ at: place(k, d + 1), m: k.l.medium, id: String(k.l.entity.id) }));
      const leaf = n.kids.filter((k) => !infra(k) && !guest(k)), wifi = leaf.filter((k) => k.l.medium === 'wifi').length;
      const group = (key: string, l: N[], one: string, many: string, href: string, m: string, what: string, more = '') => {
        if (!l.length) return;
        const id = e.id + key, gy = y;
        boxes.push({ id, x: x + W + GX, y: gy, href, t1: plural(l.length, one, many), t2: `${online(l)} ${what}${more}`, name: `${plural(l.length, one, many)} an ${e.name}`, group: true });
        wide = Math.max(wide, x + 2 * W + GX);
        below.push({ at: gy + H / 2, m, id });
        y += H + GY;
      };
      group('d', leaf, 'Gerät', 'Geräte', inv(`uplink:${q}`), wifi && wifi === leaf.length ? 'wifi' : 'lan', 'online', wifi && wifi < leaf.length ? `, ${wifi} per WLAN` : '');
      group('c', n.kids.filter((k) => guest(k) && k.l.entity.kind === 'container'), 'Container', 'Container', `#/geraet/${e.id}/container`, 'host', 'laufen');
      group('v', n.kids.filter((k) => guest(k) && k.l.entity.kind === 'vm'), 'VM', 'VMs', `#/geraet/${e.id}/vm`, 'host', 'laufen');
      group('o', n.kids.filter((k) => guest(k) && !['container', 'vm'].includes(k.l.entity.kind)), 'Weiteres', 'Weitere', `#/geraet/${e.id}/weitere`, 'host', 'online');
      let cy: number;
      if (below.length) cy = (below[0].at + below[below.length - 1].at) / 2; else { cy = y + H / 2; y += H + GY; }
      boxes.push({ id: String(e.id), x, y: cy - H / 2, href: '#/geraet/' + e.id, icon: KIND_ICON[e.kind] ?? 'puzzle', t1: cut(e.name, 19), t2: e.ip ?? e.status_name, name: e.name, group: false });
      for (const b of below) lines.push({ d: `M${x + W} ${cy}H${x + W + GX / 2}V${b.at}H${x + W + GX}`, m: b.m, id: `${e.id}-${b.id}` });
      return cy;
    };
    for (const n of tree.roots) { place(n, 0); y += GY * 2; }
    return { boxes, lines, w: wide, h: Math.max(0, y - GY * 3) };
  });
  const flat = $derived.by(() => {
    const out: { l: L; lvl: number }[] = [];
    const walk = (n: N, lvl: number) => { out.push({ l: n.l, lvl }); for (const k of n.kids) if (infra(k) || depth === 'alles' || (depth === 'geraete' && !guest(k))) walk(k, lvl + 1); };
    for (const n of tree.roots) walk(n, 0);
    return out;
  });
  const by = (l: L) => (l.parent === null ? 'Wurzel' : l.medium === 'host' ? (l.entity.kind === 'vm' ? 'VM' : l.entity.kind === 'container' ? 'Container' : 'auf dem Host') : MEDIUM[l.medium]);
  const kind = (l: L) => app.meta!.kinds.find((k) => k.id === l.entity.kind)?.name;
  const DEPTH: [typeof depth, string][] = [['netz', 'Netz'], ['geraete', 'mit Geräten'], ['alles', 'alles']];
</script>

<Page title="Topologie" icon="topology-star-3" crumbs={[['Module']]}>
  <div class="scroll">
    {#if !r.data}<p class="load">{r.error?.message ?? 'Wird geladen …'}</p>
    {:else}<div class="mpad">
      {#if tree.roots.length}
        <section class="sec"><div class="h"><h2>Uplinks</h2><span class="mut w-m">vom Gateway nach außen, Gruppen öffnen ihre Liste</span><span class="r lgd">{#each [['lan', 'Kabel'], ['wifi', 'WLAN'], ['host', 'auf dem Host']] as [m, t]}<span><svg viewBox="0 0 22 8" aria-hidden="true"><path class="ln {m}" d="M0 4H22" /></svg>{t}</span>{/each}</span></div>
          <div class="ox topow"><svg class="topo" width={draw.w + 2} height={draw.h + 2} viewBox="-1 -1 {draw.w + 2} {draw.h + 2}" role="group" aria-label="Uplinks vom Gateway zu den Geräten">
            {#each draw.lines as l (l.id)}<path class="ln {l.m}" d={l.d} />{/each}
            {#each draw.boxes as b (b.id)}<a href={b.href} aria-label={b.name}><rect class="bx" class:g={b.group} x={b.x} y={b.y} width={W} height={H} rx="2" />{#if b.icon}<svg x={b.x + 9} y={b.y + 11} width="16" height="16" class="tp-i"><Icon name={b.icon} /></svg>{/if}<text class="t1" class:b={!b.group} x={b.x + (b.group ? 10 : 34)} y={b.y + 16}>{b.t1}</text><text class="t2" x={b.x + (b.group ? 10 : 34)} y={b.y + 31}>{b.t2}</text></a>{/each}
          </svg></div></section>
        <section class="sec"><div class="h"><h2>Baum</h2><span class="seg r" role="group" aria-label="Tiefe">{#each DEPTH as [k, t]}<button aria-pressed={depth === k} onclick={() => (depth = k)}>{t}</button>{/each}</span></div>
          <table aria-label="Baum"><colgroup><col /><col class="w-m" style:width="15ch" /><col class="w-m" style:width="18ch" /><col class="w-m" style:width="13ch" /><col class="w-m" style:width="18ch" /><col style:width="20ch" /></colgroup><thead><tr><th>Objekt</th><th class="w-m">Art</th><th class="w-m">Adresse</th><th class="w-m">Anbindung</th><th class="w-m">Anschluss</th><th>Status</th></tr></thead>
            <tbody>{#each flat as { l, lvl } (l.entity.id)}<tr data-row="t-{l.entity.id}" data-href="geraet/{l.entity.id}" data-ip={l.entity.ip} use:row><td class="tt" style:--lvl={lvl}>{#each { length: lvl } as _, i}<span class="g" style:left="{16 + i * 18}px"></span>{/each}<Icon name={KIND_ICON[l.entity.kind] ?? 'puzzle'} /> <a href="#/geraet/{l.entity.id}" tabindex="-1">{l.entity.name}</a></td><td class="w-m tx2">{kind(l)}</td><td class="w-m"><Ip ip={l.entity.ip} /></td><td class="w-m tx2">{by(l)}</td><td class="w-m mut">{l.detail ?? ''}</td><td><Status status={l.entity.status} name={l.entity.status_name} archived={false} /></td></tr>{/each}</tbody></table></section>
      {:else}<div class="empty"><p><b>Noch ist kein Uplink bekannt.</b> UniFi meldet, woran ein Gerät hängt. Von Hand steht es an der Schnittstelle unter „Verbunden mit“.</p></div>{/if}
      {#if tree.lost.length}<section class="sec"><div class="h"><h2>Ohne bekannten Uplink</h2><span class="mut">{tree.lost.length}</span></div>
        <table aria-label="Ohne bekannten Uplink"><colgroup><col /><col class="w-m" style:width="15ch" /><col class="w-m" style:width="18ch" /><col style:width="20ch" /></colgroup><thead><tr><th>Objekt</th><th class="w-m">Art</th><th class="w-m">Adresse</th><th>Status</th></tr></thead>
          <tbody>{#each tree.lost.slice(0, 300) as l (l.entity.id)}<tr data-row="l-{l.entity.id}" data-href="geraet/{l.entity.id}" data-ip={l.entity.ip} use:row><td><a href="#/geraet/{l.entity.id}" tabindex="-1">{l.entity.name}</a></td><td class="w-m tx2">{kind(l)}</td><td class="w-m"><Ip ip={l.entity.ip} /></td><td><Status status={l.entity.status} name={l.entity.status_name} archived={false} /></td></tr>{/each}</tbody></table>
        {#if tree.lost.length > 300}<p class="set-n mut">Gezeigt sind 300 von {tree.lost.length}.</p>{/if}</section>{/if}
    </div>{/if}
  </div>
</Page>
