<script lang="ts">
  import type { Component } from 'svelte';
  import Page from '../components/Page.svelte';
  import { SETTINGS } from './settings/pages';
  import Missing from './Missing.svelte';
  import General from './settings/General.svelte';
  import Appearance from './settings/Appearance.svelte';
  import Modules from './settings/Modules.svelte';
  import Integrations from './settings/Integrations.svelte';
  import Areas from './settings/Areas.svelte';
  import Fields from './settings/Fields.svelte';
  import Export from './settings/Export.svelte';
  import Backup from './settings/Backup.svelte';
  import Security from './settings/Security.svelte';

  let { page }: { page: string } = $props();
  const VIEW: Record<string, Component> = {
    allgemein: General,
    darstellung: Appearance,
    vlans: Areas,
    felder: Fields,
    anbindungen: Integrations,
    module: Modules,
    export: Export,
    sicherung: Backup,
    sicherheit: Security,
  };
  const s = $derived(SETTINGS.find((x) => x.id === page));
  const C = $derived(VIEW[page]);
</script>

{#if s}
  <Page title="Einstellungen" icon="settings" crumbs={[[s.name]]} trail={null}>
    <nav class="set-tabs" aria-label="Einstellungsbereiche">
      {#each SETTINGS as t (t.id)}
        <a class="set-tab" href="#/einstellungen/{t.id}" aria-current={t.id === page ? 'page' : undefined}>{t.name}</a>
      {/each}
    </nav>
    <div class="scroll"><div class="set"><C /></div></div>
  </Page>
{:else}
  <Missing />
{/if}
