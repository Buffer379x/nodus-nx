<script lang="ts">
  import Glyph from './Glyph.svelte';
  let { status, name, archived = false }: { status: string; name: string; archived?: boolean } = $props();
</script>
<span class="st {status}"><Glyph name={archived ? 'unknown' : status} /><span>{name}</span></span>
