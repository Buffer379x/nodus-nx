<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '../lib/app.svelte';
  import Brand from './Brand.svelte';
  import type { TrailOf } from '../lib/types';
  import Icon from './Icon.svelte';
  import Trail from './Trail.svelte';
  let { title, icon, crumbs = [], acts, inspector, hasInspector = !!inspector, trail = {}, children }: { title: string; icon: string; crumbs?: [string, string?][]; acts?: Snippet; inspector?: Snippet; hasInspector?: boolean; trail?: TrailOf | null; children: Snippet } = $props();
  $effect(() => app.visit(title, icon));
</script>

<section class="work" aria-label="Arbeitsbereich" inert={app.drawer}>
  <div class="path">
    <button class="tool exp-btn" onclick={() => app.toggleNav()} aria-label="Navigation öffnen" aria-expanded={app.drawer} title="Navigation (b)"><Icon name="menu-2" /></button>
    <a class="brand-s" href="#/uebersicht" aria-label="Nodus.nx, zum Statusbericht"><Brand word={false} /></a>
    <ol>{#each crumbs as [t, h]}<li>{#if h}<a href="#/{h}">{t}</a>{:else}{t}{/if}</li>{/each}<li><h1>{title}</h1></li></ol>
    <div class="acts">{@render acts?.()}{#if hasInspector}<button class="btn hide-s insp-b" aria-pressed={app.insp && !app.hist} aria-keyshortcuts="i" onclick={() => app.toggleInsp()}><Icon name="info-circle" />Inspektor</button>{/if}</div>
    {#if trail}<button class="tool hist-b" aria-pressed={app.hist} aria-expanded={app.hist} aria-controls="hist" aria-keyshortcuts="h" onclick={() => app.toggleHist()} aria-label="Verlauf" title="Verlauf ein- und ausblenden (h)"><Icon name="history" /></button>{/if}
    <button class="find" onclick={() => { app.query = ''; app.layer = 'palette'; }} aria-keyshortcuts="Control+K /" aria-label="Suchen oder Befehl" title="Suchen oder Befehl (Strg K)"><Icon name="search" /><span>Suchen oder Befehl</span><kbd>Strg K</kbd></button>
    <button class="tool srch" onclick={() => { app.query = ''; app.layer = 'palette'; }} aria-label="Suchen oder Befehl"><Icon name="search" /></button>
  </div>
  <main class="main" id="main" tabindex="-1">{@render children()}</main>
</section>
{#if trail && app.hist}<aside class="insp hist" id="hist" aria-label="Verlauf"><Trail of={trail} /></aside>
{:else if inspector && app.insp}<aside class="insp" aria-label="Inspektor">{@render inspector()}</aside>{/if}
