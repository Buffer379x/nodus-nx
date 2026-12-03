<script lang="ts">
  import { splitIp } from '../lib/format';
  let { ip }: { ip: string | null | undefined } = $props();
  const p = $derived(ip ? splitIp(ip) : null);
</script>
{#if p}<span class="ip"><i>{p[0]}</i><b>{p[1]}</b></span>{:else}<span class="zero" title="ohne Adresse">–</span>{/if}
