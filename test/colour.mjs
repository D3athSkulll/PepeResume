// node test/colour.mjs <dir> <name…> – compares ink colour, cell by cell, between <name>.ref.pdf (Typst) and <name>.pdf (LaTeX).
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
const [dir, ...names] = process.argv.slice(2), T = process.env.PDFTOPPM ?? 'pdftoppm';
const load = f => { const b = readFileSync(f), m = /^P6\s+(\d+)\s+(\d+)\s+255\s/.exec(b.subarray(0, 40).toString('latin1')); return { w: +m[1], h: +m[2], d: b.subarray(m[0].length) }; };
const cells = p => { // average colour of the darkest ink in each 24×12 px cell
  const o = new Map();
  for (let y = 0; y < p.h; y++) for (let x = 0; x < p.w; x++) {
    const i = (y * p.w + x) * 3, r = p.d[i], g = p.d[i + 1], b = p.d[i + 2], ink = 255 - Math.min(r, g);
    if (ink < 120) continue;
    const k = ((y / 12) | 0) * 1000 + ((x / 24) | 0), c = o.get(k) ?? o.set(k, [0, 0, 0]).get(k);
    c[0] += ink; c[1] += b - r; c[2] += 1;
  }
  return o;
};
let bad = 0;
for (const n of names) {
  for (const [s, t] of [['.ref', 'a'], ['', 'b']]) execFileSync(T, ['-r', '144', `${dir}/${n}${s}.pdf`, `${dir}/${n}.${t}`]);
  const pages = t => readdirSync(dir).filter(f => f.startsWith(`${n}.${t}-`) && f.endsWith('.ppm')).sort().map(f => cells(load(`${dir}/${f}`)));
  const A = pages('a'), B = pages('b'); let total = 0, off = 0, light = 0;
  A.forEach((a, i) => { for (const [k, x] of a) { const y = B[i]?.get(k); if (!y || x[2] < 12 || y[2] < 12) continue; total++; if (Math.abs(x[1] / x[2] - y[1] / y[2]) > 35) off++; if (Math.abs(x[0] / x[2] - y[0] / y[2]) > 25) light++; } });
  console.log(`${n}: ${total} areas compared, ${off} with the wrong hue, ${light} too light or dark`);
  if (off + light > total * 0.02) bad++;
}
process.exit(bad ? 1 : 0);
