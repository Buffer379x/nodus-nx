<script lang="ts">
  import { untrack } from 'svelte';
  import { app } from '../lib/app.svelte';
  import { get, post, qs } from '../lib/api';
  import type { Change } from '../lib/types';
  import Log from '../components/Log.svelte';
  import Page from '../components/Page.svelte';
  const PAGE = 100;
  let text = $state(''), kind = $state(''), list = $state.raw<Change[] | null>(null), more = $state(false), error = $state('');
  async function load(before?: number, signal?: AbortSignal, limit = PAGE) {
    try {
      const r = await get<Change[]>('/changes' + qs({ text: text.trim(), kind, before, limit }), signal);
      list = before ? [...(list ?? []), ...r] : r;
      more = r.length === limit; error = '';
    } catch (e) { if ((e as Error).name !== 'AbortError') error = (e as Error).message; }
  }
  let filter = '';
  // Nach einer Änderung am Bestand bleibt die geladene Länge, ein anderer Filter beginnt vorn.
  $effect(() => { void app.revision; const f = text + '|' + kind, n = untrack(() => (f === filter ? Math.min(500, list?.length ?? 0) : 0)); filter = f; const c = new AbortController(), w = setTimeout(() => load(undefined, c.signal, Math.max(PAGE, n)), n ? 120 : 0); return () => { clearTimeout(w); c.abort(); }; });
  const undo = (id: number) => app.run(() => post(`/operations/${id}/undo`), 'Vorgang rückgängig gemacht');
</script>

<Page title="Verlauf" icon="history" crumbs={[['Ansichten']]} trail={null}>
  <div class="evt"><input class="inp" placeholder="Objekt oder Wert" aria-label="Verlauf durchsuchen" bind:value={text} /><select class="inp" aria-label="Art" bind:value={kind}><option value="">alle Vorgänge</option><option value="created">angelegt</option><option value="changed">geändert</option><option value="archived">archiviert</option><option value="restored">aus dem Archiv</option><option value="deleted">gelöscht</option><option value="network">Netze</option><option value="undo">rückgängig</option></select></div>
  <div class="scroll">
    {#if error}<p class="ferr">{error}</p>{/if}
    {#if list?.length}<Log changes={list} {undo} />{#if more}<p class="empty"><button class="btn" onclick={() => load(list!.at(-1)!.id)}>Ältere laden</button></p>{/if}
    {:else if list}<p class="empty">{text || kind ? 'Kein Vorgang passt.' : 'Noch keine Änderungen.'}</p>{:else}<p class="load">Wird geladen …</p>{/if}
  </div>
</Page>
