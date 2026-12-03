<script lang="ts">
  import { app } from '../lib/app.svelte';
  import { SOURCE, SRC } from '../lib/format';
  let { sources }: { sources: string[] } = $props();
  const names = $derived(SRC.filter((s) => sources.includes(s)).map((s) => SOURCE[s][0]).join(', '));
</script>
{#if app.theme.sources === 'strand'}
  <span class="str" title={names}>{#each SRC as s}<i class:on={s !== 'manual' && sources.includes(s)} class:man={s === 'manual' && sources.includes(s)}></i>{/each}<span class="sr">{names}</span></span>
{:else}
  <span class="mask" title={names}><span aria-hidden="true">{#each SRC as s}{#if sources.includes(s)}<span class={SOURCE[s][2]}>{SOURCE[s][1]}</span>{:else}<i>-</i>{/if}{/each}</span><span class="sr">{names}</span></span>
{/if}
