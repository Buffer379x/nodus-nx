<script lang="ts">
  import { tick } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { app, narrow } from '../lib/app.svelte';
  import Brand from './Brand.svelte';
  import Glyph from './Glyph.svelte';
  import Icon from './Icon.svelte';

  interface Node { id: string; label: string; icon?: string; pre?: string; href?: string; ct?: number; mark?: string; children?: Node[] }
  const open = new SvelteSet<string>(['ansichten', 'netze', 'module']);
  let current = $state('');
  let treeEl: HTMLElement;

  const nodes = $derived.by((): Node[] => {
    const t = app.tree!;
    return [
      { id: 'ansichten', label: 'Ansichten', children: [
        { id: 'a-d', label: 'Dashboard', icon: 'list-details', href: 'dashboard' },
        { id: 'a-p', label: 'Prüfen', icon: 'git-compare', href: 'pruefen', ct: t.review, mark: t.review ? 'err' : undefined },
        { id: 'a-v', label: 'Verlauf', icon: 'history', href: 'verlauf' },
      ] },
      { id: 'netze', label: 'Netze', children: t.networks.map((n) => ({
        id: 'n-' + n.id,
        label: n.name,
        pre: n.vlan ? String(n.vlan).padStart(3) : n.v6 ? ' v6' : '  –',
        href: 'netz/' + n.id,
        ct: n.review || undefined,
        mark: n.conflict ? 'err' : undefined,
      })) },
      { id: 'module', label: 'Module', children: [
        ...(app.module('backup') ? [{ id: 'm-b', label: 'Backup-Jobs', icon: 'calendar-week', href: 'backup', ct: t.jobs, mark: t.jobs_failed ? 'err' : undefined }] : []),
        ...(app.module('disks') ? [{ id: 'm-d', label: 'Datenträger', icon: 'database', href: 'datentraeger', ct: t.disks }] : []),
        ...(app.module('topology') ? [{ id: 'm-t', label: 'Topologie', icon: 'topology-star-3', href: 'topologie' }] : []),
        ...(app.module('pages') ? [{ id: 'm-p', label: 'Seiten', icon: 'note', href: 'seiten', ct: t.pages.length, children: t.pages.map((p) => ({ id: 'p-' + p.id, label: p.title, icon: 'note', href: 'seiten/' + p.id })) }] : []),
      ] },
    ].filter((r) => r.children.length) as Node[];
  });
  const flat = $derived.by(() => {
    const out: { n: Node; lvl: number; kids: boolean; parent: string }[] = [];
    const walk = (l: Node[], lvl: number, parent: string) => { for (const n of l) { const kids = !!n.children?.length; out.push({ n, lvl, kids, parent }); if (kids && open.has(n.id)) walk(n.children ?? [], lvl + 1, n.id); } };
    walk(nodes, 0, '');
    return out;
  });
  const path = $derived(app.route.path === 'einstellungen' ? 'einstellungen/darstellung' : app.route.path);
  const selected = $derived(flat.find((x) => x.n.href === path)?.n.id ?? flat.find((x) => x.n.href === app.route.parts[0] + (app.route.parts[1] ? '/' + app.route.parts[1] : ''))?.n.id ?? '');
  const focusable = $derived(flat.some((x) => x.n.id === current) ? current : selected || flat[0]?.n.id);

  function toggle(n: Node, on = !open.has(n.id)) {
    if (on) open.add(n.id); else open.delete(n.id);
    current = n.id;
  }
  function activate(n: Node) { current = n.id; if (n.href) app.go(n.href); else toggle(n); }
  function focus(id: string) { current = id; tick().then(() => { const el = treeEl.querySelector<HTMLElement>(`[data-node="${CSS.escape(id)}"]`); el?.focus({ preventScroll: true }); el?.scrollIntoView({ block: 'nearest' }); }); }
  function key(e: KeyboardEvent) {
    const i = flat.findIndex((x) => x.n.id === focusable), x = flat[i];
    if (!x) return;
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
  <div class="nav-h"><a class="brand" href="#/dashboard" aria-label="Nodus.nx, zum Dashboard"><Brand /></a><button class="tool" onclick={() => app.setNav(false)} aria-label="Navigation ausblenden" aria-keyshortcuts="b" title="Navigation ausblenden (b)"><Icon name="chevron-left" /></button></div>
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div class="tree" id="tree" role="tree" aria-label="Bereiche und Netze" bind:this={treeEl} onkeydown={key}>
    {#each flat as { n, lvl, kids } (n.id)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div class="tn" class:root={lvl === 0} role="treeitem" aria-level={lvl + 1} aria-expanded={kids ? open.has(n.id) : undefined} aria-selected={n.id === selected} data-node={n.id} tabindex={n.id === focusable ? 0 : -1} style:--lvl={lvl} onclick={() => activate(n)}>
        {#each { length: lvl } as _, i}<span class="g" style:left="{14 + i * 15}px"></span>{/each}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <span class="tw" onclick={(e) => { if (kids) { e.stopPropagation(); toggle(n); } }}>{#if kids}<Icon name="chevron-right" />{/if}</span>
        {#if n.icon}<Icon name={n.icon} />{/if}{#if n.pre}<span class="pre">{n.pre}</span>{/if}<span class="lb">{n.label}</span>
        {#if n.mark}<Glyph name={n.mark} css="dan" />{/if}{#if n.ct !== undefined}<span class="ct" class:badge={n.id.startsWith('n-')}>{n.ct}</span>{/if}
      </div>
    {/each}
  </div>
  <div class="nav-f">
    <button class="btn" onclick={() => (app.entityForm = {})} aria-keyshortcuts="n"><Icon name="plus" />Eintrag</button>
    <span class="sp"></span>
    <button class="tool" aria-pressed={app.mode === 'dark'} onclick={() => app.setMode('dark')} title="Dunkel" aria-label="Dunkel"><Icon name="moon" /></button>
    <button class="tool" aria-pressed={app.mode === 'light'} onclick={() => app.setMode('light')} title="Hell" aria-label="Hell"><Icon name="sun" /></button>
    <a class="tool" href="#/einstellungen" aria-current={app.route.parts[0] === 'einstellungen' ? 'page' : undefined} title="Einstellungen" aria-label="Einstellungen"><Icon name="settings" /></a>
  </div>
</nav>
