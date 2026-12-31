// node packaging/linux.mjs <folder with the two Linux programs> <output folder>
// Writes the .deb (Debian, Ubuntu, Mint), the .pkg.tar.zst (Arch, Manjaro) and a .tar.gz for everything else. Needs nothing but Node, so it also runs on Windows.
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { gzipSync, zstdCompressSync } from 'node:zlib';
import { createHash } from 'node:crypto';
const [bin, out] = process.argv.slice(2), V = '1.1.0', here = new URL('.', import.meta.url);
const text = f => Buffer.from(readFileSync(new URL(f, here), 'utf8').replace(/\r\n/g, '\n'));
function tar(entries, pack = b => gzipSync(b, { level: 9 })) {
  const parts = [];
  for (const { name, data, mode = 0o644 } of entries) {
    const dir = name.endsWith('/'), h = Buffer.alloc(512), put = (s, at) => h.write(s, at, 'latin1'), oct = (n, len) => n.toString(8).padStart(len - 1, '0') + '\0';
    put(name, 0); put(oct(dir ? 0o755 : mode, 8), 100); put(oct(0, 8), 108); put(oct(0, 8), 116); put(oct(dir ? 0 : data.length, 12), 124); put(oct(Math.floor(Date.now() / 1000), 12), 136);
    put('        ', 148); put(dir ? '5' : '0', 156); put('ustar\0' + '00', 257); put('root', 265); put('root', 297);
    put(oct([...h].reduce((a, b) => a + b, 0), 7) + ' ', 148);
    parts.push(h); if (!dir) parts.push(data, Buffer.alloc((512 - data.length % 512) % 512));
  }
  return pack(Buffer.concat([...parts, Buffer.alloc(1024)]));
}
const app = readFileSync(`${bin}/pepe-resume`), tui = readFileSync(`${bin}/pepe-resume-tui`), icon = readFileSync(new URL('../assets/icon.png', here)), entry = text('pepe-resume.desktop'), credits = text('../CREDITS.md');
mkdirSync(out, { recursive: true });
writeFileSync(`${out}/pepe-resume-${V}-linux-x86_64.tar.gz`, tar([
  { name: 'pepe-resume/' }, { name: 'pepe-resume/pepe-resume', data: app, mode: 0o755 }, { name: 'pepe-resume/pepe-resume-tui', data: tui, mode: 0o755 },
  { name: 'pepe-resume/install.sh', data: text('install.sh'), mode: 0o755 }, { name: 'pepe-resume/pepe-resume.png', data: icon }, { name: 'pepe-resume/pepe-resume.desktop', data: entry }, { name: 'pepe-resume/CREDITS.md', data: credits }]));
const files = [['usr/bin/pepe-resume', app, 0o755], ['usr/bin/pepe-resume-tui', tui, 0o755], ['usr/share/applications/pepe-resume.desktop', entry], ['usr/share/doc/pepe-resume/copyright', credits], ['usr/share/icons/hicolor/256x256/apps/pepe-resume.png', icon]];
const dirs = [...new Set(files.flatMap(([f]) => f.split('/').slice(0, -1).map((_, i, a) => './' + a.slice(0, i + 1).join('/') + '/')))].sort();
const control = `Package: pepe-resume
Version: ${V}
Architecture: amd64
Maintainer: PepeResume <noreply@localhost>
Installed-Size: ${Math.ceil(files.reduce((a, f) => a + f[1].length, 0) / 1024)}
Depends: libc6 (>= 2.35), libgcc-s1, libstdc++6, libxkbcommon0, libxkbcommon-x11-0, libxcb1, libx11-6, libx11-xcb1, libwayland-client0, libfontconfig1, libfreetype6, libvulkan1, libgl1
Recommends: mesa-vulkan-drivers, libgl1-mesa-dri, xdg-utils, xdg-desktop-portal
Suggests: texlive-latex-extra, texlive-fonts-extra
Section: editors
Priority: optional
Description: Editor for Typst and LaTeX resumes
 Edit resumes with forms, drag and drop and a live preview.
 Includes pepe-resume-tui for the terminal.
`;
const sums = files.map(([f, d]) => `${createHash('md5').update(d).digest('hex')}  ${f}\n`).join('');
const members = [['debian-binary', Buffer.from('2.0\n')], ['control.tar.gz', tar([{ name: './' }, { name: './control', data: Buffer.from(control) }, { name: './md5sums', data: Buffer.from(sums) }])],
  ['data.tar.gz', tar([{ name: './' }, ...dirs.map(name => ({ name })), ...files.map(([f, data, mode]) => ({ name: './' + f, data, mode }))])]];
writeFileSync(`${out}/pepe-resume_${V}_amd64.deb`, Buffer.concat([Buffer.from('!<arch>\n'), ...members.flatMap(([n, d]) => [Buffer.from(n.padEnd(16) + String(Math.floor(Date.now() / 1000)).padEnd(12) + '0     0     100644  ' + String(d.length).padEnd(10) + '`\n'), d, Buffer.alloc(d.length % 2, '\n')])]));

// Arch: install with  sudo pacman -U pepe-resume-${V}-1-x86_64.pkg.tar.zst
const info = `pkgname = pepe-resume
pkgbase = pepe-resume
pkgver = ${V}-1
pkgdesc = Editor for Typst and LaTeX resumes
url = https://typst.app
builddate = ${Math.floor(Date.now() / 1000)}
packager = Unknown Packager
size = ${files.reduce((a, f) => a + f[1].length, 0)}
arch = x86_64
license = custom
depend = glibc
depend = gcc-libs
depend = libglvnd
depend = vulkan-icd-loader
depend = libxkbcommon-x11
depend = libxcb
depend = libx11
depend = wayland
depend = fontconfig
depend = freetype2
depend = libxkbcommon
optdepend = mesa: software and open-source graphics drivers
optdepend = vulkan-driver: faster drawing
optdepend = xdg-utils: open PDFs and folders
optdepend = xdg-desktop-portal: folder chooser
optdepend = texlive-latexextra: LaTeX preview
optdepend = texlive-fontsextra: LaTeX preview
`;
writeFileSync(`${out}/pepe-resume-${V}-1-x86_64.pkg.tar.zst`, tar([{ name: '.PKGINFO', data: Buffer.from(info) }, ...dirs.map(d => ({ name: d.slice(2) })), ...files.map(([name, data, mode]) => ({ name, data, mode }))], b => zstdCompressSync(b)));
