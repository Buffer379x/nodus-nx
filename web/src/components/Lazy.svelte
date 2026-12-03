<script lang="ts" generics="P extends Record<string, unknown>">
  import type { Component } from 'svelte';
  import { app } from '../lib/app.svelte';
  // Teile der Oberfläche, die erst beim Öffnen geladen werden.
  let { load, props }: { load: () => Promise<{ default: Component<P> }>; props: P } = $props();
  const part = $derived(load());
</script>

{#await part}<section class="work" aria-label="Arbeitsbereich" aria-busy="true" inert={app.drawer}><main class="main" id="main" tabindex="-1"></main></section>
{:then m}<m.default {...props} />
{:catch}<section class="work" aria-label="Arbeitsbereich"><main class="main" id="main" tabindex="-1"><p class="empty">Dieser Teil ließ sich nicht laden, vermutlich gibt es eine neue Version. <button class="btn" onclick={() => location.reload()}>Neu laden</button></p></main></section>
{/await}
