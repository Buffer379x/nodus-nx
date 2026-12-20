<script lang="ts">
  import { app } from '../lib/app.svelte';
  import { patch } from '../lib/api';
  import { FIELD, SOURCE } from '../lib/format';
  import type { FieldInfo } from '../lib/types';

  let { entityId, fields, onResolved }: { entityId: number; fields: FieldInfo[]; onResolved?: () => void } = $props();
  let busy = $state<string | null>(null);

  export interface FieldDiff { field: string; manual: string; source: string; sourceValue: string }

  const diffs = $derived.by((): FieldDiff[] => {
    const out: FieldDiff[] = [];
    for (const f of fields) {
      if (f.field === 'category' || f.field === 'kind' || f.from !== 'manual' || !f.value) continue;
      const other = Object.entries(f.values).find(([s, val]) => s !== 'manual' && val && val !== f.value);
      if (!other) continue;
      const [source, sourceValue] = other;
      if (f.acked && f.acked === sourceValue) continue;
      out.push({ field: f.field, manual: f.value, source, sourceValue });
    }
    return out;
  });

  async function keep(d: FieldDiff) {
    if (busy) return;
    busy = d.field;
    try {
      await patch('/entities/' + entityId, { ack: { [d.field]: d.sourceValue } });
      app.say(`${FIELD[d.field] ?? d.field}: manuellen Wert behalten`);
      onResolved?.();
    } catch (e: any) {
      app.say(e?.message ?? 'Speichern fehlgeschlagen', 'warn');
    }
    busy = null;
  }

  async function accept(d: FieldDiff) {
    if (busy) return;
    busy = d.field;
    try {
      await patch('/entities/' + entityId, { set: { [d.field]: null } });
      app.say(`${FIELD[d.field] ?? d.field}: Wert aus ${SOURCE[d.source]?.[0] ?? d.source} übernommen`);
      onResolved?.();
    } catch (e: any) {
      app.say(e?.message ?? 'Übernehmen fehlgeschlagen', 'warn');
    }
    busy = null;
  }
</script>

{#if diffs.length}
  <div class="diff-wrap">
    <div class="note warn-b">
      <b class="warn">Abweichende Werte aus Quellen</b><br />
      Nichts wird automatisch überschrieben — wähle je Feld, welcher Eintrag stehen bleiben soll.
    </div>
    {#each diffs as d (d.field)}
      <div class="diff-card" data-diff={d.field}>
        <div class="diff-h"><b>{FIELD[d.field] ?? d.field}</b></div>
        <div class="diff-row">
          <span class="sm">manuell</span>
          <span class="diff-val">{d.manual}</span>
          <button type="button" class="btn sm" disabled={busy === d.field} onclick={() => keep(d)}>Behalten</button>
        </div>
        <div class="diff-row src">
          <span class={SOURCE[d.source]?.[2] ?? 'tx2'}>{SOURCE[d.source]?.[0] ?? d.source}</span>
          <span class="diff-val">{d.sourceValue}</span>
          <button type="button" class="btn sm diff-acc" disabled={busy === d.field} onclick={() => accept(d)}>Übernehmen</button>
        </div>
      </div>
    {/each}
  </div>
{/if}
