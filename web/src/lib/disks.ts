import { app } from './app.svelte';
import { post } from './api';
import { capacity } from './format';
import type { GroupItem } from './types';

/** Rollen der eigenen Felder, am Namen erkannt. */
const ROLE: Record<string, RegExp> = { bought: /^(kauf|gekauft|anschaff)/i, made: /^(herstell|baujahr|produktion)/i, size: /^(größe|groesse|kapaz)/i, smart: /smart/i };
/** Was die Seite auswertet und noch fehlt. */
const WANTED: [role: string, name: string, type: string][] = [['size', 'Größe', 'text'], ['bought', 'Kaufdatum', 'date'], ['smart', 'SMART', 'text']];

const value = (x: GroupItem, role: string): string | null => {
  for (const f of app.meta!.fields) if (ROLE[role].test(f.name) && x.entity.custom[f.id]) return x.entity.custom[f.id];
  return null;
};
const parse = (s: string | null): Date | null => { const m = s?.match(/^(\d{4})(?:-(\d\d))?(?:-(\d\d))?$/); return m ? new Date(+m[1], +(m[2] ?? 7) - 1, +(m[3] ?? 1)) : null; };

/** Kaufdatum, sonst Herstellung. */
export const since = (x: GroupItem) => parse(value(x, 'bought')) ?? parse(value(x, 'made'));
export const years = (x: GroupItem): number | null => { const d = since(x); return d ? Math.max(0, (Date.now() - +d) / (365.25 * 864e5)) : null; };
export const ageText = (y: number) => { const m = Math.floor(y * 12); return m < 12 ? `${m} Mon.` : `${Math.floor(m / 12)} J. ${m % 12 ? `${m % 12} Mon.` : ''}`.trim(); };
/** Bytes aus der Quelle oder aus Text wie `4 TB`. */
export function room(x: GroupItem): number | null {
  if (+(x.extra.size ?? 0) > 0) return +x.extra.size;
  const m = value(x, 'size')?.match(/([\d.,]+)\s*([TG])(i?)B/i);
  if (!m) return null;
  const n = +m[1].replace(/\.(?=\d{3}(\D|$))/g, '').replace(',', '.');
  return n ? n * (m[3] ? 1024 : 1000) ** (m[2].toUpperCase() === 'T' ? 4 : 3) : null;
}
/** Nur was eine Quelle oder ein Eintrag ausdrücklich als schlecht meldet. */
export const bad = (x: GroupItem) => [x.extra.smart, value(x, 'smart'), x.extra.slot_status].some((v) => /fail|error|fehler|defekt|not ok|disk_(dsbl|invalid|wrong)/i.test(v ?? '') && !/(ohne|kein\w*|0) fehler|without error/i.test(v ?? ''));
export const total = (l: GroupItem[]) => { const n = l.reduce((a, x) => a + (room(x) ?? 0), 0); return n ? capacity(n) : ''; };

export const missing = () => WANTED.filter(([r]) => !app.meta!.fields.some((f) => ROLE[r].test(f.name)));
export const addFields = () => app.run(async () => { for (const [, name, type] of missing()) await post('/fields', { name, type, options: [] }); await app.refresh(); }, 'Felder angelegt');
