<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { app, type FormSpec } from '../lib/app.svelte';
  import { ApiError } from '../lib/api';
  import Field from './Field.svelte';
  import Icon from './Icon.svelte';
  import Layer from './Layer.svelte';
  let { spec }: { spec: FormSpec } = $props();
  let v = $state<Record<string, any>>(untrack(() => Object.fromEntries(spec.fields.filter((f) => f.type !== 'note').map((f) => [f.key, f.value ?? (f.type === 'check' ? false : '')]))));
  let error = $state<ApiError | null>(null), busy = $state(false), form = $state<HTMLElement>();
  const close = () => { if (app.form === spec) app.form = null; };
  async function submit(e: Event) {
    e.preventDefault();
    if (busy) return;
    busy = true;
    error = null;
    try { await spec.submit($state.snapshot(v)); close(); } catch (x) { error = x as ApiError; await tick(); form?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus(); }
    busy = false;
  }
  const own = $derived(!!error && spec.fields.some((f) => f.key === error!.field));
</script>

<Layer label={spec.title} {close} css="dlg">
  <form bind:this={form} onsubmit={submit}>
    <div class="q"><b class="cut">{spec.title}</b><button type="button" class="tool" onclick={close} aria-label="Schließen"><Icon name="x" /></button></div>
    <div class="dl">
      {#if spec.text}<p class="tx2">{spec.text}</p>{/if}
      {#each spec.fields as f (f.key)}<Field {f} bind:value={v[f.key]} error={error?.field === f.key ? error.message : ''} />{/each}
      {#if error && !own}<p class="err" role="alert">{error.message}</p>{/if}
    </div>
    <div class="dlf"><button class="btn {spec.danger ? 'dng' : 'pri'}" aria-disabled={busy}>{spec.ok}</button><button type="button" class="btn" onclick={close}>Abbrechen</button></div>
  </form>
</Layer>
