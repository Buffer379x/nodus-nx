<script lang="ts">
  import { app } from '../lib/app.svelte';
  import Icon from './Icon.svelte';
  import Layer from './Layer.svelte';
  const G: Record<string, [string, string][]> = {
    Überall: [['/|Strg K', 'Suchen oder Befehl'], ['n', 'neuer Eintrag'], ['g|u', 'Statusbericht'], ['g|i', 'Inventar'], ['g|p', 'Prüfen'], ['g|v', 'Verlauf'], ['g|e', 'Einstellungen'], ['e', 'Navigation ansteuern'], ['b', 'Navigation ein/aus'], ['h', 'Verlauf ein/aus'], ['t', 'hell / dunkel']],
    Zeilen: [['j|k|↑|↓', 'Auswahl bewegen'], ['Pos1|Ende', 'erste, letzte Zeile'], ['Enter', 'öffnen'], ['x', 'zur Auswahl'], ['y', 'IP kopieren'], ['f', 'Filterausdruck'], ['i', 'Inspektor ein/aus']],
    Navigation: [['↑|↓', 'Knoten wählen'], ['←|→', 'zu- und aufklappen'], ['Enter', 'öffnen'], ['Alt ↑|Alt ↓', 'Ansicht verschieben'], ['Esc', 'zurück zum Inhalt']],
    Netz: [['m', 'ins Adressraster'], ['Pfeile', 'Adresse wählen']],
    Gerät: [['o', 'Wert manuell festlegen']],
  };
</script>

<Layer label="Tasten" close={() => (app.layer = '')}>
  <div class="q"><b class="cut">Tasten</b><button class="tool" onclick={() => (app.layer = '')} aria-label="Schließen"><Icon name="x" /></button></div>
  <div class="keys">{#each Object.entries(G) as [h, l]}<section><h3>{h}</h3><ul>{#each l as [k, t]}<li><span>{#each k.split('|') as x}<kbd>{x}</kbd>{' '}{/each}</span>{t}</li>{/each}</ul></section>{/each}</div>
</Layer>
