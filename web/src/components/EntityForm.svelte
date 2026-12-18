<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { app, type EntitySpec, type FormField } from '../lib/app.svelte';
  import { ApiError, get, patch, post } from '../lib/api';
  import { ASSIGN, FIELD, MEDIUM, SCOPE } from '../lib/format';
  import type { Detail, Ref } from '../lib/types';
  import Field from './Field.svelte';
  import Icon from './Icon.svelte';
  import Layer from './Layer.svelte';

  let { spec }: { spec: EntitySpec } = $props();
  interface Adr { id?: number; ip: string; assignment: string; scope: string; network: string }
  interface If { id?: number; name: string; mac: string; medium: string; uplink: string; uplink_detail: string; addresses: Adr[] }
  const KEYS = ['name', 'kind', 'category', 'hostname', 'host', 'location', 'vendor', 'model', 'os', 'url', 'image', 'netmode', 'ports', 'description'];
  const meta = app.meta!;
  let v = $state<Record<string, string>>(Object.fromEntries(KEYS.map((k) => [k, ''])));
  let tags = $state(''), custom = $state<Record<string, any>>({}), ifs = $state<If[]>([]), observed = $state(0);
  let before = $state.raw<Record<string, string>>({}), beforeCustom: Record<string, string> = {}, beforeIfs = '', beforeTags = '';
  let refs = $state.raw<Ref[]>([]), ready = $state(false), busy = $state(false), form = $state<HTMLElement>(), error = $state<ApiError | null>(null);
  const close = () => (app.entityForm = null);
  const adr = (ip = ''): Adr => ({ ip, assignment: 'unknown', scope: 'lan', network: '' });
  const domains = new Set(meta.networks.map((n) => n.domain)).size > 1;

  untrack(async () => {
    const all = get<{ rows: Ref[]; total: number }>('/entities?sort=name&q=' + encodeURIComponent('-art:container,mobilgerät,iot,drucker,disk')).then((r) => r.rows, () => []);
    try {
      if (spec.id) {
        const d = await get<Detail>('/entities/' + spec.id), e = d.entity;
        for (const k of KEYS) v[k] = String((e as any)[k] ?? '');
        v.category = meta.categories.find((c) => c.id === e.category)?.name ?? '';
        v.host = e.host ? String(e.host) : '';
        tags = e.tags.map((t) => meta.tags.find((x) => x.id === t)?.name).filter(Boolean).join(', ');
        for (const f of meta.fields) custom[f.id] = e.custom[f.id] ?? '';
        observed = e.interfaces.filter((i) => i.origin !== 'manual').length;
        ifs = d.documented.map((i) => ({ id: i.id, name: i.name ?? '', mac: i.mac ?? '', medium: i.medium, uplink: i.uplink ? String(i.uplink) : '', uplink_detail: i.uplink_detail ?? '', addresses: i.addresses.map((a) => ({ id: a.id, ip: a.ip, assignment: a.assignment, scope: a.scope, network: a.network_auto ? '' : String(a.network ?? '') })) }));
        const l = await all;
        // Verweise, die nicht in der Auswahl stehen, bleiben wählbar.
        refs = [...l, ...[d.host, ...Object.values(d.uplinks)].filter((r): r is Ref => !!r && !l.some((x) => x.id === r.id))];
      } else {
        refs = await all;
        v.kind = spec.preset?.kind ?? 'unknown';
        v.host = spec.preset?.host ? String(spec.preset.host) : '';
        for (const f of meta.fields) custom[f.id] = '';
        ifs = [{ name: '', mac: '', medium: 'lan', uplink: '', uplink_detail: '', addresses: [adr(spec.preset?.ip)] }];
      }
      before = { ...v }; beforeCustom = { ...custom }; beforeIfs = JSON.stringify(ifs); beforeTags = tags;
      ready = true;
      await tick();
      form?.querySelector<HTMLElement>('.dl input')?.focus();
    } catch (e) { error = e as ApiError; }
  });

  const guest = $derived(v.kind === 'container' || v.kind === 'vm');
  const isDisk = $derived(v.kind === 'disk');
  const list = (k: string): FormField => ({ key: k, label: FIELD[k] });
  const others = $derived(refs.filter((r) => r.id !== spec.id));
  const fields = $derived<FormField[]>([
    { ...list('name'), required: true }, { ...list('kind'), type: 'select', options: meta.kinds.map((k) => [k.id, k.name]) },
    { ...list('category'), list: meta.categories.map((c) => c.name), hint: 'Neue Namen werden angelegt' },
    ...(!isDisk || v.hostname ? [list('hostname')] : []),
    { key: 'host', label: isDisk ? 'Eingebaut in' : FIELD.host, type: 'select', options: [['', 'eigenständig'], ...others.map((r): [string, string] => [String(r.id), r.name])] },
    list('location'), list('vendor'), list('model'),
    ...(!isDisk || v.os ? [list('os')] : []),
    ...(!isDisk || v.url ? [{ ...list('url'), placeholder: 'http://' }] : []),
    ...(guest || v.image || v.netmode || v.ports ? [list('image'), list('netmode'), list('ports')] : []),
  ]);
  const cfs = $derived<FormField[]>(meta.fields.map((f) => ({ key: String(f.id), label: f.name, type: f.type === 'select' || f.type === 'bool' ? 'select' : f.type === 'date' ? 'date' : 'text', options: f.type === 'bool' ? [['', ''], ['ja', 'ja'], ['nein', 'nein']] : [['', ''], ...f.options.map((o): [string, string] => [o, o])] })));
  const ifErr = $derived(error && ['mac', 'ip', 'interfaces'].includes(error.field ?? '') ? error.message : '');
  const known = $derived(new Set([...fields.map((f) => f.key), 'description', 'mac', 'ip', 'interfaces']));

  async function submit(e: Event) {
    e.preventDefault();
    if (busy || !ready) return;
    busy = true; error = null;
    const set: Record<string, string | null> = {};
    for (const k of KEYS) if (v[k].trim() !== (spec.id ? before[k].trim() : '')) set[k] = v[k].trim() || null;
    if (!spec.id && !set.kind) set.kind = v.kind;
    const body: Record<string, any> = { set };
    if (tags !== beforeTags || !spec.id) body.tags = tags.split(',').map((t) => t.trim()).filter(Boolean);
    const c = Object.fromEntries(Object.entries(custom).filter(([k, x]) => x !== beforeCustom[k]).map(([k, x]) => [k, x || null]));
    if (Object.keys(c).length) body.custom = c;
    if (JSON.stringify(ifs) !== beforeIfs || !spec.id) body.interfaces = ifs.map((i) => ({ ...i, uplink: i.uplink ? +i.uplink : null, addresses: i.addresses.filter((a) => a.ip.trim()).map((a) => ({ ...a, network: a.network ? +a.network : null })) })).filter((i) => i.id || i.addresses.length || i.mac || i.name || i.uplink || i.uplink_detail);
    try {
      if (spec.id) { await patch('/entities/' + spec.id, body); app.say(`${v.name} gespeichert`); } else { const r = await post<{ id: number }>('/entities', body); app.say(`${v.name} angelegt`); app.go('geraet/' + r.id); }
      close();
    } catch (x) { error = x as ApiError; await tick(); form?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus(); }
    busy = false;
  }
</script>

<Layer label={spec.id ? (isDisk ? 'Datenträger bearbeiten' : 'Eintrag bearbeiten') : (isDisk ? 'Neuer Datenträger' : 'Neuer Eintrag')} {close} css="dlg wide">
  <form class="pf" bind:this={form} onsubmit={submit}>
    <div class="q"><b class="cut">{spec.id ? `${before.name ?? ''} bearbeiten` : (isDisk ? 'Neuer Datenträger' : 'Neuer Eintrag')}</b><button type="button" class="tool" onclick={close} aria-label="Schließen"><Icon name="x" /></button></div>
    <div class="dl">
      {#if ready}
        <div class="g2">
          {#each fields as f (f.key)}<Field {f} bind:value={v[f.key]} error={error?.field === f.key ? error.message : ''} />{/each}
          <Field f={{ key: 'tags', label: 'Schlagwörter', hint: 'Mit Komma getrennt' }} bind:value={tags} />
          <Field f={{ key: 'description', label: 'Beschreibung', type: 'textarea', full: true }} bind:value={v.description} error={error?.field === 'description' ? error.message : ''} />
        </div>
        {#if cfs.length}<fieldset><legend>Eigene Felder</legend><div class="g2">{#each cfs as f (f.key)}<Field {f} bind:value={custom[f.key]} />{/each}</div></fieldset>{/if}
        <fieldset><legend>Schnittstellen und Adressen</legend>
          {#if observed}<p class="mut">{observed} beobachtete Schnittstellen kommen aus den Quellen und sind hier nicht änderbar.</p>{/if}
          {#each ifs as i, n}
            <div class="ife">
              <div class="ro1">
                <label><span>Art</span><select class="inp" bind:value={i.medium}>{#each Object.entries(MEDIUM) as [k, t]}<option value={k}>{t}</option>{/each}</select></label>
                <label><span>Name</span><input class="inp" bind:value={i.name} placeholder="eth0" spellcheck="false" /></label>
                <label><span>MAC</span><input class="inp" bind:value={i.mac} placeholder="00:00:5e:00:53:01" spellcheck="false" aria-invalid={error?.field === 'mac'} /></label>
                <button type="button" class="tool" onclick={() => ifs.splice(n, 1)} aria-label="Schnittstelle entfernen" title="Schnittstelle entfernen"><Icon name="trash" /></button>
              </div>
              {#each i.addresses as a, m}
                <div class="ad" class:net={domains}>
                  <input class="inp" bind:value={a.ip} placeholder="10.77.10.5" aria-label="IP-Adresse" spellcheck="false" />
                  <select class="inp" bind:value={a.assignment} aria-label="Zuweisung">{#each Object.entries(ASSIGN) as [k, t]}<option value={k}>{t}</option>{/each}</select>
                  <select class="inp" bind:value={a.scope} aria-label="Geltung">{#each Object.entries(SCOPE) as [k, t]}<option value={k}>{t}</option>{/each}</select>
                  {#if domains}<select class="inp" bind:value={a.network} aria-label="Netz"><option value="">Netz automatisch</option>{#each meta.networks as n}<option value={String(n.id)}>{n.name} ({n.domain})</option>{/each}</select>{/if}
                  <button type="button" class="tool" onclick={() => i.addresses.splice(m, 1)} aria-label="Adresse entfernen" title="Adresse entfernen"><Icon name="x" /></button>
                </div>
              {/each}
              <div class="ro2">
                <label><span>Verbunden mit</span><select class="inp" bind:value={i.uplink}><option value="">unbekannt</option>{#each others as r}<option value={String(r.id)}>{r.name}</option>{/each}</select></label>
                <label><span>Port oder WLAN</span><input class="inp" bind:value={i.uplink_detail} spellcheck="false" /></label>
              </div>
              <div><button type="button" class="btn" onclick={() => i.addresses.push(adr())}><Icon name="plus" />Adresse</button></div>
            </div>
          {/each}
          {#if ifErr}<p class="err" role="alert">{ifErr}</p>{/if}
          <button type="button" class="btn" onclick={() => ifs.push({ name: '', mac: '', medium: 'lan', uplink: '', uplink_detail: '', addresses: [adr()] })}><Icon name="plus" />Schnittstelle</button>
        </fieldset>
      {:else if !error}<p class="mut">Wird geladen …</p>{/if}
      {#if error && !known.has(error.field ?? '')}<p class="err" role="alert">{error.message}</p>{/if}
    </div>
    <div class="dlf"><button class="btn pri" aria-disabled={busy || !ready}>{spec.id ? 'Speichern' : 'Anlegen'}</button><button type="button" class="btn" onclick={close}>Abbrechen</button></div>
  </form>
</Layer>
