<script lang="ts">
  import { app, resource } from '../lib/app.svelte';
  import { exact, when, plural, FINDING } from '../lib/format';
  import { filterLink } from '../lib/filter';
  import { networkForm } from '../lib/forms';
  import { duration, moment, result, schedule } from '../lib/jobs';
  import { row } from '../lib/rows.svelte';
  import type { Change, ConflictInfo, Job, Ref } from '../lib/types';
  import Glyph from '../components/Glyph.svelte';
  import Icon from '../components/Icon.svelte';
  import Ip from '../components/Ip.svelte';
  import Page from '../components/Page.svelte';
  interface R { jobs: Job[]; at: number; total: number; archived: number; online: number; documented: number; unclassified: number; without_network: number; conflicts: ConflictInfo[]; cases: number; broken: { id: number; name: string }[]; networks: { id: number; name: string; vlan: number | null; cidr: string; observed: number; documented: number; pool: number; strip: string; step: number }[]; categories: { name: string; total: number; online: number }[]; hosts: { entity: Ref; os: string | null; container: [number, number]; vm: [number, number]; disk: number }[]; changes: Change[] }
  const r = resource<R>(() => '/report');
  const d = $derived(r.data);
  const errors = $derived(d?.conflicts.filter((c) => c.error) ?? []);
  const failed = $derived((d?.jobs ?? []).filter((j) => j.failed));
  const show = (k: string) => app.settings.report?.[k] !== false;
  const H: Record<string, [number, number]> = { c: [0, 14], o: [3, 11], d: [8, 6], p: [11, 3], u: [13, 1] };
</script>

<Page title="Statusbericht" icon="list-details" crumbs={[['Ansichten']]}>
  <div class="scroll"><div class="pad">
    {#if !d}<p class="load">{r.error?.message ?? 'Wird geladen …'}</p>
    {:else if !d.total && !d.networks.length}
      <div class="empty"><p><b>Noch ist nichts eingetragen.</b> Lege zuerst deine Netze an, danach ordnet Nodus.nx jede Adresse selbst zu.</p><div class="acts2"><button class="btn pri" onclick={() => networkForm()}><Icon name="network" />Netz anlegen</button><button class="btn" onclick={() => (app.entityForm = {})}><Icon name="plus" />Eintrag anlegen</button></div></div>
    {:else}
      <p class="lead">Stand {exact(d.at)}. <b>{plural(d.total, 'Objekt', 'Objekte')}</b> in {plural(d.networks.length, 'Netz', 'Netzen')}, {d.documented === d.total ? 'alle' : 'davon ' + d.documented} nur dokumentiert.
        {#if errors.length}<a class="lnk" href="#/pruefen">{plural(errors.length, 'Adresse', 'Adressen')}</a> {errors.length === 1 ? 'ist' : 'sind'} doppelt belegt.{/if}{#if d.conflicts.length > errors.length} <a class="lnk" href="#/pruefen">{plural(d.conflicts.length - errors.length, 'Hinweis', 'Hinweise')}</a> zu Adressen.{/if}
        {#if d.cases}{d.cases === 1 ? 'Eine Zuordnung wartet' : `${d.cases} Zuordnungen warten`} auf <a class="lnk" href="#/pruefen">deine Entscheidung</a>.{/if}
        {#if d.broken.length}<a class="lnk" href="#/einstellungen/anbindungen">{d.broken.map((x) => x.name).join(', ')}</a> {d.broken.length === 1 ? 'gleicht' : 'gleichen'} gerade nicht ab.{/if}
        {#if failed.length}<a class="lnk" href="#/backup">{plural(failed.length, 'Backup-Job', 'Backup-Jobs')}</a> {failed.length === 1 ? 'ist' : 'sind'} zuletzt fehlgeschlagen.{/if}
        {#if d.unclassified}Bei <a class="lnk" href={filterLink('ist', 'offen')}>{plural(d.unclassified, 'Objekt', 'Objekten')}</a> ist die Art unbekannt.{/if}
        {#if d.without_network}{plural(d.without_network, 'Adresse liegt', 'Adressen liegen')} in keinem angelegten Netz.{/if}
        {#if d.archived}<a class="lnk" href={filterLink('ist', 'archiviert')}>{plural(d.archived, 'Eintrag', 'Einträge')}</a> im Archiv.{/if}
        {#if d.changes[0]}Zuletzt geändert <button class="lnk" onclick={() => { if (!app.hist) app.toggleHist(); }}>{when(d.changes[0].at)}</button>.{/if}</p>
      <div class="rep"><div>
        {#if d.conflicts.length && show('offen')}<section class="sec"><div class="h"><h2>Offen</h2><span class="mut">{d.conflicts.length}</span></div>
          <table><colgroup><col style:width="26px" /><col class="w-m" style:width="16ch" /><col style:width="17ch" /><col /></colgroup><thead><tr><th class="gut"><span class="sr">Art</span></th><th class="w-m">Anlass</th><th>Adresse</th><th>Beteiligt</th></tr></thead>
            <tbody>{#each d.conflicts as c}<tr data-row="c-{c.network}-{c.ip}" data-href="netz/{c.network}?ip={c.ip}" data-ip={c.ip} use:row={{ open: 'click' }}><td class="gut {c.error ? 'dan' : 'warn'}">{c.error ? '!' : '?'}</td><td class="w-m">{FINDING[c.kind]?.[1]}</td><td><Ip ip={c.ip} /></td><td class="tx2">{c.claims.map((x) => x.entity.name).join(', ')}</td></tr>{/each}</tbody></table></section>{/if}
        {#if show('netze') && d.networks.length}<section class="sec"><div class="h"><h2>Netze</h2><span class="mut w-m">volle Höhe beobachtet, halbe dokumentiert, flach Bereich</span></div>
          <table><colgroup><col style:width="7ch" /><col style:width="18ch" /><col class="w-m" style:width="24ch" /><col /><col style:width="8ch" /><col class="w-m" style:width="7ch" /><col class="w-m" style:width="8ch" /></colgroup>
            <thead><tr><th class="n">VLAN</th><th>Netz</th><th class="w-m">Präfix</th><th>Belegung</th><th class="n">beob.</th><th class="n w-m">dok.</th><th class="n w-m">DHCP</th></tr></thead>
            <tbody>{#each d.networks as n (n.id)}<tr data-row="net-{n.id}" data-href="netz/{n.id}" use:row={{ open: 'click' }}><td class="n">{n.vlan ?? ''}</td><td><a href="#/netz/{n.id}" tabindex="-1">{n.name}</a></td><td class="w-m">{n.cidr.split('/')[0]}<span class="mut">/{n.cidr.split('/')[1]}</span></td>
              <td>{#if n.strip}<svg class="strip" viewBox="0 0 {n.strip.length * 4} 14" preserveAspectRatio="none" aria-hidden="true">{#each n.strip as c, i}<rect class={c} x={i * 4} y={H[c][0]} width="3" height={H[c][1]} />{/each}</svg>{:else}<span class="mut">kein Raster</span>{/if}</td>
              <td class="n" class:zero={!n.observed}>{n.observed || '–'}</td><td class="n w-m" class:zero={!n.documented}>{n.documented || '–'}</td><td class="n w-m" class:zero={!n.pool}>{n.pool || '–'}</td></tr>{/each}</tbody></table></section>{/if}
      </div><div>
        {#if show('hosts') && d.hosts.length}<section class="sec"><div class="h"><h2>Hosts</h2></div>
          <table><colgroup><col style:width="14ch" /><col /><col style:width="11ch" /><col style:width="7ch" /><col style:width="7ch" /></colgroup><thead><tr><th>Host</th><th>System</th><th class="n">Container</th><th class="n">VMs</th><th class="n">Disks</th></tr></thead>
            <tbody>{#each d.hosts as h (h.entity.id)}<tr data-row="host-{h.entity.id}" data-href="geraet/{h.entity.id}" data-ip={h.entity.ip} use:row={{ open: 'click' }}><td><a href="#/geraet/{h.entity.id}" tabindex="-1">{h.entity.name}</a></td><td class="tx2">{h.os ?? ''}</td><td class="n" class:zero={!h.container[1]}>{h.container[1] || '–'}</td><td class="n" class:zero={!h.vm[1]}>{h.vm[1] || '–'}</td><td class="n" class:zero={!h.disk}>{h.disk || '–'}</td></tr>{/each}</tbody></table></section>{/if}
        {#if show('backup') && d.jobs.some((j) => j.present)}<section class="sec"><div class="h"><h2>Backup-Jobs</h2></div>
          <table><colgroup><col style:width="26px" /><col /><col class="w-m" style:width="20ch" /><col style:width="15ch" /><col style:width="9ch" /></colgroup><thead><tr><th class="gut"><span class="sr">Ergebnis</span></th><th>Job</th><th class="w-m">Zeitplan</th><th>zuletzt</th><th class="n">Dauer</th></tr></thead>
            <tbody>{#each d.jobs.filter((j) => j.present) as j (j.id)}{@const s = result(j)}<tr data-row="job-{j.id}" data-href="backup/{j.id}" use:row={{ open: 'click' }}><td class="gut"><Glyph name={s[0]} css={s[1]} /><span class="sr">{s[2]}</span></td><td><a href="#/backup/{j.id}" tabindex="-1">{j.name}</a></td><td class="tx2 w-m">{schedule(j)}</td><td class="tx2">{moment(j.runs[0]?.at)}</td><td class="n">{duration(j.runs[0]?.duration)}</td></tr>{/each}</tbody></table></section>{/if}
        {#if show('bestand') && d.categories.length}<section class="sec"><div class="h"><h2>Bestand</h2><span class="mut">nach Kategorie</span></div>
          <table><colgroup><col /><col style:width="9ch" /></colgroup><thead><tr><th>Kategorie</th><th class="n">gesamt</th></tr></thead>
            <tbody>{#each d.categories as c}<tr data-row="cat-{c.name}" data-href={filterLink('kategorie', c.name).slice(2)} use:row={{ open: 'click' }}><td>{c.name}</td><td class="n">{c.total}</td></tr>{/each}</tbody></table></section>{/if}
      </div></div>
    {/if}
  </div></div>
</Page>
