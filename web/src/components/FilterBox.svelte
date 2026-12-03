<script lang="ts">
  import { app } from '../lib/app.svelte';
  import { get, qs } from '../lib/api';
  import { paint, quote } from '../lib/filter';
  import Icon from './Icon.svelte';
  let { value, change }: { value: string; change: (q: string) => void } = $props();
  interface Opt { t: string; d: string; n: string | number; ins: string }
  let inp: HTMLInputElement, opts = $state.raw<Opt[]>([]), at = $state(-1), left = $state(0), start = 0, end = 0, run = 0, ch = $state(0);
  const keys = $derived(app.meta!.keys);
  const parts = $derived(paint(value, keys.map((k) => k.key)));
  async function suggest() {
    const my = ++run, c = inp.selectionStart ?? 0, l = inp.value.slice(0, c), part = l.match(/(?:[^\s"]|"[^"]*"?)*$/)?.[0] ?? '';
    start = c - part.length; end = c;
    const m = part.match(/^(-?)(\p{L}+):(.*)$/u), k = m && keys.find((x) => x.key === m[2].toLowerCase());
    let o: Opt[] = [];
    if (m && k && !k.free) {
      const raw = m[3].replace(/"/g, ''), tail = raw.split(',').pop()!.toLowerCase(), head = raw.slice(0, raw.length - tail.length);
      const r = await get<{ value: string; count: number; name: string | null }[]>('/entities/suggest' + qs({ key: k.key, q: inp.value.slice(0, start) + inp.value.slice(c) })).catch(() => []);
      o = r.filter((x) => x.value.startsWith(tail) || x.name?.toLowerCase().startsWith(tail)).map((x) => ({ t: x.value, d: x.name ?? '', n: x.count, ins: `${m[1]}${m[2]}:${quote(head + x.value)} ` }));
      if (o.length === 1 && o[0].t === tail) o = [];
    } else if (!part.includes(':')) {
      const neg = part.startsWith('-') ? '-' : '', p = part.replace(/^-/, '').toLowerCase();
      o = keys.filter((x) => x.key.startsWith(p)).map((x) => ({ t: neg + x.key + ':', d: x.text, n: '', ins: neg + x.key + ':' }));
    }
    if (my !== run || document.activeElement !== inp) return;
    opts = o; at = -1; ch = Math.min(start, 60);
  }
  const close = () => { run++; opts = []; };
  function take(o: Opt) {
    const v = inp.value.slice(0, start) + o.ins + inp.value.slice(end).replace(/^\s+/, o.ins.endsWith(' ') ? '' : ' '), p = start + o.ins.length;
    inp.value = v; inp.setSelectionRange(p, p); change(v);
    if (o.ins.endsWith(' ')) close(); else suggest();
  }
  function key(e: KeyboardEvent) {
    e.stopPropagation();
    const n = opts.length;
    if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && n) { e.preventDefault(); const d = e.key === 'ArrowDown' ? 1 : -1; at = at < 0 ? (d > 0 ? 0 : n - 1) : (at + d + n) % n; document.getElementById('op-' + at)?.scrollIntoView({ block: 'nearest' }); }
    else if (e.key === 'Tab' && n && !e.shiftKey && inp.value.slice(start, end)) { e.preventDefault(); take(opts[Math.max(0, at)]); }
    else if (e.key === 'Enter') { e.preventDefault(); if (at >= 0) take(opts[at]); else { close(); document.getElementById('main')?.focus(); } }
    else if (e.key === 'Escape') { e.preventDefault(); if (n) close(); else document.getElementById('main')?.focus(); }
    else if (e.key === ' ' && e.ctrlKey) { e.preventDefault(); suggest(); }
    else if (e.key.toLowerCase() === 'k' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); app.query = ''; app.layer = 'palette'; }
  }
  export function focus() { inp.focus(); inp.select(); }
</script>

<div class="fx"><Icon name="filter" /><div class="fx-w"><div class="fx-m" aria-hidden="true"><span style:margin-left="{-left}px">{#each parts as p}<span class={p.css}>{p.text}</span>{/each}</span></div>
  <input class="fx-in" id="fx" type="text" spellcheck="false" autocomplete="off" role="combobox" aria-expanded={opts.length > 0} aria-controls="pop" aria-autocomplete="list" aria-activedescendant={at >= 0 ? 'op-' + at : undefined} aria-label="Filterausdruck" placeholder="vlan:33 art:container standort:keller" {value} bind:this={inp}
    oninput={() => { change(inp.value); suggest(); }} onkeydown={key} onscroll={() => (left = inp.scrollLeft)} onfocus={() => { if (!inp.value) suggest(); }} onblur={close} /></div><kbd class="fx-hint">f</kbd></div>
<div class="pop" id="pop" role="listbox" aria-label="Vorschläge" hidden={!opts.length} style:--ch={ch}>
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  {#each opts as o, i}<div class="op" class:on={i === at} role="option" tabindex="-1" id="op-{i}" aria-selected={i === at} onpointerdown={(e) => e.preventDefault()} onclick={() => take(o)}><b>{o.t}</b><span>{o.d}</span><span>{o.n}</span></div>{/each}
</div>
