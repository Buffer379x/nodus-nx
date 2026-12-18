<script lang="ts">
  import { tick } from 'svelte';
  import { app } from './lib/app.svelte';
  import { rows } from './lib/rows.svelte';
  import Nav from './components/Nav.svelte';
  import StatusBar from './components/StatusBar.svelte';
  import Palette from './components/Palette.svelte';
  import Keys from './components/Keys.svelte';
  import FormDialog from './components/FormDialog.svelte';
  import EntityForm from './components/EntityForm.svelte';
  import Auth from './views/Auth.svelte';
  import Report from './views/Report.svelte';
  import Inventory from './views/Inventory.svelte';
  import Network from './views/Network.svelte';
  import Device from './views/Device.svelte';
  import Lazy from './components/Lazy.svelte';
  import Missing from './views/Missing.svelte';

  const lazy = {
    backup: () => import('./views/Backup.svelte'),
    job: () => import('./views/Job.svelte'),
    note: () => import('./views/Note.svelte'),
    pages: () => import('./views/Pages.svelte'),
    topology: () => import('./views/Topology.svelte'),
    settings: () => import('./views/Settings.svelte'),
    review: () => import('./views/Review.svelte'),
    history: () => import('./views/History.svelte'),
    group: () => import('./views/Group.svelte'),
    networks: () => import('./views/Networks.svelte'),
  };
  const parts = $derived(app.route.parts);
  const modal = $derived(!!app.layer || !!app.form || !!app.entityForm);
  const ready = $derived(!!app.meta && !!app.tree);
  const on = (id: string) => app.module(id);
  let chord = '', chordT = 0;

  const typing = (t: EventTarget | null) => t instanceof HTMLElement && (t.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName));
  function key(e: KeyboardEvent) {
    if (!ready) return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k' && !app.form && !app.entityForm) {
      e.preventDefault();
      app.query = '';
      app.layer = app.layer === 'palette' ? '' : 'palette';
      return;
    }
    if (modal || typing(e.target) || e.ctrlKey || e.metaKey || e.altKey) return;
    const tree = !!document.activeElement?.closest('#tree'), grid = !!document.activeElement?.closest('#hex');
    if (chord === 'g') {
      chord = '';
      const to = { u: 'uebersicht', i: 'inventar', p: 'pruefen', v: 'verlauf', e: 'einstellungen' }[e.key];
      if (to) { e.preventDefault(); app.go(to); return; }
    }
    const act: Record<string, () => void> = {
      '/': () => { app.query = ''; app.layer = 'palette'; },
      '?': () => (app.layer = 'keys'),
      g: () => { chord = 'g'; clearTimeout(chordT); chordT = setTimeout(() => (chord = ''), 1200) as unknown as number; },
      b: () => app.toggleNav(),
      t: () => app.setMode(app.dark ? 'light' : 'dark'),
      i: () => app.toggleInsp(),
      h: () => document.querySelector<HTMLElement>('.hist-b')?.click(),
      n: () => (app.entityForm = {}),
      e: () => { app.setNav(true); tick().then(() => document.querySelector<HTMLElement>('#tree .tn[tabindex="0"]')?.focus()); },
    };
    if (!tree && !grid) Object.assign(act, {
      j: () => rows.move(1), ArrowDown: () => rows.move(1), k: () => rows.move(-1), ArrowUp: () => rows.move(-1), Home: () => rows.move('first'), End: () => rows.move('last'),
      x: () => rows.control?.toggle?.(),
      y: () => { const ip = rows.ip(); if (ip) app.copy(ip); else app.say('Die gewählte Zeile hat keine Adresse', 'warn'); },
    });
    if (!tree && !grid && e.key === 'Enter' && (document.activeElement === document.body || document.activeElement?.matches('#main, [data-row]'))) act.Enter = () => rows.open();
    if (e.key === 'Escape' && app.hist && innerWidth <= 1240) act.Escape = () => app.toggleHist();
    if (e.key === 'Escape' && app.drawer) act.Escape = () => (app.drawer = false);
    if (e.key === 'Escape' && tree) act.Escape = () => document.getElementById('main')?.focus();
    const f = act[e.key];
    if (f && !(document.activeElement?.matches('button,a,summary') && (e.key === 'Enter' || e.key === ' '))) { e.preventDefault(); f(); }
  }
</script>

<svelte:window onkeydown={key} />

{#if app.bootError && !app.boot}
  <div class="auth"><div class="auth-b"><h1>Nodus.nx</h1><p>{app.bootError}</p><button class="btn pri" onclick={() => app.start()}>Erneut versuchen</button></div></div>
{:else if app.boot && !app.boot.user}
  <Auth />
{:else if ready}
  <div class="app" class:no-exp={!app.nav} class:drawer={app.drawer} class:no-insp={!app.insp} class:no-hints={app.settings.appearance?.hints === false} id="app" inert={modal}>
    <a class="skip" href="#main" onclick={(e) => { e.preventDefault(); document.getElementById('main')?.focus(); }}>Zum Inhalt springen</a>
    <Nav />
    <div class="scrim" role="presentation" onclick={() => (app.drawer = false)}></div>
    {#if parts[0] === 'uebersicht'}<Report />
    {:else if parts[0] === 'inventar'}{#key app.route.path}<Inventory view={parts[1] ? +parts[1] : null} />{/key}
    {:else if parts[0] === 'netze'}<Lazy load={lazy.networks} props={{}} />
    {:else if parts[0] === 'netz'}{#key parts[1]}<Network id={+parts[1]} />{/key}
    {:else if parts[0] === 'geraet'}{#key parts[1] + (parts[2] ?? '')}{#if parts[2]}<Lazy load={lazy.group} props={{ host: +parts[1], kind: parts[2] }} />{:else}<Device id={+parts[1]} />{/if}{/key}
    {:else if parts[0] === 'backup' && on('backup')}{#if parts[1]}{#key parts[1]}<Lazy load={lazy.job} props={{ id: +parts[1] }} />{/key}{:else}<Lazy load={lazy.backup} props={{}} />{/if}
    {:else if parts[0] === 'datentraeger' && on('disks')}<Lazy load={lazy.group} props={{ host: null, kind: 'disk' }} />
    {:else if parts[0] === 'topologie' && on('topology')}<Lazy load={lazy.topology} props={{}} />
    {:else if parts[0] === 'seiten' && on('pages')}{#if parts[1]}{#key parts[1]}<Lazy load={lazy.note} props={{ id: +parts[1] }} />{/key}{:else}<Lazy load={lazy.pages} props={{}} />{/if}
    {:else if parts[0] === 'pruefen'}<Lazy load={lazy.review} props={{}} />
    {:else if parts[0] === 'verlauf'}<Lazy load={lazy.history} props={{}} />
    {:else if parts[0] === 'einstellungen'}<Lazy load={lazy.settings} props={{ page: parts[1] ?? 'darstellung' }} />
    {:else}<Missing />{/if}
    <StatusBar />
  </div>
  {#if app.layer === 'palette'}<Palette />{:else if app.layer === 'keys'}<Keys />{/if}
  {#if app.entityForm}{#key app.entityForm}<EntityForm spec={app.entityForm} />{/key}{/if}
  {#if app.form}{#key app.form}<FormDialog spec={app.form} />{/key}{/if}
{/if}
