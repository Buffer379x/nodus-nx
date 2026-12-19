<script lang="ts">
  import { app, resource } from '../lib/app.svelte';
  import { CELL, num4, isV4, SOURCE } from '../lib/format';
  import { row } from '../lib/rows.svelte';
  import type { AssignedOverview } from '../lib/types';
  import Ip from '../components/Ip.svelte';
  import Page from '../components/Page.svelte';

  type Item = AssignedOverview['items'][number];

  const r = resource<AssignedOverview>(() => '/networks/assigned');
  let query = $state('');

  const tagMap = $derived(new Map((app.meta?.tags ?? []).map((t) => [t.id, t])));

  const filtered = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const list = r.data?.items ?? [];
    if (!q) return list;
    return list.filter((it) => {
      const names = (it.tags ?? []).map((id) => tagMap.get(id)?.name ?? '').join(' ');
      return [it.ip, it.network_name, it.vlan ? `vlan ${it.vlan}` : '', it.entity.name, it.hostname ?? '', names]
        .join(' ')
        .toLowerCase()
        .includes(q);
    });
  });

  const barWeight = (from: string, to: string) =>
    isV4(from) && isV4(to) ? Math.max(1, num4(to) - num4(from) + 1) : 10;

  const restWeight = (n: AssignedOverview['networks'][number]) => {
    if (n.free === null) return 0;
    const total = Math.max(1, n.assigned + n.free);
    const covered = n.areas.reduce((sum, a) => sum + barWeight(a.from, a.to), 0);
    return Math.max(0, total - covered);
  };

  function statusLabel(it: Item) {
    if (it.cell === 'conflict') return ['dan', '! Konflikt'];
    if (it.deviates) return ['warn', '≠ abweichend'];
    if (it.state === 'documented') return ['mut', 'eingetragen'];
    const s = it.source ? SOURCE[it.source]?.[0] ?? it.source : '';
    return ['ok', s ? `✓ ${s}` : CELL[it.state] ?? it.state];
  }

  const show = (it: Item) => app.openEntity(it.entity.id, { ip: it.ip, networkId: it.network_id });
  /** Enter und Leertaste auf der fokussierten Zeile öffnen das Detailfenster. */
  function key(e: KeyboardEvent, it: Item) {
    if (e.target !== e.currentTarget || (e.key !== 'Enter' && e.key !== ' ')) return;
    e.preventDefault();
    show(it);
  }
</script>

<Page title="Dashboard" icon="list-details" crumbs={[]} trail={null}>
  <div class="scroll"><div class="pad">
    {#if !r.data}
      <p class="load">{r.error?.message ?? 'Wird geladen …'}</p>
    {:else if !r.data.networks.length}
      <div class="empty">
        <p><b>Noch keine VLANs angelegt.</b> VLANs und Adressbereiche legst du in den Einstellungen an, danach ordnet Nodus.nx jede Adresse automatisch zu.</p>
        <p><a class="lnk" href="#/einstellungen/vlans">Einstellungen → VLANs</a></p>
      </div>
    {:else}
      <div class="nm-cards">
        {#each r.data.networks as n (n.id)}
          <a class="nm-card" href="#/netz/{n.id}">
            <div class="nm-top">
              <strong>{n.name}</strong>
              <span class="mut">{n.vlan ? `VLAN ${n.vlan}` : n.cidr.includes(':') ? 'IPv6' : 'Subnetz'}</span>
            </div>
            <div class="mono mut">{n.cidr}</div>
            <div class="nm-bar">
              {#if n.areas.length}
                {#each n.areas as a (a.id)}
                  <span data-c={a.color != null ? String(a.color) : undefined} style:--w={barWeight(a.from, a.to)}></span>
                {/each}
                {#if n.free !== null && restWeight(n) > 0}
                  <span class="nm-rest" style:--w={restWeight(n)}></span>
                {/if}
              {:else if n.free !== null}
                {#if n.assigned > 0}
                  <span style:--w={n.assigned}></span>
                {/if}
                {#if n.free > 0}
                  <span class="nm-rest" style:--w={n.free}></span>
                {/if}
              {:else if n.assigned > 0}
                <span style:--w={1}></span>
              {/if}
            </div>
            <div class="nm-foot">
              <span>{n.assigned} vergeben{n.free !== null ? ` · ${n.free} nicht beobachtet` : ''}</span>
              <span class={n.review ? 'dan' : 'mut'}>{n.review ? `${n.review} offen` : '✓ aktuell'}</span>
            </div>
          </a>
        {/each}
      </div>

      <section class="sec">
        <div class="sec-sub-bar">
          <div><b>Vergebene IP-Adressen</b> <span class="mut">{filtered.length}</span></div>
          <input class="inp" id="allNetSearch" type="search" placeholder="IP, Gerät, Hostname, VLAN …" bind:value={query} aria-label="Vergebene IP-Adressen filtern" />
        </div>
        {#if filtered.length}
          <div class="mx">
            <table>
              <colgroup>
                <col style:width="17ch" />
                <col class="w-m" style:width="17ch" />
                <col />
                <col class="w-m" style:width="24ch" />
                <col class="w-m" style:width="15ch" />
                <col style:width="14ch" />
              </colgroup>
              <thead>
                <tr>
                  <th>IP</th>
                  <th class="w-m">VLAN</th>
                  <th>Gerät</th>
                  <th class="w-m">Tags</th>
                  <th class="w-m">Hostname</th>
                  <th class="n">Status</th>
                </tr>
              </thead>
              <tbody>
                {#each filtered as it (it.address_id)}
                  {@const st = statusLabel(it)}
                  {@const tags = (it.tags ?? []).map((id) => tagMap.get(id)).filter((x) => !!x)}
                  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
                  <tr class="ip-row" data-row="all-{it.address_id}" data-ip={it.ip} data-c={it.area_color != null ? String(it.area_color) : undefined} use:row onclick={() => show(it)} onkeydown={(e) => key(e, it)}>
                    <td><Ip ip={it.ip} /></td>
                    <td class="w-m"><a class="net-pill" href="#/netz/{it.network_id}" onclick={(e) => e.stopPropagation()}>{it.vlan ? `${it.vlan} · ` : ''}{it.network_name}</a></td>
                    <td><a href="#/geraet/{it.entity.id}" tabindex="-1" onclick={(e) => e.preventDefault()}>{it.entity.name}</a></td>
                    <td class="w-m tag-td">{#if tags.length}<span class="tag-cell">{#each tags as t (t.id)}<span class="tag-chip" data-c={t.color != null ? String(t.color) : undefined}><i></i>{t.name}</span>{/each}</span>{:else}<span class="mut">–</span>{/if}</td>
                    <td class="w-m mut mono">{it.hostname ?? '–'}</td>
                    <td class="n {st[0]}">{st[1]}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {:else}
          <p class="set-n mut">{query.trim() ? 'Keine vergebenen Adressen für diesen Filter.' : 'Noch keine IP-Adressen vergeben.'}</p>
        {/if}
      </section>
    {/if}
  </div></div>
</Page>
