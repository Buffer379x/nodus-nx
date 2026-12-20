<script lang="ts">
  import { app } from '../../lib/app.svelte';
  import { del, post, put } from '../../lib/api';
  import { PALETTE } from '../../lib/format';
  import type { Named } from '../../lib/types';
  import Icon from '../../components/Icon.svelte';

  const m = $derived(app.meta!);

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
      `„${t.name}“ wird bei ${t.count} ${t.count === 1 ? 'Eintrag' : 'Einträgen'} entfernt. Die Einträge bleiben erhalten.`,
      'Löschen',
      () => del(`/labels/tags/${t.id}`),
    );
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
