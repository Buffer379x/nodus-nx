<script lang="ts">
  import { app, resource } from '../lib/app.svelte';
  import { clock, bytes, day, duration, J, jobForm, midnight, moment, monday, DAYS, plan, result, schedule, upcoming } from '../lib/jobs';
  import { plural } from '../lib/format';
  import { row } from '../lib/rows.svelte';
  import type { Job } from '../lib/types';
  import Glyph from '../components/Glyph.svelte';
  import Icon from '../components/Icon.svelte';
  import Page from '../components/Page.svelte';

  const r = resource<Job[]>(() => '/jobs');
  let week = $state(0);
  const now = new Date(), first = (j: Job) => plan(j, monday(now), midnight(monday(now), 7))[0];
  const minutes = (j: Job) => { const d = first(j) ?? upcoming(j); return d ? d.getHours() * 60 + d.getMinutes() : 1e4; };
  const jobs = $derived([...(r.data ?? [])].sort((a, b) => Number(b.present) - Number(a.present) || minutes(a) - minutes(b) || a.name.localeCompare(b.name, 'de')));
  const start = $derived(midnight(monday(now), week * 7)), days = $derived(DAYS.map((_, i) => midnight(start, i)));
  const coming = $derived(jobs.filter((j) => j.present).map((j) => ({ j, at: upcoming(j) })).filter((x) => x.at).sort((a, b) => +a.at! - +b.at!)[0]);
  const same = (a: Date, b: Date) => a.toDateString() === b.toDateString();
  /** Was an einem Tag lief oder geplant ist. */
  function cell(j: Job, d: Date): { glyph?: string; css: string; t: string; title: string }[] {
    const since = j.integration ? (j.runs.at(-1)?.at ?? Infinity) : Infinity;
    const seen = j.runs.filter((x) => same(new Date(x.at), d)), planned = plan(j, d, midnight(d, 1)), out = seen.map((x) => ({ glyph: x.ok ? 'yes' : 'err', css: x.ok ? 'ok' : 'dan', t: clock(new Date(x.at)), title: x.ok ? duration(x.duration) || 'in Ordnung' : (x.message ?? 'fehlgeschlagen'), at: x.at }));
    if (!seen.length && j.present) for (const p of planned) out.push(p.getTime() > Date.now() ? { glyph: '', css: 'tx2', t: clock(p), title: 'geplant', at: +p } : +p > since ? { glyph: 'unknown', css: 'mut', t: clock(p), title: 'Geplant, aber kein Lauf beobachtet', at: +p } : { glyph: '', css: 'mut', t: clock(p), title: j.integration ? 'Vor dem ersten Abruf' : 'Eigene Jobs melden sich nicht', at: +p });
    out.sort((a, b) => a.at - b.at);
    return out.length > 3 ? [...out.slice(0, 2), { css: 'mut', t: `+ ${out.length - 2}`, title: `${out.length} Läufe` }] : out;
  }
</script>

{#snippet acts()}<button class="btn pri" onclick={() => jobForm()}><Icon name="plus" /><span class="w-m">Job</span></button>{/snippet}

<Page title="Backup-Jobs" icon="calendar-week" crumbs={[['Module']]} {acts}>
  {#if !r.data}<p class="load">{r.error?.message ?? 'Wird geladen …'}</p>
  {:else if !jobs.length}<div class="scroll"><div class="pad"><div class="empty"><p><b>Noch ist kein Job eingetragen.</b> Duplicati lässt sich unter Anbindungen lesen. Alles andere trägst du selbst ein.</p><div class="acts2"><a class="btn pri" href="#/einstellungen/anbindungen"><Icon name="plug" />Duplicati anbinden</a><button class="btn" onclick={() => jobForm()}><Icon name="plus" />Job eintragen</button></div></div></div></div>
  {:else}
    <div class="kv1">
      <span><b>{plural(jobs.filter((j) => j.present).length, 'Job', 'Jobs')}</b></span>
      <span><i>aus Duplicati</i>{jobs.filter((j) => j.integration && j.present).length}</span>
      <span><i>fehlgeschlagen</i>{#if jobs.some((j) => j.failed)}<b class="dan">{jobs.filter((j) => j.failed).length}</b>{:else}0{/if}</span>
      {#if coming}<span><i>nächster</i><a class="lnk" href="#/backup/{coming.j.id}">{coming.j.name}</a> {moment(coming.at)}</span>{/if}
      <span class="kv-r wk">
        <button class="tool" onclick={() => week--} aria-label="Woche zurück" title="Woche zurück"><Icon name="chevron-left" /></button>
        <span class="tx2">{day(days[0])} bis {day(days[6])}</span>
        <button class="tool" onclick={() => week++} aria-label="Woche vor" title="Woche vor"><Icon name="chevron-right" /></button>
        <button class="lnk" onclick={() => (week = 0)}>heute</button>
      </span>
    </div>
    <div class="scroll wide-x">
      <table class="grp-t week" aria-label="Wochenplan">
        <colgroup><col style:width="26px" /><col style:width="22ch" />{#each days as d (+d)}<col />{/each}</colgroup>
        <thead><tr><th class="gut"><span class="sr">Ergebnis</span></th><th>Job</th>{#each days as d, i (+d)}<th class:now={same(d, now)}>{DAYS[i]} {String(d.getDate()).padStart(2, '0')}.</th>{/each}</tr></thead>
        <tbody>
          <tr class="bk-grp"><td colspan={days.length + 2}>Wochenplan</td></tr>
          {#each jobs as j (j.id)}{@const s = result(j)}<tr data-row="w-{j.id}" data-href="backup/{j.id}" class:z0={!j.present} use:row><td class="gut"><Glyph name={s[0]} css={s[1]} /><span class="sr">{s[2]}</span></td><td><a href="#/backup/{j.id}" tabindex="-1">{j.name}</a></td>
            {#each days as d (+d)}<td class:now={same(d, now)}>{#each cell(j, d) as c}<span class="dcell {c.css}" title={c.title}>{#if c.glyph}<Glyph name={c.glyph} css={c.css} />{/if}{c.t}</span>{/each}</td>{/each}</tr>{/each}
        </tbody>
      </table>
      <div class="key bk-key"><span><Glyph name="yes" css="ok" /> gelaufen</span><span><Glyph name="err" css="dan" /> fehlgeschlagen</span><span><Glyph name="unknown" css="mut" /> geplant, nicht beobachtet</span><span class="tx2">Uhrzeit allein: steht noch aus</span></div>
      <table class="grp-t jobs bk-jobs" aria-label="Jobs">
        <thead><tr><th>Job</th><th>Zeitplan</th><th>Aufbewahrung</th><th>Ziel</th><th class="n">Größe</th><th class="n">Dauer</th><th>Rückspielprobe</th><th>Zweitkopie</th><th>Quelle</th><th class="n"><span class="sr">Details</span></th></tr></thead>
        <tbody>
          <tr class="bk-grp"><td colspan="10">Jobs <span class="mut bk-note">Duplicati nennt vom Ziel nur die Art</span></td></tr>
          {#each jobs as j (j.id)}<tr data-row="j-{j.id}" data-href="backup/{j.id}" class:z0={!j.present} use:row><td>{j.name}</td><td class="tx2">{schedule(j)}</td><td class="tx2 bk-keep" title={J.keep(j)}>{J.keep(j)}</td><td class="tx2">{J.target(j)}</td><td class="n">{bytes(j.observed?.source_size)}</td><td class="n">{duration(j.observed?.duration)}</td><td>{#if j.manual.restored}{j.manual.restored.split('-').reverse().join('.')}{:else}<span class="warn">noch nie</span>{/if}</td><td class="tx2" title={j.manual.copy}>{j.manual.copy ?? ''}</td><td class={j.integration ? 'tx2' : 'sm'}>{j.integration ?? 'Manuell'}</td><td class="n acts-td"><span class="row-acts"><button class="tool" onclick={() => app.go('backup/' + j.id)} aria-label="Details zu {j.name} öffnen" title="Details öffnen"><Icon name="info-circle" /></button></span></td></tr>{/each}
        </tbody>
      </table>
    </div>
  {/if}
</Page>
