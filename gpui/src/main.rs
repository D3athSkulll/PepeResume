#![cfg_attr(windows, windows_subsystem = "windows")]
// PepeResume drawn with GPUI. Documents, edits, Typst and LaTeX come from the
// pepe-resume library, which the terminal version uses too.
mod dialogs;
mod code;
mod form;
mod layout;
mod tree;

use gpui_kit::component::{button::*, checkbox::Checkbox, input::{Editor, EditorState, Input, InputEvent, InputState, Textarea, TextareaState}, notification::Notification, resizable::*, scroll::ScrollableElement, *};
use gpui_kit::{prelude::*, white, *};
use pepe_resume::doc::{self, Op, Target, Type, P, TEMPLATES};
use pepe_resume::engine::{Diag, Engine, Page, Run};
use pepe_resume::typ::Val;
use pepe_resume::{files, latex, pagemap, save};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

actions!(studio, [Save, Undo, Redo, OpenFile, ToggleCode, AddLink, Bold, Italic]);
const MAIN: [&str; 2] = ["Shivam_CV.typ", "Shivam_SDE.typ"];

#[derive(Clone, Copy, PartialEq)]
enum View { Typst, Latex }
#[derive(Clone, Copy, PartialEq)]
enum Tab { Section, File, Latex }
struct PageView { w: f32, h: f32, text: Vec<Run>, img: Arc<RenderImage> }
/// What is being dragged: a section, a new section, or row `1` of list `0`.
#[derive(Clone)]
enum Drag { Section(usize), Tile(Type), Item(String, usize) }
struct Chip(SharedString);
/// Button text that starts at the left edge; a button centres its own label.
pub fn left(t: impl Into<SharedString>) -> Div { div().flex_1().min_w_0().truncate().text_left().child(t.into()) }
impl Render for Chip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement { div().px_3().py_1().rounded_md().bg(cx.theme().primary).text_color(cx.theme().primary_foreground).child(self.0.clone()) }
}

pub struct Studio {
    engine: Arc<Engine>, root: PathBuf, files: Vec<Value>, path: String, src: String, saved: String, stamp: String, crlf: bool, doc: Rc<doc::Doc>, broken: Option<String>,
    sel: Target, open: HashSet<usize>, tree: Vec<files::Item>, open_dirs: HashSet<String>, undo: Vec<(String, Target)>, redo: Vec<(String, Target)>, last: Option<(String, Instant)>,
    fields: HashMap<String, form::Field>, focus: Option<(doc::Path, std::ops::Range<usize>)>, active: Option<String>,
    code: Entity<EditorState>, code_range: Option<(usize, usize)>, code_shown: String, code_ctx: code::Shared, form_scroll: ScrollHandle, hub: Option<pepe_resume::hub::Hub>, peers: Vec<String>, layout_open: bool, tab: Tab, jump: Option<usize>,
    view: View, pages: Vec<PageView>, regions: Vec<pagemap::Region>, bounds: Rc<RefCell<Vec<Bounds<Pixels>>>>, scroll: ScrollHandle, zoom: f32, status: String, errors: Vec<Diag>, stale: bool, turn: u64,
    set: Value, pepe: Arc<Image>, handle: FocusHandle, _subs: Vec<Subscription>,
}

fn main() {
    // A name of its own on the taskbar, so Windows shows this program's icon and not one it cached earlier.
    #[cfg(windows)]
    {
        #[link(name = "shell32")]
        extern "system" { fn SetCurrentProcessExplicitAppUserModelID(id: *const u16) -> i32; }
        let id: Vec<u16> = "PepeResume.App\0".encode_utf16().collect();
        unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
    }
    let root = files::find_root(std::env::args_os().nth(1).map(Into::into));
    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(move |cx| {
        gpui_kit::init(cx);
        for ctx in [None, Some("Input"), Some("Textarea"), Some("Editor")] {
            cx.bind_keys([KeyBinding::new("ctrl-s", Save, ctx), KeyBinding::new("ctrl-z", Undo, ctx), KeyBinding::new("ctrl-shift-z", Redo, ctx), KeyBinding::new("ctrl-y", Redo, ctx), KeyBinding::new("ctrl-o", OpenFile, ctx),
                KeyBinding::new("ctrl-e", ToggleCode, ctx), KeyBinding::new("ctrl-k", AddLink, ctx), KeyBinding::new("ctrl-b", Bold, ctx), KeyBinding::new("ctrl-i", Italic, ctx)]);
        }
        let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1480.), px(900.)), cx))), window_min_size: Some(size(px(980.), px(560.))), titlebar: Some(TitlebarOptions { title: Some("PepeResume".into()), ..Default::default() }), app_id: Some("pepe-resume".into()), ..Default::default() };
        gpui_kit::open_window(options, cx, move |w, cx| cx.new(|cx| Studio::new(root, w, cx))).detach_and_log_err(cx);
        cx.on_window_closed(|cx, _| if cx.windows().is_empty() { cx.quit() }).detach();
    });
}

type Cx<'a> = Context<'a, Studio>;
/// A small drawing of how a kind of section looks on the page: (from, to, height) of each line.
fn sketch(kind: Type, ink: Hsla) -> Div {
    let lines: &[(f32, f32, f32)] = match kind {
        Type::Text => &[(0.0, 1.0, 0.0), (0.0, 1.0, 8.0), (0.0, 0.6, 16.0)],
        Type::Bullets => &[(0.0, 0.03, 0.0), (0.12, 1.0, 0.0), (0.0, 0.03, 8.0), (0.12, 0.85, 8.0), (0.0, 0.03, 16.0), (0.12, 0.95, 16.0)],
        Type::Tags => &[(0.0, 0.25, 8.0), (0.33, 0.62, 8.0), (0.7, 1.0, 8.0)],
        Type::Entries => &[(0.0, 0.45, 0.0), (0.8, 1.0, 0.0), (0.1, 0.95, 8.0), (0.1, 0.85, 16.0)],
        Type::Education => &[(0.0, 0.6, 3.0), (0.8, 1.0, 3.0), (0.0, 0.45, 12.0), (0.85, 1.0, 12.0)],
        _ => &[(0.0, 0.25, 0.0), (0.35, 1.0, 0.0), (0.0, 0.25, 8.0), (0.35, 0.8, 8.0), (0.0, 0.25, 16.0), (0.35, 0.9, 16.0)],
    };
    div().relative().w_full().h(px(18.)).children(lines.iter().map(|&(a, b, y)| div().absolute().left(relative(a)).w(relative(b - a)).top(px(y)).h(px(2.)).bg(ink)))
}

impl Studio {
    fn new(root: PathBuf, w: &mut Window, cx: &mut Cx) -> Self {
        let code = cx.new(|cx| EditorState::new(w, cx));
        let set = files::settings();
        let engine = Arc::new(Engine::new());
        let ctx = code::attach(&code, engine.clone(), cx);
        let subs = vec![
            cx.subscribe_in(&code, w, |t: &mut Self, _, e: &InputEvent, w, cx| if matches!(e, InputEvent::Change) { t.code_changed(w, cx) }),
            cx.observe_window_activation(w, |t, w, cx| if w.is_window_active() { t.check_disk(w, cx) }),
        ];
        let mut t = Studio { engine, root, files: vec![], path: String::new(), src: String::new(), saved: String::new(), stamp: String::new(), crlf: false, doc: Rc::new(doc::open("").unwrap()), broken: None,
            sel: Target::Header, open: HashSet::new(), tree: vec![], open_dirs: HashSet::new(), undo: vec![], redo: vec![], last: None, fields: HashMap::new(), focus: None, active: None, code, code_range: None, code_shown: String::new(), code_ctx: ctx, form_scroll: ScrollHandle::new(), hub: None, peers: vec![], layout_open: false, tab: Tab::Section, jump: None,
            view: View::Typst, pages: vec![], regions: vec![], bounds: Default::default(), scroll: ScrollHandle::new(), zoom: 0., status: String::new(), errors: vec![], stale: false, turn: 0, set, pepe: Arc::new(Image::from_bytes(ImageFormat::Png, include_bytes!("../../assets/pepe.png").to_vec())), handle: cx.focus_handle(), _subs: subs };
        files::BACKUPS.store(t.set["backups"].as_u64().unwrap_or(30) as usize, std::sync::atomic::Ordering::Relaxed);
        t.apply_theme(w, cx);
        let me = cx.entity().downgrade();
        w.on_window_should_close(cx, move |w, cx| me.update(cx, |t, cx| { if t.dirty() { t.ask_save(dialogs::Then::Close, w, cx); } !t.dirty() }).unwrap_or(true));
        // Dialogs and messages need the finished window, so the first file opens just after it.
        cx.defer_in(w, |t, w, cx| { t.open_default(w, cx); cx.notify(); });
        w.focus(&t.handle, cx);
        t
    }
    fn on(&self, k: &str, d: bool) -> bool { self.set[k].as_bool().unwrap_or(d) }
    fn remember(&mut self) { self.set["file"] = json!(self.path); self.set["root"] = json!(self.root); if !self.path.is_empty() { files::remember_root(&self.root); } files::save_settings(&self.set); }
    fn apply_theme(&self, w: &mut Window, cx: &mut Cx) {
        let pepe = self.set["theme"] == "Pepe";
        match self.set["theme"].as_str() { Some("Light" | "Pepe") => Theme::change(ThemeMode::Light, Some(w), cx), Some("Dark") => Theme::change(ThemeMode::Dark, Some(w), cx), _ => Theme::sync_system_appearance(Some(w), cx) }
        let dark = cx.theme().mode.is_dark();
        let a = |i: usize, d: u32| self.set["accent"][i].as_u64().map_or(d, |v| v as u32 & 255);
        let main = if pepe { 0x2a6596 } else { a(0, 0x2f) << 16 | a(1, 0x7d) << 8 | a(2, 0x4f) };
        // panel, raised, field, border, text, quiet text, hover, pressed, behind the page, top bar
        let p: [u32; 10] = if pepe { [0xf4f9ee, 0xffffff, 0xffffff, 0x7f9a6c, 0x12180e, 0x4e5c44, 0xd6e8c8, 0xb4d49e, 0xc8d8ba, 0x5d9140] }
            else if dark { [0x1d202b, 0x2a2e3d, 0x14161f, 0x383d50, 0xe4e6ef, 0x9ba1b8, 0x363b4e, 0x3e445c, 0x0f1117, 0x1d202b] }
            else { [0xffffff, 0xeef0f6, 0xfafbfd, 0xd6dae5, 0x1b1e2b, 0x5c627a, 0xe2e5f0, 0xd6dbec, 0xd6d9e2, 0xffffff] };
        Theme::update(cx, |t| {
            let c = &mut t.colors;
            let [panel, raised, field, line, ink, quiet, hover, press, desk, bar] = p.map(|x| Hsla::from(rgb(x)));
            let main = Hsla::from(rgb(main));
            let (over, down) = (Hsla { l: (main.l + 0.06).min(1.), ..main }, Hsla { l: main.l - 0.05, ..main });
            (c.background, c.sidebar, c.popover, c.title_bar, c.muted, c.group_box) = (panel, panel, panel, bar, desk, field);
            (c.foreground, c.popover_foreground, c.secondary_foreground, c.button_foreground, c.button_secondary_foreground, c.accent_foreground, c.muted_foreground) = (ink, ink, ink, ink, ink, ink, quiet);
            (c.border, c.input) = (line, line);
            (c.secondary, c.button_secondary, c.secondary_hover, c.button_secondary_hover, c.button_hover, c.accent) = (raised, raised, hover, hover, hover, hover);
            (c.secondary_active, c.button_secondary_active, c.button_active) = (press, press, press);
            (c.primary, c.button_primary, c.primary_hover, c.button_primary_hover, c.primary_active, c.button_primary_active) = (main, main, over, over, down, down);
            (c.primary_foreground, c.button_primary_foreground, c.ring) = (white(), white(), main);
        });
        Theme::global_mut(cx).font_size = px(self.set["size"].as_f64().unwrap_or(14.) as f32);
    }
    fn say(&self, t: impl Into<SharedString>, w: &mut Window, cx: &mut App) { w.push_notification(Notification::success(t), cx); }
    fn fail(&self, t: impl Into<SharedString>, w: &mut Window, cx: &mut App) { w.push_notification(Notification::error(t), cx); }
    fn name(&self) -> String { if self.is_details() { return "My details".into(); } self.path.rsplit('/').next().unwrap_or("").to_string() }
    fn stem(&self) -> String { self.name().trim_end_matches(".typ").to_string() }
    fn dirty(&self) -> bool { self.src != self.saved }
    fn section(&self) -> Option<&doc::Section> { if let Target::Sec(i) = self.sel { self.doc.sections.get(i) } else { None } }

    // ───────── files ─────────
    fn open_default(&mut self, w: &mut Window, cx: &mut Cx) {
        self.refresh_tree();
        let typ = |f: &&Value| f["ext"] == "typ";
        let last = self.set["file"].as_str().filter(|p| self.on("reopen", true) && self.set["root"] == json!(self.root) && self.files.iter().filter(typ).any(|f| f["path"] == **p)).map(String::from);
        match last.or_else(|| self.files.iter().filter(typ).max_by_key(|f| (MAIN.contains(&f["path"].as_str().unwrap_or("")), f["folder"] == "", f["modified"].as_u64())).and_then(|f| f["path"].as_str().map(String::from))) {
            Some(p) => self.open_file(&p, w, cx), None => self.files_dialog(w, cx),
        }
    }
    fn open_file(&mut self, p: &str, w: &mut Window, cx: &mut Cx) {
        if pepe_resume::hub::is_hub(p) { if let Err(e) = self.open_details(p) { return self.fail(e, w, cx); } } else {
            let r = match files::read(&self.root, p) { Ok(r) => r, Err(e) => return self.fail(e, w, cx) };
            let s = |k: &str| r[k].as_str().unwrap_or("").to_string();
            (self.path, self.src, self.saved, self.stamp, self.crlf) = (p.into(), s("text"), s("text"), s("stamp"), r["crlf"] == true);
        }
        self.layout_open = false;
        self.load_hub();
        (self.undo, self.redo, self.last, self.sel) = (vec![], vec![], None, Target::Sec(0));
        self.open.clear(); self.fields.clear(); self.pages.clear(); self.code_range = None; self.tab = if self.full_code() { Tab::File } else { Tab::Section };
        self.doc = Rc::new(doc::open("").unwrap());
        self.reveal_in_tree();
        self.remember();
        self.refresh(cx);
    }
    fn save(&mut self, overwrite: bool, replace_tex: bool, w: &mut Window, cx: &mut Cx) -> bool {
        if self.is_details() { return self.save_details(w, cx); }
        let (stamp, before) = (self.stamp.clone(), self.saved.clone());
        let o = save::Options { pdf: self.on("pdf", true), tex: self.on("tex", true) && self.broken.is_none(), replace_tex, crlf: self.crlf, expect: (!overwrite).then_some(&stamp) };
        match save::save(&self.engine, &self.root, &self.path, &self.src, o) {
            Ok(save::Outcome::Saved { stamp, wrote, problems }) => { (self.saved, self.stamp) = (self.src.clone(), stamp); self.files = files::list(&self.root); self.say(format!("Saved {}", wrote.join(", ")), w, cx); for p in problems { self.fail(p, w, cx); } self.after_save(before, w, cx); cx.notify(); true }
            Ok(save::Outcome::Conflict) => { self.conflict_dialog(w, cx); false }
            Err(e) => { self.fail(e, w, cx); false }
        }
    }
    fn check_disk(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.is_details() { return; }
        let Ok(r) = files::read(&self.root, &self.path) else { return };
        if r["stamp"] == json!(self.stamp) || self.path.is_empty() { return; }
        if self.dirty() { return self.fail(format!("{} also changed on disk. You will be asked which version to keep when you save.", self.name()), w, cx); }
        let t = r["text"].as_str().unwrap_or("").to_string();
        (self.stamp, self.crlf, self.saved) = (r["stamp"].as_str().unwrap_or("").into(), r["crlf"] == true, t.clone());
        self.commit(t, None, None, cx);
    }

    // ───────── changing the source ─────────
    fn refresh(&mut self, cx: &mut Cx) {
        match doc::open(&self.src) { Ok(d) => { self.doc = Rc::new(d); self.broken = None; } Err(e) => self.broken = Some(e) }
        if let Target::Sec(i) = self.sel { self.sel = if self.doc.sections.is_empty() { Target::Header } else { Target::Sec(i.min(self.doc.sections.len() - 1)) }; }
        self.draw(cx);
        cx.notify();
    }
    fn commit(&mut self, next: String, key: Option<String>, sel: Option<Target>, cx: &mut Cx) {
        if next == self.src { return; }
        let same = key.is_some() && self.last.as_ref().is_some_and(|(k, t)| Some(k) == key.as_ref() && t.elapsed() < Duration::from_millis(1500));
        if !same { self.undo.push((self.src.clone(), self.sel)); if self.undo.len() > 300 { self.undo.remove(0); } }
        if key.as_deref() != Some("code") { self.code_range = None; }
        self.last = key.map(|k| (k, Instant::now()));
        self.redo.clear(); self.src = next;
        if let Some(s) = sel { self.select(s); }
        self.refresh(cx);
    }
    fn history(&mut self, back: bool, cx: &mut Cx) {
        let Some((s, sel)) = (if back { self.undo.pop() } else { self.redo.pop() }) else { return };
        let now = (std::mem::replace(&mut self.src, s), self.sel);
        if back { self.redo.push(now) } else { self.undo.push(now) }
        self.select(sel); self.last = None; self.fields.clear(); self.code_range = None;
        self.refresh(cx);
    }
    /// Applies an edit to a section (the selected one unless given) and reports what went wrong.
    fn edit(&mut self, at: Target, op: Op, sel: Option<Target>, w: &mut Window, cx: &mut Cx) -> bool {
        match doc::apply(&self.src, at, &op) { Ok(t) => { self.commit(t, None, sel, cx); true } Err(e) => { self.fail(e, w, cx); false } }
    }
    fn select(&mut self, t: Target) { if self.sel != t { self.sel = t; self.form_scroll.set_offset(point(px(0.), px(0.))); self.open.clear(); self.fields.clear(); self.active = None; } self.code_range = None; if self.tab == Tab::Latex { self.tab = Tab::Section; } }
    fn move_section(&mut self, from: usize, to: usize, w: &mut Window, cx: &mut Cx) { if from != to { self.edit(self.sel, Op::SecMove(from, to), Some(Target::Sec(to)), w, cx); } }
    fn add_section(&mut self, kind: Type, index: Option<usize>, title: Option<String>, data: Option<Val>, w: &mut Window, cx: &mut Cx) {
        let index = index.unwrap_or(if let Target::Sec(i) = self.sel { i + 1 } else { 0 }).min(self.doc.sections.len());
        let title = title.unwrap_or_else(|| TEMPLATES.iter().find(|t| t.0 == kind).map_or("New section", |t| t.2).into());
        if self.edit(self.sel, Op::SecAdd { kind, title: title.clone(), index, data }, Some(Target::Sec(index)), w, cx) { self.open = HashSet::from([0]); self.focus = Some((vec!["#title".into()], 0..title.len())); }
    }
    fn dropped(&mut self, d: &Drag, at: usize, w: &mut Window, cx: &mut Cx) {
        match d { Drag::Section(i) => self.move_section(*i, if at > *i { at - 1 } else { at }, w, cx), Drag::Tile(k) => self.add_section(*k, Some(at), None, None, w, cx), _ => {} }
    }

    // ───────── preview ─────────
    fn draw(&mut self, cx: &mut Cx) {
        self.turn += 1;
        let (turn, view, engine, root, rel, text, stem) = (self.turn, self.view, self.engine.clone(), self.root.clone(), self.path.clone(), self.src.clone(), self.stem());
        let (scale, tex_engine) = (if self.zoom > 1. { 3.4 } else { 2.6 }, self.set["engine"].as_str().unwrap_or("pdflatex").to_string());
        if view == View::Latex { self.status = "Building LaTeX…".into(); }
        cx.spawn(async move |me, cx| {
            // A short pause, so a burst of typing is drawn once.
            cx.background_executor().timer(Duration::from_millis(if view == View::Latex { 700 } else { 25 })).await;
            if me.read_with(cx, |t, _| t.turn != turn).unwrap_or(true) { return; }
            let job = cx.background_executor().spawn(async move {
                let one = |m: String| vec![Diag { message: m, ..Default::default() }];
                let (pages, status) = if view == View::Typst { let p = engine.preview(&root, &rel, &text, scale)?; (p.pages, format!("{} page{}, {:.0} ms", 0, "", p.ms)) } else {
                    let tex = latex::to_latex(&text, &stem).map_err(one)?.0;
                    let ms = files::run_latex(&tex, &tex_engine).map_err(one)?["ms"].as_f64().unwrap_or(0.);
                    (engine.view_pdf(&files::latex_dir(), "preview.pdf", scale).map_err(one)?, format!("LaTeX, {:.1} s", ms / 1000.))
                };
                let status = status.replacen("0 page", &format!("{} page{}", pages.len(), if pages.len() == 1 { "" } else { "s" }), 1);
                Ok::<_, Vec<Diag>>((pages.into_iter().map(picture).collect::<Vec<_>>(), status))
            });
            let r = job.await;
            let _ = me.update(cx, |t, cx| {
                if t.turn != turn { return; }
                match r {
                    Ok((pages, status)) => {
                        for old in std::mem::replace(&mut t.pages, pages) { cx.drop_image(old.img, None); }
                        (t.status, t.errors, t.stale) = (status, vec![], false);
                        t.regions = if t.view == View::Typst && t.broken.is_none() { pagemap::regions(&t.doc, &t.runs()) } else { vec![] };
                    }
                    Err(e) => { t.errors = e; t.stale = true; t.status = "Showing the last version that worked".into(); }
                }
                cx.notify();
            });
        }).detach();
    }
    fn runs(&self) -> Vec<&[Run]> { self.pages.iter().map(|p| &p.text[..]).collect() }
    fn point(&self, n: usize, p: Point<Pixels>) -> Option<(f32, f32)> { let b = *self.bounds.borrow().get(n)?; let k = self.pages.get(n)?.w / f32::from(b.size.width); Some((f32::from(p.x - b.origin.x) * k, f32::from(p.y - b.origin.y) * k)) }
    fn click_page(&mut self, n: usize, p: Point<Pixels>, cx: &mut Cx) {
        let Some((x, y)) = self.point(n, p) else { return };
        let Some(h) = pagemap::click(&self.doc, &self.runs(), &self.regions, n, x, y) else { return };
        self.pick(h.sec);
        if self.full_code() {
            let word = pagemap::run_at(&self.pages[n].text, x, y).map(|t| t.text.trim().to_string()).unwrap_or_default();
            if self.tab == Tab::File { self.jump = Some(pagemap::in_source(&self.src, self.section_range(), &self.doc, &h, &word)); }
            return cx.notify();
        }
        if let Some(P::I(i)) = h.path.first() { self.open.insert(*i); }
        self.focus = Some((h.path, h.caret..h.caret));
        cx.notify();
    }
    fn drop_page(&mut self, n: usize, d: &Drag, w: &mut Window, cx: &mut Cx) {
        let Some((_, y)) = self.point(n, w.mouse_position()) else { return };
        let here: Vec<_> = self.regions.iter().filter(|g| g.page == n).filter_map(|g| if let Target::Sec(i) = g.sec { Some((i, g.y0, g.y1)) } else { None }).collect();
        let at = here.iter().find(|g| y < (g.1 + g.2) / 2.).map(|g| g.0).or(here.last().map(|g| g.0 + 1)).unwrap_or(self.doc.sections.len());
        self.dropped(d, at, w, cx);
    }

    // ───────── code pane ─────────
    fn code_text(&self) -> (String, Option<(usize, usize)>) {
        if self.tab == Tab::Latex { return (latex::to_latex(&self.src, &self.stem()).map_or_else(|e| e, |t| t.0), None); }
        let r = self.code_range.unwrap_or_else(|| if self.tab == Tab::File || self.broken.is_some() { (0, self.src.len()) } else { self.section_range() });
        (self.src[r.0..r.1].into(), Some(r))
    }
    fn code_changed(&mut self, _: &mut Window, cx: &mut Cx) {
        let text = self.code.read(cx).value().to_string();
        if text == self.code_shown { return; }
        let (_, Some((s, e))) = self.code_text() else { return };
        self.code_shown = text.clone();
        let next = format!("{}{text}{}", &self.src[..s], &self.src[e..]);
        self.commit(next, Some("code".into()), None, cx);
        self.code_range = Some((s, s + text.len()));
    }
}

fn picture(p: Page) -> PageView {
    let ([w, h], mut px) = p.image;
    for c in px.chunks_exact_mut(4) { c.swap(0, 2); } // GPUI wants BGRA
    let frame = image::Frame::new(image::RgbaImage::from_raw(w as u32, h as u32, px).unwrap());
    PageView { w: p.w, h: p.h, text: p.text, img: Arc::new(RenderImage::new(vec![frame])) }
}
fn dots(id: impl Into<ElementId>, d: Drag, label: String) -> impl IntoElement {
    div().id(id).px_1().cursor_grab().child("⠿").on_drag(d, move |_, _, _, cx| { let l = label.clone(); cx.new(|_| Chip(l.into())) })
}

impl Studio {
    fn bar(&self, cx: &mut Cx) -> impl IntoElement {
        let (icons, f, ok) = (doc::icons(&self.src, &self.doc) == Some(true), self.doc.format, self.broken.is_none() && self.doc.format != doc::Format::Plain);
        let style = |id: &'static str, t: &'static str, to: doc::Format, cx: &mut Cx| Button::new(id).label(t).selected(f == to).disabled(!ok).on_click(cx.listener(move |t, _, w, cx| if t.doc.format != to { match doc::switch_format(&t.src) { Ok(s) => t.commit(s, None, None, cx), Err(e) => t.fail(e, w, cx) } }));
        let link = |id: &'static str, t: &'static str, on: bool, cx: &mut Cx| Button::new(id).label(t).selected(icons == on).disabled(!ok).on_click(cx.listener(move |t, _, w, cx| match doc::set_icons(&t.src, on) { Ok(s) => t.commit(s, None, None, cx), Err(e) => t.fail(e, w, cx) }));
        let quiet = if self.set["theme"] == "Pepe" { white() } else { cx.theme().muted_foreground };
        h_flex().w_full().gap_2().p_2().border_b_1().border_color(cx.theme().border).bg(cx.theme().title_bar)
            .child(Button::new("file").label(format!("{}{}", if self.dirty() { "• " } else { "" }, if self.path.is_empty() { "Open…".into() } else { self.name() })).icon(IconName::ChevronDown).on_click(cx.listener(|t, _, w, cx| t.files_dialog(w, cx))))
            .child(Button::new("undo").label("Undo").disabled(self.undo.is_empty()).on_click(cx.listener(|t, _, _, cx| t.history(true, cx)))).child(Button::new("redo").label("Redo").disabled(self.redo.is_empty()).on_click(cx.listener(|t, _, _, cx| t.history(false, cx))))
            .child(div().text_color(quiet).child("Code style")).child(style("f1", "Data + renderer", doc::Format::Renderer, cx)).child(style("f2", "Inline", doc::Format::Inline, cx))
            .child(div().text_color(quiet).child("Links")).child(link("l1", "Labels", false, cx)).child(link("l2", "Icons", true, cx))
            .child(div().flex_1())
            .children([("Form", false, false), ("Split", true, false), ("Code", true, true)].into_iter().enumerate().map(|(i, (l, show, full))| { let now = (self.on("code", false), self.on("code", false) && self.on("full_code", false)); Button::new(("mode", i)).label(l).selected(now == (show, full) && !self.layout_open).on_click(cx.listener(move |t, _, _, cx| t.code_mode(show, full, cx))) }).collect::<Vec<_>>())
            .child(Button::new("layout").label("Layout").tooltip("Colours, fonts, sizes and spacing of the resume").selected(self.layout_open).disabled(!ok || self.is_details()).on_click(cx.listener(|t, _, _, cx| t.open_layout(cx))))
            .child(Button::new("pkgs").label("Packages").on_click(cx.listener(|t, _, w, cx| t.packages_dialog(w, cx))))
            .child(Button::new("set").icon(IconName::Settings).tooltip("Settings").on_click(cx.listener(|t, _, w, cx| t.settings_dialog(w, cx))))
            .child(Button::new("save").primary().label("Save").on_click(cx.listener(|t, _, w, cx| { t.save(false, false, w, cx); })))
    }
    fn full_code(&self) -> bool { self.on("code", false) && self.on("full_code", false) }
    fn toggle_code(&mut self, cx: &mut Cx) { let on = !self.full_code(); self.code_mode(on, on, cx); }
    fn code_mode(&mut self, show: bool, full: bool, cx: &mut Cx) {
        self.layout_open = false;
        (self.set["code"], self.set["full_code"]) = (json!(show), json!(full));
        self.tab = if full { Tab::File } else { Tab::Section };
        self.code_range = None;
        if full { self.jump = Some(self.section_range().0); }
        self.remember(); cx.notify();
    }
    fn section_range(&self) -> (usize, usize) {
        let (s, e) = match self.sel { Target::Header => self.doc.header_range().or(self.doc.header.as_ref().map(|h| h.span)), Target::Sec(i) => self.doc.sections.get(i).map(|s| s.span) }.unwrap_or((0, 0));
        let l = pepe_resume::typ::line_start(&self.src, s);
        (if self.src[l..s].trim().is_empty() { l } else { s }, e)
    }
    fn sections(&self, cx: &mut Cx) -> impl IntoElement {
        let line = cx.theme().primary;
        let mut list = v_flex().gap_1().child(Button::new("head").ghost().w_full().child(left("Name and contact")).selected(self.sel == Target::Header && !self.layout_open).on_click(cx.listener(|t, _, _, cx| { t.pick(Target::Header); cx.notify(); }))).child(self.intro_row(cx));
        for (i, s) in self.doc.sections.iter().enumerate() {
            let hidden = s.hidden;
            list = list.child(h_flex().id(("sec", i)).w_full().rounded_md().border_t_2().border_color(transparent_black()).drag_over::<Drag>(move |s, d, _, _| if matches!(d, Drag::Item(..)) { s } else { s.border_color(line) })
                .on_drop(cx.listener(move |t, d: &Drag, w, cx| t.dropped(d, i, w, cx)))
                .child(dots(("sg", i), Drag::Section(i), s.name().into()))
                .child(div().flex_1().min_w_0().child(Button::new(("sb", i)).ghost().w_full().child(left(s.name().to_string())).selected(self.sel == Target::Sec(i) && !self.layout_open).when(hidden, |b| b.opacity(0.5)).on_click(cx.listener(move |t, _, _, cx| { t.pick(Target::Sec(i)); t.show_selected(); if t.full_code() && t.tab == Tab::File { t.jump = Some(t.section_range().0); } cx.notify(); }))))
                .child(Button::new(("se", i)).ghost().small().icon(if hidden { IconName::EyeOff } else { IconName::Eye }).tooltip(if hidden { "Hidden. Click to show it in the resume" } else { "Hide from the resume without deleting it" }).on_click(cx.listener(move |t, _, w, cx| { t.edit(Target::Sec(i), Op::SecHide, None, w, cx); }))));
        }
        let n = self.doc.sections.len();
        list = list.child(div().id("sec-end").h_3().w_full().border_t_2().border_color(transparent_black()).drag_over::<Drag>(move |s, _, _, _| s.border_color(line)).on_drop(cx.listener(move |t, d: &Drag, w, cx| t.dropped(d, n, w, cx))));
        let in_files = self.on("files", false);
        let tabs = h_flex().w_full().gap_2().children([("Sections", false), ("Files", true)].into_iter().map(|(l, v)| Button::new(l).label(l).flex_1().selected(in_files == v).on_click(cx.listener(move |t, _, _, cx| { t.set["files"] = json!(v); t.refresh_tree(); t.remember(); cx.notify(); }))).collect::<Vec<_>>());
        let tiles = TEMPLATES.iter().enumerate().map(|(i, (kind, name, _))| { let kind = *kind;
            div().id(("tile", i)).w(relative(0.48)).h(px(64.)).px(px(10.)).pt(px(11.)).pb_1().flex().flex_col().justify_between().rounded_md().border_1().border_color(cx.theme().border).bg(cx.theme().secondary).cursor_grab().hover(|s| s.border_color(line)).child(sketch(kind, cx.theme().muted_foreground)).child(div().text_sm().child(*name))
                .on_drag(Drag::Tile(kind), move |_, _, _, cx| cx.new(|_| Chip((*name).into()))).on_click(cx.listener(move |t, _, w, cx| t.add_section(kind, None, None, None, w, cx))) }).collect::<Vec<_>>();
        v_flex().size_full().p_3().gap_2().bg(cx.theme().sidebar).when(self.set["theme"] == "Pepe", |d| d.child(img(ImageSource::Image(self.pepe.clone())).mx_auto().w(px(118.)))).child(tabs).when(in_files, |d| d.child(self.file_tree(cx))).when(!in_files, |d| d.child(list).child(div().font_semibold().child("Add a section")).child(div().text_sm().text_color(cx.theme().muted_foreground).child("Click, or drag onto the list or the page."))
            .child(h_flex().flex_wrap().gap_2().children(tiles))
            )
            .child(Button::new("mine").w_full().label("My details").tooltip("Everything from all your resumes in one place. Change it once, then choose which resumes to update").selected(self.is_details()).on_click(cx.listener(|t, _, w, cx| { let p = t.details_path(); t.leave(dialogs::Then::Open(p), w, cx) })))
            .child(Button::new("ai").w_full().label("AI prompts…").on_click(cx.listener(|t, _, w, cx| t.prompts_dialog(w, cx)))).child(Button::new("lib").w_full().label("From another resume…").on_click(cx.listener(|t, _, w, cx| t.library_dialog(w, cx))))
            .overflow_y_scrollbar()
    }
    fn show_selected(&self) {
        let (Some(g), b) = (self.regions.iter().find(|g| g.sec == self.sel), self.bounds.borrow()) else { return };
        let (Some(p), Some(v)) = (b.get(g.page), self.pages.get(g.page)) else { return };
        let y = p.origin.y - self.scroll.offset().y - self.scroll.bounds().origin.y + p.size.height * (g.y0 / v.h) - px(60.);
        self.scroll.set_offset(point(self.scroll.offset().x, -y.max(px(0.))));
    }
    fn preview(&self, w: &mut Window, cx: &mut Cx) -> impl IntoElement {
        let accent = rgb(0x1c2480);
        let room = f32::from(self.scroll.bounds().size.width).max(400.) - 40.;
        self.bounds.borrow_mut().resize(self.pages.len(), Bounds::default());
        let pages = self.pages.iter().enumerate().map(|(n, p)| {
            let width = if self.zoom > 0. { p.w * self.zoom } else { room };
            let k = width / p.w;
            let store = self.bounds.clone();
            div().id(("page", n)).relative().flex_none().mx_auto().w(px(width)).h(px(p.h * k)).bg(white()).shadow_md().when(self.stale, |d| d.opacity(0.6))
                .child(img(ImageSource::Render(p.img.clone())).size_full())
                .child(canvas(move |b, _, _| { if let Some(x) = store.borrow_mut().get_mut(n) { *x = b; } }, |_, _, _, _| {}).absolute().top_0().left_0().size_full())
                .children(self.regions.iter().filter(|g| g.page == n).enumerate().map(|(i, g)| { let on = g.sec == self.sel && self.on("outline", true);
                    div().id(("region", n * 100 + i)).absolute().left(px(5.)).right(px(5.)).top(px(g.y0 * k)).h(px((g.y1 - g.y0) * k)).rounded_md().border_1().border_color(if on { accent.into() } else { transparent_black() }).hover(|s| s.border_color(rgb(0x8a93e0))) }))
                .on_click(cx.listener(move |t, e: &ClickEvent, _, cx| t.click_page(n, e.position(), cx))).on_drop(cx.listener(move |t, d: &Drag, w, cx| t.drop_page(n, d, w, cx)))
        }).collect::<Vec<_>>();
        let view = |id: &'static str, t: &'static str, v: View, cx: &mut Cx| Button::new(id).label(t).selected(self.view == v).on_click(cx.listener(move |t, _, _, cx| if t.view != v { t.view = v; t.errors.clear(); t.regions.clear(); t.draw(cx); cx.notify(); }));
        let now = if self.zoom > 0. { self.zoom } else { self.pages.first().map_or(1., |p| room / p.w) };
        let zoom = |id: &'static str, t: &'static str, z: f32, cx: &mut Cx| Button::new(id).ghost().label(t).on_click(cx.listener(move |t, _, _, cx| { t.zoom = z; t.draw(cx); cx.notify(); }));
        let _ = w;
        v_flex().size_full().bg(cx.theme().muted)
            .child(h_flex().w_full().gap_2().p_2().bg(cx.theme().background).border_b_1().border_color(cx.theme().border).child(view("v1", "Typst", View::Typst, cx)).child(view("v2", "LaTeX", View::Latex, cx)).child(div().flex_1().text_color(cx.theme().muted_foreground).child(self.status.clone()))
                .child(zoom("z-", "−", (now / 1.2).max(0.4), cx)).child(zoom("z0", "Fit", 0., cx)).child(zoom("z+", "+", (now * 1.2).min(5.), cx)))
            .when(!self.errors.is_empty(), |d| d.child(v_flex().p_3().gap_1().bg(cx.theme().background).text_color(cx.theme().danger).children(self.errors.iter().take(4).map(|e| div().child(format!("{}{}", e.offset.map_or(String::new(), |o| format!("Line {}: ", pepe_resume::typ::line_of(&self.src, o))), e.message))))
                .child(div().text_color(cx.theme().muted_foreground).child("If you meant a plain * _ # $ @ or ` in the text, put a \\ before it."))))
            .child(div().id("pages").flex_1().min_h_0().overflow_scroll().track_scroll(&self.scroll).p_4().child(v_flex().gap_4().children(pages)))
    }
    fn code_pane(&mut self, w: &mut Window, cx: &mut Cx) -> impl IntoElement {
        let (text, range) = self.code_text();
        let (s, e) = range.unwrap_or((0, 0));
        let (before, after) = if range.is_some() { (self.src[..s].to_string(), self.src[e..].to_string()) } else { Default::default() };
        let moved = self.code_ctx.set(code::Around { before, after, tex: range.is_none(), dark: cx.theme().mode.is_dark(), root: self.root.clone(), file: self.path.clone() });
        let asked = self.jump.is_some();
        if text != self.code_shown {
            self.code_shown = text.clone();
            self.code.update(cx, |c, cx| c.set_value(text.clone(), w, cx));
            if self.tab == Tab::File && !asked { self.jump = Some(self.section_range().0); }
        } else if moved { self.code_ctx.recolour(&self.code, cx); }
        if let Some(at) = self.jump.take() {
            // Coming up from the end puts the wanted line at the top of the pane.
            let (code, end) = (self.code.clone(), text.len());
            code.update(cx, |c, cx| { if asked { c.focus(w, cx); } c.set_selected_range(end..end, cx); });
            w.on_next_frame(move |_, cx| code.update(cx, |c, cx| c.set_selected_range(at..at, cx)));
        }
        let ro = range.is_none();
        self.code.update(cx, |c, cx| if c.is_editable() == ro { c.set_readonly(ro, cx) });
        let tab = |id: &'static str, t: &'static str, v: Tab, cx: &mut Cx| Button::new(id).label(t).small().selected(self.tab == v).on_click(cx.listener(move |t, _, _, cx| { t.tab = v; t.code_range = None; cx.notify(); }));
        v_flex().size_full().child(h_flex().w_full().gap_2().p_2().border_y_1().border_color(cx.theme().border).child(tab("t1", "This section", Tab::Section, cx)).child(tab("t2", "Whole file", Tab::File, cx)).child(tab("t3", "LaTeX", Tab::Latex, cx)).child(div().flex_1())
            .child(Button::new("copy").small().icon(IconName::Copy).label("Copy code").on_click(cx.listener(|t, _, w, cx| { let s = t.code_text().0; cx.write_to_clipboard(ClipboardItem::new_string(s)); t.say("Code copied", w, cx); }))))
            .child(div().flex_1().min_h_0().child(Editor::new(&self.code).size_full()))
    }
}
impl Render for Studio {
    fn render(&mut self, w: &mut Window, cx: &mut Cx) -> impl IntoElement {
        w.set_window_title(&if self.path.is_empty() { "PepeResume".to_string() } else { format!("{}{} – PepeResume", if self.dirty() { "• " } else { "" }, self.name()) });
        let form = if self.path.is_empty() { v_flex().size_full().items_center().justify_center().gap_3().child("No resume is open.").child(Button::new("start").primary().label("Open or start one…").on_click(cx.listener(|t, _, w, cx| t.files_dialog(w, cx)))).into_any_element() } else if self.full_code() { div().into_any_element() } else { self.form(w, cx).into_any_element() };
        let mid = if self.path.is_empty() { form } else if self.full_code() { self.code_pane(w, cx).into_any_element() } else if self.on("code", false) || self.doc.format == doc::Format::Plain { let c = self.code_pane(w, cx).into_any_element(); v_resizable("mid").child(resizable_panel().child(form)).child(resizable_panel().child(c)).into_any_element() } else { form };
        v_flex().size_full().track_focus(&self.handle).bg(cx.theme().background).text_color(cx.theme().foreground)
            .on_action(cx.listener(|t, _: &Save, w, cx| { t.save(false, false, w, cx); })).on_action(cx.listener(|t, _: &Undo, _, cx| t.history(true, cx))).on_action(cx.listener(|t, _: &Redo, _, cx| t.history(false, cx)))
            .on_action(cx.listener(|t, _: &OpenFile, w, cx| t.files_dialog(w, cx))).on_action(cx.listener(|t, _: &ToggleCode, _, cx| t.toggle_code(cx))).on_action(cx.listener(|t, _: &AddLink, w, cx| t.link_dialog(w, cx)))
            .on_action(cx.listener(|t, _: &Bold, w, cx| t.wrap("*", w, cx))).on_action(cx.listener(|t, _: &Italic, w, cx| t.wrap("_", w, cx)))
            .child(self.bar(cx))
            .child(div().flex_1().min_h_0().child(h_resizable("main").child(resizable_panel().size(px(240.)).size_range(px(190.)..px(340.)).child(self.sections(cx))).child(resizable_panel().size(px(580.)).child(mid)).child(resizable_panel().child(self.preview(w, cx)))))
    }
}
