<script lang="ts">
  import { app } from '../../lib/app.svelte';
  import { ageThresholds } from '../../lib/disks';

  const saved = $derived(ageThresholds(app.settings));
  let yellow = $state(String(ageThresholds(app.settings).yellow));
  let red = $state(String(ageThresholds(app.settings).red));
  let error = $state('');

  $effect(() => {
    yellow = String(saved.yellow);
    red = String(saved.red);
  });

  const yNum = $derived(Number(yellow));
  const rNum = $derived(Number(red));
  const dirty = $derived(yellow !== String(saved.yellow) || red !== String(saved.red));

  async function save(e: Event) {
    e.preventDefault();
    if (!Number.isInteger(yNum) || yNum < 1 || yNum > 49) {
      error = '„Gelb ab“ muss eine ganze Zahl zwischen 1 und 49 sein.';
      return;
    }
    if (!Number.isInteger(rNum) || rNum <= yNum || rNum > 50) {
      error = '„Rot ab“ muss größer als „Gelb ab“ und höchstens 50 sein.';
      return;
    }
    error = '';
    await app.save('disks', { age_yellow: yNum, age_red: rNum });
    app.say('Datenträger-Einstellungen gespeichert');
  }
</script>

<form class="disk-cfg" onsubmit={save} aria-label="Datenträger-Einstellungen">
  <div class="disk-cfg-h">
    <b>Datenträger</b>
    <span class="mut">Altersstufen für Alterstext und -balken</span>
  </div>
  <div class="disk-cfg-grid">
    <div class="disk-lv">
      <span class="age age-ok"><svg viewBox="0 0 100 6" preserveAspectRatio="none" aria-hidden="true"><rect class="r" width="100" height="6" /><rect class="v" width="35" height="6" /></svg><b>Grün</b></span>
      <span class="mut">unter {Number.isInteger(yNum) && yNum >= 1 ? yNum : saved.yellow} {yNum === 1 ? 'Jahr' : 'Jahren'}</span>
    </div>
    <label class="disk-lv">
      <span class="age age-warn"><svg viewBox="0 0 100 6" preserveAspectRatio="none" aria-hidden="true"><rect class="r" width="100" height="6" /><rect class="v" width="65" height="6" /></svg><b>Gelb ab</b></span>
      <span class="disk-lv-in"><input class="inp" type="number" min="1" max="49" step="1" bind:value={yellow} aria-label="Gelb ab (Jahre)" /><span class="mut">Jahren</span></span>
    </label>
    <label class="disk-lv">
      <span class="age age-dan"><svg viewBox="0 0 100 6" preserveAspectRatio="none" aria-hidden="true"><rect class="r" width="100" height="6" /><rect class="v" width="100" height="6" /></svg><b>Rot ab</b></span>
      <span class="disk-lv-in"><input class="inp" type="number" min="2" max="50" step="1" bind:value={red} aria-label="Rot ab (Jahre)" /><span class="mut">Jahren</span></span>
    </label>
    <div class="disk-cfg-act">
      <button type="submit" class="btn pri" disabled={!dirty}>Speichern</button>
    </div>
  </div>
  {#if error}<p class="err" role="alert">{error}</p>{/if}
</form>
