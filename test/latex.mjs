// node test/latex.mjs <outdir> <file.typ…> – builds the LaTeX twin and compares it word by word with Typst's PDF.
import { execFileSync, spawnSync } from 'node:child_process';
import { basename, join } from 'node:path';
const [out, ...files] = process.argv.slice(2), T = process.env.PDFTOTEXT ?? 'pdftotext';
const boxes = pdf => {
  const pages = execFileSync(T, ['-bbox', pdf, '-'], { encoding: 'utf8' }).split('<page ').slice(1);
  return pages.flatMap((p, pg) => [...p.matchAll(/xMin="([\d.-]+)" yMin="([\d.-]+)" xMax="([\d.-]+)" yMax="([\d.-]+)">(.*?)<\/word>/g)].map(m => ({ pg, x: +m[1], X: +m[3], y: (+m[2] + +m[4]) / 2, w: m[5].normalize('NFKC') })));
};
for (const f of files) {
  const n = basename(f, '.typ'), engine = process.env.ENGINE ?? 'pdflatex';
  execFileSync('target/debug/examples/tex', [f, join(out, n + '.tex')], { stdio: 'inherit' });
  const t0 = Date.now();
  const r = spawnSync(engine, ['-interaction=nonstopmode', '-halt-on-error', n + '.tex'], { cwd: out, encoding: 'utf8' });
  const ms = Date.now() - t0;
  if (r.status) { console.log(n, 'LATEX ERROR\n', r.stdout.split('\n').filter(l => /^!|^l\./.test(l)).join('\n')); continue; }
  spawnSync('typst', ['compile', f, join(out, n + '.ref.pdf')]);
  const a = boxes(join(out, n + '.ref.pdf')), b = boxes(join(out, n + '.pdf'));
  let off = 0, max = 0, worst = '', bad = 0, i = 0, j = 0, matched = 0;
  const key = (l, k) => l.map(o => o.w).join('').length;
  void key;
  // align by text; names with letterspacing may split differently
  while (i < a.length && j < b.length) {
    if (a[i].w !== b[j].w) {
      let hit = false;
      for (let d = 1; d < 12 && !hit; d++) for (let e = 0; e <= d && !hit; e++) for (const [p, q] of [[e, d], [d, e]]) if (a[i + p]?.w === b[j + q]?.w && a[i + p]) { bad += Math.max(p, q); i += p; j += q; hit = true; break; }
      if (!hit) { bad++; i++; j++; }
      continue;
    }
    const dx = Math.abs(a[i].x - b[j].x), dy = Math.abs(a[i].y - b[j].y), dd = a[i].pg !== b[j].pg ? 999 : Math.max(dx, dy);
    if (dd > max) { max = dd; worst = `${a[i].w} p${a[i].pg + 1}/${b[j].pg + 1} dx=${dx.toFixed(2)} dy=${dy.toFixed(2)}`; }
    if (dd > 1 && a[i].y > 40) off++;
    matched++; i++; j++;
  }
  console.log(`${n}: ${matched}/${a.length} words matched, ${bad} unmatched, ${off} more than 1pt away, max offset ${max.toFixed(3)}pt (${worst}), ${engine} ${ms}ms`);
}
