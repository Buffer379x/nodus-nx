<script lang="ts">
  import { app } from '../../lib/app.svelte';
  import { del, post, put } from '../../lib/api';
  import { filterLink } from '../../lib/filter';
  import { PALETTE, plural } from '../../lib/format';
  import { networkForm, rangeForm } from '../../lib/forms';
  import type { Named, Network, Range } from '../../lib/types';
  import Icon from '../../components/Icon.svelte';
  import Fields from './Fields.svelte';

  const m = $derived(app.meta!);

  const dropNet = (n: Network) =>
    app.confirm(
      'Netz entfernen',
      `„${n.name}“ (${n.cidr}) wird mit seinen Adressbereichen entfernt. Eingetragene Geräte und Adressen bleiben erhalten.`,
      'Entfernen',
      () => del('/networks/' + n.id),
    );

  const dropRange = (n: Network, r: Range) =>
    app.run(() => del(`/networks/${n.id}/ranges/${r.id}`), 'Adressbereich entfernt');

  const setRangeColor = (n: Network, r: Range, color: number) =>
    app.run(
      () =>
        put(`/networks/${n.id}/ranges/${r.id}`, {
          from: r.from,
          to: r.to !== r.from ? r.to : '',
          type: r.type,
          label: r.label ?? '',
          color,
        }),
      `Farbe für „${r.label || (r.type === 'dhcp' ? 'DHCP' : 'Bereich')}“ geändert`,
    );

  const tagForm = (t?: Named) =>
    (app.form = {
      title: t ? `Tag „${t.name}“ bearbeiten` : 'Neuer Tag',
      fields: [
        { key: 'name', label: 'Name', value: t?.name, required: true },
        {
          key: 'color',
          label: 'Farbe',
          type: 'select',
          value: t?.color != null ? String(t.color) : '',
          options: [['', 'ohne Farbe'], ...PALETTE.map((lbl, i): [string, string] => [String(i), lbl])],
        },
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
</script>

<section class="sec">
  <div class="h">
    <h2>Netze (VLANs)</h2>
    <span class="mut">{m.networks.length}</span>
    <button class="r btn pri" onclick={() => networkForm()}><Icon name="plus" />Netz</button>
  </div>
  {#if m.networks.length}
    <table>
      <colgroup><col style:width="10ch" /><col /><col class="w-m" style:width="20ch" /><col class="w-m" style:width="14ch" /><col style:width="84px" /></colgroup>
      <thead><tr><th>VLAN</th><th>Name</th><th class="w-m">Präfix</th><th class="w-m">Gateway</th><th class="n"><span class="sr">Aktionen</span></th></tr></thead>
      <tbody>
        {#each m.networks as n (n.id)}
          <tr>
            <td class="mut mono">{n.vlan ? `VLAN ${n.vlan}` : '–'}</td>
            <td><a href="#/netz/{n.id}"><b>{n.name}</b></a></td>
            <td class="w-m mono mut">{n.cidr}</td>
            <td class="w-m mono mut">{n.gateway ?? '–'}</td>
            <td class="n acts-td">
              <div class="row-acts">
                <button class="tool" onclick={() => networkForm(n)} aria-label="Netz {n.name} bearbeiten" title="Bearbeiten"><Icon name="pencil" /></button>
                <button class="tool" onclick={() => dropNet(n)} aria-label="Netz {n.name} entfernen" title="Entfernen"><Icon name="trash" /></button>
              </div>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {:else}
    <p class="set-n mut">Noch keine Netze angelegt.</p>
  {/if}
</section>

{#each m.networks as n (n.id)}
  <section class="sec">
    <div class="h">
      <h2>Adressbereiche · {n.vlan ? `VLAN ${n.vlan} ` : ''}{n.name}</h2>
      <span class="mut w-m">{n.cidr}</span>
      <button class="r btn" onclick={() => rangeForm(n.id)}><Icon name="plus" />Bereich</button>
    </div>
    {#if n.ranges.length}
      {#each n.ranges as r (r.id)}
        <div class="or area-or">
          <div>
            <b>
              <span class="tag-chip" data-c={r.color != null ? String(r.color) : undefined}>
                <i></i>{r.label || (r.type === 'dhcp' ? 'DHCP' : 'Reserviert')}
              </span>
              {#if r.type === 'dhcp'}<span class="kind-pill">DHCP</span>{/if}
            </b>
            <p class="mono mut">{r.from}{r.to !== r.from ? ` – ${r.to}` : ''}</p>
          </div>
          <div class="oc">
            <div class="color-dots" role="group" aria-label="Farbe für {r.label || r.from}">
              {#each PALETTE as lbl, i}
                <button class="cdot" data-c={String(i)} aria-pressed={r.color === i} title={lbl} aria-label="{r.label || r.from}: {lbl}" onclick={() => setRangeColor(n, r, i)}></button>
              {/each}
              <span class="mut">{r.color != null ? PALETTE[r.color] : 'ohne'}</span>
            </div>
            <div class="row-acts">
              <button class="tool" onclick={() => rangeForm(n.id, r)} aria-label="Bereich bearbeiten" title="Bearbeiten"><Icon name="pencil" /></button>
              <button class="tool" onclick={() => dropRange(n, r)} aria-label="Bereich entfernen" title="Entfernen"><Icon name="trash" /></button>
            </div>
          </div>
        </div>
      {/each}
    {:else}
      <p class="set-n mut">Noch keine Adressbereiche in diesem Netz.</p>
    {/if}
  </section>
{/each}

<section class="sec">
  <div class="h">
    <h2>Tags</h2>
    <span class="mut">{m.tags.length}</span>
    <button class="r btn pri" onclick={() => tagForm()}><Icon name="plus" />Tag</button>
  </div>
  {#if m.tags.length}
    <div class="tag-grid">
      {#each m.tags as t (t.id)}
        <div class="tag-card">
          <div class="tag-card-h">
            <a class="tag-chip" data-c={t.color != null ? String(t.color) : undefined} href={filterLink('tag', t.name)}><i></i>{t.name}</a>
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
            <span class="mut">{t.color != null ? PALETTE[t.color] : 'ohne'}</span>
          </div>
        </div>
      {/each}
    </div>
  {:else}
    <p class="set-n mut">Noch keine Tags angelegt.</p>
  {/if}
</section>

<Fields showTags={false} />
