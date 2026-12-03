<script lang="ts">
  import type { Snippet } from 'svelte';
  let { label, close, css = '', children }: { label: string; close: () => void; css?: string; children: Snippet } = $props();
  const before = document.activeElement as HTMLElement | null;
  let el: HTMLElement;
  $effect(() => {
    (el.querySelector<HTMLElement>('[data-focus]') ?? el.querySelector<HTMLElement>('input,select,textarea') ?? el.querySelector<HTMLElement>('button'))?.focus();
    return () => setTimeout(() => (before?.isConnected ? before : document.getElementById('main'))?.focus({ preventScroll: true }));
  });
  function key(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === 'Escape') { e.preventDefault(); close(); }
    if (e.key === 'Tab') {
      const f = [...el.querySelectorAll<HTMLElement>('a[href],button:not([disabled]),input:not([disabled]),select:not([disabled]),textarea,[tabindex="0"]')].filter((x) => x.getClientRects().length);
      if (!f.length) return;
      const a = document.activeElement;
      if (e.shiftKey ? a === f[0] : a === f[f.length - 1]) { e.preventDefault(); f[e.shiftKey ? f.length - 1 : 0].focus(); }
    }
  }
  let down = false;
  // Fällt der Fokus aus dem Dialog, etwa weil ein Knopf verschwand, gilt die Taste trotzdem.
  function outside(e: KeyboardEvent) { if (!el.contains(e.target as Node)) { if (e.key === 'Tab' || e.key === 'Escape') key(e); } }
</script>

<svelte:window onkeydown={outside} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="veil" onpointerdown={(e) => (down = e.target === e.currentTarget)} onclick={(e) => { if (down && e.target === e.currentTarget) close(); }}>
  <div class="pal {css}" role="dialog" aria-modal="true" aria-label={label} tabindex="-1" bind:this={el} onkeydown={key}>{@render children()}</div>
</div>
