<script lang="ts">
  import { describe, SOURCE, when, exact } from '../lib/format';
  import type { Change } from '../lib/types';
  import { row } from '../lib/rows.svelte';
  let { changes, named = true, undo }: { changes: Change[]; named?: boolean; undo?: (id: number) => void } = $props();
  const first = (i: number) => changes[i].operation_id !== changes[i - 1]?.operation_id;
</script>
<table class="log">
  <colgroup><col style:width="26px" /><col class="c-t" /><col style:width="4ch" />{#if named}<col class="c-o" />{/if}<col /></colgroup>
  <thead class="sr"><tr><th>Art</th><th>Zeit</th><th>Quelle</th>{#if named}<th>Objekt</th>{/if}<th>Vorgang</th></tr></thead>
  <tbody>
    {#each changes as c, i (c.id)}
      {@const d = describe(c)}
      <tr data-row="log-{c.id}" data-href={c.entity_id ? 'geraet/' + c.entity_id : undefined} use:row>
        <td class="gut {d.css}">{d.sign}</td>
        <td class="nw mut" title={exact(c.at)}>{when(c.at)}</td>
        <td class="nw {SOURCE[c.source]?.[2]}" title={SOURCE[c.source]?.[0]}>{SOURCE[c.source]?.[1]}<span class="sr"> {SOURCE[c.source]?.[0]}</span></td>
        {#if named}<td class="cut">{#if c.entity_id}<a href="#/geraet/{c.entity_id}" tabindex="-1">{c.subject}</a>{:else}{c.subject}{/if}</td>{/if}
        <td class="lv"><span>{d.text}</span>{#if c.old}<s>{c.old}</s>{/if}{#if c.new}<ins>{c.new}</ins>{/if}{#if undo && c.undoable && c.operation_id && first(i)}<button class="lnk lnkb" onclick={() => undo(c.operation_id!)}>Vorgang rückgängig</button>{/if}</td>
      </tr>
    {/each}
  </tbody>
</table>
