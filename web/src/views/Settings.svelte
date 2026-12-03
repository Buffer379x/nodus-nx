<script lang="ts">
  import type { Component } from 'svelte';
  import Page from '../components/Page.svelte';
  import { SETTINGS } from './settings/pages';
  import Missing from './Missing.svelte';
  import General from './settings/General.svelte';
  import Appearance from './settings/Appearance.svelte';
  import Modules from './settings/Modules.svelte';
  import Integrations from './settings/Integrations.svelte';
  import Fields from './settings/Fields.svelte';
  import Export from './settings/Export.svelte';
  import Backup from './settings/Backup.svelte';
  import Security from './settings/Security.svelte';
  let { page }: { page: string } = $props();
  const VIEW: Record<string, Component> = { allgemein: General, darstellung: Appearance, module: Modules, anbindungen: Integrations, felder: Fields, export: Export, sicherung: Backup, sicherheit: Security };
  const s = $derived(SETTINGS.find((x) => x.id === page)), C = $derived(VIEW[page]);
</script>

{#if s}<Page title={s.name} icon={s.icon} crumbs={[['System'], ['Einstellungen', 'einstellungen']]} trail={null}><div class="scroll"><div class="set"><C /></div></div></Page>{:else}<Missing />{/if}
