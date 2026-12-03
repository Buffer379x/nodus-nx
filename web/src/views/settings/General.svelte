<script lang="ts">
  import { app } from '../../lib/app.svelte';
  import { plural, size } from '../../lib/format';
  import Switch from '../../components/Switch.svelte';
  const m = $derived(app.meta!), rep = $derived(app.settings.report ?? {});
  const W: [string, string][] = [['offen', 'Offen'], ['netze', 'Netze'], ['hosts', 'Hosts'], ['bestand', 'Bestand'], ['backup', 'Backup-Jobs']];
</script>

<section class="sec"><div class="h"><h2>Nodus.nx</h2></div>
  <div class="or"><div><b>Version</b></div><div class="oc">{m.version}</div></div>
  <div class="or"><div><b>Datenbank</b></div><div class="oc">{size(m.database)}</div></div>
  <div class="or"><div><b>Bestand</b></div><div class="oc">{plural(app.tree!.entities, 'Objekt', 'Objekte')}, {plural(m.networks.length, 'Netz', 'Netze')}</div></div>
  <div class="or"><div><b>Startseite</b><p>Was nach dem Öffnen erscheint.</p></div><div class="oc"><select class="slc" aria-label="Startseite" value={app.settings.general?.start ?? 'uebersicht'} onchange={(e) => app.save('general', { ...app.settings.general, start: e.currentTarget.value })}><option value="uebersicht">Statusbericht</option><option value="inventar">Inventar</option><option value="pruefen">Prüfen</option></select></div></div></section>
<section class="sec"><div class="h"><h2>Statusbericht</h2><span class="mut">Bereiche einzeln ausblenden</span></div>
  {#each W as [k, t]}<div class="or"><div><b>{t}</b></div><div class="oc"><Switch on={rep[k] !== false} label={t} change={(v) => app.save('report', { ...rep, [k]: v })} /></div></div>{/each}</section>
