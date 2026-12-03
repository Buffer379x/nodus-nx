<script lang="ts">
  import { resource } from '../lib/app.svelte';
  import { bytes, clock, day, duration, J, jobForm, linkForm, midnight, moment, plan, removeJob, result, schedule, unlink, upcoming } from '../lib/jobs';
  import { exact, KIND_ICON, plural } from '../lib/format';
  import { row } from '../lib/rows.svelte';
  import type { Job } from '../lib/types';
  import Glyph from '../components/Glyph.svelte';
  import Icon from '../components/Icon.svelte';
  import Page from '../components/Page.svelte';
  import Status from '../components/Status.svelte';
  import Missing from './Missing.svelte';

  let { id }: { id: number } = $props();
  const r = resource<Job[]>(() => '/jobs');
  const j = $derived(r.data?.find((x) => x.id === id));
  const max = $derived(Math.max(1, ...(j?.runs ?? []).map((x) => x.duration ?? 0)));
  const ahead = $derived(j ? plan(j, new Date(), midnight(new Date(), 8)).slice(0, 8) : []);
  const values = $derived.by((): [label: string, value: string, from: string][] => {
    if (!j) return [];
    const o = j.observed, m = j.manual, src = j.integration ?? '', of = (k: string) => (m[k] != null ? 'Manuell' : src);
    return ([
      ['Inhalt', J.text(j), of('description')], ['Zeitplan', schedule(j), j.integration ? src : 'Manuell'], ['Aufbewahrung', J.keep(j), of('keep')], ['Ziel', J.target(j), of('target')],
      ['Größe der Quelle', o ? [bytes(o.source_size), o.source_files != null ? plural(o.source_files, 'Datei', 'Dateien') : ''].filter(Boolean).join(', ') : '', src], ['Größe am Ziel', o ? [bytes(o.target_size), o.versions != null ? plural(o.versions, 'Version', 'Versionen') : ''].filter(Boolean).join(', ') : '', src],
      ['Letzter Fehler', o?.error ? [o.error_at ? exact(o.error_at) : '', o.error].filter(Boolean).join(': ') : '', src],
      ['Zweitkopie', m.copy ?? '', 'Manuell'], ['Zuletzt zurückgespielt', m.restored ? [m.restored.split('-').reverse().join('.'), m.restored_note].filter(Boolean).join(', ') : '', 'Manuell'], ['Notiz', m.note ?? '', 'Manuell'],
    ] as [string, string, string][]).filter((x) => x[1]);
  });
</script>

{#snippet acts()}{#if j}<button class="btn" onclick={() => jobForm(j)}><Icon name="pencil" />Bearbeiten</button>{#if !j.integration || !j.present}<button class="btn dng" onclick={() => removeJob(j)}><Icon name="trash" />Löschen</button>{/if}{/if}{/snippet}

{#if j}
{@const s = result(j)}
<Page title={j.name} icon="calendar-week" crumbs={[['Module'], ['Backup-Jobs', 'backup']]} {acts} trail={null}>
  <div class="scroll devs">
    <div class="kv1"><span class={s[1] === 'mut' ? 'tx2' : s[1]}><Glyph name={s[0]} css={s[1]} /> {s[2]}</span><span class={j.integration ? 'tx2' : 'sm'}>{j.integration ?? 'Manuell'}</span>{#if j.runs[0]}<span><i>zuletzt</i>{moment(j.runs[0].at)}</span>{/if}{#if upcoming(j)}<span><i>nächster</i>{moment(upcoming(j))}</span>{/if}</div>
    <div class="dev"><div>
      <section class="blk"><div class="h"><h2>Werte</h2></div>
        {#each values as [l, v, f], i}<div class="ro bl eff" data-row="v-{i}" use:row><span class="src {f === 'Manuell' ? 'sm' : 'tx2'}">{f}</span><span class="fld">{l}</span><span class="sg"></span><span class="val" class:dan={l === 'Letzter Fehler'}>{v}</span></div>{:else}<p class="b mut">Noch keine Angaben.</p>{/each}
        {#if !j.manual.restored}<p class="b warn">Noch nie zurückgespielt. Erst eine Probe zeigt, dass die Sicherung taugt.</p>{/if}</section>
      <section class="blk"><div class="h"><h2>Beobachtete Läufe</h2><span class="mut">{j.runs.length ? `${j.runs.length}, aus den Abrufen gesammelt` : ''}</span></div>
        {#if j.runs.length}<table aria-label="Beobachtete Läufe"><colgroup><col style:width="26px" /><col style:width="18ch" /><col style:width="10ch" /><col /></colgroup><thead><tr><th class="gut"><span class="sr">Ergebnis</span></th><th>Beginn</th><th class="n">Dauer</th><th>Verlauf</th></tr></thead>
          <tbody>{#each j.runs as x, i (x.at)}<tr data-row="r-{i}" use:row><td class="gut"><Glyph name={x.ok ? 'yes' : 'err'} css={x.ok ? 'ok' : 'dan'} /><span class="sr">{x.ok ? 'in Ordnung' : 'fehlgeschlagen'}</span></td><td>{moment(x.at)}</td><td class="n">{duration(x.duration)}</td><td>{#if x.ok}<svg class="durb" viewBox="0 0 100 8" preserveAspectRatio="none" aria-hidden="true"><rect width={((x.duration ?? 0) / max) * 100} height="8" /></svg>{:else}<span class="dan" title={x.message}>{x.message}</span>{/if}</td></tr>{/each}</tbody></table>
        {:else}<p class="b mut">{j.integration ? 'Noch kein Lauf beobachtet.' : 'Eigene Jobs melden sich nicht. Nodus.nx kann hier nur den Plan zeigen.'}</p>{/if}</section>
    </div><div class="rt">
      <section class="blk"><div class="h"><h2>Nächste Läufe</h2></div>{#if ahead.length}<dl class="facts b">{#each ahead as d}<dt>{day(d)}</dt><dd>{clock(d)}</dd>{/each}</dl>{:else}<p class="b mut">In den nächsten sieben Tagen ist keiner geplant.</p>{/if}</section>
      <section class="blk"><div class="h"><h2>Sichert</h2><span class="mut">{j.entities.length || ''}</span><button class="r lnk" onclick={() => linkForm(j)}>Gerät verknüpfen</button></div>
        {#each j.entities as e (e.id)}<div class="ro lk" data-row="e-{e.id}" data-href="geraet/{e.id}" use:row><span><Icon name={KIND_ICON[e.kind] ?? 'puzzle'} /> <a class="lnk" href="#/geraet/{e.id}" tabindex="-1">{e.name}</a></span><span class="r"><button class="lnk" onclick={() => unlink(j, e.id)} aria-label="Verknüpfung mit {e.name} lösen">Lösen</button></span><span class="l2"><Status status={e.status} name={e.status_name} archived={e.archived} /></span></div>{:else}<p class="b mut">Noch nichts verknüpft.</p>{/each}</section>
    </div></div>
  </div>
</Page>
{:else if r.data}<Missing what="Diesen Job gibt es nicht mehr." />
{:else}<Page title="…" icon="calendar-week"><p class="load">{r.error?.message ?? 'Wird geladen …'}</p></Page>{/if}
