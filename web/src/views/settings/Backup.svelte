<script lang="ts">
  import { app } from '../../lib/app.svelte';
  import { del, get, post, unlockHeader } from '../../lib/api';
  import { exact, size } from '../../lib/format';
  import type { Backup } from '../../lib/types';
  import Icon from '../../components/Icon.svelte';
  import Switch from '../../components/Switch.svelte';
  let list = $state.raw<Backup[] | null>(null), busy = $state(false), file: HTMLInputElement;
  const s = $derived({ daily: true, keep: 14, history_days: 365, ...(app.settings.backup ?? {}) });
  const KIND: Record<string, string> = { manual: 'von Hand', daily: 'täglich', migration: 'vor Update', restore: 'vor Wiederherstellung', sealed: 'mit Zugangsdaten' };
  const load = async () => { list = (await app.run(() => get<Backup[]>('/backups'))) ?? list ?? []; };
  load();
  async function make() { busy = true; await app.run(() => post('/backups'), 'Sicherung erstellt'); await load(); busy = false; }
  async function restored() { app.say('Wiederhergestellt. Bitte neu anmelden.'); await app.start(); }
  const seal = () => (app.form = {
    title: 'Sichern mit Zugangsdaten', text: 'Andere Sicherungen enthalten keine Zugangsdaten der Anbindungen. Diese enthält sie, verschlüsselt mit einem eigenen Passwort. Ohne das Passwort sind sie verloren.',
    fields: [{ key: 'password', label: 'Passwort dieser Sicherung', type: 'password', required: true, hint: 'Mindestens 12 Zeichen' }], ok: 'Sichern',
    submit: async (v) => { await post('/backups', { password: v.password }); app.say('Sicherung erstellt'); await load(); },
  });
  const unlock = (text: string, go: (pw: string) => Promise<unknown>) => (app.form = { title: 'Wiederherstellen', text, fields: [{ key: 'password', label: 'Passwort der Sicherung', type: 'password', hint: 'Leer lassen, um ohne die Zugangsdaten wiederherzustellen' }], ok: 'Wiederherstellen', danger: true, submit: async (v) => { await go(v.password); await restored(); } });
  const restore = (b: Backup) => b.kind === 'sealed' ? unlock(`Der jetzige Stand wird durch die Sicherung vom ${exact(b.at)} ersetzt. Vorher entsteht eine Sicherung des jetzigen Stands. Danach ist eine neue Anmeldung nötig.`, (pw) => post(`/backups/${b.name}/restore`, {}, unlockHeader(pw))) : app.confirm('Wiederherstellen', `Der jetzige Stand wird durch die Sicherung vom ${exact(b.at)} ersetzt. Vorher entsteht eine Sicherung des jetzigen Stands. Danach ist eine neue Anmeldung nötig.`, 'Wiederherstellen', async () => { await post(`/backups/${b.name}/restore`); await restored(); });
  function upload() {
    const f = file.files?.[0];
    if (!f) return;
    const text = `Der jetzige Stand wird durch „${f.name}“ ersetzt. Vorher entsteht eine Sicherung des jetzigen Stands. Danach gilt das Konto aus der Datei.`;
    if (f.name.includes('sealed')) unlock(text, (pw) => post('/backups/upload', f, unlockHeader(pw)));
    else app.confirm('Wiederherstellen', text, 'Wiederherstellen', async () => { await post('/backups/upload', f); await restored(); });
    file.value = '';
  }
  const drop = (b: Backup) => app.confirm('Sicherung löschen', `${b.name} wird gelöscht.`, 'Löschen', async () => { await del('/backups/' + b.name); await load(); });
  function num(k: 'keep' | 'history_days', e: Event, min: number, max: number) { const i = e.currentTarget as HTMLInputElement, v = Math.round(+i.value); if (v >= min && v <= max) app.save('backup', { ...s, [k]: v }); else i.value = String(s[k]); }
</script>

<section class="sec"><div class="h"><h2>Automatik</h2></div>
  <div class="or"><div><b>Täglich sichern</b><p>Geprüfte Kopie im laufenden Betrieb, in <code>/data/backups</code>.</p></div><div class="oc"><Switch on={s.daily} label="Täglich sichern" change={(v) => app.save('backup', { ...s, daily: v })} /></div></div>
  <div class="or"><div><b>Tägliche Sicherungen behalten</b></div><div class="oc"><input class="slc" type="number" min="1" max="365" value={s.keep} onchange={(e) => num('keep', e, 1, 365)} aria-label="Anzahl" /></div></div>
  <div class="or"><div><b>Verlauf behalten, Tage</b></div><div class="oc"><input class="slc" type="number" min="7" max="3650" value={s.history_days} onchange={(e) => num('history_days', e, 7, 3650)} aria-label="Tage" /></div></div></section>
<section class="sec"><div class="h"><h2>Sicherungen</h2><span class="mut">{list?.length ?? ''}</span></div>
  <div class="acts2"><button class="btn pri" onclick={make} disabled={busy}><Icon name="database" />Jetzt sichern</button><button class="btn" onclick={seal}><Icon name="shield-lock" />Mit Zugangsdaten</button><button class="btn" onclick={() => file.click()}><Icon name="upload" />Aus Datei wiederherstellen</button><input class="sr" type="file" accept=".db" tabindex="-1" aria-hidden="true" bind:this={file} onchange={upload} /></div>
  {#each list ?? [] as b (b.name)}<div class="or"><div><b>{exact(b.at)}</b> <span class="mut">{KIND[b.kind] ?? b.kind}, {size(b.size)}</span><p class="cut" title={b.sha256}>{b.name}</p></div><div class="oc"><a class="tool" href="/api/v1/backups/{b.name}" download aria-label="Herunterladen" title="Herunterladen"><Icon name="download" /></a><button class="tool" onclick={() => restore(b)} aria-label="Wiederherstellen" title="Wiederherstellen"><Icon name="arrow-back-up" /></button><button class="tool" onclick={() => drop(b)} aria-label="Löschen" title="Löschen"><Icon name="trash" /></button></div></div>{:else}{#if list}<p class="set-n mut">Noch keine.</p>{/if}{/each}</section>
