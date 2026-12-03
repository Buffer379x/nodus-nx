<script lang="ts">
  import { download } from '../../lib/export';
  import Icon from '../../components/Icon.svelte';
  const PARTS: [scope: string, name: string, text: string][] = [
    ['all', 'Gesamte Dokumentation', 'Einträge, Schnittstellen, Adressen, Netze, Bereiche und Verlauf. Excel mit einem Blatt je Bereich, CSV als ZIP, JSON zum Weiterverarbeiten.'],
    ['history', 'Verlauf', 'Alle Änderungen mit Vorher, Nachher und Quelle.'],
  ];
</script>

<section class="sec"><div class="h"><h2>Export</h2></div>
  <p class="set-n tx2">Konto, Sitzungen und Zugangsdaten sind nie enthalten. Für eine vollständige Kopie zum Wiederherstellen gibt es die <a class="lnk" href="#/einstellungen/sicherung">Sicherung</a>. Einzelne Listen lassen sich im Inventar exportieren.</p>
  {#each PARTS as [scope, name, text]}<div class="or"><div><b>{name}</b><p>{text}</p></div><div class="oc">{#each ['xlsx', 'csv', 'json'] as format}<button class="btn" onclick={() => download({ scope, format })} aria-label="{name} als {format.toUpperCase()}"><Icon name="download" />{format.toUpperCase()}</button>{/each}</div></div>{/each}
</section>
