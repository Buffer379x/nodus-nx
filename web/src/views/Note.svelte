<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { app, resource } from '../lib/app.svelte';
  import { ApiError, del, get, put } from '../lib/api';
  import { exact, KIND_ICON } from '../lib/format';
  import { toggleLine } from '../lib/md';
  import { row } from '../lib/rows.svelte';
  import type { PageInfo, Ref } from '../lib/types';
  import Icon from '../components/Icon.svelte';
  import Markdown from '../components/Markdown.svelte';
  import Page from '../components/Page.svelte';
  import Missing from './Missing.svelte';

  let { id }: { id: number } = $props();
  type Full = PageInfo & { body: string };
  const r = resource<Full>(() => '/pages/' + id);
  const d = $derived(r.data);
  let editing = $state(false), title = $state(''), body = $state(''), base = $state(0), error = $state(''), busy = $state(false), side = $state(true), area = $state<HTMLTextAreaElement>();
  const dirty = $derived(editing && !!d && (title !== d.title || body !== d.body));
  // Wer mitten im Schreiben wegklickt, findet den Text wieder.
  const draft = $derived('seite-' + id);
  $effect(() => { if (dirty) sessionStorage.setItem(draft, JSON.stringify({ title, body, base })); });
  const forget = () => sessionStorage.removeItem(draft);
  async function edit() {
    if (!d) return;
    title = d.title; body = d.body; base = d.updated_at; error = ''; editing = true;
    const s = sessionStorage.getItem(draft);
    if (s) { const x = JSON.parse(s); title = x.title; body = x.body; base = x.base; error = 'Das ist dein noch nicht gespeicherter Stand.'; }
    await tick();
    area?.focus();
  }
  // Frisch angelegte Seiten öffnen sich zum Schreiben.
  $effect(() => { if (d && app.route.query.get('bearbeiten') === '1') untrack(() => { if (!editing) edit(); }); });
  async function save() {
    if (busy) return;
    busy = true; error = '';
    try { await put('/pages/' + id, { title, body, updated_at: base }); editing = false; forget(); app.say('Seite gespeichert'); if (app.route.query.get('bearbeiten')) app.go('seiten/' + id); await app.refresh(); } catch (e) { error = (e as ApiError).message; }
    busy = false;
  }
  function stop() {
    const leave = async () => { editing = false; forget(); if (app.route.query.get('bearbeiten')) app.go('seiten/' + id); };
    if (dirty) app.confirm('Änderungen verwerfen', 'Der geänderte Text geht verloren.', 'Verwerfen', leave); else leave();
  }
  const check = (line: number) => app.run(() => put('/pages/' + id, { title: d!.title, body: toggleLine(d!.body, line), updated_at: d!.updated_at }));
  const remove = () => app.confirm('Seite löschen', `„${d!.title}“ wird endgültig gelöscht.`, 'Löschen', async () => { const t = d!.title; await del('/pages/' + id); app.say(`${t} gelöscht`); app.go('seiten'); });
  function put_(before: string, after = '') {
    if (!area) return;
    const a = area.selectionStart, b = area.selectionEnd, pick = body.slice(a, b);
    body = body.slice(0, a) + before + pick + after + body.slice(b);
    tick().then(() => { area!.focus(); area!.setSelectionRange(a + before.length, a + before.length + pick.length); });
  }
  async function device() {
    const list = await app.run(() => get<{ rows: Ref[] }>('/entities?sort=name'));
    if (!list) return;
    const label = (x: Ref) => (x.ip ? `${x.name} (${x.ip})` : x.name);
    app.form = { title: 'Gerät verlinken', text: 'Der Link zeigt auf den Eintrag und bleibt gültig, wenn sich Name oder Adresse ändern.', fields: [{ key: 'e', label: 'Gerät', required: true, list: list.rows.map(label) }], ok: 'Einfügen', submit: async (v) => {
      const x = list.rows.find((o) => label(o) === v.e) ?? list.rows.find((o) => o.name === v.e);
      if (!x) throw new Error('Bitte einen Eintrag aus der Liste wählen.');
      setTimeout(() => put_(`[${x.name.replace(/[[\]]/g, '')}](#/geraet/${x.id})`));
    } };
  }
  function key(e: KeyboardEvent) {
    if (editing && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') { e.preventDefault(); save(); }
    if (!editing && e.key === 'o' && !e.ctrlKey && !e.metaKey && !app.form && !app.layer && !(e.target as HTMLElement).matches('input,textarea,select')) { e.preventDefault(); edit(); }
  }
  const guard = (e: BeforeUnloadEvent) => { if (dirty) e.preventDefault(); };
</script>

<svelte:window onkeydown={key} onbeforeunload={guard} />

{#snippet acts()}{#if d}{#if editing}<button class="btn pri" aria-disabled={busy} onclick={save} title="Speichern (Strg S)"><Icon name="check" />Speichern</button><button class="btn" onclick={stop} title="Abbrechen"><Icon name="x" />Abbrechen</button>{:else}<button class="btn" onclick={edit}><Icon name="pencil" />Bearbeiten</button><button class="btn dng hide-s" onclick={remove}><Icon name="trash" />Löschen</button>{/if}{/if}{/snippet}

{#if r.error?.status === 404}<Missing what="Diese Seite gibt es nicht mehr." />
{:else if d}
<Page title={d.title} icon="note" crumbs={[['Module'], ['Seiten', 'seiten']]} {acts} trail={null}>
  {#if editing}
    <div class="pge" class:one={!side}>
      <div class="pge-h"><input class="inp" bind:value={title} aria-label="Titel" spellcheck="true" />
        <span class="pge-t"><button class="btn" onclick={() => put_('**', '**')} title="Fett"><b>F</b></button><button class="btn" onclick={() => put_('`', '`')} title="Code"><code>c</code></button><button class="btn" onclick={() => put_('\n- [ ] ')} title="Häkchen"><Icon name="square-check" /><span class="sr">Häkchen</span></button><button class="btn" onclick={device}><Icon name="plus" />Gerät</button><button class="btn" aria-pressed={side} onclick={() => (side = !side)}>Vorschau</button></span>
        {#if error}<p class="err" role="alert">{error}</p>{/if}</div>
      <textarea class="inp" bind:this={area} bind:value={body} aria-label="Text in Markdown" spellcheck="true" placeholder={'# Überschrift\n\nText, **fett**, `Code`, [Link](https://…)\n\n- [ ] Häkchen\n\n| Spalte | Spalte |\n|---|---|'}></textarea>
      {#if side}<div class="pge-p" aria-label="Vorschau"><Markdown src={body} /></div>{/if}
    </div>
  {:else}
  <div class="scroll devs"><div class="dev"><div class="pgb">{#if d.body.trim()}<Markdown src={d.body} {check} />{:else}<p class="mut">Noch ist nichts geschrieben. <button class="lnk" onclick={edit}>Jetzt schreiben</button></p>{/if}</div>
    <div class="rt"><section class="blk"><div class="h"><h2>Geräte</h2><span class="mut">{d.entities.length || ''}</span></div>{#each d.entities as e (e.id)}<div class="ro lk" data-row="e-{e.id}" data-href="geraet/{e.id}" use:row><span><Icon name={KIND_ICON[e.kind] ?? 'puzzle'} /> <a class="lnk" href="#/geraet/{e.id}" tabindex="-1">{e.name}</a></span><span class="r mut">{e.ip ?? ''}</span></div>{:else}<p class="b mut">Keine verlinkt. Ein Link auf ein Gerät im Text erscheint hier und auf dessen Seite.</p>{/each}</section>
    <section class="blk"><div class="h"><h2>Stand</h2></div><dl class="facts b"><dt>Angelegt</dt><dd>{exact(d.created_at)}</dd><dt>Geändert</dt><dd>{exact(d.updated_at)}</dd></dl></section></div></div></div>
  {/if}
</Page>
{:else}<Page title="…" icon="note"><p class="load">{r.error?.message ?? 'Wird geladen …'}</p></Page>{/if}
