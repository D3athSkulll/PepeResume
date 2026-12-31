// node packaging/pepe.mjs – cuts the sticker out of assets/pepe-source.png. Uses ffmpeg.
import { execFileSync } from 'node:child_process';
const run = (args, input) => execFileSync('ffmpeg', ['-v', 'error', '-y', ...args], { input, maxBuffer: 1 << 28 });
const W = 640, H = 480, src = 'assets/pepe-source.png';
const px = run(['-i', src, '-vf', `scale=${W}:${H}`, '-f', 'rawvideo', '-pix_fmt', 'rgba', '-']);
// The sticker has a white rim. Everything reachable from the edge without crossing it is background.
const at = (x, y) => (y * W + x) * 4, rim = i => Math.min(px[i], px[i + 1], px[i + 2]) > 236;
const out = new Uint8Array(W * H), q = [];
for (let x = 0; x < W; x++) q.push([x, 0], [x, H - 1]);
for (let y = 0; y < H; y++) q.push([0, y], [W - 1, y]);
while (q.length) { const [x, y] = q.pop(); if (x < 0 || y < 0 || x >= W || y >= H || out[y * W + x] || rim(at(x, y))) continue; out[y * W + x] = 1; q.push([x + 1, y], [x - 1, y], [x, y + 1], [x, y - 1]); }
// Keep only the largest piece, so bright creases in the paper disappear.
const seen = new Int32Array(W * H); let best = [];
for (let s = 0; s < W * H; s++) { if (out[s] || seen[s]) continue; const c = [s]; seen[s] = 1; for (let i = 0; i < c.length; i++) { const p = c[i], x = p % W; for (const n of [x ? p - 1 : -1, x < W - 1 ? p + 1 : -1, p - W, p + W]) if (n >= 0 && n < W * H && !out[n] && !seen[n]) { seen[n] = 1; c.push(n); } } if (c.length > best.length) best = c; }
const keep = new Uint8Array(W * H); let x0 = W, y0 = H, x1 = 0, y1 = 0;
for (const p of best) { keep[p] = 1; const x = p % W, y = (p / W) | 0; x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y); }
for (let p = 0; p < W * H; p++) px[p * 4 + 3] = keep[p] ? 255 : 0;
console.log('sticker', x0, y0, x1, y1);
run(['-f', 'rawvideo', '-pix_fmt', 'rgba', '-s', `${W}x${H}`, '-i', '-', '-vf', `crop=${x1 - x0 + 3}:${y1 - y0 + 3}:${x0 - 1}:${y0 - 1},scale=iw*2:-1:flags=lanczos`, 'assets/pepe.png'], px);
