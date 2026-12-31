// Files, backups, LaTeX runs and environment details.
use serde_json::{json, Value};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Component, Path, PathBuf};
use chrono::{Datelike, Timelike};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const STATE: &str = ".pepe-resume";
/// How many old versions of each file are kept.
pub static BACKUPS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(30);

fn now() -> [u32; 7] {
    let t = chrono::Local::now();
    [t.year() as u32, t.month(), t.day(), t.hour(), t.minute(), t.second(), t.timestamp_subsec_millis()]
}
pub fn local_date() -> (i32, u8, u8) {
    let t = now();
    (t[0] as i32, t[1] as u8, t[2] as u8)
}

/// A command that never flashes a console window.
fn quiet(cmd: &str) -> Command {
    let mut c = Command::new(cmd);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // CREATE_NO_WINDOW
    c.stdin(Stdio::null());
    c
}

fn env_dir(var: &str, home_sub: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(home_sub)))
}
pub fn data_dir() -> PathBuf {
    let base = if cfg!(windows) { env_dir("LOCALAPPDATA", "AppData/Local") } else { env_dir("XDG_DATA_HOME", ".local/share") };
    base.unwrap_or_else(std::env::temp_dir).join(if cfg!(windows) { "PepeResume" } else { "pepe-resume" })
}
/// Where the Typst CLI looks for packages: its data folder, then its cache (downloads go there).
pub fn package_bases() -> Vec<PathBuf> {
    let dirs = if cfg!(windows) { [env_dir("APPDATA", "AppData/Roaming"), env_dir("LOCALAPPDATA", "AppData/Local")] }
        else { [env_dir("XDG_DATA_HOME", ".local/share"), env_dir("XDG_CACHE_HOME", ".cache")] };
    dirs.into_iter().flatten().map(|d| d.join("typst").join("packages")).collect()
}
pub fn latex_dir() -> PathBuf { data_dir().join("latex") }

fn has_resumes(d: &Path) -> bool {
    std::fs::read_dir(d).is_ok_and(|r| r.flatten().any(|e| e.path().extension().is_some_and(|x| x == "typ")))
}

/// The folder the .exe sits in, else its parent folders, else the last folder used.
pub fn find_root(asked: Option<PathBuf>) -> PathBuf {
    if let Some(p) = asked.and_then(|p| std::path::absolute(p).ok()).filter(|p| p.is_dir()) {
        return p;
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let last = std::fs::read_to_string(data_dir().join("last-folder.txt")).ok().map(PathBuf::from);
    exe.parent().map(Path::to_path_buf).filter(|p| has_resumes(p))
        .or_else(|| last.filter(|p| p.is_dir()))
        .or_else(|| exe.ancestors().skip(2).take(3).find(|p| has_resumes(p)).map(Path::to_path_buf))
        .unwrap_or_else(|| {
            // Nothing known yet. Made only when the first resume is saved in it.
            let home = env_dir(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, "").unwrap_or_default();
            let docs = home.join("Documents");
            (if docs.is_dir() { docs } else { home }).join("PepeResume")
        })
}
pub fn remember_root(p: &Path) {
    let _ = std::fs::create_dir_all(data_dir());
    let _ = std::fs::write(data_dir().join("last-folder.txt"), p.display().to_string());
}

/// Resolves a path the UI sent, refusing anything outside the open folder.
pub fn inside(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let p = Path::new(rel);
    if rel.is_empty() || !p.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(format!("“{rel}” is outside the open folder"));
    }
    Ok(root.join(p))
}

pub fn list(root: &Path) -> Vec<Value> {
    let mut out = vec![];
    let mut scan = |dir: &Path, folder: &str| {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
            if e.path().is_file() && matches!(ext.as_str(), "typ" | "pdf" | "tex" | "ltx") {
                let when = e.metadata().and_then(|m| m.modified()).ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
                let path = if folder.is_empty() { name.clone() } else { format!("{folder}/{name}") };
                out.push(json!({ "path": path, "name": name, "folder": folder, "ext": ext, "modified": when }));
            }
        }
    };
    scan(root, "");
    if let Ok(rd) = std::fs::read_dir(root) {
        for e in rd.flatten().filter(|e| e.path().is_dir()) {
            let n = e.file_name().to_string_lossy().into_owned();
            // Skip hidden folders and this tool's own source tree.
            if !n.starts_with('.') && !e.path().join("Cargo.toml").exists() {
                scan(&e.path(), &n);
            }
        }
    }
    out.sort_by_key(|v| v["path"].as_str().unwrap_or("").to_lowercase());
    out
}

pub fn settings() -> Value {
    std::fs::read_to_string(data_dir().join("settings.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({}))
}
pub fn save_settings(v: &Value) {
    let _ = std::fs::create_dir_all(data_dir());
    let _ = std::fs::write(data_dir().join("settings.json"), v.to_string());
}


fn stamp(bytes: &[u8]) -> String {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    format!("{:x}", h.finish())
}

pub fn read(root: &Path, rel: &str) -> Result<Value, String> {
    let b = std::fs::read(inside(root, rel)?).map_err(|e| format!("Could not open {rel}: {e}"))?;
    let text = String::from_utf8(b.clone()).map_err(|_| format!("{rel} is not a UTF-8 text file"))?;
    Ok(json!({ "text": text.replace("\r\n", "\n"), "stamp": stamp(&b), "crlf": text.contains("\r\n") }))
}

fn write_atomic(p: &Path, data: &[u8]) -> Result<(), String> {
    let tmp = p.with_extension(format!("{}.saving", p.extension().unwrap_or_default().to_string_lossy()));
    std::fs::write(&tmp, data).and_then(|_| std::fs::rename(&tmp, p)).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("Could not write {}: {e}. Is it open in another program?", p.file_name().unwrap_or_default().to_string_lossy())
    })
}

/// Copies the current version to .pepe-resume/backups (the newest ones are kept, 30 per file by default) before replacing it.
pub fn write_with_backup(root: &Path, p: &Path, data: &[u8]) -> Result<(), String> {
    if let Ok(old) = std::fs::read(p) {
        if old == data {
            return Ok(());
        }
        let rel = p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace(['/', '\\'], "__");
        let dir = root.join(STATE).join("backups").join(&rel);
        std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create a backup: {e}"))?;
        let t = now();
        let name = format!("{:04}-{:02}-{:02}_{:02}-{:02}-{:02}-{:03}.{}", t[0], t[1], t[2], t[3], t[4], t[5], t[6],
            p.extension().unwrap_or_default().to_string_lossy());
        std::fs::write(dir.join(name), old).map_err(|e| format!("Could not create a backup: {e}"))?;
        let mut all: Vec<_> = std::fs::read_dir(&dir).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
        all.sort();
        for extra in all.iter().take(all.len().saturating_sub(BACKUPS.load(std::sync::atomic::Ordering::Relaxed))) {
            let _ = std::fs::remove_file(extra);
        }
    }
    write_atomic(p, data)
}

pub fn save(root: &Path, rel: &str, text: &str, expect: Option<&str>) -> Result<Value, String> {
    let p = inside(root, rel)?;
    if let (Ok(cur), Some(want)) = (std::fs::read(&p), expect) {
        if stamp(&cur) != want {
            return Ok(json!({ "conflict": true }));
        }
    }
    write_with_backup(root, &p, text.as_bytes())?;
    Ok(json!({ "stamp": stamp(text.as_bytes()) }))
}

/// One line of the file tree.
#[derive(Clone, Debug, PartialEq)]
pub struct Item { pub path: String, pub name: String, pub dir: bool, pub depth: usize }
/// Folders first, then files, skipping hidden folders and source code projects.
pub fn tree(root: &Path) -> Vec<Item> {
    fn walk(dir: &Path, rel: &str, depth: usize, out: &mut Vec<Item>) {
        let mut all: Vec<(bool, String)> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| (e.path().is_dir(), e.file_name().to_string_lossy().into_owned()))
            .filter(|(d, n)| !n.starts_with(['.', '~', '$']) && !(*d && dir.join(n).join("Cargo.toml").exists())).collect();
        all.sort_by_key(|(d, n)| (!d, n.to_lowercase()));
        for (d, name) in all {
            if out.len() > 3000 { return; }
            let path = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            out.push(Item { path: path.clone(), name: name.clone(), dir: d, depth });
            if d && depth < 5 { walk(&dir.join(&name), &path, depth + 1, out); }
        }
    }
    let mut out = vec![];
    walk(root, "", 0, &mut out);
    out
}
fn good_name(name: &str) -> Result<&str, String> {
    let n = name.trim();
    if n.is_empty() || n.starts_with('.') || n.ends_with('.') || n.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) { return Err("Type a name without \\ / : * ? \" < > |".into()); }
    Ok(n)
}
fn under(folder: &str, name: &str) -> Result<String, String> { let n = good_name(name)?; Ok(if folder.is_empty() { n.into() } else { format!("{folder}/{n}") }) }
/// A folder with its own main resume in it, like a project on Overleaf. Returns the resume's path.
pub fn new_project(root: &Path, name: &str, text: &str) -> Result<String, String> {
    let dir = under("", name)?;
    let p = inside(root, &dir)?;
    if p.exists() { return Err(format!("{dir} already exists")); }
    std::fs::create_dir(&p).map_err(|e| e.to_string())?;
    let main = format!("{dir}/main.typ");
    create(root, &main, text)?;
    Ok(main)
}
pub fn new_folder(root: &Path, folder: &str, name: &str) -> Result<String, String> { let rel = under(folder, name)?; std::fs::create_dir(inside(root, &rel)?).map_err(|e| format!("Could not create {rel}: {e}"))?; Ok(rel) }
/// A name without an ending becomes a .typ resume. New resumes start from the template.
pub fn new_file(root: &Path, folder: &str, name: &str, template: &str) -> Result<String, String> {
    let rel = under(folder, name)?;
    let rel = if rel.rsplit('/').next().is_some_and(|n| n.contains('.')) { rel } else { format!("{rel}.typ") };
    create(root, &rel, if rel.ends_with(".typ") { template } else { "" })?;
    Ok(rel)
}
pub fn rename(root: &Path, rel: &str, name: &str) -> Result<String, String> {
    let to = under(rel.rsplit_once('/').map_or("", |x| x.0), name)?;
    let (from, dest) = (inside(root, rel)?, inside(root, &to)?);
    if dest.exists() && !rel.eq_ignore_ascii_case(&to) { return Err(format!("{to} already exists")); }
    std::fs::rename(from, dest).map_err(|e| format!("Could not rename {rel}: {e}"))?;
    Ok(to)
}
/// Copies a file from elsewhere into the project.
pub fn import(root: &Path, folder: &str, from: &Path) -> Result<String, String> {
    let rel = under(folder, &from.file_name().unwrap_or_default().to_string_lossy())?;
    let to = inside(root, &rel)?;
    if to.exists() { return Err(format!("{rel} already exists")); }
    std::fs::copy(from, to).map_err(|e| e.to_string())?;
    Ok(rel)
}
/// Moves a file or folder to .pepe-resume/trash, so deleting can be undone by hand.
pub fn trash(root: &Path, rel: &str) -> Result<(), String> {
    let from = inside(root, rel)?;
    let dir = root.join(STATE).join("trash");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let t = now();
    let name = format!("{:04}-{:02}-{:02}_{:02}-{:02}-{:02}-{:03}__{}", t[0], t[1], t[2], t[3], t[4], t[5], t[6], rel.replace('/', "__"));
    std::fs::rename(from, dir.join(name)).map_err(|e| format!("Could not delete {rel}: {e}. Is it open in another program?"))
}

pub fn create(root: &Path, rel: &str, text: &str) -> Result<Value, String> {
    let p = inside(root, rel)?;
    if p.exists() {
        return Err(format!("{rel} already exists"));
    }
    write_atomic(&p, text.as_bytes())?;
    Ok(json!({ "path": rel }))
}

/// latex/<name>.tex, with a checksum line so hand edits are noticed before overwriting.
pub fn save_twin(root: &Path, rel: &str, tex: &str, force: bool) -> Result<String, String> {
    let p = inside(root, rel)?;
    let dir = p.parent().unwrap_or(root).join("latex");
    let out = dir.join(p.file_stem().unwrap_or_default()).with_extension("tex");
    let name = out.strip_prefix(root).unwrap_or(&out).to_string_lossy().replace('\\', "/");
    const TAG: &str = "% checksum: ";
    if let (Ok(old), false) = (std::fs::read_to_string(&out), force) {
        let (body, tag) = old.split_once(TAG).unwrap_or((&old, ""));
        if tag.trim() != stamp(body.replace("\r\n", "\n").as_bytes()) {
            return Err(format!("{name} was edited by hand, so it was left alone. Use “Overwrite LaTeX” to replace it."));
        }
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    write_with_backup(root, &out, format!("{tex}{TAG}{}\n", stamp(tex.as_bytes())).as_bytes())?;
    Ok(name)
}

pub fn run_latex(tex: &str, engine: &str) -> Result<Value, String> {
    let engine = if ["xelatex", "lualatex"].contains(&engine) { engine } else { "pdflatex" }; // like Overleaf
    let dir = latex_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("preview.tex"), tex).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(dir.join("preview.pdf"));
    let t0 = Instant::now();
    let mut child = quiet(engine)
        .args(["-interaction=nonstopmode", "-halt-on-error", "-no-shell-escape", "preview.tex"])
        .current_dir(&dir).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
        .map_err(|_| format!("{engine} was not found. Install MiKTeX or TeX Live to preview LaTeX."))?;
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(s) => break s,
            None if t0.elapsed() > Duration::from_secs(180) => {
                let _ = child.kill();
                return Err("LaTeX did not finish within 3 minutes and was stopped".into());
            }
            None => std::thread::sleep(Duration::from_millis(30)),
        }
    };
    let log = String::from_utf8_lossy(&std::fs::read(dir.join("preview.log")).unwrap_or_default()).into_owned();
    if !status.success() || !dir.join("preview.pdf").exists() {
        let at = log.lines().position(|l| l.starts_with('!')).unwrap_or(0);
        return Err(log.lines().skip(at).take(8).collect::<Vec<_>>().join("\n"));
    }
    Ok(json!({ "ms": t0.elapsed().as_millis() as u64 }))
}

pub fn save_latex_pdf(root: &Path, rel: &str) -> Result<Value, String> {
    let p = inside(root, rel)?;
    let b = std::fs::read(latex_dir().join("preview.pdf")).map_err(|_| "Build the LaTeX preview first".to_string())?;
    std::fs::create_dir_all(p.parent().unwrap_or(root)).map_err(|e| e.to_string())?;
    write_with_backup(root, &p, &b)?;
    Ok(json!({ "path": rel }))
}

pub fn download_package(url: &str, dir: &Path) -> Result<(), String> {
    let tmp = data_dir().join(format!("package-{}", stamp(url.as_bytes())));
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let file = tmp.join("p.tar.gz");
    let ok = quiet("curl").args(["-fsSL", "--max-time", "60", "-o"]).arg(&file).arg(url).status().is_ok_and(|s| s.success());
    let res = if !ok {
        Err("could not download the package".into())
    } else {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let ok = quiet("tar").arg("-xzf").arg(&file).arg("-C").arg(dir).status().is_ok_and(|s| s.success());
        if ok { Ok(()) } else { Err("could not unpack the package".to_string()) }
    };
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_dir(&tmp);
    res
}

pub fn packages(root: &Path, families: Vec<String>) -> Value {
    let ver = |c: &str| quiet(c).arg("--version").output().ok().filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().next().unwrap_or("").trim().to_string());
    let find = |f: &str| quiet("kpsewhich").arg(f).output().ok().is_some_and(|o| o.status.success() && !o.stdout.is_empty());
    let (typst, pdf, xe, lua) = std::thread::scope(|s| {
        let (a, p, b, c) = (s.spawn(|| ver("typst")), s.spawn(|| ver("pdflatex")), s.spawn(|| ver("xelatex")), s.spawn(|| ver("lualatex")));
        (a.join().unwrap(), p.join().unwrap(), b.join().unwrap(), c.join().unwrap())
    });
    let tex: Vec<Value> = if pdf.is_some() {
        let want = ["geometry.sty", "iftex.sty", "xcolor.sty", "libertinus-type1.sty", "DejaVuSansMono.sty", "microtype.sty", "hyperref.sty", "fontawesome7.sty"];
        std::thread::scope(|s| {
            let jobs: Vec<_> = want.iter().map(|f| s.spawn(move || json!({ "name": f, "ok": find(f) }))).collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        })
    } else { vec![] };
    let mut typ = vec![];
    for base in package_bases() {
        let dir = base.join("preview");
        for p in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            for v in std::fs::read_dir(p.path()).into_iter().flatten().flatten() {
                typ.push(format!("{}:{}", p.file_name().to_string_lossy(), v.file_name().to_string_lossy()));
            }
        }
    }
    typ.sort();
    let mut imports = vec![];
    for f in list(root) {
        let path = f["path"].as_str().unwrap_or("");
        let Ok(t) = std::fs::read_to_string(root.join(path)) else { continue };
        let used: Vec<String> = match f["ext"].as_str() {
            Some("typ") => t.split("@preview/").skip(1).filter_map(|s| s.split('"').next()).map(String::from).collect(),
            Some("tex" | "ltx") => t.lines().filter(|l| l.trim_start().starts_with("\\usepackage"))
                .filter_map(|l| l.rsplit('{').next()?.split('}').next()).map(String::from).collect(),
            _ => continue,
        };
        imports.push(json!({ "path": path, "uses": used }));
    }
    let fonts: Vec<Value> = ["Libertinus Serif", "DejaVu Sans Mono", "Font Awesome 7 Free", "Font Awesome 7 Brands"].iter()
        .map(|n| json!({ "name": n, "ok": families.iter().any(|f| f == n) })).collect();
    json!({ "engine": "Typst 0.15.1 (built in)", "typstCli": typst, "pdflatex": pdf, "xelatex": xe, "lualatex": lua, "latexFiles": tex,
            "typstPackages": typ, "imports": imports, "fonts": fonts })
}

pub fn reveal(root: &Path, rel: &str) -> Result<Value, String> {
    let p = inside(root, rel)?;
    #[cfg(windows)]
    let done = {
        use std::os::windows::process::CommandExt;
        Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", p.display().to_string().replace('/', "\\"))).spawn()
    };
    #[cfg(not(windows))]
    let done = quiet("xdg-open").arg(p.parent().unwrap_or(root)).spawn();
    done.map(|_| Value::Null).map_err(|e| format!("Could not open the file manager: {e}"))
}

/// Opens a file with the program the system uses for it.
pub fn open_file(p: &Path) -> Result<(), String> {
    if !p.exists() {
        return Err(format!("{} does not exist yet. Save first.", p.display()));
    }
    let done = if cfg!(windows) { quiet("rundll32.exe").arg("url.dll,FileProtocolHandler").arg(p).spawn() } else { quiet("xdg-open").arg(p).stdout(Stdio::null()).stderr(Stdio::null()).spawn() };
    done.map(|_| ()).map_err(|e| e.to_string())
}
