<script lang="ts">
  import { tick } from 'svelte';
  import { SvelteMap, SvelteSet } from 'svelte/reactivity';
  import { app, narrow } from '../lib/app.svelte';
  import { get } from '../lib/api';
  import { GROUP } from '../lib/format';
  import type { Ref } from '../lib/types';
  import { SETTINGS } from '../views/settings/pages';
  import Brand from './Brand.svelte';
  import Glyph from './Glyph.svelte';
  import Icon from './Icon.svelte';

  interface Node { id: string; label: string; icon?: string; pre?: string; href?: string; ct?: number; mark?: string; st?: Ref; children?: Node[]; load?: string; dim?: boolean; view?: number }
  const open = new SvelteSet<string>(['ansichten', 'netze', 'hosts', 'module', 'system']);
  const loaded = new SvelteMap<string, { entity: Ref; ip?: string }[]>();
  let current = $state('');
  let treeEl: HTMLElement;

  async function load(path: string) {
    const d = await app.run(() => get<{ entity: Ref; ip?: string }[]>('/tree/' + path));
    if (d) loaded.set(path, d);
  }
  // Offene Zweige nach Änderungen auffrischen.
  $effect(() => { void app.revision; for (const p of [...loaded.keys()]) load(p); });

  const device = (e: Ref, pre: string, from: string): Node => ({ id: `${from}-${e.id}-${pre}`, label: e.name, pre, href: 'geraet/' + e.id, st: e, dim: e.archived });
  const last = (ip?: string) => (ip?.includes('.') ? '.' + ip.split('.')[3] : (ip?.slice(ip.lastIndexOf(':')) ?? ''));
  const nodes = $derived.by((): Node[] => {
    const t = app.tree!;
    const list = (path: string, f: (x: { entity: Ref; ip?: string }) => Node) => (loaded.get(path) ?? []).map(f);
    return [
      { id: 'ansichten', label: 'Ansichten', children: [
        { id: 'a-u', label: 'Statusbericht', icon: 'list-details', href: 'uebersicht' },
        { id: 'a-i', label: 'Inventar', icon: 'table', href: 'inventar', ct: t.entities, children: t.views.map((v) => ({ id: 'v-' + v.id, label: v.name, icon: 'bookmark', href: 'inventar/' + v.id, ct: v.count, view: v.id })) },
        { id: 'a-p', label: 'Prüfen', icon: 'git-compare', href: 'pruefen', ct: t.review, mark: t.review ? 'err' : undefined },
        { id: 'a-v', label: 'Verlauf', icon: 'history', href: 'verlauf' },
      ] },
      { id: 'netze', label: 'Netze', children: t.networks.map((n) => ({ id: 'n-' + n.id, label: n.name, pre: n.vlan ? String(n.vlan).padStart(3) : n.v6 ? ' v6' : '  –', href: 'netz/' + n.id, ct: n.count, mark: n.conflict ? 'err' : undefined, load: n.count ? 'network/' + n.id : undefined, children: list('network/' + n.id, (x) => device(x.entity, last(x.ip), 'n' + n.id)) })) },
      { id: 'hosts', label: 'Hosts', children: t.hosts.map((h) => {
        const p = 'host/' + h.entity.id, all = loaded.get(p) ?? [], n = h.container + h.vm + h.disk + h.other;
        const part = (k: string, kind: string, f: (r: Ref) => boolean) => { const l = all.filter((x) => f(x.entity)); return l.length ? [{ id: `h-${h.entity.id}-${k}`, label: GROUP[kind].many, href: `geraet/${h.entity.id}/${kind}`, ct: l.length, children: l.map((x) => device(x.entity, '', k)) }] : []; };
        return { id: 'h-' + h.entity.id, label: h.entity.name, icon: 'server', href: 'geraet/' + h.entity.id, ct: n || undefined, load: n ? p : undefined, children: [...part('ct', 'container', (r) => r.kind === 'container'), ...part('vm', 'vm', (r) => r.kind === 'vm'), ...part('dk', 'disk', (r) => r.kind === 'disk'), ...part('x', 'weitere', (r) => !['container', 'vm', 'disk'].includes(r.kind))] };
      }) },
      { id: 'module', label: 'Module', children: [
        ...(app.module('backup') ? [{ id: 'm-b', label: 'Backup-Jobs', icon: 'calendar-week', href: 'backup', ct: t.jobs, mark: t.jobs_failed ? 'err' : undefined }] : []),
        ...(app.module('disks') ? [{ id: 'm-d', label: 'Datenträger', icon: 'database', href: 'datentraeger', ct: t.disks }] : []),
        ...(app.module('topology') ? [{ id: 'm-t', label: 'Topologie', icon: 'topology-star-3', href: 'topologie' }] : []),
        ...(app.module('pages') ? [{ id: 'm-p', label: 'Seiten', icon: 'note', href: 'seiten', ct: t.pages.length, children: t.pages.map((p) => ({ id: 'p-' + p.id, label: p.title, icon: 'note', href: 'seiten/' + p.id })) }] : []),
      ] },
      { id: 'system', label: 'System', children: [{ id: 's-e', label: 'Einstellungen', icon: 'settings', href: 'einstellungen', children: SETTINGS.map((s) => ({ id: 's-' + s.id, label: s.name, icon: s.icon, href: 'einstellungen/' + s.id })) }] },
    ].filter((r) => r.children.length) as Node[];
  });
  const flat = $derived.by(() => {
    const out: { n: Node; lvl: number; kids: boolean; parent: string }[] = [];
    const walk = (l: Node[], lvl: number, parent: string) => { for (const n of l) { const kids = !!n.load || !!n.children?.length; out.push({ n, lvl, kids, parent }); if (kids && open.has(n.id)) walk(n.children ?? [], lvl + 1, n.id); } };
    walk(nodes, 0, '');
    return out;
  });
  const path = $derived(app.route.path === 'einstellungen' ? 'einstellungen/allgemein' : app.route.path);
  const selected = $derived(flat.find((x) => x.n.href === path)?.n.id ?? flat.find((x) => x.n.href === app.route.parts[0] + (app.route.parts[1] ? '/' + app.route.parts[1] : ''))?.n.id ?? (path.startsWith('einstellungen') ? 's-e' : ''));
  const focusable = $derived(flat.some((x) => x.n.id === current) ? current : selected || flat[0]?.n.id);
  $effect(() => { if (path.startsWith('einstellungen')) open.add('s-e'); if (path.startsWith('inventar/')) open.add('a-i'); });

  function toggle(n: Node, on = !open.has(n.id)) {
    if (on) { open.add(n.id); if (n.load && !loaded.has(n.load)) load(n.load); } else open.delete(n.id);
    current = n.id;
  }
  function activate(n: Node) { current = n.id; if (n.href) app.go(n.href); else toggle(n); }
  function focus(id: string) { current = id; tick().then(() => { const el = treeEl.querySelector<HTMLElement>(`[data-node="${CSS.escape(id)}"]`); el?.focus({ preventScroll: true }); el?.scrollIntoView({ block: 'nearest' }); }); }
  // Ansichten lassen sich ziehen oder mit Alt und Pfeil verschieben.
  let drag = $state<number | null>(null), over = $state<number | null>(null);
  const place = (id: number) => app.meta!.views.findIndex((v) => v.id === id);
  function drop(e: DragEvent, id: number) { e.preventDefault(); if (drag !== null) app.moveView(drag, place(id)); drag = over = null; }
  function key(e: KeyboardEvent) {
    const i = flat.findIndex((x) => x.n.id === focusable), x = flat[i];
    if (!x) return;
    if (e.altKey && x.n.view && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) { e.preventDefault(); e.stopPropagation(); app.moveView(x.n.view, place(x.n.view) + (e.key === 'ArrowUp' ? -1 : 1)).then(() => focus(x.n.id)); return; }
    const f: Record<string, () => void> = {
      ArrowDown: () => flat[i + 1] && focus(flat[i + 1].n.id), ArrowUp: () => flat[i - 1] && focus(flat[i - 1].n.id), Home: () => focus(flat[0].n.id), End: () => focus(flat[flat.length - 1].n.id),
      ArrowRight: () => (x.kids && !open.has(x.n.id) ? toggle(x.n, true) : flat[i + 1]?.parent === x.n.id && focus(flat[i + 1].n.id)),
      ArrowLeft: () => (x.kids && open.has(x.n.id) ? toggle(x.n, false) : x.parent && focus(x.parent)),
      Enter: () => activate(x.n), ' ': () => activate(x.n),
    };
    if (f[e.key]) { e.preventDefault(); e.stopPropagation(); f[e.key](); }
  }
  $effect(() => { if (app.drawer && narrow()) tick().then(() => treeEl.querySelector<HTMLElement>('[tabindex="0"]')?.focus({ preventScroll: true })); });
</script>

<nav class="exp" id="exp" aria-label="Navigation">
  <div class="nav-h"><a class="brand" href="#/uebersicht" aria-label="Nodus.nx, zum Statusbericht"><Brand /></a><button class="tool" onclick={() => app.setNav(false)} aria-label="Navigation ausblenden" aria-keyshortcuts="b" title="Navigation ausblenden (b)"><Icon name="chevron-left" /></button></div>
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div class="tree" id="tree" role="tree" aria-label="Bereiche und Objekte" bind:this={treeEl} onkeydown={key}>
    {#each flat as { n, lvl, kids } (n.id)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div class="tn" class:root={lvl === 0} class:dim={n.dim} class:drag={!!n.view && n.view === drag} class:over={!!n.view && n.view === over && n.view !== drag} draggable={n.view ? 'true' : undefined} ondragstart={(e) => { if (n.view) { drag = n.view; e.dataTransfer!.effectAllowed = 'move'; e.dataTransfer!.setData('text/plain', n.label); } }} ondragover={(e) => { if (n.view && drag !== null) { e.preventDefault(); over = n.view; } }} ondragend={() => (drag = over = null)} ondrop={(e) => { if (n.view) drop(e, n.view); }} role="treeitem" aria-level={lvl + 1} aria-expanded={kids ? open.has(n.id) : undefined} aria-selected={n.id === selected} data-node={n.id} tabindex={n.id === focusable ? 0 : -1} style:--lvl={lvl} onclick={() => activate(n)}>
        {#each { length: lvl } as _, i}<span class="g" style:left="{14 + i * 15}px"></span>{/each}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <span class="tw" onclick={(e) => { if (kids) { e.stopPropagation(); toggle(n); } }}>{#if kids}<Icon name="chevron-right" />{:else if n.st}<Glyph name={n.st.archived ? 'unknown' : n.st.status} css={n.st.status === 'online' ? 'ok' : 'mut'} />{/if}</span>
        {#if n.icon}<Icon name={n.icon} />{/if}{#if n.pre}<span class="pre">{n.pre}</span>{/if}<span class="lb">{n.label}</span>
        {#if n.mark}<Glyph name={n.mark} css="dan" />{/if}{#if n.ct !== undefined}<span class="ct">{n.ct}</span>{/if}
      </div>
    {/each}
  </div>
  <div class="nav-f">
    <button class="btn" onclick={() => (app.entityForm = {})} aria-keyshortcuts="n"><Icon name="plus" />Eintrag</button>
    <span class="sp"></span>
    <button class="tool" aria-pressed={app.mode === 'dark'} onclick={() => app.setMode('dark')} title="Dunkel" aria-label="Dunkel"><Icon name="moon" /></button>
    <button class="tool" aria-pressed={app.mode === 'light'} onclick={() => app.setMode('light')} title="Hell" aria-label="Hell"><Icon name="sun" /></button>
  </div>
</nav>
