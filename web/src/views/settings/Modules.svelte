<script lang="ts">
  import { app } from '../../lib/app.svelte';
  import { put } from '../../lib/api';
  import Icon from '../../components/Icon.svelte';
  import Switch from '../../components/Switch.svelte';
  const T: Record<string, [string, string, string]> = {
    backup: ['Backup-Jobs', 'calendar-week', 'Wochenplan und Ergebnisse aus Duplicati, dazu eigene Jobs.'], disks: ['Datenträger', 'database', 'Alle Disks mit Host, Größe, Alter und SMART in einer Liste.'],
    topology: ['Topologie', 'topology-star-3', 'Uplinks vom Gateway bis zum Container.'], pages: ['Seiten', 'note', 'Anleitungen und Notizen neben den Geräten.'],
  };
  const CORE: [string, string][] = [['Statusbericht', 'list-details'], ['Inventar', 'table'], ['Netze', 'grid-dots'], ['Prüfen', 'git-compare'], ['Verlauf', 'history'], ['Einstellungen', 'settings'], ['Sicherung', 'database']];
  const toggle = (id: string, v: boolean) => app.run(async () => { await put('/modules/' + id, { enabled: v }); await app.refresh(); });
</script>

<section class="sec"><div class="h"><h2>Optionale Module</h2></div>
  <p class="set-n tx2">Ein abgeschaltetes Modul verschwindet aus Navigation, Statusbericht und Suche und fragt nichts ab. Seine Daten bleiben.</p>
  <div class="mods">{#each app.meta!.modules as m (m.id)}{@const t = T[m.id]}<div class="md-c" class:off={!m.enabled}><div class="or"><div><b><Icon name={t[1]} />{t[0]}</b><p>{t[2]}{m.available ? '' : ` Geplant für Version ${m.version}.`}</p></div><div class="oc">{#if m.available}<Switch on={m.enabled} label={t[0]} change={(v) => toggle(m.id, v)} />{:else}<span class="mut">noch nicht enthalten</span>{/if}</div></div></div>{/each}</div></section>
<section class="sec"><div class="h"><h2>Immer dabei</h2></div>{#each CORE as [t, i]}<div class="or"><div><b><Icon name={i} /> {t}</b></div></div>{/each}</section>
