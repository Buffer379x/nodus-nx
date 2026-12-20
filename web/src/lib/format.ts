import type { Change } from './types';

export const KIND_ICON: Record<string, string> = {
  gateway: 'router', switch: 'network', ap: 'access-point', server: 'server', vm: 'server-2', container: 'box', computer: 'device-desktop', mobile: 'device-mobile', iot: 'plug', media: 'device-tv', printer: 'printer', disk: 'database', other: 'puzzle', unknown: 'help-circle',
};
export const FIELD: Record<string, string> = {
  name: 'Name', kind: 'Art', hostname: 'Hostname', category: 'Kategorie', host: 'Läuft auf', vendor: 'Hersteller', model: 'Modell', os: 'System', location: 'Standort', description: 'Beschreibung', url: 'Weboberfläche', image: 'Image', netmode: 'Netzmodus', ports: 'Ports',
  bay: 'Bay', disk_media: 'Typ', disk_size: 'Größe', disk_rpm: 'RPM', disk_cache: 'Puffer', disk_interface: 'Anschluss', disk_serial: 'Seriennummer', disk_firmware: 'Firmware', disk_fw_update: 'Firmware-Update', disk_made: 'Herstellungsdatum', disk_bought: 'Kaufdatum',
  tags: 'Tags', interface: 'Schnittstelle', cidr: 'Präfix', vlan: 'VLAN', gateway: 'Gateway', dhcp: 'DHCP-Bereich', reserved: 'Reservierung', ip: 'Adresse', mac: 'MAC', status: 'Status', split: 'Trennung',
};
export const EXTRA: Record<string, string> = { slot: 'Platz', slot_status: 'Zustand', size: 'Größe', fs: 'Dateisystem', serial: 'Seriennummer', firmware: 'Firmware', interface: 'Anschluss', device: 'Gerätename', media: 'Bauart', smart: 'SMART', project: 'Projekt', comment: 'Bemerkung' };
/** Bereiche eines Hosts. */
export const GROUP: Record<string, { one: string; many: string; icon: string }> = { container: { one: 'Container', many: 'Container', icon: 'box' }, vm: { one: 'VM', many: 'VMs', icon: 'server-2' }, disk: { one: 'Disk', many: 'Disks', icon: 'database' }, weitere: { one: 'Eintrag', many: 'Weitere', icon: 'puzzle' } };
export const SOURCE: Record<string, [name: string, short: string, css: string]> = { unifi: ['UniFi', 'U', 'su'], unraid: ['Unraid', 'R', 'sr-'], docker: ['Docker', 'D', 'sd'], duplicati: ['Duplicati', 'B', 'tx2'], manual: ['Manuell', 'M', 'sm'] };
export const SRC = ['unifi', 'unraid', 'docker', 'manual'];
export const MEDIUM: Record<string, string> = { lan: 'LAN', wifi: 'WLAN', virtual: 'virtuell', other: 'sonstige' };
export const ASSIGN: Record<string, string> = { static: 'fest', dhcp: 'DHCP', unknown: 'unbekannt' };
export const SCOPE: Record<string, string> = { lan: 'eigene Adresse', docker_internal: 'intern (Docker)', host_shared: 'Adresse des Hosts' };
export const PALETTE = ['Grau', 'Blau', 'Petrol', 'Grün', 'Oliv', 'Ocker', 'Rost', 'Koralle', 'Erika'] as const;
export const CELL: Record<string, string> = { observed: 'bestätigt', historical: 'zuletzt gesehen', configured: 'fest eingetragen', documented: 'nur eingetragen', reserved: 'reserviert', dhcp: 'DHCP-Bereich', unknown: 'nicht beobachtet', conflict: 'Konflikt', gateway: 'Gateway', archived: 'archiviert', net: 'Netz oder Broadcast' };
export const FLAG: Record<string, [sign: string, css: string, text: string]> = { archiviert: ['#', 'mut', 'archiviert'], konflikt: ['!', 'dan', 'Adresskonflikt'], neu: ['+', 'ok', 'neu erkannt'], manuell: ['~', 'sm', 'manueller Wert verdeckt eine Quelle'], offen: ['?', 'warn', 'Art unbekannt'] };
/** Befunde zu mehrfach beanspruchten Adressen: Überschrift und Art. */
export const FINDING: Record<string, [title: string, kind: string]> = { current: ['ist doppelt belegt', 'Adresskonflikt'], documented: ['ist doppelt dokumentiert', 'Dokumentation'], potential: ['ist widersprüchlich belegt', 'Möglicher Konflikt'], duplicate: ['steht an zwei Einträgen mit derselben MAC', 'Doppelter Eintrag'] };
export const flagOf = (flags: string[]) => ['archiviert', 'konflikt', 'neu', 'manuell', 'offen'].find((f) => flags.includes(f));

const d2 = new Intl.DateTimeFormat('de-DE', { day: '2-digit', month: '2-digit' });
const t2 = new Intl.DateTimeFormat('de-DE', { hour: '2-digit', minute: '2-digit' });
const full = new Intl.DateTimeFormat('de-DE', { dateStyle: 'medium', timeStyle: 'short' });
const today = (ms: number) => new Date(ms).toDateString() === new Date().toDateString();
export const when = (ms: number | null | undefined) => (ms == null ? 'nie' : today(ms) ? t2.format(ms) : `${d2.format(ms)} ${t2.format(ms)}`);
export const exact = (ms: number | null | undefined) => (ms == null ? 'nie' : full.format(ms));
export const plural = (n: number, a: string, b: string) => `${n.toLocaleString('de-DE')} ${n === 1 ? a : b}`;
export const size = (b: number) => (b < 1024 * 1024 ? `${Math.max(1, Math.round(b / 1024))} KB` : `${(b / 1024 / 1024).toLocaleString('de-DE', { maximumFractionDigits: 1 })} MB`);
/** Größen von Datenträgern, wie Hersteller sie angeben. */
export const capacity = (b: number) => (b >= 1e12 ? `${(b / 1e12).toLocaleString('de-DE', { maximumFractionDigits: 2 })} TB` : `${Math.round(b / 1e9).toLocaleString('de-DE')} GB`);
/** Zusatzangabe einer Quelle, lesbar. */
export const extra = (k: string, v: string) => (k === 'size' && +v > 0 ? capacity(+v) : v);
export const splitIp = (ip: string): [string, string] => {
  const i = Math.max(ip.lastIndexOf('.'), ip.lastIndexOf(':')) + 1;
  return [ip.slice(0, i), ip.slice(i)];
};
export const isV4 = (ip: string) => ip.includes('.');
export const num4 = (ip: string) => ip.split('.').reduce((a, b) => a * 256 + +b, 0);
export const ip4 = (n: number) => [24, 16, 8, 0].map((s) => Math.floor(n / 2 ** s) % 256).join('.');

/** Zeichen und Text für eine Zeile im Verlauf. */
export function describe(c: Change): { sign: string; css: string; text: string } {
  const f = c.field ? (FIELD[c.field] ?? c.field) : '';
  switch (c.kind) {
    case 'created': return { sign: '+', css: 'ok', text: 'angelegt' };
    case 'deleted': return { sign: '−', css: 'dan', text: 'gelöscht' };
    case 'archived': return { sign: '#', css: 'mut', text: 'archiviert' };
    case 'restored': return { sign: '+', css: 'ok', text: 'aus dem Archiv geholt' };
    case 'network': return { sign: c.old && !c.new ? '−' : c.old ? '~' : '+', css: c.old && !c.new ? 'dan' : c.old ? 'mut' : 'ok', text: f || (c.new ? 'Netz angelegt' : 'Netz entfernt') };
    case 'job': return { sign: c.new ? '+' : '−', css: c.new ? 'ok' : 'dan', text: c.new ? 'Job angelegt' : 'Job entfernt' };
    case 'page': return { sign: c.old && c.new ? '~' : c.new ? '+' : '−', css: c.old && c.new ? 'sm' : c.new ? 'ok' : 'dan', text: c.old && c.new ? 'Seite geändert' : c.new ? 'Seite angelegt' : 'Seite gelöscht' };
    case 'linked': return { sign: '=', css: 'ok', text: 'zugeordnet' };
    case 'merged': return { sign: '=', css: 'sm', text: 'zusammengeführt' };
    case 'split': return { sign: '~', css: 'sm', text: 'getrennt' };
    case 'separate': return { sign: '~', css: 'sm', text: 'bleibt getrennt von' };
    case 'integration': return c.field === 'error' ? { sign: '!', css: 'dan', text: 'Abgleich gestört' } : c.field === 'ok' ? { sign: '+', css: 'ok', text: 'Abgleich läuft wieder' } : { sign: c.new ? '+' : '−', css: c.new ? 'ok' : 'dan', text: c.new ? 'Anbindung angelegt' : 'Anbindung entfernt' };
    case 'undo': return { sign: '~', css: 'mut', text: `${f}, rückgängig` };
    default: return { sign: '~', css: c.source === 'manual' ? 'sm' : 'mut', text: f };
  }
}
