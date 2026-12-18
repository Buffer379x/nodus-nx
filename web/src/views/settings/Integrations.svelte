<script lang="ts">
  import { app, resource } from '../../lib/app.svelte';
  import { del, get, post, put } from '../../lib/api';
  import { exact, plural, SOURCE, when } from '../../lib/format';
  import { integrationForm } from '../../lib/forms';
  import type { Integration, Report, Run } from '../../lib/types';
  import Icon from '../../components/Icon.svelte';
  const r = resource<{ items: Integration[]; kinds: { id: string; name: string; secret: boolean }[] }>(() => '/integrations');
  let busy = $state<Record<number, string>>({}), open = $state<number | null>(null), runs = $state.raw<Run[]>([]);
  const kind = (k: string) => r.data?.kinds.find((x) => x.id === k)?.name ?? k;
  const name = (k: string) => SOURCE[k] ?? [kind(k), '', 'tx2'];
  // Läufe ohne Änderung am Bestand melden sich nicht von selbst.
  $effect(() => { const t = setInterval(() => document.hidden || r.reload(), 20000); return () => clearInterval(t); });

  function status(i: Integration): [sign: string, css: string, text: string] {
    if (i.locked) return ['!', 'dan', 'Zugang nicht lesbar'];
    if (busy[i.id] || i.running) return ['~', 'warn', busy[i.id] || 'gleicht ab'];
    if (!i.passed) return i.report ? ['!', 'dan', 'Prüfung nicht bestanden'] : ['?', 'warn', 'noch nicht geprüft'];
    if (!i.enabled) return ['#', 'mut', 'ausgeschaltet'];
    if (i.state === 'error') return ['!', 'dan', 'gestört'];
    if (i.state === 'paused') return ['!', 'warn', 'wartet auf dich'];
    return i.state === 'ok' ? ['+', 'ok', 'läuft'] : ['?', 'mut', 'noch nicht abgeglichen'];
  }
  async function act<T>(i: Integration, text: string, f: () => Promise<T>) {
    busy[i.id] = text;
    const x = await app.run(f);
    delete busy[i.id];
    await r.reload();
    return x;
  }
  const check = async (i: Integration) => { const x = await act(i, 'prüft', () => post<Report>(`/integrations/${i.id}/check`)); if (x) app.say(x.ok ? `${i.name}: Prüfung bestanden` : `${i.name}: Prüfung nicht bestanden`, x.ok ? '' : 'warn'); };
  async function sync(i: Integration) {
    const x = await act(i, 'gleicht ab', () => post<Run | null>(`/integrations/${i.id}/sync`));
    if (x) app.say(x.result === 'error' ? `${i.name}: ${x.message}` : `${i.name}: ${counts(x)}`, x.result === 'error' ? 'warn' : '');
    if (open === i.id) await log(i, true);
  }
  const readDisks = (i: Integration) =>
    app.confirm(
      `Disks von „${i.name}“ abfragen`,
      'Disks und SMART-Werte werden jetzt einmalig gelesen. Das kann schlafende Festplatten aus dem Ruhemodus wecken. Manuelle Einträge und geänderte Werte bleiben unverändert.',
      'Einmalig abfragen',
      async () => {
        const x = await act(i, 'liest Disks', () => post<Run | null>(`/integrations/${i.id}/disks`));
        if (x) app.say(x.result === 'error' ? `${i.name}: ${x.message}` : `${i.name}: Disks gelesen — ${counts(x)}`, x.result === 'error' ? 'warn' : '');
        if (open === i.id) await log(i, true);
      },
    );
  async function log(i: Integration, keep = false) {
    if (open === i.id && !keep) { open = null; return; }
    runs = (await app.run(() => get<Run[]>(`/integrations/${i.id}/runs`))) ?? [];
    open = i.id;
  }
  const counts = (x: Run) => {
    const c = x.counts, l = [[c.created, 'neu'], [c.linked, 'zugeordnet'], [c.changed, 'geändert'], [c.gone, 'verschwunden'], [c.cases, 'zu prüfen'], [c.networks, 'Netzangaben']].filter(([n]) => n).map(([n, t]) => `${n} ${t}`);
    return `${plural(c.records ?? 0, 'Datensatz', 'Datensätze')}, ${l.join(', ') || 'nichts geändert'}`;
  };
  const pin = (i: Integration, fp: string) => app.confirm('Zertifikat anerkennen', `Vergleiche den Fingerabdruck mit dem Zertifikat auf dem System selbst. Danach gilt für „${i.name}“ nur noch dieses Zertifikat.\n\n${fp}`, 'Anerkennen', async () => { await put(`/integrations/${i.id}/pin`, { pin: fp }); await r.reload(); check(i); });
  const unpin = (i: Integration) => app.confirm('Fingerabdruck entfernen', 'Danach muss das Zertifikat von einer bekannten Stelle kommen oder neu anerkannt werden.', 'Entfernen', async () => { await put(`/integrations/${i.id}/pin`, { pin: null }); await r.reload(); });
  const remove = (i: Integration) => (app.form = {
    title: `${i.name} entfernen`, text: 'Der Zugang und die Datensätze dieser Anbindung werden gelöscht. Das angebundene System bleibt unberührt.',
    fields: [{ key: 'what', label: 'Einträge und Werte aus dieser Quelle', type: 'select', value: 'keep', options: [['keep', 'behalten, als manuelle Angaben'], ['discard', 'verwerfen, soweit sie nirgends sonst stehen']] }],
    ok: 'Entfernen', danger: true, submit: async (v) => { await del(`/integrations/${i.id}${v.what === 'discard' ? '?discard=true' : ''}`); await r.reload(); },
  });
  const SIGN: Record<string, [string, string]> = { ok: ['+', 'ok'], info: ['=', 'mut'], warn: ['!', 'warn'], fail: ['−', 'dan'] };
  const ORIGIN: Record<string, string> = { schedule: 'nach Plan', manual: 'von Hand', disks: 'Disks (einmalig)' };
</script>

<section class="sec"><div class="h"><h2>Anbindungen</h2><span class="mut">{r.data?.items.length ?? ''}</span></div>
  <p class="set-n tx2">Angebundene Systeme werden nur gelesen. Abgeglichen wird erst, wenn die Prüfung bestanden ist. Sie legt nichts an, und ihr Ergebnis nennt keine Namen und Adressen.</p>
  <p class="set-n mut">Unraid-Datenträger: Disks und SMART-Werte werden nie automatisch oder regelmäßig gelesen, damit schlafende Festplatten im Ruhemodus bleiben. Abfragen erfolgen ausschließlich einmalig nach Bestätigung.</p>
  <div class="acts2">{#each r.data?.kinds ?? [] as k (k.id)}<button class="btn" onclick={() => integrationForm(k, undefined, async (id) => { await r.reload(); const i = r.data?.items.find((x) => x.id === id); if (i) check(i); })}><Icon name="plus" />{k.name}</button>{/each}</div>
</section>
{#each r.data?.items ?? [] as i (i.id)}
  {@const s = status(i)}
  <section class="sec itg"><div class="h"><h2>{i.name}</h2><span class={name(i.kind)[2]}>{kind(i.kind)}</span><span class="r {s[1]}" role="status"><b aria-hidden="true">{s[0]}</b> {s[2]}</span></div>
    <dl class="facts b">
      <dt>Adresse</dt><dd>{i.base_url}</dd>
      {#if i.passed}<dt>Abgleich</dt><dd>{i.enabled ? `alle ${plural(i.interval_min, 'Minute', 'Minuten')}` : 'nur von Hand'}{i.last_ok ? `, zuletzt ${when(i.last_ok)}` : ''}{i.enabled && i.next_run ? `, wieder ${when(i.next_run)}` : ''}</dd>{/if}
      {#if i.records}<dt>Bestand</dt><dd>{plural(i.records, 'Datensatz', 'Datensätze')}</dd>{/if}
      {#if i.tls_pin}<dt>Zertifikat</dt><dd><span class="fp">{i.tls_pin}</span> <button class="lnk" onclick={() => unpin(i)}>entfernen</button></dd>{/if}
    </dl>
    {#if i.message}<p class="b {i.state === 'error' ? 'dan' : 'warn'}">{i.message}</p>{/if}
    {#if i.report && (!i.passed || open === -i.id)}<ul class="pts">{#each i.report.points as p (p.id)}{@const g = SIGN[p.state]}<li><b class={g[1]} aria-hidden="true">{g[0]}</b><span>{p.title}</span><span class="tx2">{p.text}</span></li>{/each}</ul>
      {#if i.report.fingerprint}<div class="note warn-b"><b>Fingerabdruck des Zertifikats (SHA-256)</b><p class="fp">{i.report.fingerprint}</p><button class="btn pri" onclick={() => pin(i, i.report!.fingerprint!)}>Vergleichen und anerkennen</button></div>{/if}{/if}
    <div class="acts2">
      {#if i.passed}<button class="btn pri" disabled={!!busy[i.id] || i.running} onclick={() => sync(i)}><Icon name="arrow-back-up" />Jetzt abgleichen</button>{/if}
      {#if i.passed && i.kind === 'unraid' && app.module('disks')}<button class="btn" disabled={!!busy[i.id] || i.running} onclick={() => readDisks(i)}><Icon name="database" />Disks abfragen</button>{/if}
      <button class="btn" class:pri={!i.passed} disabled={!!busy[i.id]} onclick={() => check(i)}><Icon name="shield-lock" />Prüfen</button>
      {#if i.passed && i.report}<button class="btn" aria-expanded={open === -i.id} onclick={() => (open = open === -i.id ? null : -i.id)}>Prüfbericht</button>{/if}
      <button class="btn" onclick={() => integrationForm(r.data!.kinds.find((k) => k.id === i.kind)!, i, async (_, again) => { await r.reload(); if (again) check(i); })}><Icon name="pencil" />Bearbeiten</button>
      <button class="btn" aria-expanded={open === i.id} onclick={() => log(i)}><Icon name="history" />Protokoll</button>
      <button class="btn dng" onclick={() => remove(i)}><Icon name="trash" />Entfernen</button>
    </div>
    {#if open === i.id}<ul class="pts">{#each runs as x (x.id)}<li><b class={x.result === 'ok' ? 'ok' : x.result === 'partial' ? 'warn' : 'dan'} aria-hidden="true">{x.result === 'ok' ? '+' : x.result === 'partial' ? '!' : '−'}</b><span title={exact(x.started)}>{when(x.started)}</span><span class="tx2">{x.result === 'error' ? x.message : counts(x)}{x.result === 'partial' && x.message ? `. ${x.message}` : ''} <span class="mut">({ORIGIN[x.origin] ?? x.origin}, {((x.finished - x.started) / 1000).toLocaleString('de-DE', { maximumFractionDigits: 1 })} s)</span></span></li>{:else}<li class="mut">Noch kein Lauf.</li>{/each}</ul>{/if}
  </section>
{:else}{#if r.data}<section class="sec"><p class="set-n mut">Noch keine. Für Unraid genügt ein API-Schlüssel mit Leserechten, für UniFi ein API-Schlüssel der lokalen Integration.</p></section>{/if}{/each}
