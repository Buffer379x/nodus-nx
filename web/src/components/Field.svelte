<script lang="ts">
  import type { FormField } from '../lib/app.svelte';
  import { PALETTE } from '../lib/format';
  let { f, value = $bindable(), error = '' }: { f: FormField; value: any; error?: string } = $props();
  const id = 'f-' + Math.random().toString(36).slice(2);
</script>

{#if f.type === 'note'}<p class="mut full">{f.label}</p>
{:else if f.type === 'check'}<label class="ck" class:full={f.full}><input type="checkbox" bind:checked={value} disabled={f.disabled} />{f.label}</label>
{:else if f.type === 'color'}
  <div class="color-field" class:full={f.full}>
    <span class="color-lbl">{f.label}</span>
    <div class="color-dots" role="group" aria-label={f.label}>
      {#each PALETTE as lbl, i}
        <button type="button" class="cdot" data-c={String(i)} aria-pressed={value === String(i)} title={lbl} aria-label={lbl} onclick={() => (value = String(i))}></button>
      {/each}
      <button type="button" class="cdot-none" aria-pressed={value === ''} title="Ohne Farbe" aria-label="Ohne Farbe" onclick={() => (value = '')}>ohne</button>
    </div>
    {#if error}<span class="err" role="alert">{error}</span>{:else if f.hint}<span class="mut">{f.hint}</span>{/if}
  </div>
{:else}
  <label class:full={f.full} for={id}><span>{f.label}{#if f.required}<span class="mut">{" (nötig)"}</span>{/if}</span>
    {#if f.type === 'select'}<select {id} class="inp" bind:value disabled={f.disabled} aria-invalid={!!error}>{#each f.options ?? [] as [v, t]}<option value={v}>{t}</option>{/each}</select>
    {:else if f.type === 'textarea'}<textarea {id} class="inp" bind:value rows="4" aria-invalid={!!error}></textarea>
    {:else}<input {id} class="inp" type={f.type ?? 'text'} bind:value placeholder={f.placeholder} disabled={f.disabled} list={f.list ? id + 'l' : undefined} spellcheck="false" autocomplete={f.type === 'password' ? 'new-password' : 'off'} aria-invalid={!!error} />{#if f.list}<datalist id={id + 'l'}>{#each f.list as o}<option value={o}></option>{/each}</datalist>{/if}{/if}
    {#if error}<span class="err" role="alert">{error}</span>{:else if f.hint}<span class="mut">{f.hint}</span>{/if}
  </label>
{/if}
