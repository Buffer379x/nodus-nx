import { app } from './app.svelte';
import { get, post, put } from './api';
import type { Integration, Network, Range, Ref } from './types';

export function networkForm(n?: Network) {
  app.form = {
    title: n ? `${n.name} bearbeiten` : 'Neues Netz',
    fields: [
      { key: 'name', label: 'Name', value: n?.name, required: true },
      { key: 'cidr', label: 'Präfix', value: n?.cidr, required: true, placeholder: '10.77.10.0/24', hint: 'IPv4 oder IPv6' },
      { key: 'vlan', label: 'VLAN', type: 'text', value: n?.vlan ? String(n.vlan) : '' },
      { key: 'gateway', label: 'Gateway', value: n?.gateway ?? '' },
      { key: 'description', label: 'Zweck', value: n?.description ?? '' },
      { key: 'domain', label: 'Umgebung', value: n && n.domain !== 'default' ? n.domain : '', hint: 'Nur nötig, wenn dasselbe Subnetz mehrfach vorkommt' },
    ],
    ok: n ? 'Speichern' : 'Anlegen',
    submit: async (v) => {
      const vlan = v.vlan.trim();
      const body = { ...v, vlan: vlan ? (/^\d+$/.test(vlan) ? +vlan : -1) : null };
      if (n) await put('/networks/' + n.id, body);
      else app.go('netz/' + (await post<{ id: number }>('/networks', body)).id);
      app.say(`${v.name} gespeichert`);
    },
  };
}

export function rangeForm(net: number, r?: Range, preset?: { from: string; type: 'dhcp' | 'reserved' }) {
  app.form = {
    title: r ? 'Adressbereich bearbeiten' : 'Neuer Adressbereich',
    fields: [
      { key: 'type', label: 'Art', type: 'select', options: [['reserved', 'Statisch / reserviert'], ['dhcp', 'DHCP-Bereich']], value: r?.type ?? preset?.type ?? 'reserved' },
      { key: 'from', label: 'Von', value: r?.from ?? preset?.from ?? '', required: true },
      { key: 'to', label: 'Bis', value: r && r.to !== r.from ? r.to : '', hint: 'Leer für eine einzelne Adresse' },
      { key: 'label', label: 'Bezeichnung', value: r?.label ?? '' },
      { key: 'color', label: 'Farbe', type: 'select', value: r?.color != null ? String(r.color) : '', options: [['', 'ohne Farbe'], ['0', 'Grau'], ['1', 'Blau'], ['2', 'Petrol'], ['3', 'Grün'], ['4', 'Oliv'], ['5', 'Ocker'], ['6', 'Rost'], ['7', 'Koralle'], ['8', 'Erika']] },
    ],
    ok: r ? 'Speichern' : 'Anlegen',
    submit: async (v) => {
      const body = { from: v.from, to: v.to, type: v.type, label: v.label, color: v.color === '' ? null : +v.color };
      await (r ? put(`/networks/${net}/ranges/${r.id}`, body) : post(`/networks/${net}/ranges`, body));
      app.say('Adressbereich gespeichert');
    },
  };
}

const ACCESS: Record<string, [label: string, hint: string, url: string]> = {
  unraid: ['API-Schlüssel', 'Einstellungen, Management Access, API Keys. Nötig sind nur Leserechte.', 'https://tower.lan'],
  docker: ['Zugang', '', 'http://10.77.0.10:2375'],
  duplicati: ['Passwort der Weboberfläche', 'Duplicati kennt keinen Nur-Lese-Zugang. Nodus.nx meldet sich an und liest nur', 'http://10.77.0.10:8200'],
  unifi: ['API-Schlüssel', 'In UniFi Network unter Integrationen anlegen', 'https://10.77.0.1'],
};

/** `done` erfährt, ob danach neu geprüft werden muss. */
export async function integrationForm(kind: { id: string; name: string; secret: boolean }, i: Integration | undefined, done: (id: number, again: boolean) => void) {
  const a = ACCESS[kind.id] ?? ['Zugang', '', 'http://'], o = i?.options ?? {};
  const hosts = kind.id === 'unraid' || kind.id === 'docker' ? await get<{ rows: Ref[] }>('/entities?sort=name&q=art:server').then((r) => r.rows, () => []) : [];
  app.form = {
    title: i ? `${i.name} bearbeiten` : `${kind.name} anbinden`,
    text: kind.id === 'docker'
      ? 'Nur über einen Socket-Proxy anbinden, der CONTAINERS, NETWORKS und INFO zum Lesen freigibt. Der Docker-Socket selbst gehört nicht ins Netz.'
      : kind.id === 'unraid'
        ? 'Disks und SMART-Werte werden nie automatisch oder regelmäßig gelesen, damit schlafende Festplatten im Ruhemodus bleiben. Abfrage nur manuell nach Bestätigung.'
        : undefined,
    fields: [
      { key: 'name', label: 'Name', value: i?.name ?? kind.name, required: true },
      { key: 'base_url', label: 'Adresse', value: i?.base_url ?? '', required: true, placeholder: a[2], hint: kind.secret ? 'Im lokalen Netz. Ist sie neu, wird der Zugang erneut gebraucht' : 'Im lokalen Netz' },
      ...(kind.secret ? [{ key: 'secret', label: a[0], type: 'password' as const, value: '', required: !i, hint: i ? 'Leer lassen, um ihn nicht zu ändern' : `${a[1]}. Er wird verschlüsselt gespeichert und nie angezeigt` }] : []),
      ...(hosts.length ? [{ key: 'host', label: 'Gehört zu', type: 'select' as const, value: String(o.host ?? ''), options: [['', 'automatisch erkennen'], ...hosts.map((h): [string, string] => [String(h.id), h.name])] as [string, string][] }] : []),
      ...(kind.id === 'unifi' ? [{ key: 'site', label: 'Kennung der Site', value: o.site ?? '', hint: 'Nur nötig, wenn der Schlüssel mehrere Sites sieht. Die Prüfung nennt sie' }] : []),
      { key: 'interval_min', label: 'Abgleich alle … Minuten', type: 'number', value: String(i?.interval_min ?? (kind.id === 'duplicati' ? 30 : 5)) },
      { key: 'enabled', label: 'Regelmäßig abgleichen', type: 'check', value: i?.enabled ?? true },
      { key: 'on_start', label: 'Auch beim Start abgleichen', type: 'check', value: i?.on_start ?? true },
      ...(kind.id === 'unraid' || kind.id === 'docker' ? [{ key: 'archive', label: 'Verschwundene Container archivieren', type: 'check' as const, value: o.archive ?? true }] : []),
    ],
    ok: i ? 'Speichern' : 'Anlegen und prüfen',
    submit: async (v) => {
      const options: Record<string, unknown> = { ...o };
      delete options.disks;
      if ('archive' in v) options.archive = v.archive;
      if ('site' in v) { if (v.site.trim()) options.site = v.site.trim(); else delete options.site; }
      if ('host' in v) { if (v.host) options.host = +v.host; else delete options.host; }
      const body = { kind: kind.id, name: v.name, base_url: v.base_url, secret: v.secret ?? '', enabled: v.enabled, on_start: v.on_start, interval_min: Math.round(+v.interval_min) || 0, options };
      if (i) { await put('/integrations/' + i.id, body); done(i.id, body.secret !== '' || body.base_url !== i.base_url || options.site !== o.site); }
      else done((await post<{ id: number }>('/integrations', body)).id, true);
    },
  };
}
