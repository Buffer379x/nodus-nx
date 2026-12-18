// Prüft, dass jedes Farbschema alle Tokens hat und lesbar ist, und dass jedes Theme vollständig ist.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
const root = new URL('../src/', import.meta.url);
const read = (p) => readFileSync(new URL(p, root), 'utf8');
const BASE = 'bg chrome raised hover sel line line2 tx tx2 mut faint acc acc-soft on-acc ok warn dan dan-soft warn-soft s-u s-r s-d s-m c-obs c-obs-tx c-res c-dhcp mark-l mark-r mark-f'.split(' ');
const PAL = Array.from({ length: 9 }, (_, i) => [`p${i}`, `p${i}-bg`, `p${i}-bd`, `p${i}-tx`]).flat();
const TOKENS = [...BASE, ...PAL];
const bad = [];
const rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
const lum = (h) => rgb(h).map((c) => ((c /= 255) <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)).reduce((s, c, i) => s + c * [0.2126, 0.7152, 0.0722][i], 0);
const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
const schemes = readdirSync(new URL('schemes/', root)).filter((f) => f.endsWith('.css')).map((f) => f.slice(0, -4));
for (const id of schemes) {
  const css = read(`schemes/${id}.css`);
  if (!existsSync(new URL(`schemes/${id}.ts`, root)) || !read(`schemes/${id}.ts`).includes(`id: '${id}'`)) bad.push(`${id}: ${id}.ts fehlt oder hat eine andere id`);
  for (const mode of ['dark', 'light']) {
    const body = css.match(new RegExp(`\\[data-scheme="${id}"\\]\\[data-mode="${mode}"\\] \\{([^}]*)\\}`))?.[1];
    if (!body) { bad.push(`${id} ${mode}: Block fehlt`); continue; }
    const t = Object.fromEntries([...body.matchAll(/--([\w-]+):\s*([^;]+);/g)].map((m) => [m[1], m[2].trim()]));
    for (const k of TOKENS) if (!t[k]) bad.push(`${id} ${mode}: --${k} fehlt`);
    for (const k of Object.keys(t)) if (!TOKENS.includes(k)) bad.push(`${id} ${mode}: --${k} ist unbekannt`);
    const need = (fg, bgs, min) => bgs.forEach((b) => { const r = ratio(t[fg], t[b]); if (r < min) bad.push(`${id} ${mode}: ${fg} auf ${b} nur ${r.toFixed(2)}:1, nötig ${min}:1`); });
    for (const fg of ['tx', 'tx2', 'mut', 'acc', 'ok', 'warn', 'dan', 's-u', 's-r', 's-d', 's-m']) need(fg, ['bg', 'chrome'], 4.5);
    need('mut', ['hover', 'sel'], 4.5); need('tx', ['raised', 'hover', 'sel', 'acc-soft', 'dan-soft', 'warn-soft'], 4.5); need('on-acc', ['acc'], 4.5); need('c-obs-tx', ['c-obs'], 4.5); need('line2', ['bg', 'chrome'], 3);
    for (let i = 0; i < 9; i++) { need(`p${i}`, [`p${i}-bg`], 4.5); need(`p${i}-tx`, [`p${i}`], 4.5); }
  }
}
const themes = readdirSync(new URL('themes/', root), { withFileTypes: true }).filter((d) => d.isDirectory()).map((d) => d.name);
for (const id of themes) {
  for (const f of ['theme.ts', 'theme.css']) if (!existsSync(new URL(`themes/${id}/${f}`, root))) bad.push(`Theme ${id}: ${f} fehlt`);
  if (!read(`themes/${id}/theme.ts`).includes(`id: '${id}'`)) bad.push(`Theme ${id}: id passt nicht zum Ordner`);
  const css = read(`themes/${id}/theme.css`).replace(/\/\*[\s\S]*?\*\//g, '');
  if (/#[0-9a-f]{3,8}\b/i.test(css)) bad.push(`Theme ${id}: feste Farbe, nur Tokens sind erlaubt`);
  for (const v of ['--font', '--mono']) if (!css.includes(`${v}:`)) bad.push(`Theme ${id}: ${v} fehlt`);
  const outer = css.replace(/@font-face\s*\{[^}]*\}/g, '').replace(/\{(?:[^{}]|\{[^{}]*\})*\}/g, ';');
  for (const s of outer.split(';').map((x) => x.trim()).filter(Boolean)) if (!s.startsWith(`[data-theme="${id}"]`)) bad.push(`Theme ${id}: Regel außerhalb des Themes: ${s}`);
}
if (bad.length) { console.error(bad.join('\n')); process.exit(1); }
console.log(`Themes ${themes.join(', ')} und Schemata ${schemes.join(', ')} in Ordnung`);
