<script lang="ts">
  import { app } from '../lib/app.svelte';
  import { plural } from '../lib/format';
  import Glyph from './Glyph.svelte';
  const t = $derived(app.tree!);
  const hints = $derived.by((): [string, string][] => {
    switch (app.route.parts[0]) {
      case 'inventar': return [['j k', 'Zeile'], ['Enter', 'öffnen'], ['x', 'auswählen'], ['y', 'IP kopieren'], ['f', 'filtern']];
      case 'netz': return [['j k', 'Zeile'], ['m', 'Raster'], ['Enter', 'öffnen'], ['y', 'IP kopieren']];
      case 'geraet': return [['j k', 'Feld'], ['o', 'festlegen'], ['y', 'IP kopieren']];
      default: return [['j k', 'Zeile'], ['Enter', 'öffnen'], ['n', 'Eintrag']];
    }
  });
</script>

<footer class="status" inert={app.drawer}>
  <span class="sg" title={app.live ? 'Änderungen erscheinen sofort' : 'Verbindung zum Server unterbrochen'}><Glyph name={app.live ? 'online' : 'warn'} css={app.live ? 'ok' : 'warn'} /><em>{app.live ? 'verbunden' : 'getrennt'}</em></span>
  <a class="sg opt" href="#/inventar">{plural(t.entities, 'Objekt', 'Objekte')}</a>
  {#if t.review}<a class="sg" href="#/pruefen"><Glyph name="err" css="dan" />{t.review.toLocaleString('de-DE')} zu prüfen</a>{:else}<span class="sg opt"><em>nichts zu prüfen</em></span>{/if}
  <div class="msg {app.message?.tone ?? ''}" role="status" aria-live="polite">{#if app.message}{app.message.text}{#if app.message.undo}&ensp;<button class="lnk" onclick={() => { const u = app.message?.undo; app.message = null; u?.(); }}>Rückgängig</button>{/if}{/if}</div>
  <div class="hints">{#each hints as [k, x]}<span><kbd>{k}</kbd>{x}</span>{/each}<span><kbd>/</kbd>suchen</span><span><kbd>?</kbd>Tasten</span></div>
</footer>
