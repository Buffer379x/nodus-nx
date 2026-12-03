/** Markdown ohne HTML: Text wird zu Bausteinen, die Svelte als Text ausgibt. */
export type Inline = { t: 'text' | 'code' | 'b' | 'i' | 's'; v: string; kids?: Inline[] } | { t: 'a'; href: string; out: boolean; kids: Inline[] } | { t: 'br' };
export type Item = { kids: Inline[]; done?: boolean; line: number; sub?: Block[] };
export type Block = { t: 'h'; n: number; kids: Inline[]; id: string } | { t: 'p'; kids: Inline[] } | { t: 'code'; v: string } | { t: 'quote'; kids: Block[] } | { t: 'list'; ordered: boolean; start: number; items: Item[] } | { t: 'table'; head: Inline[][]; rows: Inline[][][]; align: string[] } | { t: 'hr' };

/** Nur Ziele, die nichts ausführen können. */
export const safe = (h: string) => /^(https?:\/\/|mailto:|#\/)[^\s]*$/i.test(h);
const link = (href: string, kids: Inline[]): Inline => ({ t: 'a', href, out: !href.startsWith('#'), kids });

export function inline(s: string): Inline[] {
  const out: Inline[] = [];
  let buf = '';
  const flush = () => { if (buf) out.push({ t: 'text', v: buf }); buf = ''; };
  for (let i = 0; i < s.length; ) {
    const r = s.slice(i);
    let m: RegExpMatchArray | null;
    if (s[i] === '\\' && /[\\`*_[\]()#+\-.!~|>]/.test(s[i + 1] ?? '')) { buf += s[i + 1]; i += 2; continue; }
    if ((m = r.match(/^(`+)([\s\S]*?[^`])\1(?!`)/))) { flush(); out.push({ t: 'code', v: m[2].trim() }); i += m[0].length; continue; }
    if ((m = r.match(/^!?\[((?:[^[\]\\]|\\.)*)\]\(\s*([^)\s]+)(?:\s+"[^"]*")?\s*\)/))) {
      if (safe(m[2])) { flush(); out.push(link(m[2], inline(m[1] || m[2]))); } else buf += m[1];
      i += m[0].length; continue;
    }
    if ((m = r.match(/^<(https?:\/\/[^\s<>]+|mailto:[^\s<>]+)>/))) { flush(); out.push(link(m[1], [{ t: 'text', v: m[1].replace(/^mailto:/, '') }])); i += m[0].length; continue; }
    if ((m = r.match(/^https?:\/\/[^\s<>()]*[^\s<>().,;:!?"']/)) && !/[\w/]/.test(s[i - 1] ?? '')) { flush(); out.push(link(m[0], [{ t: 'text', v: m[0] }])); i += m[0].length; continue; }
    if ((m = r.match(/^(\*\*|__)(?=\S)([\s\S]*?\S)\1/))) { flush(); out.push({ t: 'b', v: '', kids: inline(m[2]) }); i += m[0].length; continue; }
    if ((m = r.match(/^~~(?=\S)([\s\S]*?\S)~~/))) { flush(); out.push({ t: 's', v: '', kids: inline(m[1]) }); i += m[0].length; continue; }
    if ((m = r.match(/^([*_])(?=\S)((?:(?!\1)[\s\S])*?\S)\1(?!\w)/)) && !/\w/.test(s[i - 1] ?? '')) { flush(); out.push({ t: 'i', v: '', kids: inline(m[2]) }); i += m[0].length; continue; }
    if ((m = r.match(/^( {2,}|\\)\n/))) { flush(); out.push({ t: 'br' }); i += m[0].length; continue; }
    buf += s[i++];
  }
  flush();
  return out;
}
export const plain = (l: Inline[]): string => l.map((x) => (x.t === 'br' ? ' ' : x.t === 'a' ? plain(x.kids) : x.kids ? plain(x.kids) : x.v)).join('');

const LI = /^(\s*)(?:[-*+]|(\d{1,9})[.)])\s+(.*)$/;
const FENCE = /^\s{0,3}(```+|~~~+)/;
const HR = /^\s{0,3}([-*_])(?:\s*\1){2,}\s*$/;
const starts = (l: string) => /^#{1,6}\s/.test(l) || /^>/.test(l) || FENCE.test(l) || HR.test(l) || LI.test(l);
const cells = (l: string) => l.trim().replace(/^\||\|$/g, '').split(/(?<!\\)\|/).map((c) => c.trim().replace(/\\\|/g, '|'));

export function blocks(src: string): Block[] { return parse(src.replace(/\r\n?/g, '\n').split('\n'), 0, 0, new Map()); }

function parse(L: string[], base: number, depth: number, ids: Map<string, number>): Block[] {
  const out: Block[] = [];
  let i = 0;
  while (i < L.length) {
    const l = L[i];
    let m: RegExpMatchArray | null;
    if (!l.trim()) { i++; continue; }
    if ((m = l.match(FENCE))) {
      const end = m[1], c: string[] = [];
      for (i++; i < L.length && !L[i].trim().startsWith(end); i++) c.push(L[i]);
      i++;
      out.push({ t: 'code', v: c.join('\n') });
      continue;
    }
    if ((m = l.match(/^(#{1,6})\s+(.*?)\s*#*$/))) {
      const kids = inline(m[2]), b = plain(kids).toLowerCase().replace(/[^\p{L}\d]+/gu, '-').replace(/^-|-$/g, '') || 'abschnitt', n = ids.get(b) ?? 0;
      ids.set(b, n + 1);
      out.push({ t: 'h', n: m[1].length, kids, id: n ? `${b}-${n}` : b });
      i++;
      continue;
    }
    if (HR.test(l)) { out.push({ t: 'hr' }); i++; continue; }
    if (l.startsWith('>')) {
      const c: string[] = [], at = i;
      while (i < L.length && L[i].startsWith('>')) c.push(L[i++].replace(/^> ?/, ''));
      out.push({ t: 'quote', kids: depth < 6 ? parse(c, base + at, depth + 1, ids) : [{ t: 'p', kids: inline(c.join('\n')) }] });
      continue;
    }
    if (l.includes('|') && /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/.test(L[i + 1] ?? '') && (L[i + 1].includes('|') || l.trim().startsWith('|'))) {
      const head = cells(l), align = cells(L[i + 1]).map((c) => (/^:.*:$/.test(c) ? 'center' : c.endsWith(':') ? 'right' : '')), rows: Inline[][][] = [];
      for (i += 2; i < L.length && L[i].includes('|') && L[i].trim(); i++) { const c = cells(L[i]); rows.push(head.map((_, k) => inline(c[k] ?? ''))); }
      out.push({ t: 'table', head: head.map(inline), rows, align });
      continue;
    }
    if ((m = l.match(LI))) {
      const indent = m[1].length, ordered = m[2] !== undefined, items: Item[] = [], start = +(m[2] ?? 1);
      while (i < L.length) {
        const x = L[i].match(LI);
        if (!x || x[1].length > indent + 1 || x[1].length < indent || (x[2] !== undefined) !== ordered) break;
        const line = base + i, text = [x[3]], sub: string[] = [];
        let subAt = 0;
        for (i++; i < L.length; i++) {
          const n = L[i], y = n.match(LI), deep = n.search(/\S/);
          if (!n.trim()) { if (sub.length && (L[i + 1] ?? '').search(/\S/) > indent + 1) { sub.push(''); continue; } break; }
          if (y && y[1].length <= indent + 1) break;
          if (y || (sub.length && deep > indent + 1)) { if (!sub.length) subAt = i; sub.push(n); continue; }
          if (starts(n)) break;
          text.push(n.trim());
        }
        while (i < L.length && !L[i].trim() && LI.test(L[i + 1] ?? '') && (L[i + 1].match(LI)![2] !== undefined) === ordered && L[i + 1].match(LI)![1].length === indent) i++;
        const c = text[0].match(/^\[([ xX])\]\s+(.*)$/);
        if (c) text[0] = c[2];
        const cut = Math.min(...sub.filter((s) => s.trim()).map((s) => s.search(/\S/)));
        items.push({ kids: inline(text.join('\n')), line, done: c ? c[1] !== ' ' : undefined, sub: sub.length && depth < 6 ? parse(sub.map((s) => s.slice(cut)), base + subAt, depth + 1, ids) : undefined });
      }
      out.push({ t: 'list', ordered, start, items });
      continue;
    }
    const c = [l];
    for (i++; i < L.length && L[i].trim() && !starts(L[i]); i++) c.push(L[i]);
    out.push({ t: 'p', kids: inline(c.map((x) => x.replace(/^\s+/, '')).join('\n')) });
  }
  return out;
}

/** Häkchen in Zeile `line` umschalten. */
export const toggleLine = (src: string, line: number) => { const L = src.split('\n'); if (L[line] !== undefined) L[line] = L[line].replace(/\[([ xX])\]/, (_, c) => (c === ' ' ? '[x]' : '[ ]')); return L.join('\n'); };
