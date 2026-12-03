/** Zerlegt den Filterausdruck nur für die Einfärbung. Gefiltert wird auf dem Server. */
export interface Part { text: string; css: string }

export function paint(q: string, keys: string[]): Part[] {
  const out: Part[] = [];
  for (const m of q.matchAll(/(-?)(\p{L}+):(?![:/])("[^"]*"?|[^\s"]*(?:"[^"]*"?)?)|"[^"]*"?|[^\s]+|\s+/gu)) {
    if (m[2] === undefined) out.push({ text: m[0], css: m[0].trim() ? 'tk-t' : '' });
    else if (!keys.includes(m[2].toLowerCase())) out.push({ text: m[0], css: 'tk-b' });
    else {
      if (m[1]) out.push({ text: m[1], css: 'tk-n' });
      out.push({ text: m[2] + ':', css: 'tk-k' }, { text: m[3], css: 'tk-v' });
    }
  }
  return out;
}
export const quote = (v: string) => (/\s/.test(v) ? `"${v}"` : v);
export const filterLink = (key: string, value: string) => `#/inventar?q=${encodeURIComponent(`${key}:${quote(value)}`)}`;
