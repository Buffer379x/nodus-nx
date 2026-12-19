<script lang="ts">
  import Page from '../components/Page.svelte';
  let { what = '' }: { what?: string } = $props();
</script>
<Page title="Nicht gefunden" icon="help-circle"><div class="scroll"><p class="empty">{what || 'Diese Seite gibt es nicht.'} Mit <kbd>Strg K</kbd> suchen oder zum <a class="lnk" href="#/dashboard">Dashboard</a> wechseln.</p></div></Page>
