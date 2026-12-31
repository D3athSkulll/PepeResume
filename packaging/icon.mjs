// node packaging/icon.mjs – draws the icon at every size Windows and Linux need. Uses the typst command.
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync, rmSync } from 'node:fs';
const sizes = [16, 24, 32, 48, 64, 128, 256], shots = sizes.map(s => { const f = `assets/icon-${s}.png`; execFileSync('typst', ['compile', '--input', `small=${s <= 64 ? 'yes' : 'no'}`, 'assets/icon.typ', f, '--ppi', String(72 * s / 256)]); const b = readFileSync(f); if (!process.argv.includes('--keep')) rmSync(f); return b; });
let at = 6 + 16 * sizes.length;
const head = Buffer.alloc(at); head.writeUInt16LE(1, 2); head.writeUInt16LE(sizes.length, 4);
shots.forEach((b, i) => { const o = 6 + 16 * i; head[o] = head[o + 1] = sizes[i] % 256; head.writeUInt16LE(1, o + 4); head.writeUInt16LE(32, o + 6); head.writeUInt32LE(b.length, o + 8); head.writeUInt32LE(at, o + 12); at += b.length; });
writeFileSync('assets/icon.ico', Buffer.concat([head, ...shots])); writeFileSync('assets/icon.png', shots.at(-1)); writeFileSync('assets/icon-small.png', shots[sizes.indexOf(64)]);
