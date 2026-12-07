<script lang="ts">
  import { tick } from 'svelte';
  import { app, resource } from '../lib/app.svelte';
  import { del, patch } from '../lib/api';
  import { filterLink } from '../lib/filter';
  import { ASSIGN, CELL, exact, EXTRA, extra, FIELD, KIND_ICON, MEDIUM, SCOPE, SOURCE, SRC, when } from '../lib/format';
  import { moment, result, schedule } from '../lib/jobs';
  import { mergeForm, split } from '../lib/merge';
  import { row, rows } from '../lib/rows.svelte';
  import type { Detail, FieldInfo, Ref } from '../lib/types';
  import Glyph from '../components/Glyph.svelte';
  import Icon from '../components/Icon.svelte';
  import Ip from '../components/Ip.svelte';
  import Page from '../components/Page.svelte';
  import Status from '../components/Status.svelte';
  import Missing from './Missing.svelte';

  let { id }: { id: number } = $props();
  const r = resource<Detail>(() => '/entities/' + id);
  const d = $derived(r.data), e = $derived(r.data?.entity), m = $derived(app.meta!);
  let editing = $state<string | null>(null), draft = $state(''), empty = $state(false), all = $state(true);
  const LEVEL: Record<string, string> = { new: 'eigener Eintrag', kept: 'eigener Eintrag', manual: '', certain: 'sicher', high: 'sehr wahrscheinlich', medium: 'wahrscheinlich' };
  const SHOWN = ['name', 'kind', 'category', 'hostname', 'host', 'vendor', 'model', 'os', 'location', 'url', 'image', 'netmode', 'ports'];
  const TEXT = new Set(['name', 'hostname', 'vendor', 'model', 'os', 'location', 'url', 'image', 'netmode', 'ports', 'category']);
  const fields = $derived.by((): FieldInfo[] => {
    const have = new Map(d?.fields.map((f) => [f.field, f]));
    const guest = e?.kind === 'container' || e?.kind === 'vm';
    return SHOWN.filter((k) => have.get(k)?.value != null || (empty && (guest || !['image', 'netmode', 'ports'].includes(k)))).map((k) => have.get(k) ?? { field: k, value: null, from: null, values: {}, set_at: null });
  });
  const guests = $derived(d?.children.filter((x) => x.kind !== 'disk') ?? []), disks = $derived(d?.children.filter((x) => x.kind === 'disk') ?? []);
  const label = (k: string) => (k === 'host' && e?.kind === 'disk' ? 'Eingebaut in' : FIELD[k]);
  const diffs = $derived(fields.filter((f) => Object.entries(f.values).some(([s, v]) => s !== f.from && v !== f.value)).length);
  const net = (n: number | null) => m.networks.find((x) => x.id === n);
  async function edit(f: FieldInfo) {
    if (!TEXT.has(f.field)) { app.entityForm = { id }; return; }
    editing = f.field; draft = f.value ?? '';
    await tick();
    document.querySelector<HTMLInputElement>('.bl input')?.select();
  }
  async function commit(f: FieldInfo, back = true) {
    if (editing !== f.field) return;
    const v = draft.trim();
    editing = null;
    if (v !== (f.value ?? '')) await app.run(() => patch('/entities/' + id, { set: { [f.field]: v || null } }), `${FIELD[f.field]} ${v ? 'festgelegt' : 'aufgehoben'}`);
    if (back) { await tick(); rows.select(document.querySelector<HTMLElement>(`[data-row="f-${f.field}"]`)); }
  }
  const undo = (f: FieldInfo) => app.run(() => patch('/entities/' + id, { set: { [f.field]: null } }), `${FIELD[f.field]}: manueller Wert aufgehoben`);
  const sources = (f: FieldInfo) => Object.keys(f.values).filter((s) => s !== f.from);
  const archive = (on: boolean) => app.run(() => patch('/entities/' + id, { archived: on }), on ? `${e!.name} archiviert` : `${e!.name} aus dem Archiv geholt`);
  const remove = () => app.confirm('Endgültig löschen', `„${e!.name}“ wird mit allen Angaben gelöscht. Der Verlauf bleibt. Archivieren ist der umkehrbare Weg.`, 'Endgültig löschen', async () => { const n = e!.name; await del('/entities/' + id); app.say(`${n} gelöscht`); app.go('inventar'); });
  const crumbs = $derived.by((): [string, string?][] => {
    if (!d || !e) return [];
    if (d.host) return [['Hosts'], [d.host.name, 'geraet/' + d.host.id]];
    const n = net(d.row.network);
    return e.kind === 'server' ? [['Hosts']] : n ? [['Netze'], [n.name, 'netz/' + n.id]] : [['Inventar', 'inventar']];
  });
  function key(ev: KeyboardEvent) {
    if (ev.key !== 'o' || ev.ctrlKey || (ev.target as HTMLElement).matches('input,textarea,select') || app.form || app.entityForm || app.layer) return;
    const k = rows.current()?.dataset.row?.slice(2), f = fields.find((x) => x.field === k) ?? fields[0];
    if (f) { ev.preventDefault(); edit(f); }
  }
</script>

<svelte:window onkeydown={key} />

{#snippet acts()}
  {#if e}
    {#if e.url}<a class="btn" href={e.url} target="_blank" rel="noopener noreferrer"><Icon name="external-link" /><span class="sr">Weboberfläche</span><span class="w-m">{e.url.replace(/^https?:\/\//, '')}</span></a>{/if}
    <button class="btn" onclick={() => (app.entityForm = { id })}><Icon name="pencil" />Bearbeiten</button>
    {#if e.archived_at}<button class="btn hide-s" onclick={() => archive(false)}><Icon name="arrow-back-up" />Aus dem Archiv</button><button class="btn dng hide-s" onclick={remove}><Icon name="trash" />Löschen</button>{:else}<button class="btn hide-s" onclick={() => mergeForm(e)}><Icon name="git-compare" /><span class="w-m">Zusammenführen</span></button><button class="btn hide-s" onclick={() => archive(true)}><Icon name="archive" />Archivieren</button>{/if}
  {/if}
{/snippet}
{#snippet refs(l: Ref[])}<table><colgroup><col style:width="18ch" /><col /><col style:width="5ch" /></colgroup><tbody>{#each l as x (x.id)}<tr data-row="k-{x.id}" data-href="geraet/{x.id}" data-ip={x.ip} use:row><td><Ip ip={x.ip} /></td><td><a href="#/geraet/{x.id}" tabindex="-1">{x.name}</a></td><td class="st-s" title={x.status_name}><Status status={x.status} name={x.status_name} archived={x.archived} /></td></tr>{/each}</tbody></table>{/snippet}

{#if r.error?.status === 404}<Missing what="Diesen Eintrag gibt es nicht mehr." />
{:else if d && e}
<Page title={e.name} icon={KIND_ICON[e.kind] ?? 'puzzle'} {crumbs} {acts} trail={{ entity: id, children: d.children.length > 0, title: e.name }}>
  <div class="scroll devs" data-main-ip={d.row.ip}>
    <div class="kv1">
      <span><Status status={d.row.status} name={d.row.status_name} archived={d.row.archived} /></span><span><i>Art</i>{m.kinds.find((k) => k.id === e.kind)?.name}</span>
      {#if d.row.ip}<span><i>Adresse</i><button class="lnkb" onclick={() => app.copy(d.row.ip!)} title="IP kopieren"><Ip ip={d.row.ip} /></button></span>{/if}
      <span><i>Quellen</i>{#each SRC.filter((s) => e.sources.includes(s)) as s, i}{i ? ', ' : ''}<span class={SOURCE[s][2]}>{SOURCE[s][0]}</span>{/each}</span>
      <span><i>angelegt</i>{exact(e.created_at)}</span>
      {#if e.tags.length}<span>{#each e.tags as t}{@const n = m.tags.find((x) => x.id === t)?.name ?? ''}<a class="tag" href={filterLink('tag', n)}>{n}</a>{' '}{/each}</span>{/if}
    </div>
    {#each d.conflicts as c}<div class="note {c.error ? 'dan-b' : 'warn-b'}">{#if c.error}<b class="dan">! {c.ip} doppelt belegt</b>{:else}<b class="warn">? {c.ip} prüfen</b>{/if}<br />{c.reason} Auch {#each c.others as o, i}{i ? ', ' : ''}<a class="lnk" href="#/geraet/{o.id}">{o.name}</a>{/each}. <a class="lnk" href="#/netz/{c.network}?ip={c.ip}">Im Netz zeigen</a></div>{/each}
    <div class="dev"><div>
      <section class="blk"><div class="h"><h2>Werte</h2><span class="mut">{diffs ? `bei ${diffs} widersprechen sich Quellen` : ''}</span><button class="r lnk" onclick={() => (empty = !empty)}>{empty ? 'Leere ausblenden' : 'Leere Felder zeigen'}</button></div>
        <div>{#each fields as f (f.field)}
          <div class="ro bl eff" data-row="f-{f.field}" use:row>
            <span class="src {f.from ? SOURCE[f.from][2] : 'none'}">{f.from ? SOURCE[f.from][0] : 'kein Wert'}</span><span class="fld">{label(f.field)}</span><span class="sg ok" aria-hidden="true">{f.from ? '+' : ''}</span>
            {#if editing === f.field}<span class="val"><input bind:value={draft} aria-label={FIELD[f.field]} list={f.field === 'category' ? 'cats' : undefined} spellcheck="false" onkeydown={(ev) => { ev.stopPropagation(); if (ev.key === 'Enter') { ev.preventDefault(); commit(f); } if (ev.key === 'Escape') { editing = null; } }} onblur={() => commit(f, false)} />{#if f.field === 'category'}<datalist id="cats">{#each m.categories as c}<option value={c.name}></option>{/each}</datalist>{/if}</span>
            {:else}<span class="val">{#if f.value === null}<span class="mut">leer</span>{:else if f.field === 'host' && d.host}<a class="lnk" href="#/geraet/{d.host.id}">{f.value}</a>{:else if f.field === 'url' && e.url}<a class="lnk" href={e.url} target="_blank" rel="noopener noreferrer">{f.value}</a>{:else}{f.value}{/if}</span>{/if}
            <span class="via">{#if f.from === 'manual' && sources(f).length}<button class="mini" tabindex="-1" onclick={() => undo(f)}>aufheben</button>{/if}<button class="mini" tabindex="-1" onclick={() => edit(f)}>{f.from === 'manual' ? 'ändern' : 'festlegen'}</button>{#if f.set_at}<span title={exact(f.set_at)}>von Hand</span>{/if}</span>
          </div>
          {#if all}{#each sources(f) as s}{@const same = f.values[s] === f.value}<div class="ro bl sh {same ? 'same' : 'dif'}"><span class="src {SOURCE[s][2]}">{SOURCE[s][0]}</span><span class="fld"></span><span class="sg" aria-label={same ? 'bestätigt' : 'verdeckt'}>{same ? '=' : '−'}</span><span class="val">{f.values[s]}</span><span class="via"></span></div>{/each}{/if}
        {/each}</div>
        <div class="key"><span><b class="ok">+</b> gilt</span><span><b class="dan">−</b> anderer Wert, verdeckt</span><span><b>=</b> gleicher Wert</span>{#if d.fields.some((f) => sources(f).length)}<button class="lnk" onclick={() => (all = !all)}>{all ? 'Nur gültige Werte' : 'Alle Quellen zeigen'}</button>{/if}</div></section>
      {#if guests.length}<section class="blk"><div class="h"><h2>Läuft hier</h2><span class="mut">{guests.length}</span><button class="r lnk" onclick={() => (app.entityForm = { preset: { host: id, kind: 'container' } })}>Eintrag hinzufügen</button></div>{@render refs(guests)}</section>{/if}
      {#if disks.length}<section class="blk"><div class="h"><h2><a href="#/geraet/{id}/disk">Disks</a></h2><span class="mut">{disks.length}</span><button class="r lnk" onclick={() => (app.entityForm = { preset: { host: id, kind: 'disk' } })}>Disk hinzufügen</button></div><table><colgroup><col /><col style:width="20ch" /></colgroup><tbody>{#each disks as x (x.id)}<tr data-row="d-{x.id}" data-href="geraet/{x.id}" use:row><td><a href="#/geraet/{x.id}" tabindex="-1">{x.name}</a></td><td><Status status={x.status} name={x.status_name} archived={x.archived} /></td></tr>{/each}</tbody></table></section>{/if}
      {#if d.attached.length}<section class="blk"><div class="h"><h2>Angeschlossen</h2><span class="mut">{d.attached.length}</span></div><table><colgroup><col style:width="15ch" /><col /><col style:width="18ch" /></colgroup><tbody>{#each d.attached as x, i}<tr data-row="at-{i}" data-href="geraet/{x.entity.id}" data-ip={x.entity.ip} use:row><td class="tx2">{x.detail ?? MEDIUM[x.medium]}</td><td><a href="#/geraet/{x.entity.id}" tabindex="-1">{x.entity.name}</a></td><td><Ip ip={x.entity.ip} /></td></tr>{/each}</tbody></table></section>{/if}
    </div><div class="rt">
      <section class="blk"><div class="h"><h2>Schnittstellen</h2><span class="mut">{e.interfaces.length}</span><button class="r lnk" onclick={() => (app.entityForm = { id })}>Bearbeiten</button></div>
        {#each e.interfaces as i (i.id)}
          {#each i.addresses.length ? i.addresses : [null] as a, n}
            {@const w = a && net(a.network)}
            <div class="ro ifc" data-row="if-{i.id}-{n}" data-ip={a?.ip} data-href={w ? `netz/${w.id}?ip=${a.ip}` : undefined} use:row>
              <span class="tx2">{n ? '' : (i.name ?? MEDIUM[i.medium])}</span><span class="nw"><Ip ip={a?.ip} /></span>
              <span class="nw cut">{#if w}<a class="lnk" href="#/netz/{w.id}?ip={a.ip}" tabindex="-1">{w.vlan ? w.vlan + ' ' : ''}{w.name}</a>&ensp;{:else if a}<span class="mut">in keinem Netz</span>&ensp;{/if}{#if a}<span class="mut">{CELL[a.state]}</span>{#if a.deviates}<b class="warn" title="Die Quellen melden hier eine andere Adresse"> ~ Abweichung</b>{/if}{/if}{#if a && d.conflicts.some((c) => c.ip === a.ip && c.error)}<b class="dan"> ! Konflikt</b>{:else if a && d.conflicts.some((c) => c.ip === a.ip)}<b class="warn"> ? prüfen</b>{/if}</span>
              <span class="l2">{#if !n}<span>{i.mac ?? 'ohne MAC'}{i.mac_class === 'private' ? ' (privat)' : i.mac_class === 'virtual' ? ' (virtuell)' : ''}</span><span>{MEDIUM[i.medium]}</span>{/if}{#if a}<span>{ASSIGN[a.assignment]}</span>{#if a.scope !== 'lan'}<span>{SCOPE[a.scope]}</span>{/if}{/if}{#if !n && (i.uplink || i.uplink_detail)}<span>{#if i.uplink && d.uplinks[i.uplink]}<a class="lnk" href="#/geraet/{i.uplink}" tabindex="-1">{d.uplinks[i.uplink].name}</a>{/if}{i.uplink && i.uplink_detail ? ' / ' : ''}{i.uplink_detail ?? ''}</span>{/if}</span>
            </div>
          {/each}
        {:else}<div class="b mut">Keine eingetragen.</div>{/each}</section>
      {#if d.links.length}<section class="blk"><div class="h"><h2>Datensätze</h2><span class="mut">{d.links.length}</span></div>
        {#each d.links as l (l.id)}<div class="ro lk" data-row="l-{l.id}" use:row><span><span class={SOURCE[l.source][2]}>{l.integration}</span> {l.name}{#if !l.present}<span class="mut"> nicht mehr gemeldet</span>{/if}</span><span class="r">{#if d.links.length > 1 || e.sources.includes('manual')}<button class="lnk" onclick={() => split(id, l.name, l.id)}>Lösen</button>{/if}</span><span class="l2"><span>{LEVEL[l.level ?? ''] ?? ''}{l.reason ? (LEVEL[l.level ?? ''] ? ': ' : '') + l.reason : ''}</span><span>gesehen {when(l.last_seen)}</span>{#each Object.entries(l.extra).filter(([k]) => EXTRA[k]) as [k, v]}<span>{EXTRA[k]} {extra(k, v)}</span>{/each}</span></div>{/each}</section>{/if}
      {#if d.jobs.length}<section class="blk"><div class="h"><h2>Backup</h2><span class="mut">{d.jobs.length}</span></div>{#each d.jobs as j (j.id)}{@const s = result(j)}<div class="ro lk" data-row="j-{j.id}" data-href="backup/{j.id}" use:row><span><Glyph name={s[0]} css={s[1]} /> <a class="lnk" href="#/backup/{j.id}" tabindex="-1">{j.name}</a></span><span class="r mut">{j.runs[0] ? moment(j.runs[0].at) : ''}</span><span class="l2"><span>{s[2]}</span><span>{schedule(j)}</span></span></div>{/each}</section>{/if}
      {#if d.pages.length}<section class="blk"><div class="h"><h2>Seiten</h2><span class="mut">{d.pages.length}</span></div>{#each d.pages as x (x.id)}<div class="ro lk" data-row="s-{x.id}" data-href="seiten/{x.id}" use:row><span><Icon name="note" /> <a class="lnk" href="#/seiten/{x.id}" tabindex="-1">{x.title}</a></span><span class="r mut">{when(x.updated_at)}</span></div>{/each}</section>{/if}
      {#if e.description || m.fields.some((f) => e.custom[f.id])}<section class="blk"><div class="h"><h2>Angaben</h2></div>{#if e.description}<p class="b tx2 desc">{e.description}</p>{/if}<dl class="facts b">{#each m.fields.filter((f) => e.custom[f.id]) as f}<dt>{f.name}</dt><dd>{#if f.type === 'url'}<a class="lnk" href={e.custom[f.id]} target="_blank" rel="noopener noreferrer">{e.custom[f.id]}</a>{:else if f.type === 'date'}{e.custom[f.id].split('-').reverse().join('.')}{:else}{e.custom[f.id]}{/if}</dd>{/each}</dl></section>{/if}
    </div></div>
  </div>
</Page>
{:else}<Page title="…" icon="puzzle"><p class="load">{r.error?.message ?? 'Wird geladen …'}</p></Page>{/if}
