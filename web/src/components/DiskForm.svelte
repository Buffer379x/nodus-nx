<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { app, type EntitySpec } from '../lib/app.svelte';
  import { ApiError, get, patch, post } from '../lib/api';
  import type { Detail, FieldInfo, Ref } from '../lib/types';
  import DiffChoices from './DiffChoices.svelte';
  import Icon from './Icon.svelte';
  import Layer from './Layer.svelte';

  let { spec }: { spec: EntitySpec } = $props();
  const meta = app.meta!;
  const KEYS = [
    'name', 'host', 'bay', 'vendor', 'model', 'disk_media', 'disk_size',
    'disk_interface', 'disk_rpm', 'disk_cache', 'disk_serial', 'disk_firmware',
    'disk_fw_update', 'disk_made', 'disk_bought', 'description',
  ];
  let v = $state<Record<string, string>>(Object.fromEntries(KEYS.map((k) => [k, ''])));
  let tags = $state(''), before = $state.raw<Record<string, string>>({}), beforeTags = '';
  let fields = $state.raw<FieldInfo[]>([]);
  let refs = $state.raw<Ref[]>([]), ready = $state(false), busy = $state(false);
  let form = $state<HTMLElement>(), error = $state<ApiError | null>(null);
  const close = () => (app.entityForm = null);

  async function load() {
    const all = get<{ rows: Ref[]; total: number }>('/entities?sort=name&q=' + encodeURIComponent('-art:container,mobilgerät,iot,drucker,disk')).then((r) => r.rows, () => []);
    try {
      if (spec.id) {
        const d = await get<Detail>('/entities/' + spec.id);
        const e = d.entity;
        for (const k of KEYS) v[k] = String((e as any)[k] ?? '');
        v.host = e.host ? String(e.host) : '';
        tags = e.tags.map((t) => meta.tags.find((x) => x.id === t)?.name).filter(Boolean).join(', ');
        fields = d.fields;
        const l = await all;
        refs = [...l, ...(d.host && !l.some((x) => x.id === d.host!.id) ? [d.host] : [])];
      } else {
        refs = await all;
        v.host = spec.preset?.host ? String(spec.preset.host) : '';
        fields = [];
      }
      before = { ...v };
      beforeTags = tags;
      ready = true;
      await tick();
      form?.querySelector<HTMLElement>('.dl input')?.focus();
    } catch (e) {
      error = e as ApiError;
    }
  }

  untrack(() => { void load(); });

  const others = $derived(refs.filter((r) => r.id !== spec.id));

  async function submit(e: Event) {
    e.preventDefault();
    if (busy || !ready) return;
    busy = true;
    error = null;
    const set: Record<string, string | null> = {};
    for (const k of KEYS) {
      if (v[k].trim() !== (spec.id ? before[k].trim() : '')) set[k] = v[k].trim() || null;
    }
    if (!spec.id) set.kind = 'disk';
    const body: Record<string, any> = { set };
    if (tags !== beforeTags || !spec.id) body.tags = tags.split(',').map((t) => t.trim()).filter(Boolean);
    try {
      if (spec.id) {
        await patch('/entities/' + spec.id, body);
        app.say(`${v.name} gespeichert`);
      } else {
        const r = await post<{ id: number }>('/entities', body);
        app.say(`${v.name} angelegt`);
        app.openEntity(r.id);
      }
      close();
    } catch (x) {
      error = x as ApiError;
      await tick();
      form?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
    }
    busy = false;
  }

  const errOf = (k: string) => (error?.field === k ? error.message : '');
</script>

<Layer label={spec.id ? 'Datenträger bearbeiten' : 'Neuer Datenträger'} {close} css="dlg wide">
  <form class="pf disk-form" bind:this={form} onsubmit={submit}>
    <div class="q">
      <b class="cut">{spec.id ? `${before.name ?? ''} bearbeiten` : 'Neuer Datenträger'}</b>
      <button type="button" class="tool" onclick={close} aria-label="Schließen"><Icon name="x" /></button>
    </div>
    <div class="dl">
      {#if ready}
        {#if spec.id && fields.length}
          <DiffChoices entityId={spec.id} {fields} onResolved={() => void load()} />
        {/if}

        <fieldset class="df-g3">
          <legend>Einbau &amp; Zuordnung</legend>
          <label class="df-f">
            <span>Bezeichnung *</span>
            <input class="inp" bind:value={v.name} required aria-invalid={!!errOf('name')} placeholder="Disk 1" />
            {#if errOf('name')}<small class="err">{errOf('name')}</small>{/if}
          </label>
          <label class="df-f">
            <span>Eingebaut in (Host)</span>
            <select class="inp" bind:value={v.host}>
              <option value="">eigenständig</option>
              {#each others as r (r.id)}<option value={String(r.id)}>{r.name}</option>{/each}
            </select>
          </label>
          <label class="df-f">
            <span>Bay</span>
            <input class="inp" bind:value={v.bay} placeholder="Bay 1" />
          </label>
          <label class="df-f df-span3">
            <span>Tags</span>
            <input class="inp" bind:value={tags} placeholder="Mit Komma getrennt, z. B. array, backup" />
          </label>
        </fieldset>

        <fieldset class="df-g3">
          <legend>Hardware</legend>
          <label class="df-f">
            <span>Hersteller</span>
            <input class="inp" bind:value={v.vendor} placeholder="Beispielwerk" />
          </label>
          <label class="df-f df-span2">
            <span>Modell (HDD / SSD)</span>
            <input class="inp" bind:value={v.model} placeholder="StorePro 18" />
          </label>
          <label class="df-f">
            <span>Typ</span>
            <input class="inp" bind:value={v.disk_media} placeholder="HDD, SSD, NVMe" />
          </label>
          <label class="df-f">
            <span>Größe</span>
            <input class="inp" bind:value={v.disk_size} placeholder="18 TB" />
          </label>
          <label class="df-f">
            <span>Anschluss</span>
            <input class="inp" bind:value={v.disk_interface} placeholder="SATA, SAS, NVMe" />
          </label>
          <label class="df-f">
            <span>RPM</span>
            <input class="inp" bind:value={v.disk_rpm} placeholder="7200 RPM" />
          </label>
          <label class="df-f">
            <span>Puffer</span>
            <input class="inp" bind:value={v.disk_cache} placeholder="512 MB" />
          </label>
          <label class="df-f">
            <span>Seriennummer</span>
            <input class="inp mono" bind:value={v.disk_serial} placeholder="SN-DEMO-0001" spellcheck="false" />
          </label>
          <label class="df-f">
            <span>Firmware</span>
            <input class="inp mono" bind:value={v.disk_firmware} placeholder="FW01" spellcheck="false" />
          </label>
          <label class="df-f">
            <span>Firmware-Update</span>
            <select class="inp" bind:value={v.disk_fw_update}>
              <option value="">–</option>
              <option value="nein">nein</option>
              <option value="ja">ja</option>
            </select>
          </label>
        </fieldset>

        <fieldset class="df-g2">
          <legend>Daten &amp; Kommentar</legend>
          <label class="df-f">
            <span>Herstellungsdatum</span>
            <input class="inp" type="text" bind:value={v.disk_made} placeholder="dd.mm.yyyy (z. B. 15.05.2023 oder 2023)" spellcheck="false" aria-invalid={!!errOf('disk_made')} />
            {#if errOf('disk_made')}<small class="err">{errOf('disk_made')}</small>{/if}
          </label>
          <label class="df-f">
            <span>Kaufdatum</span>
            <input class="inp" type="text" bind:value={v.disk_bought} placeholder="dd.mm.yyyy (z. B. 15.06.2024 oder ca. 2021)" spellcheck="false" aria-invalid={!!errOf('disk_bought')} />
            {#if errOf('disk_bought')}<small class="err">{errOf('disk_bought')}</small>{/if}
          </label>
          <label class="df-f df-span2">
            <span>Kommentar</span>
            <textarea class="inp" rows="2" bind:value={v.description} placeholder="Alter wird automatisch aus dem Kaufdatum berechnet."></textarea>
          </label>
        </fieldset>

        {#if error && !['name', 'disk_made', 'disk_bought'].includes(error.field ?? '')}
          <p class="err">{error.message}</p>
        {/if}
      {:else}
        <p class="load">{error?.message ?? 'Wird geladen …'}</p>
      {/if}
    </div>
    <div class="df">
      <button type="button" class="btn" onclick={close}>Abbrechen</button>
      <button type="submit" class="btn pri" disabled={busy || !ready}>{spec.id ? 'Speichern' : 'Anlegen'}</button>
    </div>
  </form>
</Layer>
