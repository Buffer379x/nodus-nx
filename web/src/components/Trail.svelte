<script lang="ts">
  import { app, resource } from '../lib/app.svelte';
  import { qs } from '../lib/api';
  import { describe, exact, SOURCE } from '../lib/format';
  import type { Change, TrailOf } from '../lib/types';
  import Icon from './Icon.svelte';
  let { of }: { of: TrailOf } = $props();
  const r = resource<Change[]>(() => '/changes' + qs({ entity: of.entity, with_children: of.entity ? !!of.children : undefined, text: of.text, limit: 60 }));
  const day = new Intl.DateTimeFormat('de-DE', { weekday: 'short', day: '2-digit', month: '2-digit', year: 'numeric' }), time = new Intl.DateTimeFormat('de-DE', { hour: '2-digit', minute: '2-digit' });
  const days = $derived.by(() => { const out: { label: string; list: Change[] }[] = []; for (const c of r.data ?? []) { const l = day.format(c.at); if (out.at(-1)?.label !== l) out.push({ label: l, list: [] }); out.at(-1)!.list.push(c); } return out; });
  const named = $derived(!of.entity || !!of.children);
</script>

<div class="hd"><b class="cut">Verlauf{#if of.title}<span class="mut"> {of.title}</span>{/if}</b><button class="tool" onclick={() => app.toggleHist()} aria-label="Verlauf ausblenden" title="Verlauf ausblenden (h)"><Icon name="x" /></button></div>
{#each days as d (d.label)}
  <div class="bd"><h3>{d.label}</h3><ul class="trl">{#each d.list as c (c.id)}{@const x = describe(c)}
    <li><span class={x.css} aria-hidden="true">{x.sign}</span><span class="mut" title={exact(c.at)}>{time.format(c.at)}</span><span>{#if named}{#if c.entity_id && c.entity_id !== of.entity}<a class="lnk" href="#/geraet/{c.entity_id}">{c.subject}</a>{:else}{c.subject}{/if}{' '}{/if}<span class="tx2">{x.text}</span>{#if c.old} <s>{c.old}</s>{/if}{#if c.new} <ins>{c.new}</ins>{/if}{#if c.source !== 'manual'} <span class={SOURCE[c.source]?.[2]}>{SOURCE[c.source]?.[0]}</span>{/if}</span></li>
  {/each}</ul></div>
{:else}<p class="bd mut">{r.error?.message ?? (r.data ? 'Noch keine Änderungen.' : 'Wird geladen …')}</p>{/each}
{#if r.data}<div class="bd"><a class="lnk" href="#/verlauf">Ganzer Verlauf</a></div>{/if}
