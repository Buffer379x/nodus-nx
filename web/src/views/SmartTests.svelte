<script lang="ts">
  import { tick } from 'svelte';
  import { app, resource } from '../lib/app.svelte';
  import { ApiError, del, patch, post, put } from '../lib/api';
  import { ageLevel, ageText, ageThresholds, isEuDate, todayEu, years } from '../lib/disks';
  import { plural } from '../lib/format';
  import { row } from '../lib/rows.svelte';
  import type { GroupData, SmartResult, SmartTest } from '../lib/types';
  import Icon from '../components/Icon.svelte';
  import Layer from '../components/Layer.svelte';
  import Page from '../components/Page.svelte';

  const testsRes = resource<SmartTest[]>(() => '/smart-tests');
  const disksRes = resource<GroupData>(() => '/group/disk');

  let q = $state('');
  let showArchived = $state(false);
  let selectedId = $state<number | null>(null);

  // Dialog für Neu / Bearbeiten
  let formOpen = $state(false);
  let editId = $state<number | null>(null);
  let fDate = $state('');
  let fKind = $state('SMART Short');
  let fNote = $state('');
  let fResults = $state<Record<number, { status: 'ok' | 'warn' | 'fail' | 'none'; note: string }>>({});
  let fErr = $state('');
  let fBusy = $state(false);
  let formEl = $state<HTMLElement>();

  const STATUS_META: Record<string, [string, string]> = {
    ok: ['OK', 'ok'],
    warn: ['Warnung', 'warn'],
    fail: ['Fehler', 'dan'],
    none: ['–', 'mut'],
  };

  const thresholds = $derived(ageThresholds(app.settings));

  const disks = $derived.by(() => {
    const cmp = new Intl.Collator('de', { numeric: true });
    return [...(disksRes.data?.items ?? [])].sort((a, b) => cmp.compare(a.row.name, b.row.name));
  });

  const allTests = $derived(testsRes.data ?? []);
  const activeTests = $derived(allTests.filter((t) => !t.archived_at));
  const tests = $derived.by(() => {
    const words = q.trim().toLowerCase().split(/\s+/).filter(Boolean);
    return allTests.filter((t) => {
      if (!showArchived && t.archived_at) return false;
      if (!words.length) return true;
      const hay = [
        t.test_date,
        t.kind,
        t.note ?? '',
        ...t.results.map((r) => `${r.status} ${r.note ?? ''} ${STATUS_META[r.status]?.[0] ?? ''}`),
      ].join(' ').toLowerCase();
      return words.every((w) => hay.includes(w));
    });
  });

  const selected = $derived(selectedId !== null ? allTests.find((t) => t.id === selectedId) ?? null : null);
  const warnings = $derived(activeTests.reduce((n, t) => n + t.results.filter((r) => r.status === 'warn').length, 0));
  const failures = $derived(activeTests.reduce((n, t) => n + t.results.filter((r) => r.status === 'fail').length, 0));
  const lastDate = $derived(activeTests[0]?.test_date ?? '');

  function resOf(t: SmartTest, diskId: number): SmartResult | undefined {
    return t.results.find((r) => r.entity_id === diskId);
  }

  function openDetail(id: number) {
    app.closeDetail();
    selectedId = id;
  }

  function closeDetail() {
    selectedId = null;
  }

  function openForm(existing?: SmartTest) {
    fErr = '';
    if (existing) {
      editId = existing.id;
      fDate = existing.test_date;
      fKind = existing.kind;
      fNote = existing.note ?? '';
      const map: typeof fResults = {};
      for (const d of disks) {
        const r = resOf(existing, d.row.id);
        map[d.row.id] = { status: r?.status ?? 'none', note: r?.note ?? '' };
      }
      fResults = map;
    } else {
      editId = null;
      fDate = todayEu();
      fKind = 'SMART Short';
      fNote = '';
      const map: typeof fResults = {};
      for (const d of disks) {
        map[d.row.id] = { status: 'ok', note: '' };
      }
      fResults = map;
    }
    formOpen = true;
    tick().then(() => formEl?.querySelector<HTMLElement>('input')?.focus());
  }

  function closeForm() {
    formOpen = false;
    fErr = '';
  }

  async function saveForm(e: Event) {
    e.preventDefault();
    if (fBusy) return;
    if (!isEuDate(fDate)) {
      fErr = 'Bitte ein gültiges Datum als dd.mm.yyyy eingeben.';
      return;
    }
    if (!fKind.trim()) {
      fErr = 'Bitte eine Testart eingeben.';
      return;
    }
    fBusy = true;
    fErr = '';
    const results: SmartResult[] = disks.map((d) => ({
      entity_id: d.row.id,
      status: fResults[d.row.id]?.status ?? 'none',
      note: fResults[d.row.id]?.note.trim() || null,
    }));
    const body = {
      test_date: fDate.trim(),
      kind: fKind.trim(),
      note: fNote.trim() || null,
      results,
    };
    try {
      if (editId !== null) {
        await put('/smart-tests/' + editId, body);
        app.say('SMART Test gespeichert');
      } else {
        const r = await post<{ id: number }>('/smart-tests', body);
        app.say('SMART Test angelegt');
        openDetail(r.id);
      }
      closeForm();
      await app.refresh();
    } catch (err) {
      fErr = err instanceof ApiError ? err.message : 'Speichern fehlgeschlagen.';
    }
    fBusy = false;
  }

  const archiveTest = (t: SmartTest, on: boolean) =>
    app.run(() => patch('/smart-tests/' + t.id, { archived: on }), on ? 'SMART Test archiviert' : 'SMART Test wiederhergestellt');

  const removeTest = (t: SmartTest) =>
    app.confirm(
      'SMART Test löschen',
      `Der SMART Test vom ${t.test_date} (${t.kind}) wird dauerhaft gelöscht. Archivieren ist der umkehrbare Weg.`,
      'Endgültig löschen',
      async () => {
        await del('/smart-tests/' + t.id);
        if (selectedId === t.id) selectedId = null;
        app.say('SMART Test gelöscht');
      },
    );

  function key(ev: KeyboardEvent) {
    if (ev.key !== 'Escape' || !selected || formOpen || app.form || app.entityForm || app.layer) return;
    if ((ev.target as HTMLElement | null)?.matches?.('input,textarea,select')) return;
    closeDetail();
  }
</script>

<svelte:window onkeydown={key} />

{#snippet acts()}
  <button class="btn pri" onclick={() => openForm()} aria-label="SMART Test anlegen" title="SMART Test anlegen"><Icon name="plus" /><span class="w-m">Test</span></button>
{/snippet}

<Page title="SMART Tests" icon="square-check" crumbs={[['Datenträger']]} {acts}>
  {#if !testsRes.data || !disksRes.data}
    <p class="load">{testsRes.error?.message ?? disksRes.error?.message ?? 'Wird geladen …'}</p>
  {:else}
    <div class="kv1">
      <span><b>{plural(activeTests.length, 'Test', 'Tests')}</b></span>
      <span><i>Disks</i>{disks.length}</span>
      {#if lastDate}<span><i>letzter Test</i>{lastDate}</span>{/if}
      {#if warnings}<span class="warn"><i>Hinweise</i>{warnings}</span>{/if}
      {#if failures}<span class="dan"><i>Fehler</i>{failures}</span>{/if}
      <span class="kv-r smart-bar">
        <label class="smart-chk"><input type="checkbox" bind:checked={showArchived} /><span>Archivierte zeigen</span></label>
        <input class="inp" type="search" placeholder="In der Liste suchen" aria-label="In der Liste suchen" bind:value={q} />
      </span>
    </div>
    <div class="scroll wide-x">
      {#if !disks.length}
        <div class="empty">
          <p>Noch ist keine Disk eingetragen. Lege zuerst Datenträger an, um SMART Tests zu dokumentieren.</p>
          <div class="acts2">
            <a class="btn pri" href="#/datentraeger"><Icon name="database" />Zu Datenträgern</a>
          </div>
        </div>
      {:else}
        <table class="grp-t smart-t" aria-label="SMART Tests">
          <thead>
            <tr>
              <th class="smart-first">Disk / Test</th>
              {#each disks as d (d.row.id)}
                <th>{d.row.name}</th>
              {/each}
              <th class="n"><span class="sr">Details</span></th>
            </tr>
          </thead>
          <tbody>
            <tr class="smart-meta">
              <td class="smart-first">Typ</td>
              {#each disks as d (d.row.id)}<td>{d.entity.disk_media ?? d.extra.media ?? '–'}</td>{/each}
              <td></td>
            </tr>
            <tr class="smart-meta">
              <td class="smart-first">Bezeichnung</td>
              {#each disks as d (d.row.id)}<td>{d.entity.model ?? '–'}</td>{/each}
              <td></td>
            </tr>
            <tr class="smart-meta">
              <td class="smart-first">Größe</td>
              {#each disks as d (d.row.id)}<td>{d.entity.disk_size ?? '–'}</td>{/each}
              <td></td>
            </tr>
            <tr class="smart-meta smart-sep">
              <td class="smart-first">Alter</td>
              {#each disks as d (d.row.id)}
                {@const y = years(d)}
                <td>
                  {#if y !== null}
                    <span class="age age-{ageLevel(y, thresholds)}"><svg viewBox="0 0 100 6" preserveAspectRatio="none" aria-hidden="true"><rect class="r" width="100" height="6" /><rect class="v" width={Math.min(100, (y / Math.max(10, thresholds.red + 2)) * 100)} height="6" /></svg><span>{ageText(y)}</span></span>
                  {:else}
                    <span class="mut">–</span>
                  {/if}
                </td>
              {/each}
              <td></td>
            </tr>
            {#each tests as t (t.id)}
              <tr class:smart-arch={!!t.archived_at} data-row="st-{t.id}" use:row
                onkeydown={(e) => { if (e.key === 'Enter' && e.target === e.currentTarget) { e.stopPropagation(); openDetail(t.id); } }}>
                <td class="smart-first">
                  <b>{t.test_date}</b>{#if t.archived_at}<span class="kind-pill">archiviert</span>{/if}<br />
                  <span class="mut smart-sub">{t.kind}</span>
                </td>
                {#each disks as d (d.row.id)}
                  {@const r = resOf(t, d.row.id)}
                  {@const meta = STATUS_META[r?.status ?? 'none'] ?? STATUS_META.none}
                  <td>
                    <div class="smart-cell">
                      <span class={meta[1]}>{meta[0]}</span>
                      {#if r?.note}<small class="mut" title={r.note}>{r.note}</small>{/if}
                    </div>
                  </td>
                {/each}
                <td class="n acts-td">
                  <span class="row-acts">
                    <button class="tool" onclick={() => openDetail(t.id)} aria-label="Details zu SMART Test vom {t.test_date} öffnen" title="Details öffnen"><Icon name="info-circle" /></button>
                  </span>
                </td>
              </tr>
            {:else}
              <tr>
                <td class="mut smart-empty" colspan={disks.length + 2}>
                  {q ? 'Kein SMART Test passt auf die Suche.' : 'Noch kein SMART Test dokumentiert. Oben rechts auf „+ Test“ klicken.'}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
        <div class="smart-legend mut">
          <span><span class="ok">OK</span> bestanden</span>
          <span><span class="warn">Warnung</span> beobachten</span>
          <span><span class="dan">Fehler</span> prüfen / tauschen</span>
          <span class="smart-leg-r">Datumsformat: dd.mm.yyyy</span>
        </div>
      {/if}
    </div>
  {/if}
</Page>

<div class="edrawer-slot" class:open={!!selected} class:left={app.mapPos === 'right'} inert={!selected}>
  <div class="edrawer-scrim" role="presentation" onclick={closeDetail}></div>
  <aside class="edrawer" aria-label="SMART Test Details">
    {#if selected}
      {@const wCount = selected.results.filter((r) => r.status === 'warn').length}
      {@const fCount = selected.results.filter((r) => r.status === 'fail').length}
      <div class="edrawer-h">
        <Icon name="square-check" />
        <b class="cut">{selected.kind}</b>
        {#if selected.archived_at}<span class="kind-pill">archiviert</span>{/if}
        <button class="tool" onclick={closeDetail} aria-label="Details schließen"><Icon name="x" /></button>
      </div>
      <div class="edrawer-b">
        <dl class="facts">
          <dt>Datum</dt><dd>{selected.test_date}</dd>
          <dt>Testart</dt><dd>{selected.kind}</dd>
          <dt>Status</dt>
          <dd>
            {#if fCount}<span class="dan">{plural(fCount, 'Fehler', 'Fehler')}</span>
            {:else if wCount}<span class="warn">{plural(wCount, 'Hinweis', 'Hinweise')}</span>
            {:else}<span class="ok">OK</span>{/if}
          </dd>
          {#if selected.note}<dt>Kommentar</dt><dd>{selected.note}</dd>{/if}
        </dl>
        <h3 class="edrawer-t">Ergebnisse ({disks.length} Disks)</h3>
        <dl class="facts">
          {#each disks as d (d.row.id)}
            {@const r = resOf(selected, d.row.id)}
            {@const meta = STATUS_META[r?.status ?? 'none'] ?? STATUS_META.none}
            <dt>{d.row.name}</dt>
            <dd><span class={meta[1]}>{meta[0]}</span>{#if r?.note}<span class="mut"> · {r.note}</span>{/if}</dd>
          {/each}
        </dl>
      </div>
      <div class="edrawer-f">
        <button class="btn pri" onclick={() => openForm(selected)}><Icon name="pencil" />Bearbeiten</button>
        {#if selected.archived_at}
          <button class="btn" onclick={() => archiveTest(selected, false)}><Icon name="arrow-back-up" />Wiederherstellen</button>
        {:else}
          <button class="btn" onclick={() => archiveTest(selected, true)}><Icon name="archive" />Archivieren</button>
        {/if}
        <button class="btn dng" onclick={() => removeTest(selected)}><Icon name="trash" />Löschen</button>
      </div>
    {/if}
  </aside>
</div>

{#if formOpen}
  <Layer label={editId !== null ? 'SMART Test bearbeiten' : 'Neuer SMART Test'} close={closeForm} css="dlg wide">
    <form class="pf smart-form" bind:this={formEl} onsubmit={saveForm}>
      <div class="q">
        <b class="cut">{editId !== null ? 'SMART Test bearbeiten' : 'Neuer SMART Test'}</b>
        <button type="button" class="tool" onclick={closeForm} aria-label="Schließen"><Icon name="x" /></button>
      </div>
      <div class="dl">
        <div class="sf-top">
          <label class="df-f">
            <span>Datum * (dd.mm.yyyy)</span>
            <input class="inp" type="text" bind:value={fDate} placeholder="20.12.2026" required spellcheck="false" />
          </label>
          <label class="df-f">
            <span>Testart *</span>
            <select class="inp" bind:value={fKind}>
              <option value="SMART Short">SMART Short</option>
              <option value="SMART Extended">SMART Extended</option>
              <option value="SMART Conveyance">SMART Conveyance</option>
              <option value="Sonstiger">Sonstiger</option>
            </select>
          </label>
          <label class="df-f">
            <span>Kommentar zum Lauf</span>
            <input class="inp" type="text" bind:value={fNote} placeholder="z. B. Quartalsprüfung" />
          </label>
        </div>
        <fieldset class="sf-list">
          <legend>Ergebnisse je Datenträger</legend>
          {#each disks as d (d.row.id)}
            <div class="sf-row">
              <div class="sf-nm">
                <b>{d.row.name}</b>
                <small class="mut">{[d.entity.model, d.entity.disk_size].filter(Boolean).join(' · ')}</small>
              </div>
              <select class="inp" aria-label="Ergebnis für {d.row.name}" value={fResults[d.row.id]?.status ?? 'none'} onchange={(e) => (fResults[d.row.id] = { status: e.currentTarget.value as 'ok' | 'warn' | 'fail' | 'none', note: fResults[d.row.id]?.note ?? '' })}>
                <option value="ok">OK</option>
                <option value="warn">Warnung</option>
                <option value="fail">Fehler</option>
                <option value="none">– (nicht getestet)</option>
              </select>
              <input class="inp" type="text" aria-label="Kommentar für {d.row.name}" placeholder="Kommentar (optional)" value={fResults[d.row.id]?.note ?? ''} oninput={(e) => (fResults[d.row.id] = { status: fResults[d.row.id]?.status ?? 'none', note: e.currentTarget.value })} />
            </div>
          {/each}
        </fieldset>
        {#if fErr}<p class="err" role="alert">{fErr}</p>{/if}
      </div>
      <div class="df">
        <button type="button" class="btn" onclick={closeForm}>Abbrechen</button>
        <button type="submit" class="btn pri" disabled={fBusy}>{editId !== null ? 'Speichern' : 'Anlegen'}</button>
      </div>
    </form>
  </Layer>
{/if}
