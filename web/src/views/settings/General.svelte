<script lang="ts">
  import { app } from '../../lib/app.svelte';
  import { plural, size } from '../../lib/format';
  const m = $derived(app.meta!);
</script>

<section class="sec"><div class="h"><h2>Nodus.nx</h2></div>
  <div class="or"><div><b>Version</b></div><div class="oc">{m.version}</div></div>
  <div class="or"><div><b>Datenbank</b></div><div class="oc">{size(m.database)}</div></div>
  <div class="or"><div><b>Bestand</b></div><div class="oc">{plural(app.tree!.entities, 'Objekt', 'Objekte')}, {plural(m.networks.length, 'Netz', 'Netze')}</div></div>
  <div class="or"><div><b>Startseite</b><p>Was nach dem Öffnen erscheint.</p></div><div class="oc"><select class="slc" aria-label="Startseite" value={app.settings.general?.start === 'pruefen' ? 'pruefen' : 'dashboard'} onchange={(e) => app.save('general', { ...app.settings.general, start: e.currentTarget.value })}><option value="dashboard">Dashboard</option><option value="pruefen">Prüfen</option></select></div></div></section>
