<script lang="ts">
  import { app } from '../lib/app.svelte';
  import { ApiError, del, get, patch } from '../lib/api';
  import { rangeForm } from '../lib/forms';
  import { ASSIGN, CELL, extra, EXTRA, FIELD, KIND_ICON, MEDIUM, SCOPE, SOURCE, SRC, when } from '../lib/format';
  import { ageLevel, ageText, ageThresholds, fmtDate, yearsOf } from '../lib/disks';
  import type { Detail } from '../lib/types';
  import DiffChoices from './DiffChoices.svelte';
  import Icon from './Icon.svelte';
  import Ip from './Ip.svelte';
  import Status from './Status.svelte';

  const m = $derived(app.meta);
  const t = $derived(app.detail);

  // ---- Objekt laden -------------------------------------------------------
  // Eigene Ladelogik statt resource(): Beim Wechsel des Objekts darf nie das alte
  // Objekt unter neuer Kennung stehen, und beim Schließen bleibt der Inhalt für die Ausblend-Animation.
  let loaded = $state.raw<Detail | null>(null);
  let failed = $state.raw<{ id: number; error: ApiError } | null>(null);
  const wanted = $derived(app.detailOpen && t?.kind === 'entity' ? t.id : null);
  $effect(() => {
    const id = wanted;
    void app.revision;
    if (id === null) return;
    const c = new AbortController();
    get<Detail>('/entities/' + id, c.signal).then(
      (x) => { loaded = x; failed = null; },
      (e) => {
        if (e?.name === 'AbortError') return;
        failed = { id, error: e instanceof ApiError ? e : new ApiError(0, 'unknown', 'Der Eintrag konnte nicht geladen werden.') };
        if (loaded?.entity.id === id) loaded = null;
      },
    );
    return () => c.abort();
  });

  const entityId = $derived(t?.kind === 'entity' ? t.id : null);
  const d = $derived(loaded && loaded.entity.id === entityId ? loaded : null);
  const e = $derived(d?.entity);
  const miss = $derived(failed && failed.id === entityId ? failed.error : null);
  const fieldOf = $derived(new Map(d?.fields.map((f) => [f.field, f]) ?? []));
  const from = (k: string) => fieldOf.get(k)?.from ?? null;
  const net = (n: number | null) => m?.networks.find((x) => x.id === n);
  const kindName = $derived(m?.kinds.find((k) => k.id === e?.kind)?.name ?? '');
  const tags = $derived((e?.tags ?? []).map((id) => m?.tags.find((x) => x.id === id)).filter((x) => !!x));
  const diskAge = $derived(e?.kind === 'disk' ? yearsOf(e) : null);
  const diskAgeClass = $derived(diskAge === null ? '' : ageLevel(diskAge, ageThresholds(app.settings)));
  const LEVEL: Record<string, string> = { new: 'eigener Eintrag', kept: 'eigener Eintrag', manual: '', certain: 'sicher', high: 'sehr wahrscheinlich', medium: 'wahrscheinlich' };

  // ---- Adresse ohne Objekt -----------------------------------------------
  const ipt = $derived(t?.kind === 'ip' ? t : null);
  const ipState = $derived.by((): [label: string, text: string] => {
    if (!ipt) return ['', ''];
    const c = ipt.cell ?? (ipt.rangeType === 'dhcp' ? 'dhcp' : ipt.rangeType === 'reserved' ? 'reserved' : 'unknown');
    if (c === 'gateway') return ['Gateway', 'Diese Adresse ist als Gateway des Netzes eingetragen.'];
    if (c === 'dhcp') return ['DHCP-Bereich', 'Die Adresse liegt im DHCP-Bereich. Ein Router vergibt sie dynamisch; sie ist derzeit keinem Objekt zugeordnet.'];
    if (c === 'reserved') return ['Adressbereich', 'Die Adresse liegt in einem eingetragenen Adressbereich. Sie ist derzeit keinem Objekt zugeordnet.'];
    if (c === 'net') return ['Netz- oder Broadcast-Adresse', 'Diese Adresse steht für das Netz selbst oder für den Broadcast und wird nicht an Geräte vergeben.'];
    return ['nicht beobachtet', 'Keine angebundene Quelle hat diese Adresse gemeldet. Das heißt nicht, dass sie unbenutzt ist: Geräte, die nicht abgefragt werden, bleiben unsichtbar.'];
  });
  const ipNet = $derived(ipt ? net(ipt.networkId ?? null) : undefined);
  const RANGE = { dhcp: 'DHCP-Bereich', reserved: 'Statisch / reserviert' } as const;

  // ---- Aktionen ------------------------------------------------------------
  const archive = (on: boolean) => app.run(() => patch('/entities/' + e!.id, { archived: on }), on ? `${e!.name} archiviert` : `${e!.name} aus dem Archiv geholt`);
  const remove = () =>
    app.confirm('Endgültig löschen', `„${e!.name}“ wird mit allen Angaben gelöscht. Der Verlauf bleibt. Archivieren ist der umkehrbare Weg.`, 'Endgültig löschen', async () => {
      const n = e!.name, id = e!.id;
      await del('/entities/' + id);
      app.say(`${n} gelöscht`);
      app.closeDetail();
    });
  const reserve = () => { if (ipt?.networkId) rangeForm(ipt.networkId, undefined, { from: ipt.ip, type: 'reserved' }); };
  const macClass = (c: string | null) => (c === 'private' ? ' (privat)' : c === 'virtual' ? ' (virtuell)' : '');
  const label = (k: string) => (k === 'host' && e?.kind === 'disk' ? 'Eingebaut in' : FIELD[k] ?? k);

  function key(ev: KeyboardEvent) {
    if (ev.key !== 'Escape' || !app.detailOpen || app.form || app.entityForm || app.layer) return;
    if ((ev.target as HTMLElement | null)?.matches?.('input,textarea,select')) return;
    app.closeDetail();
  }
</script>

<svelte:window onkeydown={key} />

{#snippet src(k: string)}
  {@const s = from(k)}{#if s}<span class="mut"> · </span><span class={SOURCE[s][2]} title={s === 'manual' ? 'Von Hand festgelegt' : 'Wert aus ' + SOURCE[s][0]}>{s === 'manual' ? 'manuell' : SOURCE[s][0]}</span>{/if}
{/snippet}

<!-- Hinweis: Auf schmalen Fenstern liegt der Schleier hinter dem Fenster, ein Klick darauf schließt es. -->
<div class="edrawer-slot" class:open={app.detailOpen} class:left={app.mapPos === 'right'} inert={!app.detailOpen}>
  <div class="edrawer-scrim" role="presentation" onclick={() => app.closeDetail()}></div>
  <aside class="edrawer" aria-label="Details">
    {#if t?.kind === 'entity'}
      <div class="edrawer-h">
        {#if e}<Icon name={KIND_ICON[e.kind] ?? 'puzzle'} />{/if}
        <b class="cut">{e?.name ?? 'Details'}</b>
        {#if d && e}<Status status={d.row.status} name={d.row.status_name} archived={!!e.archived_at} />{/if}
        <button class="tool" onclick={() => app.closeDetail()} aria-label="Details schließen"><Icon name="x" /></button>
      </div>
      <div class="edrawer-b">
        {#if miss?.status === 404}
          <p class="mut">Diesen Eintrag gibt es nicht mehr.</p>
        {:else if d && e && m}
          {#if d.conflicts.length}
            {#each d.conflicts as c}<div class="note {c.error ? 'dan-b' : 'warn-b'}">{#if c.error}<b class="dan">! {c.ip} doppelt belegt</b>{:else}<b class="warn">? {c.ip} prüfen</b>{/if}<br />{c.reason} <a class="lnk" href="#/netz/{c.network}?ip={c.ip}">Im Netz zeigen</a></div>{/each}
          {/if}
          <DiffChoices entityId={e.id} fields={d.fields} />
          <dl class="facts">
            <dt>Art</dt><dd>{kindName}</dd>
            {#if d.host}<dt>{label('host')}</dt><dd><button class="lnk" onclick={() => app.openEntity(d.host!.id)}>{d.host.name}</button></dd>{/if}
            {#if e.hostname}<dt>Hostname</dt><dd><span class="mono">{e.hostname}</span>{@render src('hostname')}</dd>{/if}
            {#if e.location}<dt>Standort</dt><dd>{e.location}{@render src('location')}</dd>{/if}
            {#if e.bay}<dt>Bay</dt><dd>{e.bay}{@render src('bay')}</dd>{/if}
            {#if e.vendor}<dt>Hersteller</dt><dd>{e.vendor}{@render src('vendor')}</dd>{/if}
            {#if e.model}<dt>Modell</dt><dd>{e.model}{@render src('model')}</dd>{/if}
            {#if e.disk_media}<dt>Typ</dt><dd>{e.disk_media}{@render src('disk_media')}</dd>{/if}
            {#if e.disk_size}<dt>Größe</dt><dd>{e.disk_size}{@render src('disk_size')}</dd>{/if}
            {#if e.disk_rpm}<dt>RPM</dt><dd>{e.disk_rpm}{@render src('disk_rpm')}</dd>{/if}
            {#if e.disk_cache}<dt>Puffer</dt><dd>{e.disk_cache}{@render src('disk_cache')}</dd>{/if}
            {#if e.disk_interface}<dt>Anschluss</dt><dd>{e.disk_interface}{@render src('disk_interface')}</dd>{/if}
            {#if e.disk_serial}<dt>Seriennummer</dt><dd><span class="mono">{e.disk_serial}</span>{@render src('disk_serial')}</dd>{/if}
            {#if e.disk_firmware}<dt>Firmware</dt><dd><span class="mono">{e.disk_firmware}</span>{@render src('disk_firmware')}</dd>{/if}
            {#if e.disk_fw_update}<dt>Update</dt><dd>{#if e.disk_fw_update === 'ja'}<span class="warn">ja</span>{:else if e.disk_fw_update === 'nein'}<span class="ok">nein</span>{:else}{e.disk_fw_update}{/if}{@render src('disk_fw_update')}</dd>{/if}
            {#if e.disk_made}<dt>Herstellung</dt><dd>{fmtDate(e.disk_made)}{@render src('disk_made')}</dd>{/if}
            {#if e.disk_bought}<dt>Kaufdatum</dt><dd>{fmtDate(e.disk_bought)}{#if diskAge !== null}{' '}<span class={diskAgeClass}>({ageText(diskAge)})</span>{/if}{@render src('disk_bought')}</dd>{/if}
            {#if e.os}<dt>System</dt><dd>{e.os}{@render src('os')}</dd>{/if}
            {#if e.image}<dt>Image</dt><dd><span class="mono">{e.image}</span></dd>{/if}
            {#if e.ports}<dt>Ports</dt><dd>{e.ports}</dd>{/if}
            {#if e.url}<dt>URL</dt><dd><a class="lnk" href={e.url} target="_blank" rel="noopener noreferrer">{e.url.replace(/^https?:\/\//, '')}</a></dd>{/if}
            <dt>Quellen</dt><dd>{#each SRC.filter((s) => e.sources.includes(s)) as s, i}{i ? ', ' : ''}<span class={SOURCE[s][2]}>{SOURCE[s][0]}</span>{/each}</dd>
            <dt>Gesehen</dt><dd>{when(e.last_seen)}</dd>
          </dl>
          {#if e.description}<p class="tx2 desc">{e.description}</p>{/if}
          {#if tags.length}
            <div class="edrawer-tags">{#each tags as x (x.id)}<span class="tag-chip" data-c={String(x.color ?? 0)}><i></i>{x.name}</span>{/each}</div>
          {/if}

          <h3 class="edrawer-t">Schnittstellen und Adressen</h3>
          {#each e.interfaces as i (i.id)}
            <div class="edrawer-if">
              <div class="tx2">{i.name ?? MEDIUM[i.medium]} {#if i.mac}<span class="mut mono">{i.mac}</span><span class="mut">{macClass(i.mac_class)}</span>{:else}<span class="mut">ohne MAC{macClass(i.mac_class)}</span>{/if}</div>
              {#each i.addresses as a (a.id)}
                {@const w = net(a.network)}
                <div class="edrawer-ip">
                  <span class="edrawer-ipl">
                    <Ip ip={a.ip} />
                    {#if w}<a class="net-pill" href="#/netz/{w.id}?ip={a.ip}">{w.vlan ? `${w.vlan} · ` : ''}{w.name}</a>{:else}<span class="mut">in keinem Netz</span>{/if}
                  </span>
                  <span class="mut">
                    {ASSIGN[a.assignment]}{a.scope !== 'lan' ? ` · ${SCOPE[a.scope]}` : ''} · {CELL[a.state] ?? a.state}{a.last_seen ? ` · gesehen ${when(a.last_seen)}` : ''}{#if a.deviates}<b class="warn" title="Die Quellen melden hier eine andere Adresse"> · ~ Abweichung</b>{/if}{#if d.conflicts.some((c) => c.ip === a.ip && c.error)}<b class="dan"> · ! Konflikt</b>{:else if d.conflicts.some((c) => c.ip === a.ip)}<b class="warn"> · ? prüfen</b>{/if}
                  </span>
                </div>
              {:else}
                <div class="mut">Keine Adresse eingetragen.</div>
              {/each}
            </div>
          {:else}
            <p class="mut">Keine Schnittstellen eingetragen.</p>
          {/each}

          {#if d.links.length}
            <h3 class="edrawer-t">Quelldatensätze</h3>
            {#each d.links as l (l.id)}
              <div class="edrawer-if">
                <div><span class={SOURCE[l.source][2]}>{l.integration}</span> {l.name}{#if !l.present}<span class="mut"> · nicht mehr gemeldet</span>{/if}</div>
                <div class="mut">{#if LEVEL[l.level ?? '']}{LEVEL[l.level ?? '']}{l.reason ? ': ' + l.reason : ''} · {/if}gesehen {when(l.last_seen)}{#each Object.entries(l.extra).filter(([k]) => EXTRA[k]) as [k, v]} · {EXTRA[k]} {extra(k, v)}{/each}</div>
              </div>
            {/each}
          {/if}
        {:else if miss}
          <p class="dan">{miss.message}</p>
        {:else}
          <p class="mut">Wird geladen …</p>
        {/if}
      </div>
      {#if d && e}
        <div class="edrawer-f">
          <button class="btn pri" onclick={() => (app.entityForm = { id: e.id, kind: e.kind })}><Icon name="pencil" />Bearbeiten</button>
          {#if e.archived_at}
            <button class="btn" onclick={() => archive(false)}><Icon name="arrow-back-up" />Wiederherstellen</button>
          {:else}
            <button class="btn" onclick={() => archive(true)}><Icon name="archive" />Archivieren</button>
          {/if}
          <button class="btn dng" onclick={remove}><Icon name="trash" />Löschen</button>
        </div>
      {/if}
    {:else if ipt}
      <div class="edrawer-h">
        <Ip ip={ipt.ip} />
        <b class="cut">{ipState[0]}</b>
        <button class="tool" onclick={() => app.closeDetail()} aria-label="Details schließen"><Icon name="x" /></button>
      </div>
      <div class="edrawer-b">
        <p class="tx2">{ipState[1]}</p>
        <dl class="facts">
          <dt>Adresse</dt><dd class="mono">{ipt.ip}</dd>
          {#if ipNet}<dt>Netz</dt><dd><a class="net-pill" href="#/netz/{ipNet.id}?ip={ipt.ip}">{ipNet.vlan ? `${ipNet.vlan} · ` : ''}{ipNet.name}</a></dd>{/if}
          {#if ipt.rangeLabel || ipt.rangeType}<dt>Bereich</dt><dd>{ipt.rangeLabel ?? ''}{ipt.rangeLabel && ipt.rangeType ? ' · ' : ''}{ipt.rangeType ? RANGE[ipt.rangeType as keyof typeof RANGE] ?? ipt.rangeType : ''}</dd>{/if}
        </dl>
      </div>
      <div class="edrawer-f">
        {#if ipt.cell !== 'net'}<button class="btn pri" onclick={() => (app.entityForm = { preset: { ip: ipt.ip } })}><Icon name="plus" />Eintrag</button>{/if}
        {#if (ipt.cell === 'unknown' || ipt.cell === 'dhcp') && ipt.networkId}<button class="btn" onclick={reserve}>Reservieren</button>{/if}
      </div>
    {:else}
      <div class="edrawer-h">
        <b class="cut">Details</b>
        <button class="tool" onclick={() => app.closeDetail()} aria-label="Details schließen"><Icon name="x" /></button>
      </div>
      <div class="edrawer-b"><p class="mut">Wähle eine Adresse oder ein Objekt aus, um Details zu sehen.</p></div>
    {/if}
  </aside>
</div>
