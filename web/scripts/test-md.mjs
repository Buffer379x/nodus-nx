// Prüft den Markdown-Leser. Läuft mit „npm run check“.
import assert from 'node:assert/strict';
import { blocks, inline, plain, safe, toggleLine } from '../src/lib/md.ts';

const types = (s) => blocks(s).map((b) => b.t).join();
assert.equal(types('# A\n\nText\nweiter\n\n- a\n- b\n\n1. x\n2. y\n\n> Zitat\n\n```\n<b>\n```\n\n---\n\n| a | b |\n|---|--:|\n| 1 | 2 |'), 'h,p,list,list,quote,code,hr,table');
assert.equal(plain(inline('**fett** und *kursiv* `c*d` ~~weg~~ snake_case_name')), 'fett und kursiv c*d weg snake_case_name');
assert.equal(inline('snake_case_name')[0].t, 'text');
const a = inline('[Gerät](#/geraet/7) [x](javascript:alert(1)) ![b](data:text/html,x) https://beispiel.invalid/a. <mailto:a@beispiel.invalid>');
assert.deepEqual(a.filter((x) => x.t === 'a').map((x) => [x.href, x.out]), [['#/geraet/7', false], ['https://beispiel.invalid/a', true], ['mailto:a@beispiel.invalid', true]]);
assert(!JSON.stringify(a).includes('javascript'));
for (const bad of ['javascript:x', 'data:x', 'vbscript:x', '//fremd', '/api/v1/logout', 'file:///x', ' https://a b', 'JaVaScRiPt:x']) assert(!safe(bad), bad);
// HTML bleibt Text.
assert.equal(plain(inline('<img src=x onerror=alert(1)>')), '<img src=x onerror=alert(1)>');
const l = blocks('- [ ] eins\n- [x] zwei\n  - innen\n  - [ ] tief\n- drei')[0];
assert.deepEqual(l.items.map((x) => [plain(x.kids), x.done, x.line]), [['eins', false, 0], ['zwei', true, 1], ['drei', undefined, 4]]);
assert.deepEqual(l.items[1].sub[0].items.map((x) => [plain(x.kids), x.done, x.line]), [['innen', undefined, 2], ['tief', false, 3]]);
assert.equal(toggleLine('a\n- [ ] b', 1), 'a\n- [x] b');
assert.equal(toggleLine('- [X] b', 0), '- [ ] b');
assert.deepEqual(blocks('> - [ ] im Zitat')[0].kids[0].items[0].line, 0);
assert.equal(blocks('# A\n# A')[1].id, 'a-1');
assert.deepEqual(blocks('| a | b |\n|:-:|--:|\n| 1 |')[0].rows[0].map(plain), ['1', '']);
assert.deepEqual(blocks('3. c\n4. d')[0].start, 3);
assert.equal(blocks('').length, 0);
// Bösartige Eingaben dürfen den Browser nicht aufhalten.
for (const s of ['*', '[', '`', '> ', '- ', '[a](', '**a', '_a ', '|', '~~a', '<https://', '![']) {
  const t = performance.now();
  blocks(s.repeat(20_000 / s.length));
  const ms = performance.now() - t;
  assert(ms < 1500, `${JSON.stringify(s)} dauert ${Math.round(ms)} ms`);
}
console.log('Markdown in Ordnung');
