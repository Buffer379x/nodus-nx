<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '../lib/app.svelte';
  import Brand from './Brand.svelte';
  import type { TrailOf } from '../lib/types';
  import Icon from './Icon.svelte';
  let { title, icon, crumbs = [], acts, inspector, hasInspector = !!inspector, trail = null, children }: { title: string; icon: string; crumbs?: [string, string?][]; acts?: Snippet; inspector?: Snippet; hasInspector?: boolean; trail?: TrailOf | null; children: Snippet } = $props();
  $effect(() => { void trail; app.visit(title, icon); });
</script>

<section class="work" aria-label="Arbeitsbereich" inert={app.drawer}>
  <div class="path">
    <button class="tool exp-btn" onclick={() => app.toggleNav()} aria-label="Navigation öffnen" aria-expanded={app.drawer} title="Navigation (b)"><Icon name="menu-2" /></button>
    <a class="brand-s" href="#/dashboard" aria-label="Nodus.nx, zum Dashboard"><Brand word={false} /></a>
    <ol>{#each crumbs as [t, h]}<li>{#if h}<a href="#/{h}">{t}</a>{:else}{t}{/if}</li>{/each}<li><h1>{title}</h1></li></ol>
    <div class="acts">{@render acts?.()}{#if hasInspector}<button class="btn hide-s insp-b" aria-pressed={app.insp} aria-keyshortcuts="i" onclick={() => app.toggleInsp()}><Icon name="info-circle" />Inspektor</button>{/if}</div>
    <button class="find" onclick={() => { app.query = ''; app.layer = 'palette'; }} aria-keyshortcuts="Control+K /" aria-label="Suchen oder Befehl" title="Suchen oder Befehl (Strg K)"><Icon name="search" /><span>Suchen oder Befehl</span><kbd>Strg K</kbd></button>
    <button class="tool srch" onclick={() => { app.query = ''; app.layer = 'palette'; }} aria-label="Suchen oder Befehl"><Icon name="search" /></button>
  </div>
  <main class="main" id="main" tabindex="-1">{@render children()}</main>
</section>
{#if inspector && app.insp}<aside class="insp" aria-label="Inspektor">{@render inspector()}</aside>{/if}
