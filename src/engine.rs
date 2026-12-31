// In-process Typst compiler. Fonts and packages stay loaded, and Typst's own
// memoisation makes repeat previews incremental.
use crate::files;
use crate::syntax::{self, Suggestion};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use typst::diag::{FileError, FileResult, PackageError, SourceDiagnostic, Warned};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::layout::{Frame, FrameItem, Point, Transform};
use typst::syntax::{package::PackageSpec, FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World, WorldExt};
use typst_kit::fonts::FontStore;
use typst_layout::PagedDocument;

const FA: &[(&str, &[u8])] = &[
    ("typst.toml", include_bytes!("../assets/fontawesome/typst.toml")),
    ("lib.typ", include_bytes!("../assets/fontawesome/lib.typ")),
    ("lib-impl.typ", include_bytes!("../assets/fontawesome/lib-impl.typ")),
    ("lib-gen-func.typ", include_bytes!("../assets/fontawesome/lib-gen-func.typ")),
    ("lib-gen-map.typ", include_bytes!("../assets/fontawesome/lib-gen-map.typ")),
];
const FA_FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/FontAwesome7Free-Solid-900.otf"),
    include_bytes!("../assets/fonts/FontAwesome7Free-Regular-400.otf"),
    include_bytes!("../assets/fonts/FontAwesome7Brands-Regular-400.otf"),
];

/// A problem in the source; `offset` is a byte position in the résumé itself.
#[derive(Clone, Debug, Default)]
pub struct Diag { pub message: String, pub offset: Option<usize>, pub hints: Vec<String> }
#[derive(Clone, Debug)]
pub struct Run { pub x: f32, pub y: f32, pub w: f32, pub size: f32, pub text: String }
/// One page: its size in points, the text on it, and its picture (premultiplied RGBA).
pub struct Page { pub w: f32, pub h: f32, pub text: Vec<Run>, pub image: ([usize; 2], Vec<u8>) }
pub struct Preview { pub pages: Vec<Page>, pub warnings: Vec<Diag>, pub ms: f64 }

type Fonts = Arc<(Mutex<Option<Arc<FontStore>>>, Condvar)>;

pub struct Engine {
    fonts: Fonts,
    library: LazyHash<Library>,
    packages: Mutex<HashMap<FileId, (Bytes, Option<Source>)>>,
    main: Mutex<Option<Source>>,
    turn: Mutex<()>,
}

impl Engine {
    pub fn new() -> Self {
        let fonts: Fonts = Arc::new((Mutex::new(None), Condvar::new()));
        let bg = fonts.clone();
        // Scanning system fonts takes a moment; don't hold up the window.
        std::thread::spawn(move || {
            let mut store = FontStore::new();
            store.extend(typst_kit::fonts::system());
            store.extend(typst_kit::fonts::embedded());
            for data in FA_FONTS {
                for font in Font::iter(Bytes::new(*data)) {
                    let info = font.info().clone();
                    store.push((font, info));
                }
            }
            *bg.0.lock().unwrap() = Some(Arc::new(store));
            bg.1.notify_all();
        });
        Engine { fonts, library: LazyHash::new(Library::default()), packages: Default::default(), main: Mutex::new(None), turn: Mutex::new(()) }
    }

    fn fonts(&self) -> Arc<FontStore> {
        let mut g = self.fonts.0.lock().unwrap();
        while g.is_none() {
            g = self.fonts.1.wait(g).unwrap();
        }
        g.clone().unwrap()
    }

    pub fn families(&self) -> Vec<String> {
        self.fonts().book().families().map(|(n, _)| n.to_string()).collect()
    }

    fn compile(&self, root: &Path, rel: &str, text: &str) -> Result<(PagedDocument, Vec<Diag>), Vec<Diag>> {
        let id = FileId::new(RootedPath::new(
            VirtualRoot::Project,
            VirtualPath::new(format!("/{}", rel.replace('\\', "/"))).map_err(|e| vec![Diag { message: format!("{e:?}"), ..Default::default() }])?,
        ));
        // Re-use the previous parse tree so only the edited part is re-parsed.
        let source = {
            let mut m = self.main.lock().unwrap();
            match m.as_mut() {
                Some(s) if s.id() == id => { s.replace(text); }
                _ => *m = Some(Source::new(id, text.to_string())),
            }
            m.clone().unwrap()
        };
        let world = Session { engine: self, fonts: self.fonts(), root: root.to_path_buf(), source };
        let Warned { output, warnings } = typst::compile::<PagedDocument>(&world);
        comemo::evict(8);
        let show = |d: &SourceDiagnostic| {
            // Prefer a location in the résumé itself over one inside a package.
            let at = std::iter::once(d.span).chain(d.trace.iter().map(|t| t.span.into()))
                .find(|s| s.id() == Some(id))
                .and_then(|s| world.range(s))
                .map(|r| r.start);
            Diag { message: d.message.to_string(), offset: at, hints: d.hints.iter().map(|h| h.v.to_string()).collect() }
        };
        let warnings = warnings.iter().map(show).collect();
        match output {
            Ok(doc) => Ok((doc, warnings)),
            Err(errs) => Err(errs.iter().map(show).collect()),
        }
    }

    pub fn preview(&self, root: &Path, rel: &str, text: &str, scale: f32) -> Result<Preview, Vec<Diag>> {
        let _turn = self.turn.lock().unwrap_or_else(|e| e.into_inner());
        let t0 = std::time::Instant::now();
        let (doc, warnings) = self.compile(root, rel, text)?;
        let pages = std::thread::scope(|sc| {
            let jobs: Vec<_> = doc.pages().iter().map(|p| sc.spawn(move || draw(p, scale))).collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        Ok(Preview { pages, warnings, ms: t0.elapsed().as_secs_f64() * 1e3 })
    }

    pub fn pdf(&self, root: &Path, rel: &str, text: &str) -> Result<Vec<u8>, String> {
        let _turn = self.turn.lock().unwrap_or_else(|e| e.into_inner());
        let (doc, _) = self.compile(root, rel, text).map_err(|e| e.first().map(|d| d.message.clone()).unwrap_or_default())?;
        typst_pdf::pdf(&doc, &Default::default()).map_err(|e| e.first().map(|d| d.message.to_string()).unwrap_or_default())
    }

    /// What can be typed at `cursor`: (where the replaced text starts, suggestions). `asked` is true for Ctrl+Space.
    pub fn complete(&self, root: &Path, rel: &str, text: &str, cursor: usize, asked: bool) -> (usize, Vec<Suggestion>) {
        use typst_ide::CompletionKind as K;
        let Ok(path) = VirtualPath::new(format!("/{}", rel.replace('\\', "/"))) else { return (cursor, vec![]) };
        if !text.is_char_boundary(cursor) { return (cursor, vec![]); }
        let source = Source::new(FileId::new(RootedPath::new(VirtualRoot::Project, path)), text.into());
        let start = syntax::word(text, cursor);
        let mut all = if asked || start < cursor { syntax::fields(&source, cursor) } else { vec![] };
        let world = Session { engine: self, fonts: self.fonts(), root: root.to_path_buf(), source: source.clone() };
        let found = typst_ide::autocomplete(&world, None::<&PagedDocument>, &source, cursor, asked);
        let from = found.as_ref().map_or(start, |f| f.0.min(cursor));
        // Our own names start at the word; only mix the two when they replace the same text.
        if from != start && found.as_ref().is_some_and(|f| !f.1.is_empty()) { all.clear(); }
        let from = if all.is_empty() { from } else { start };
        for c in found.map(|f| f.1).unwrap_or_default() {
            if all.iter().any(|a| a.label == c.label.as_str()) { continue; }
            let kind = match c.kind { K::Func => "function", K::Type => "type", K::Param => "field", K::Constant => "constant", K::Path | K::Package => "file", K::Font => "font", K::Symbol(_) => "symbol", K::Label => "label", K::Syntax => "syntax" };
            all.push(Suggestion { insert: syntax::snippet(c.apply.as_ref().unwrap_or(&c.label)), label: c.label.to_string(), detail: c.detail.map(|d| d.to_string()).unwrap_or_default(), kind });
        }
        // Names that begin with what was typed come first.
        let typed = text[from..cursor].trim_start_matches(['"', '#', '@', '<']).to_lowercase();
        let rank = |s: &Suggestion| { let l = s.label.trim_start_matches(['"', '#', '@', '<']).to_lowercase(); if l.starts_with(&typed) { 0 } else if typed.len() > 1 && l.contains(&typed) { 1 } else { 2 } };
        all.retain(|s| rank(s) < 2 && (asked || s.label.to_lowercase() != typed));
        all.sort_by_key(rank);
        all.truncate(80);
        (from, all)
    }

    /// Draws an existing PDF, using Typst's own PDF reader.
    pub fn view_pdf(&self, dir: &Path, file: &str, scale: f32) -> Result<Vec<Page>, String> {
        let _turn = self.turn.lock().unwrap_or_else(|e| e.into_inner());
        let mut pages = vec![];
        for n in 1..=30 {
            let src = format!("#set page(width: auto, height: auto, margin: 0pt)\n#image({}, page: {n})", crate::typ::q(file));
            match self.compile(dir, "__view.typ", &src) {
                Ok((doc, _)) => pages.extend(doc.pages().iter().map(|p| draw(p, scale))),
                Err(e) if n == 1 => return Err(e.first().map(|d| d.message.clone()).unwrap_or_default()),
                Err(_) => break,
            }
        }
        Ok(pages)
    }

    fn package_file(&self, id: FileId, spec: &PackageSpec) -> FileResult<(Bytes, Option<Source>)> {
        if let Some(hit) = self.packages.lock().unwrap().get(&id) {
            return Ok(hit.clone());
        }
        let rel = id.get().vpath().get_without_slash().to_string();
        let bundled = (spec.namespace == "preview" && spec.name == "fontawesome" && spec.version.to_string() == "0.6.0")
            .then(|| FA.iter().find(|f| f.0 == rel)).flatten();
        let bytes = match bundled {
            Some(f) => Bytes::new(f.1),
            None => {
                let dir = package_dir(spec)?;
                let p = dir.join(&rel);
                Bytes::new(std::fs::read(&p).map_err(|e| FileError::from_io(e, &p))?)
            }
        };
        let source = std::str::from_utf8(&bytes).ok().filter(|_| rel.ends_with(".typ")).map(|t| Source::new(id, t.to_string()));
        self.packages.lock().unwrap().insert(id, (bytes.clone(), source.clone()));
        Ok((bytes, source))
    }
}

/// Finds a package where the Typst CLI keeps it, downloading it there if it is missing.
fn package_dir(spec: &PackageSpec) -> Result<PathBuf, PackageError> {
    let sub = format!("{}/{}/{}", spec.namespace, spec.name, spec.version);
    let bases = files::package_bases();
    if let Some(d) = bases.iter().map(|b| b.join(&sub)).find(|d| d.join("typst.toml").exists()) {
        return Ok(d);
    }
    if spec.namespace != "preview" {
        return Err(PackageError::NotFound(spec.clone()));
    }
    let dir = bases.last().ok_or_else(|| PackageError::NotFound(spec.clone()))?.join(&sub);
    files::download_package(&format!("https://packages.typst.org/preview/{}-{}.tar.gz", spec.name, spec.version), &dir)
        .map_err(|e| PackageError::NetworkFailed(Some(e.into())))?;
    Ok(dir)
}

struct Session<'a> {
    engine: &'a Engine,
    fonts: Arc<FontStore>,
    root: PathBuf,
    source: Source,
}

impl World for Session<'_> {
    fn library(&self) -> &LazyHash<Library> { &self.engine.library }
    fn book(&self) -> &LazyHash<FontBook> { self.fonts.book() }
    fn main(&self) -> FileId { self.source.id() }
    fn font(&self, i: usize) -> Option<Font> { self.fonts.font(i) }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.source.id() {
            return Ok(self.source.clone());
        }
        if let VirtualRoot::Package(spec) = id.get().root() {
            return self.engine.package_file(id, spec)?.1.ok_or(FileError::NotSource);
        }
        let text = String::from_utf8(self.file(id)?.to_vec()).map_err(|_| FileError::InvalidUtf8)?;
        Ok(Source::new(id, text))
    }
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.source.id() {
            return Ok(Bytes::from_string(self.source.clone()));
        }
        if let VirtualRoot::Package(spec) = id.get().root() {
            return Ok(self.engine.package_file(id, spec)?.0);
        }
        let p = id.get().vpath().realize(&self.root).map_err(|_| FileError::AccessDenied)?;
        std::fs::read(&p).map(Bytes::new).map_err(|e| FileError::from_io(e, &p))
    }
    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        let (y, m, d) = files::local_date();
        Datetime::from_ymd(y, m, d)
    }
}

impl typst_ide::IdeWorld for Session<'_> {
    fn upcast(&self) -> &dyn World { self }
}

fn draw(page: &typst_layout::Page, scale: f32) -> Page {
    let opts = typst_render::RenderOptions { pixel_per_pt: (scale as f64).into(), ..Default::default() };
    let map = typst_render::render(page, &opts);
    let mut text = vec![];
    walk(&page.frame, Transform::identity(), &mut text);
    let size = page.frame.size();
    Page { w: size.x.to_pt() as f32, h: size.y.to_pt() as f32, text, image: ([map.width() as usize, map.height() as usize], map.take()) }
}

/// Collects every text run with its position (y is the baseline).
fn walk(frame: &Frame, ts: Transform, out: &mut Vec<Run>) {
    for (pos, item) in frame.items() {
        match item {
            FrameItem::Group(g) => {
                walk(&g.frame, ts.pre_concat(Transform::translate(pos.x, pos.y)).pre_concat(g.transform), out)
            }
            FrameItem::Text(t) => {
                let p = Point::new(pos.x, pos.y).transform(ts);
                out.push(Run { x: p.x.to_pt() as f32, y: p.y.to_pt() as f32, w: t.width().to_pt() as f32, size: t.size.to_pt() as f32, text: t.text.to_string() });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // RESUME=<file.typ> cargo test -- --nocapture : timings and the text layer
    #[test]
    fn previews_a_resume() {
        let Some(p) = std::env::var_os("RESUME").map(PathBuf::from) else { return };
        let (e, text) = (Engine::new(), std::fs::read_to_string(&p).unwrap());
        for t in [text.clone(), text.clone() + " ", text.clone() + "  "] {
            let v = e.preview(p.parent().unwrap(), "x.typ", &t, 2.0).unwrap_or_else(|d| panic!("{d:?}"));
            println!("{} pages in {:.1} ms", v.pages.len(), v.ms);
        }
        assert!(e.pdf(p.parent().unwrap(), "x.typ", &text).unwrap().starts_with(b"%PDF"));
    }
}
