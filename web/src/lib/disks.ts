import { capacity } from './format';
import type { Entity, GroupItem } from './types';

const parse = (s: string | null | undefined): Date | null => {
  const v = s?.trim();
  if (!v) return null;
  let m = v.match(/^(\d{4})(?:-(\d{1,2}))?(?:-(\d{1,2}))?$/);
  if (m) return new Date(+m[1], +(m[2] ?? 7) - 1, +(m[3] ?? 1));
  m = v.match(/^(\d{1,2})\.(\d{1,2})\.(\d{4})$/);
  if (m) return new Date(+m[3], +m[2] - 1, +m[1]);
  m = v.match(/^(\d{1,2})[./](\d{4})$/);
  if (m) return new Date(+m[2], +m[1] - 1, 1);
  m = v.match(/^(\d{4})\/(\d{1,2})$/);
  if (m) return new Date(+m[1], +m[2] - 1, 1);
  m = v.match(/\b((?:19|20)\d{2})\b/);
  return m ? new Date(+m[1], 6, 1) : null;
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

export interface AgeThresholds { yellow: number; red: number }
export const DEFAULT_AGE: AgeThresholds = { yellow: 3, red: 5 };

export function ageThresholds(settings?: Record<string, any> | null): AgeThresholds {
  const d = settings?.disks;
  const y = Number(d?.age_yellow);
  const r = Number(d?.age_red);
  if (Number.isInteger(y) && Number.isInteger(r) && y >= 1 && r > y && r <= 50) return { yellow: y, red: r };
  return DEFAULT_AGE;
}

export function ageLevel(y: number, t: AgeThresholds = DEFAULT_AGE): 'ok' | 'warn' | 'dan' {
  return y >= t.red ? 'dan' : y >= t.yellow ? 'warn' : 'ok';
}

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

export const fmtDate = (v: string | null | undefined) => {
  if (!v) return '';
  return /^\d{4}-\d{2}-\d{2}$/.test(v) ? v.split('-').reverse().join('.') : v;
};

export const todayEu = () => {
  const d = new Date();
  return `${String(d.getDate()).padStart(2, '0')}.${String(d.getMonth() + 1).padStart(2, '0')}.${d.getFullYear()}`;
};

export const isEuDate = (v: string) => {
  const m = v.trim().match(/^(\d{2})\.(\d{2})\.(\d{4})$/);
  if (!m) return false;
  const d = +m[1], mo = +m[2], y = +m[3];
  if (y < 1900 || y > 2100 || mo < 1 || mo > 12 || d < 1) return false;
  const test = new Date(y, mo - 1, d);
  return test.getFullYear() === y && test.getMonth() === mo - 1 && test.getDate() === d;
};
