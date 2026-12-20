import { app } from './app.svelte';
import { del, get, post, put } from './api';
import type { Job, Ref } from './types';

export const DAYS = ['Mo', 'Di', 'Mi', 'Do', 'Fr', 'Sa', 'So'];
const DAY = ['Montag', 'Dienstag', 'Mittwoch', 'Donnerstag', 'Freitag', 'Samstag', 'Sonntag'];
/** Montag zuerst. */
export const weekday = (d: Date) => (d.getDay() + 6) % 7;
export const midnight = (d: Date, add = 0) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + add);
export const monday = (d: Date) => midnight(d, -weekday(d));

type Step = [n: number, unit: string];
const steps = (s: string): Step[] => [...s.matchAll(/(\d+)([smhDWMY])/g)].map((m) => [+m[1], m[2]]).filter(([n]) => (n as number) > 0) as Step[];
/** `n`-mal den Abstand weiter, in örtlicher Zeit, damit die Uhrzeit über die Zeitumstellung gleich bleibt. */
function shift(at: Date, l: Step[], n: number): Date {
  const d = new Date(at);
  for (const [k, u] of l) {
    if (u === 'D') d.setDate(d.getDate() + k * n);
    else if (u === 'W') d.setDate(d.getDate() + 7 * k * n);
    else if (u === 'M') d.setMonth(d.getMonth() + k * n);
    else if (u === 'Y') d.setFullYear(d.getFullYear() + k * n);
    else d.setTime(d.getTime() + k * n * { s: 1e3, m: 6e4, h: 36e5 }[u as 's']!);
  }
  return d;
}
const next = (j: Job) => j.observed?.next ?? (j.manual.time ? null : j.manual.next) ?? null;
const repeat = (j: Job) => j.observed?.repeat ?? j.manual.repeat ?? null;
/** Zugelassene Wochentage, leer heißt alle. */
const allowed = (j: Job) => j.observed?.days ?? j.manual.days ?? [];
export const paused = (j: Job) => !!j.observed && !j.observed.enabled;

/** Geplante Läufe von `from` bis vor `to`. */
export function plan(j: Job, from: Date, to: Date): Date[] {
  const days = allowed(j), ok = (d: Date) => !days.length || days.includes(weekday(d)), out: Date[] = [];
  if (j.manual.time && !j.observed) {
    const [h, m] = j.manual.time.split(':').map(Number);
    for (let d = midnight(from); d < to; d = midnight(d, 1)) { const x = new Date(d.getFullYear(), d.getMonth(), d.getDate(), h, m); if (x >= from && x < to && ok(x)) out.push(x); }
    return out;
  }
  const n = next(j), l = steps(repeat(j) ?? '');
  if (n == null || paused(j)) return out;
  const at = new Date(n);
  if (!l.length) return at >= from && at < to ? [at] : out;
  // Grob an den Anfang springen, dann schrittweise.
  const len = Math.max(6e4, shift(at, l, 1).getTime() - n);
  let k = Math.floor((from.getTime() - n) / len) - 1;
  for (let i = 0; i < 800; i++, k++) { const x = shift(at, l, k); if (x >= to) break; if (x >= from && ok(x)) out.push(x); }
  return out;
}
export const upcoming = (j: Job, now = Date.now()): Date | null => { const n = j.observed?.next; return n && n >= now && !paused(j) ? new Date(n) : (plan(j, new Date(now), new Date(now + 400 * 864e5))[0] ?? null); };

const UNIT: Record<string, [one: string, n: string]> = { s: ['sekündlich', 'Sekunden'], m: ['minütlich', 'Minuten'], h: ['stündlich', 'Stunden'], D: ['täglich', 'Tage'], W: ['wöchentlich', 'Wochen'], M: ['monatlich', 'Monate'], Y: ['jährlich', 'Jahre'] };
export const clock = (d: Date) => d.toLocaleTimeString('de-DE', { hour: '2-digit', minute: '2-digit' });
export const day = (d: Date) => `${DAYS[weekday(d)]} ${d.toLocaleDateString('de-DE', { day: '2-digit', month: '2-digit' })}`;
export const moment = (ms: number | Date | null | undefined) => { if (ms == null) return ''; const d = new Date(ms); return `${d.toDateString() === new Date().toDateString() ? 'heute' : day(d)} ${clock(d)}`; };
/** Zeitplan in Worten. */
export function schedule(j: Job): string {
  const days = [...allowed(j)].sort(), names = days.length && days.length < 7 ? days.map((d) => DAYS[d]).join(', ') : '';
  if (j.manual.time && !j.observed) return `${names || 'täglich'} ${j.manual.time}`;
  const n = next(j);
  if (n == null) return '';
  const l = steps(repeat(j) ?? ''), at = new Date(n);
  if (!l.length) return `einmal, ${moment(at)}`;
  const [k, u] = l[0], every = l.length > 1 ? repeat(j)! : k === 1 ? UNIT[u][0] : `alle ${k} ${UNIT[u][1]}`;
  if (u === 'W' && l.length === 1) return `${every}, ${names || DAY[weekday(at)]} ${clock(at)}`;
  return [names && k === 1 && u === 'D' ? names : [every, names].filter(Boolean).join(', '), 'smh'.includes(u) ? '' : clock(at)].filter(Boolean).join(' ');
}
export const duration = (s: number | null | undefined) => (s == null ? '' : s < 90 ? `${s} s` : s < 5400 ? `${Math.round(s / 60)} min` : `${Math.floor(s / 3600)} h ${String(Math.floor((s % 3600) / 60)).padStart(2, '0')}`);
export const bytes = (b: number | null | undefined) => { if (b == null) return ''; let i = 0, x = b; while (x >= 1000 && i < 4) { x /= 1000; i++; } return `${x.toLocaleString('de-DE', { maximumFractionDigits: i && x < 100 ? 1 : 0 })} ${['B', 'KB', 'MB', 'GB', 'TB'][i]}`; };
const TARGET: Record<string, string> = { file: 'Ordner', s3: 'S3', b2: 'Backblaze B2', ssh: 'SFTP', webdav: 'WebDAV', webdavs: 'WebDAV', ftp: 'FTP', ftps: 'FTP', aftp: 'FTP', smb: 'SMB', googledrive: 'Google Drive', gcs: 'Google Cloud Storage', onedrivev2: 'OneDrive', azure: 'Azure Blob', dropbox: 'Dropbox', rclone: 'Rclone', openstack: 'OpenStack', jottacloud: 'Jottacloud', box: 'Box', storj: 'Storj', tardigrade: 'Storj', msgroup: 'Microsoft Group', sharepoint: 'SharePoint', mega: 'Mega', pcloud: 'pCloud' };

export const J = {
  text: (j: Job) => j.manual.description ?? j.observed?.description ?? '',
  keep: (j: Job) => j.manual.keep ?? j.observed?.keep ?? '',
  target: (j: Job) => j.manual.target ?? (j.observed?.target ? (TARGET[j.observed.target] ?? j.observed.target) : ''),
};
/** Zeichen, Farbe und Text zum letzten Stand. */
export function result(j: Job): [glyph: string, css: string, text: string] {
  if (!j.present) return ['unknown', 'mut', 'nicht mehr gemeldet'];
  if (j.failed) return ['err', 'dan', 'fehlgeschlagen'];
  if (paused(j)) return ['unknown', 'mut', 'pausiert'];
  return j.runs.length ? ['yes', 'ok', 'in Ordnung'] : ['unknown', 'mut', 'ohne Rückmeldung'];
}

const body = (j: Job, manual: Record<string, unknown>, entities = j.entities.map((e) => e.id)) => ({ manual, entities });

export function jobForm(j?: Job) {
  const own = !j?.integration, m = j?.manual ?? {};
  app.form = {
    title: j ? `${j.name} bearbeiten` : 'Neuer Job',
    text: own ? undefined : 'Name und Zeitplan kommen aus Duplicati. Leere Angaben übernehmen, was Duplicati meldet.',
    fields: [
      ...(own ? [{ key: 'name', label: 'Name', value: m.name ?? '', required: true }, { key: 'time', label: 'Uhrzeit', value: m.time ?? '', placeholder: '03:00', hint: 'Stunde und Minute, leer ohne festen Plan' }, ...DAY.map((t, i) => ({ key: 'd' + i, label: t, type: 'check' as const, value: !m.days?.length || m.days.includes(i) }))] : []),
      { key: 'description', label: 'Inhalt', value: m.description ?? '', placeholder: j?.observed?.description ?? '', hint: 'Was gesichert wird' },
      { key: 'keep', label: 'Aufbewahrung', value: m.keep ?? '', placeholder: j?.observed?.keep ?? '' },
      { key: 'target', label: 'Ziel', value: m.target ?? '', placeholder: j?.observed ? J.target({ ...j, manual: {} }) : '' },
      { key: 'copy', label: 'Zweitkopie', value: m.copy ?? '', hint: 'Wo eine weitere Kopie liegt' },
      { key: 'restored', label: 'Zuletzt zurückgespielt', type: 'text', placeholder: 'dd.mm.yyyy', value: m.restored ? m.restored.split('-').reverse().join('.') : '' },
      { key: 'restored_note', label: 'Was dabei geprüft wurde', value: m.restored_note ?? '' },
      { key: 'note', label: 'Notiz', type: 'textarea', value: m.note ?? '' },
    ],
    ok: j ? 'Speichern' : 'Anlegen',
    submit: async (v) => {
      const x: Record<string, unknown> = {};
      for (const [k, t] of Object.entries(v)) if (!/^d\d$/.test(k)) x[k] = t;
      if (own) {
        const days = DAY.map((_, i) => i).filter((i) => v['d' + i]);
        x.days = days.length === 7 ? [] : days;
        // Ein übernommener Plan gilt, bis eine Uhrzeit gesetzt ist.
        if (!v.time) for (const k of ['next', 'repeat']) if (m[k] != null) x[k] = m[k];
      }
      if (j) await put('/jobs/' + j.id, body(j, x));
      else app.go('backup/' + (await post<{ id: number }>('/jobs', { manual: x, entities: [] })).id);
      app.say('Job gespeichert');
    },
  };
}

export async function linkForm(j: Job) {
  const list = await app.run(() => get<{ rows: Ref[] }>('/entities?sort=name'));
  if (!list) return;
  const others = list.rows.filter((x) => !j.entities.some((e) => e.id === x.id)), label = (x: Ref) => (x.ip ? `${x.name} (${x.ip})` : x.name);
  app.form = {
    title: 'Gerät verknüpfen', fields: [{ key: 'e', label: 'Was der Job sichert', required: true, list: others.map(label), hint: 'Namen oder Adresse eingeben und auswählen' }], ok: 'Verknüpfen',
    submit: async (v) => {
      const x = others.find((o) => label(o) === v.e) ?? others.find((o) => o.name === v.e);
      if (!x) throw new Error('Bitte einen Eintrag aus der Liste wählen.');
      await put('/jobs/' + j.id, body(j, j.manual, [...j.entities.map((e) => e.id), x.id]));
      app.say(`${x.name} verknüpft`);
    },
  };
}
export const unlink = (j: Job, id: number) => app.run(() => put('/jobs/' + j.id, body(j, j.manual, j.entities.map((e) => e.id).filter((e) => e !== id))), 'Verknüpfung gelöst');
export const removeJob = (j: Job) => app.confirm('Job löschen', `„${j.name}“ wird mit seinen beobachteten Läufen gelöscht.`, 'Löschen', async () => { await del('/jobs/' + j.id); app.say(`${j.name} gelöscht`); app.go('backup'); });
