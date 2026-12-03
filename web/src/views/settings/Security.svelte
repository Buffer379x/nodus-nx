<script lang="ts">
  import { app } from '../../lib/app.svelte';
  import { del, get, post } from '../../lib/api';
  import { exact, when } from '../../lib/format';
  import type { Session } from '../../lib/types';
  import Icon from '../../components/Icon.svelte';
  let list = $state.raw<Session[]>([]);
  const load = async () => { list = (await app.run(() => get<Session[]>('/sessions'))) ?? list; };
  load();
  const password = () => (app.form = {
    title: 'Passwort ändern', text: 'Alle anderen Sitzungen werden beendet.',
    fields: [{ key: 'current', label: 'Jetziges Passwort', type: 'password' }, { key: 'password', label: 'Neues Passwort', type: 'password', hint: `Mindestens ${app.boot!.min_password} Zeichen` }, { key: 'again', label: 'Neues Passwort wiederholen', type: 'password' }], ok: 'Ändern',
    submit: async (v) => { if (v.password !== v.again) throw Object.assign(new Error('Die beiden Passwörter sind verschieden.'), { field: 'again' }); await post('/password', v); app.say('Passwort geändert'); load(); },
  });
  const end = async (s: Session) => { await app.run(() => del('/sessions/' + s.id), 'Sitzung beendet'); load(); };
  const others = async () => { await app.run(() => del('/sessions'), 'Andere Sitzungen beendet'); load(); };
  const agent = (a: string | null) => { if (!a) return 'unbekannt'; const b = /Firefox/.test(a) ? 'Firefox' : /Edg\//.test(a) ? 'Edge' : /Chrome/.test(a) ? 'Chrome' : /Safari/.test(a) ? 'Safari' : 'Browser', o = /Android/.test(a) ? 'Android' : /iPhone|iPad/.test(a) ? 'iOS' : /Windows/.test(a) ? 'Windows' : /Mac OS/.test(a) ? 'macOS' : /Linux/.test(a) ? 'Linux' : ''; return [b, o].filter(Boolean).join(', '); };
</script>

<section class="sec"><div class="h"><h2>Konto</h2></div>
  <div class="or"><div><b>{app.meta!.user}</b></div><div class="oc"><button class="btn" onclick={password}><Icon name="key" />Passwort ändern</button><button class="btn" onclick={() => app.logout()}><Icon name="logout" />Abmelden</button></div></div>
  <div class="or"><div><b>Verbindung</b><p>{location.protocol === 'https:' ? 'Verschlüsselt (HTTPS).' : 'Nicht verschlüsselt. Empfohlen ist ein Reverse Proxy mit HTTPS, dazu NODUS_TRUSTED_PROXIES setzen.'}</p></div><div class="oc" class:warn={location.protocol !== 'https:'}>{location.protocol === 'https:' ? 'HTTPS' : 'HTTP'}</div></div></section>
<section class="sec"><div class="h"><h2>Sitzungen</h2><span class="mut">{list.length}</span>{#if list.length > 1}<button class="r lnk" onclick={others}>Andere beenden</button>{/if}</div>
  {#each list as s (s.id)}<div class="or"><div><b>{agent(s.agent)}</b> {#if s.current}<span class="ok">diese Sitzung</span>{/if}<p>{s.ip ?? ''}, zuletzt {when(s.last_used)}, seit {exact(s.created_at)}</p></div><div class="oc">{#if !s.current}<button class="btn" onclick={() => end(s)}>Beenden</button>{/if}</div></div>{/each}</section>
