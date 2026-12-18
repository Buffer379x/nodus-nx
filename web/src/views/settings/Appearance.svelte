<script lang="ts">
  import { app, type Mode } from '../../lib/app.svelte';
  import { SCHEMES, THEMES } from '../../themes';
  import Brand from '../../components/Brand.svelte';
  import Seg from '../../components/Seg.svelte';
  import Switch from '../../components/Switch.svelte';
  const MODES: [string, string][] = [['dark', 'Dunkel'], ['light', 'Hell'], ['system', 'wie das System']];
  const ROWS: [string, string][] = [['22', 'eng'], ['24', 'normal'], ['28', 'weit']];
  const MAPPOS: [string, string][] = [['left', 'Links'], ['right', 'Rechts']];
</script>

<section class="sec"><div class="h"><h2>Adressraster</h2><span class="mut">10 Adressen je Zeile neben der Tabelle</span></div>
  <div class="or"><div><b>Position neben der Tabelle</b><p>Ein- und Ausblenden geht jederzeit direkt im Netz mit dem Raster-Button.</p></div><div class="oc"><Seg value={app.mapPos} options={MAPPOS} label="Position des Adressrasters" change={(v) => app.setAppearance({ map_pos: v })} /></div></div>
  <div class="or"><div><b>Beim Öffnen anzeigen</b><p>Legt fest, ob das 10er-Adressraster beim Öffnen eines Netzes eingeblendet startet.</p></div><div class="oc"><Switch on={app.mapOpen} label="Adressraster beim Öffnen anzeigen" change={(v) => app.setAppearance({ map_open: v })} /></div></div></section>
<section class="sec"><div class="h"><h2>Theme</h2><span class="mut">Schrift, Maße und Markierung</span></div>
  <div class="smps">{#each THEMES as t (t.id)}<button class="thc" data-theme={t.id} aria-pressed={app.theme.id === t.id} onclick={() => app.setAppearance({ theme: t.id })}><b>{t.name}</b><span class="thc-s" aria-hidden="true">atlas 10.77.20.<b>10</b> online</span><p>{t.text}</p></button>{/each}</div></section>
<section class="sec"><div class="h"><h2>Farbschema</h2><span class="mut">Jedes passt zu jedem Theme</span></div>
  <div class="smps">{#each SCHEMES as s (s.id)}{#each ['dark', 'light'] as mode}
    <button class="smp" data-scheme={s.id} data-mode={mode} aria-pressed={app.scheme.id === s.id && (app.dark ? 'dark' : 'light') === mode} onclick={() => { app.setMode(mode as Mode); app.setAppearance({ scheme: s.id }); }}>
      <span class="smp-n"><Brand word={false} /><i></i><i></i><i class="on"></i><i></i></span>
      <span class="smp-m"><b>{s.name} {mode === 'dark' ? 'dunkel' : 'hell'}</b><span>{s.text}</span><span class="smp-c"><i class="o"></i><i class="o"></i><i class="r"></i><i class="d"></i><i class="o"></i><i class="e"></i><i class="e"></i></span><span><span class="su">U</span><span class="sr-">R</span><span class="si">I</span><span class="sm">M</span> <span class="ok">ok</span> <span class="warn">warn</span> <span class="dan">fehler</span></span></span>
    </button>
  {/each}{/each}</div></section>
<section class="sec"><div class="h"><h2>Anzeige</h2></div>
  <div class="or"><div><b>Helligkeit</b><p>Gilt für dieses Gerät. Auch unten in der Navigation und mit der Taste <kbd>t</kbd>.</p></div><div class="oc"><Seg value={app.mode} options={MODES} label="Helligkeit" change={(v) => app.setMode(v as Mode)} /></div></div>
  <div class="or"><div><b>Zeilenhöhe</b></div><div class="oc"><Seg value={app.row} options={ROWS} label="Zeilenhöhe" change={(v) => app.setAppearance({ row: v })} /></div></div>
  <div class="or"><div><b>Tastenhinweise</b><p>In der Statuszeile unten rechts.</p></div><div class="oc"><Switch on={app.settings.appearance?.hints !== false} label="Tastenhinweise" change={(v) => app.setAppearance({ hints: v })} /></div></div>
  <p class="set-n mut">Theme, Farbschema und Zeilenhöhe gelten auf allen Geräten.</p></section>
