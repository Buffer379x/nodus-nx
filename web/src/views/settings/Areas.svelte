<script lang="ts">
  import { app } from '../../lib/app.svelte';
  import { del, put } from '../../lib/api';
  import { PALETTE } from '../../lib/format';
  import { networkForm, rangeForm } from '../../lib/forms';
  import type { Network, Range } from '../../lib/types';
  import Icon from '../../components/Icon.svelte';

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
</script>

<section class="sec">
  <div class="h">
    <h2>VLANs</h2>
    <span class="mut">{m.networks.length}</span>
    <button class="r btn pri" onclick={() => networkForm()}><Icon name="plus" />Hinzufügen</button>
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
                <button class="tool" onclick={() => networkForm(n)} aria-label="VLAN {n.name} bearbeiten" title="Bearbeiten"><Icon name="pencil" /></button>
                <button class="tool" onclick={() => dropNet(n)} aria-label="VLAN {n.name} entfernen" title="Entfernen"><Icon name="trash" /></button>
              </div>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {:else}
    <p class="set-n mut">Noch keine VLANs angelegt.</p>
  {/if}
</section>

{#each m.networks as n (n.id)}
  <section class="sec">
    <div class="h">
      <h2>Adressbereiche · {n.vlan ? `VLAN ${n.vlan} ` : ''}{n.name}</h2>
      <span class="mut w-m">{n.cidr}</span>
      <button class="r btn pri" onclick={() => rangeForm(n.id)}><Icon name="plus" />Hinzufügen</button>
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
            </div>
            <div class="row-acts">
              <button class="tool" onclick={() => rangeForm(n.id, r)} aria-label="Bereich bearbeiten" title="Bearbeiten"><Icon name="pencil" /></button>
              <button class="tool" onclick={() => dropRange(n, r)} aria-label="Bereich entfernen" title="Entfernen"><Icon name="trash" /></button>
            </div>
          </div>
        </div>
      {/each}
    {:else}
      <p class="set-n mut">Noch keine Adressbereiche in diesem VLAN.</p>
    {/if}
  </section>
{/each}
