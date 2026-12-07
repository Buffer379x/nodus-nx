<script lang="ts">
  import { app, resource } from '../lib/app.svelte';
  import { post } from '../lib/api';
  import { when, CELL, FINDING, SOURCE } from '../lib/format';
  import { row } from '../lib/rows.svelte';
  import type { Broken, CaseInfo, CaseSide, Claim, ConflictInfo } from '../lib/types';
  import Page from '../components/Page.svelte';
  const r = resource<{ conflicts: ConflictInfo[]; cases: CaseInfo[]; broken: Broken[] }>(() => '/review');
  let busy = $state(0);
  const TYPE: Record<string, string> = { host: 'Host', container: 'Container', vm: 'VM', device: 'Netzwerkgerät', client: 'Client', disk: 'Disk' };
  async function decide(c: CaseInfo, join: boolean) {
    busy = c.case.id;
    const x = await app.run(() => post<{ operation: number }>('/cases/' + c.case.id, { join }));
    if (x) app.say(join ? `Mit ${c.other?.entity.name} zusammengeführt` : 'Bleibt getrennt', '', () => app.run(() => post(`/operations/${x.operation}/undo`), 'Rückgängig gemacht'));
    busy = 0;
  }
  /** Wer die Adresse beansprucht, laut wem und wann. */
  const claim = (x: Claim) => {
    const at = x.state === 'historical' ? `zuletzt gesehen ${when(x.seen)}` : [CELL[x.state] ?? x.state, x.seen && 'bestätigt ' + when(x.seen)].filter(Boolean).join(' ');
    return [at, x.mac ? 'MAC ' + x.mac : 'ohne MAC', x.source ? 'laut ' + (SOURCE[x.source]?.[0] ?? x.source) : x.state === 'documented' && 'von Hand', x.first && x.state !== 'documented' && 'seit ' + when(x.first)].filter(Boolean).join(', ');
  };
</script>

{#snippet side(label: string, x: CaseSide | null)}{#if x}<div><span class="mut">{label}</span><a class="lnk" href="#/geraet/{x.entity.id}">{x.entity.name}</a><span class="tx2">{x.ips.join(', ') || 'ohne Adresse'}</span><span class="tx2 mono">{x.macs.join(', ') || 'ohne MAC'}</span><span class="tx2">{[x.row.host_name && 'auf ' + x.row.host_name, x.row.location, x.row.detail].filter(Boolean).join(', ')}</span><span class="mut">{x.row.seen ? 'gesehen ' + when(x.row.seen) : x.entity.status_name}</span></div>{/if}{/snippet}

<Page title="Prüfen" icon="git-compare" crumbs={[['Ansichten']]}>
  <div class="scroll">
    {#if !r.data}<p class="load">{r.error?.message ?? 'Wird geladen …'}</p>
    {:else}
      {#each r.data.broken as b (b.id)}
        <div class="rv"><div class="ro" data-row="b-{b.id}" data-href="einstellungen/anbindungen" use:row><h2><b class="dan">!</b> {b.name} gleicht nicht ab</h2><span class="mut">Anbindung</span></div>
          <p class="rv-t">{b.message ?? ''} {b.last_ok ? `Zuletzt erfolgreich ${when(b.last_ok)}.` : ''}</p>
          <div class="acts2"><a class="btn pri" href="#/einstellungen/anbindungen">Anbindungen öffnen</a></div></div>
      {/each}
      {#each r.data.conflicts as c (c.network + c.ip)}
        <div class="rv"><div class="ro" data-row="{c.network}-{c.ip}" data-ip={c.ip} data-href="netz/{c.network}?ip={c.ip}" use:row><h2>{#if c.error}<b class="dan">!</b>{:else}<b class="warn">?</b>{/if} {c.ip} in {c.network_name} {FINDING[c.kind]?.[0]}</h2><span class="mut">{FINDING[c.kind]?.[1]}</span></div>
          <p class="rv-t">{c.reason}</p>
          <ul>{#each c.claims as x}<li class={x.involved ? (c.error ? 'm' : 'q') : 'z0'}><span></span><span><a class="lnk" href="#/geraet/{x.entity.id}">{x.entity.name}</a> <span class="mut">{claim(x)}</span></span></li>{/each}</ul>
          <div class="acts2"><a class="btn pri" href="#/netz/{c.network}?ip={c.ip}">Im Netz zeigen</a>{#each c.claims.filter((x, i, l) => x.involved && l.findIndex((y) => y.entity.id === x.entity.id) === i) as x}<button class="btn" onclick={() => (app.entityForm = { id: x.entity.id })}>{x.entity.name} bearbeiten</button>{/each}</div></div>
      {/each}
      {#each r.data.cases as c (c.case.id)}
        <div class="rv"><div class="ro" data-row="c-{c.case.id}" data-href={c.own ? 'geraet/' + c.own.entity.id : undefined} use:row><h2><b class="warn">?</b> Ist {c.case.record_name} dasselbe wie {c.other?.entity.name}?</h2><span class="mut">{TYPE[c.case.record_type] ?? c.case.record_type} aus <span class={SOURCE[c.case.source]?.[2]}>{c.case.integration}</span></span></div>
          <div class="cmp">{@render side('gemeldet', c.own)}{@render side('vorhanden', c.other)}</div>
          <ul>{#each c.case.reasons as t}<li class="p"><span></span><span>{t}</span></li>{/each}{#each c.case.against as t}<li class="m"><span></span><span>{t}</span></li>{/each}</ul>
          <div class="acts2"><button class="btn pri" disabled={busy === c.case.id} onclick={() => decide(c, true)}>Zusammenführen</button><button class="btn" disabled={busy === c.case.id} onclick={() => decide(c, false)}>Getrennt lassen</button></div></div>
      {/each}
      {#if !r.data.broken.length && !r.data.conflicts.length && !r.data.cases.length}<p class="empty"><b>Nichts zu prüfen.</b> Hier erscheinen doppelt belegte Adressen, unsichere Zuordnungen aus den Quellen und gestörte Anbindungen.</p>{/if}
    {/if}
  </div>
</Page>
