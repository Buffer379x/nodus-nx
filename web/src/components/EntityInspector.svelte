<script lang="ts">
  import { app } from '../lib/app.svelte';
  import { filterLink } from '../lib/filter';
  import { FLAG, flagOf, SOURCE, SRC, when } from '../lib/format';
  import type { Detail } from '../lib/types';
  import Icon from './Icon.svelte';
  import Ip from './Ip.svelte';
  import Status from './Status.svelte';
  let { d }: { d: Detail } = $props();
  const e = $derived(d.entity), m = $derived(app.meta!), f = $derived(FLAG[flagOf(d.row.flags) ?? '']);
  const fields = $derived(m.fields.filter((x) => e.custom[x.id]));
  const net = $derived(m.networks.find((n) => n.id === d.row.network));
</script>

<div class="hd"><b class="cut">{e.name}</b><button class="tool" onclick={() => app.toggleInsp()} aria-label="Inspektor schließen"><Icon name="x" /></button></div>
<div class="bd">
  {#if f}<p class={f[1]}><b>{f[0]}</b> {f[2]}</p>{/if}
  <dl>
    <dt>Status</dt><dd><Status status={d.row.status} name={d.row.status_name} archived={d.row.archived} /></dd>
    <dt>Art</dt><dd>{m.kinds.find((k) => k.id === e.kind)?.name}</dd>
    {#if d.row.category}<dt>Kategorie</dt><dd>{m.categories.find((c) => c.id === d.row.category)?.name}</dd>{/if}
    {#if d.host}<dt>Host</dt><dd><a class="lnk" href="#/geraet/{d.host.id}">{d.host.name}</a></dd>{/if}
    {#each e.interfaces.flatMap((i) => i.addresses) as a, n}<dt>{n ? '' : 'Adresse'}</dt><dd><Ip ip={a.ip} /></dd>{/each}
    {#if net}<dt>Netz</dt><dd><a class="lnk" href="#/netz/{net.id}{d.row.ip ? '?ip=' + d.row.ip : ''}">{net.vlan ? net.vlan + ' ' : ''}{net.name}</a></dd>{/if}
    {#if d.row.mac}<dt>MAC</dt><dd>{d.row.mac}</dd>{/if}
    {#if !d.host && d.row.up}<dt>Uplink</dt><dd>{d.row.up}</dd>{/if}
    {#if e.image}<dt>Image</dt><dd>{e.image}</dd>{/if}
    {#if e.vendor || e.model}<dt>Modell</dt><dd>{[e.vendor, e.model].filter(Boolean).join(' ')}</dd>{/if}
    {#if e.os}<dt>System</dt><dd>{e.os}</dd>{/if}
    {#if e.ports}<dt>Ports</dt><dd>{e.ports}</dd>{/if}
    {#if e.location}<dt>Standort</dt><dd>{e.location}</dd>{/if}
    {#if e.tags.length}<dt>Tags</dt><dd>{#each e.tags as t}{@const n = m.tags.find((x) => x.id === t)?.name ?? ''}<a class="tag" href={filterLink('tag', n)}>{n}</a>{' '}{/each}</dd>{/if}
    <dt>Gesehen</dt><dd>{when(e.last_seen)}</dd>
  </dl>
  {#if fields.length}<dl class="cf">
    {#each fields as x (x.id)}<dt>{x.name}</dt><dd>{x.type === 'date' ? e.custom[x.id].split('-').reverse().join('.') : e.custom[x.id]}</dd>{/each}
  </dl>{/if}
  <div class="acts2"><a class="btn pri" href="#/geraet/{e.id}">Öffnen</a><button class="btn" onclick={() => (app.entityForm = { id: e.id })}>Bearbeiten</button>{#if d.row.ip}<button class="btn" onclick={() => app.copy(d.row.ip!)}>IP kopieren</button>{/if}{#if e.url}<a class="btn" href={e.url} target="_blank" rel="noopener noreferrer"><Icon name="external-link" />Web</a>{/if}</div>
</div>
<div class="bd"><dl><dt>Quellen</dt><dd>{#each SRC.filter((s) => e.sources.includes(s)) as s, i}{i ? ', ' : ''}<span class={SOURCE[s][2]}>{SOURCE[s][0]}</span>{/each}</dd></dl>{#if e.description}<p class="tx2 desc">{e.description}</p>{/if}</div>
