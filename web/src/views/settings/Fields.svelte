<script lang="ts">
  import { app } from '../../lib/app.svelte';
  import { del, post, put } from '../../lib/api';
  import { filterLink } from '../../lib/filter';
  import { plural } from '../../lib/format';
  import type { CustomField, Named } from '../../lib/types';
  import Icon from '../../components/Icon.svelte';
  let { showTags = true }: { showTags?: boolean } = $props();
  const m = $derived(app.meta!);
  const TYPES: [string, string][] = [['text', 'Text'], ['number', 'Zahl'], ['date', 'Datum'], ['url', 'Adresse (URL)'], ['bool', 'ja oder nein'], ['select', 'Auswahl']];
  type Kind = 'categories' | 'tags';
  const NAME: Record<Kind, string> = { categories: 'Kategorie', tags: 'Schlagwort' };
  const label = (k: Kind, x?: Named) => (app.form = { title: x ? `${NAME[k]} umbenennen` : `${k === 'tags' ? 'Neues' : 'Neue'} ${NAME[k]}`, fields: [{ key: 'name', label: 'Name', value: x?.name, required: true }], ok: 'Speichern', submit: (v) => (x ? put(`/labels/${k}/${x.id}`, v) : post('/labels/' + k, v)) });
  const drop = (k: Kind, x: Named) => app.confirm(`${NAME[k]} löschen`, `„${x.name}“ wird bei ${plural(x.count, 'Eintrag', 'Einträgen')} entfernt. Die Einträge bleiben.`, 'Löschen', () => del(`/labels/${k}/${x.id}`));
  const field = (f?: CustomField) => (app.form = {
    title: f ? 'Feld ändern' : 'Neues Feld',
    fields: [{ key: 'name', label: 'Name', value: f?.name, required: true }, { key: 'type', label: 'Art', type: 'select', options: TYPES, value: f?.type ?? 'text', disabled: !!f }, { key: 'options', label: 'Werte der Auswahl', value: f?.options.join(', ') ?? '', hint: 'Nur bei Auswahl, mit Komma getrennt' }],
    ok: 'Speichern',
    submit: (v) => { const b = { name: v.name, type: v.type, options: v.options.split(',').map((s: string) => s.trim()).filter(Boolean) }; return f ? put('/fields/' + f.id, b) : post('/fields', b); },
  });
  const dropField = (f: CustomField) => app.confirm('Feld löschen', `„${f.name}“ wird mit den Werten von ${plural(f.count, 'Eintrag', 'Einträgen')} gelöscht.`, 'Löschen', () => del('/fields/' + f.id));
</script>

{#snippet labels(k: Kind, list: Named[], key: string, title: string, none: string)}
  <section class="sec"><div class="h"><h2>{title}</h2><span class="mut">{list.length}</span><button class="r lnk" onclick={() => label(k)}>Hinzufügen</button></div>
    {#each list as x (x.id)}<div class="or"><div><b>{x.name}</b></div><div class="oc"><a class="lnk" href={filterLink(key, x.name)}>{plural(x.count, 'Eintrag', 'Einträge')}</a><button class="tool" onclick={() => label(k, x)} aria-label="{x.name} umbenennen" title="Umbenennen"><Icon name="pencil" /></button><button class="tool" onclick={() => drop(k, x)} aria-label="{x.name} löschen" title="Löschen"><Icon name="trash" /></button></div></div>{:else}<p class="set-n mut">{none}</p>{/each}</section>
{/snippet}
{@render labels('categories', m.categories, 'kategorie', 'Kategorien', 'Noch keine. Sie entstehen auch beim Bearbeiten eines Eintrags.')}
{#if showTags}{@render labels('tags', m.tags, 'tag', 'Schlagwörter', 'Noch keine.')}{/if}
<section class="sec"><div class="h"><h2>Eigene Felder</h2><span class="mut">{m.fields.length}</span><button class="r lnk" onclick={() => field()}>Hinzufügen</button></div>
  {#each m.fields as f (f.id)}<div class="or"><div><b>{f.name}</b><p>{TYPES.find((t) => t[0] === f.type)?.[1]}{f.options.length ? ': ' + f.options.join(', ') : ''}</p></div><div class="oc"><span class="mut">{plural(f.count, 'Wert', 'Werte')}</span><button class="tool" onclick={() => field(f)} aria-label="{f.name} ändern" title="Ändern"><Icon name="pencil" /></button><button class="tool" onclick={() => dropField(f)} aria-label="{f.name} löschen" title="Löschen"><Icon name="trash" /></button></div></div>{:else}<p class="set-n mut">Noch keine. Zum Beispiel Kaufdatum oder Garantie.</p>{/each}</section>
