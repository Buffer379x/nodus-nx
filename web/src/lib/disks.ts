import { capacity } from './format';
import type { Entity, GroupItem } from './types';

const parse = (s: string | null | undefined): Date | null => {
  const m = s?.match(/^(\d{4})(?:-(\d\d))?(?:-(\d\d))?$/);
  return m ? new Date(+m[1], +(m[2] ?? 7) - 1, +(m[3] ?? 1)) : null;
};

/** Kaufdatum, sonst Herstellung. */
export const since = (e: Pick<Entity, 'disk_bought' | 'disk_made'>) => parse(e.disk_bought) ?? parse(e.disk_made);
export const yearsOf = (e: Pick<Entity, 'disk_bought' | 'disk_made'>): number | null => {
  const d = since(e);
  return d ? Math.max(0, (Date.now() - +d) / (365.25 * 864e5)) : null;
};
export const years = (x: GroupItem): number | null => yearsOf(x.entity);
export const ageText = (y: number) => {
  const m = Math.floor(y * 12);
  return m < 12 ? `${m} Mon.` : `${Math.floor(m / 12)} J. ${m % 12 ? `${m % 12} Mon.` : ''}`.trim();
};

/** Bytes aus der Quelle oder aus Text wie `18 TB`. */
export function room(x: GroupItem): number | null {
  if (+(x.extra.size ?? 0) > 0) return +x.extra.size;
  const m = x.entity.disk_size?.match(/([\d.,]+)\s*([TG])(i?)B/i);
  if (!m) return null;
  const n = +m[1].replace(/\.(?=\d{3}(\D|$))/g, '').replace(',', '.');
  return n ? n * (m[3] ? 1024 : 1000) ** (m[2].toUpperCase() === 'T' ? 4 : 3) : null;
}

/** Nur was eine Quelle ausdrücklich als schlecht meldet. */
export const bad = (x: GroupItem) =>
  [x.extra.smart, x.extra.slot_status].some(
    (v) => /fail|error|fehler|defekt|not ok|disk_(dsbl|invalid|wrong)/i.test(v ?? '') && !/(ohne|kein\w*|0) fehler|without error/i.test(v ?? ''),
  );

export const total = (l: GroupItem[]) => {
  const n = l.reduce((a, x) => a + (room(x) ?? 0), 0);
  return n ? capacity(n) : '';
};

export const fmtDate = (v: string | null | undefined) => (v ? v.split('-').reverse().join('.') : '');
