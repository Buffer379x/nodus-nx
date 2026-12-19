<script lang="ts">
  import { app } from '../../lib/app.svelte';
  import { del, post, put } from '../../lib/api';
  import { PALETTE, plural } from '../../lib/format';
  import type { CustomField, Named } from '../../lib/types';
  import Icon from '../../components/Icon.svelte';

  const m = $derived(app.meta!);
  const TYPES: [string, string][] = [['text', 'Text'], ['number', 'Zahl'], ['date', 'Datum'], ['url', 'Adresse (URL)'], ['bool', 'ja oder nein'], ['select', 'Auswahl']];

  const tagForm = (t?: Named) =>
    (app.form = {
      title: t ? `Tag „${t.name}“ bearbeiten` : 'Neuer Tag',
      fields: [
        { key: 'name', label: 'Name', value: t?.name, required: true },
        { key: 'color', label: 'Farbe', type: 'color', value: t?.color != null ? String(t.color) : '' },
      ],
      ok: 'Speichern',
      submit: (v) => {
        const body = { name: v.name, color: v.color === '' ? null : +v.color };
        return t ? put(`/labels/tags/${t.id}`, body) : post('/labels/tags', body);
      },
    });

  const setTagColor = (t: Named, color: number) =>
    app.run(() => put(`/labels/tags/${t.id}`, { name: t.name, color }), `Farbe für Tag „${t.name}“ geändert`);

  const dropTag = (t: Named) =>
    app.confirm(
      'Tag löschen',
      `„${t.name}“ wird bei ${plural(t.count, 'Eintrag', 'Einträgen')} entfernt. Die Einträge bleiben erhalten.`,
      'Löschen',
      () => del(`/labels/tags/${t.id}`),
    );

  const catForm = (x?: Named) =>
    (app.form = {
      title: x ? 'Kategorie umbenennen' : 'Neue Kategorie',
      fields: [{ key: 'name', label: 'Name', value: x?.name, required: true }],
      ok: 'Speichern',
      submit: (v) => (x ? put(`/labels/categories/${x.id}`, v) : post('/labels/categories', v)),
    });

  const dropCat = (x: Named) =>
    app.confirm('Kategorie löschen', `„${x.name}“ wird bei ${plural(x.count, 'Eintrag', 'Einträgen')} entfernt. Die Einträge bleiben.`, 'Löschen', () => del(`/labels/categories/${x.id}`));

  const field = (f?: CustomField) =>
    (app.form = {
      title: f ? 'Feld ändern' : 'Neues Feld',
      fields: [
        { key: 'name', label: 'Name', value: f?.name, required: true },
        { key: 'type', label: 'Art', type: 'select', options: TYPES, value: f?.type ?? 'text', disabled: !!f },
        { key: 'options', label: 'Werte der Auswahl', value: f?.options.join(', ') ?? '', hint: 'Nur bei Auswahl, mit Komma getrennt' },
      ],
      ok: 'Speichern',
      submit: (v) => {
        const b = { name: v.name, type: v.type, options: v.options.split(',').map((s: string) => s.trim()).filter(Boolean) };
        return f ? put('/fields/' + f.id, b) : post('/fields', b);
      },
    });

  const dropField = (f: CustomField) =>
    app.confirm('Feld löschen', `„${f.name}“ wird mit den Werten von ${plural(f.count, 'Eintrag', 'Einträgen')} gelöscht.`, 'Löschen', () => del('/fields/' + f.id));
</script>

<section class="sec">
  <div class="h">
    <h2>Tags</h2>
    <span class="mut">{m.tags.length}</span>
    <button class="r btn pri" onclick={() => tagForm()}><Icon name="plus" />Hinzufügen</button>
  </div>
  {#if m.tags.length}
    <div class="tag-grid">
      {#each m.tags as t (t.id)}
        <div class="tag-card">
          <div class="tag-card-h">
            <span class="tag-chip" data-c={t.color != null ? String(t.color) : undefined}><i></i>{t.name}</span>
            <div class="row-acts">
              <span class="mut">{t.count}×</span>
              <button class="tool" onclick={() => tagForm(t)} aria-label="Tag {t.name} bearbeiten" title="Bearbeiten"><Icon name="pencil" /></button>
              <button class="tool" onclick={() => dropTag(t)} aria-label="Tag {t.name} löschen" title="Löschen"><Icon name="trash" /></button>
            </div>
          </div>
          <div class="color-dots" role="group" aria-label="Farbe für Tag {t.name}">
            {#each PALETTE as lbl, i}
              <button class="cdot" data-c={String(i)} aria-pressed={t.color === i} title={lbl} aria-label="Tag {t.name}: {lbl}" onclick={() => setTagColor(t, i)}></button>
            {/each}
          </div>
        </div>
      {/each}
    </div>
  {:else}
    <p class="set-n mut">Noch keine Tags angelegt.</p>
  {/if}
</section>

<section class="sec">
  <div class="h">
    <h2>Kategorien</h2>
    <span class="mut">{m.categories.length}</span>
    <button class="r btn pri" onclick={() => catForm()}><Icon name="plus" />Hinzufügen</button>
  </div>
  {#each m.categories as x (x.id)}
    <div class="or">
      <div><b>{x.name}</b></div>
      <div class="oc">
        <span class="mut">{plural(x.count, 'Eintrag', 'Einträge')}</span>
        <button class="tool" onclick={() => catForm(x)} aria-label="{x.name} umbenennen" title="Umbenennen"><Icon name="pencil" /></button>
        <button class="tool" onclick={() => dropCat(x)} aria-label="{x.name} löschen" title="Löschen"><Icon name="trash" /></button>
      </div>
    </div>
  {:else}
    <p class="set-n mut">Noch keine. Sie entstehen auch beim Bearbeiten eines Eintrags.</p>
  {/each}
</section>

<section class="sec">
  <div class="h">
    <h2>Eigene Felder</h2>
    <span class="mut">{m.fields.length}</span>
    <button class="r btn pri" onclick={() => field()}><Icon name="plus" />Hinzufügen</button>
  </div>
  {#each m.fields as f (f.id)}
    <div class="or">
      <div>
        <b>{f.name}</b>
        <p>{TYPES.find((t) => t[0] === f.type)?.[1]}{f.options.length ? ': ' + f.options.join(', ') : ''}</p>
      </div>
      <div class="oc">
        <span class="mut">{plural(f.count, 'Wert', 'Werte')}</span>
        <button class="tool" onclick={() => field(f)} aria-label="{f.name} ändern" title="Ändern"><Icon name="pencil" /></button>
        <button class="tool" onclick={() => dropField(f)} aria-label="{f.name} löschen" title="Löschen"><Icon name="trash" /></button>
      </div>
    </div>
  {:else}
    <p class="set-n mut">Noch keine. Zum Beispiel Kaufdatum oder Garantie.</p>
  {/each}
</section>
