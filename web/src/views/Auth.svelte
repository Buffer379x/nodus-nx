<script lang="ts">
  import { app } from '../lib/app.svelte';
  import { ApiError, post } from '../lib/api';
  import Brand from '../components/Brand.svelte';
  const boot = $derived(app.boot!);
  let user = $state(''), password = $state(''), again = $state(''), file = $state<FileList | null>(null), restore = $state(false);
  let error = $state(''), field = $state<string | null>(null), busy = $state(false), note = $state('');
  async function submit(e: Event) {
    e.preventDefault();
    error = ''; field = null;
    if (boot.setup && !restore && password !== again) { error = 'Die beiden Passwörter sind verschieden.'; field = 'again'; return; }
    busy = true;
    try {
      if (restore) {
        if (!file?.[0]) throw new Error('Bitte eine Sicherung auswählen.');
        await post('/setup/restore', file[0]);
        note = 'Die Sicherung ist wiederhergestellt. Bitte mit dem Konto aus der Sicherung anmelden.';
        restore = false; password = again = '';
        await app.start();
      } else {
        const r = await post<{ user: string; token: string }>(boot.setup ? '/setup' : '/login', { user, password });
        if (boot.setup) location.hash = '#/einstellungen/darstellung';
        await app.signedIn(r.user, r.token);
      }
    } catch (x) { error = (x as Error).message; field = (x as ApiError).field ?? null; }
    busy = false;
  }
</script>

<div class="auth"><form class="auth-b" onsubmit={submit}>
  <div class="brand"><Brand /></div>
  <h1>{boot.setup ? (restore ? 'Sicherung wiederherstellen' : 'Einrichten') : 'Anmelden'}</h1>
  {#if note}<p class="ok">{note}</p>{/if}
  {#if boot.setup_blocked}<p>{boot.setup_blocked}</p>
  {:else if restore}
    <p>Eine Sicherung von Nodus.nx enthält Bestand, Einstellungen und Konto.</p>
    <label><span>Datei</span><input class="inp" type="file" accept=".db" bind:files={file} /></label>
  {:else}
    {#if boot.setup}<p>Lege das Konto an, mit dem du dich anmeldest. Danach lassen sich Netze und Geräte eintragen.</p>{/if}
    <label><span>Name</span><input class="inp" autocomplete="username" bind:value={user} required aria-invalid={field === 'user'} /></label>
    <label><span>Passwort</span><input class="inp" type="password" autocomplete={boot.setup ? 'new-password' : 'current-password'} bind:value={password} required aria-invalid={field === 'password'} />{#if boot.setup}<span class="mut">Mindestens {boot.min_password} Zeichen</span>{/if}</label>
    {#if boot.setup}<label><span>Passwort wiederholen</span><input class="inp" type="password" autocomplete="new-password" bind:value={again} required aria-invalid={field === 'again'} /></label>{/if}
  {/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  {#if !boot.setup_blocked}<div class="acts2"><button class="btn pri" disabled={busy}>{boot.setup ? (restore ? 'Wiederherstellen' : 'Konto anlegen') : 'Anmelden'}</button>{#if boot.setup}<button type="button" class="btn" onclick={() => { restore = !restore; error = ''; }}>{restore ? 'Zurück' : 'Sicherung wiederherstellen'}</button>{/if}</div>{/if}
  {#if !boot.https && location.protocol === 'http:' && location.hostname !== 'localhost'}<p class="mut">Die Verbindung ist nicht verschlüsselt. Im Netz mitlesende Geräte könnten das Passwort sehen. Empfohlen ist ein Reverse Proxy mit HTTPS.</p>{/if}
</form></div>
