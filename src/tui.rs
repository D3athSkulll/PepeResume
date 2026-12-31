// The terminal version. Same documents, edits, LaTeX and Typst engine as the window.
use crate::doc::{self, *};
use crate::typ::{Val, R};
use crate::{at_, engine::Engine, files, latex, prompts, save};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{prelude::*, widgets::*};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

const BLUE: Color = Color::Rgb(122, 140, 255);
const HELP: &str = "\
Move       ↑ ↓ or j k      Tab switches between sections and fields
Edit       Enter           opens the field; Enter saves it, Esc cancels
Reorder    J K             moves a section, entry or bullet down or up
Add        a               a section, or an item in the current list
Remove     x               the section or item (u brings it back)
Hide       h  the section   t  its heading and line   d  its dates
Link       in the editor, Ctrl+K turns the word at the cursor into a link
Stash      Space           prints an entry, or keeps it in the file unprinted
Styles     f  data block or inline       i  icon or label links
View       v  form, Typst code, LaTeX    c  copies the code shown
File       o  open   s  save (with PDF and LaTeX)   p  open the PDF
Undo       u   redo  r     Quit  q";

#[derive(Clone)]
struct Row { depth: usize, label: String, text: String, path: Option<doc::Path>, item: Option<(doc::Path, usize)>, list: bool }
#[derive(PartialEq, Clone, Copy)]
enum View { Form, Code, Latex }
enum Mode { Normal, Edit { path: doc::Path, list: bool, title: bool, chars: Vec<char>, at: usize }, Link { path: doc::Path, chars: Vec<char>, from: usize, to: usize, url: String }, Files(usize), Add(usize), Help, Quit, Conflict }

pub struct Tui {
    engine: std::sync::Arc<Engine>, root: PathBuf, files: Vec<Value>, path: String, src: String, saved: String, stamp: String, crlf: bool, doc: Doc, broken: Option<String>,
    undo: Vec<String>, redo: Vec<String>, sec: usize, row: usize, right: bool, view: View, scroll: u16, mode: Mode, note: String, bad: bool, page: String,
    jobs: Sender<(PathBuf, String, String)>, done: Receiver<String>, quit: bool,
}

pub fn run(arg: Option<PathBuf>) -> R<()> {
    let (dir, file) = match arg { Some(p) if p.is_file() => (p.parent().map(|d| if d.as_os_str().is_empty() { ".".into() } else { d.to_path_buf() }), p.file_name().map(|n| n.to_string_lossy().into_owned())), a => (a, None) };
    let mut t = Tui::new(files::find_root(dir), file)?;
    let mut term = ratatui::try_init().map_err(|e| e.to_string())?;
    let r = (|| -> std::io::Result<()> {
        while !t.quit {
            while let Ok(p) = t.done.try_recv() { t.page = p; }
            term.draw(|f| t.draw(f))?;
            if event::poll(std::time::Duration::from_millis(120))? { if let Event::Key(k) = event::read()? { if k.kind != KeyEventKind::Release { t.key(k); } } }
        }
        Ok(())
    })();
    ratatui::restore();
    r.map_err(|e| e.to_string())
}

/// The editable lines of a value, in reading order.
fn rows(v: &Val, path: doc::Path, depth: usize, label: &str, out: &mut Vec<Row>) {
    let add = |p: P| { let mut x = path.clone(); x.push(p); x };
    let nice = |k: &str| match k { "href" => "Link".into(), "tech" => "Tools".into(), "gpa" => "Score".into(), "from" => "Start (month/year)".into(), "to" => "End (month/year)".into(), k => { let mut c = k.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) } };
    let plain = |v: &Val| v.arr().iter().all(|x| x.as_str().is_some());
    match v {
        Val::Str(s) => out.push(Row { depth, label: label.into(), text: s.clone(), path: Some(path), item: None, list: false }),
        Val::Arr(_) if v.date().is_some() => { let (m, y) = v.date().unwrap(); out.push(Row { depth, label: label.into(), text: format!("{m}/{y}"), path: Some(path), item: None, list: true }); }
        Val::Arr(a) if matches!(path.last(), Some(P::K(k)) if k == "tech" || k == "items") && plain(v) => out.push(Row { depth, label: label.into(), text: a.iter().map(Val::text).collect::<Vec<_>>().join(", "), path: Some(path), item: None, list: true }),
        Val::Arr(a) => for (i, x) in a.iter().enumerate() {
            let at = out.len();
            if x.is_obj() || x.is_arr() {
                let name = ["title", "institution", "category", "label", "text"].iter().find_map(|k| x.get(k)).map_or_else(|| format!("{label} {}", i + 1), |t| t.text().to_string());
                out.push(Row { depth, label: if doc::printed(x) { "▸" } else { "□" }.into(), text: if doc::printed(x) { name } else { format!("{name} (stashed)") }, path: None, item: None, list: false });
                rows(x, add(P::I(i)), depth + 1, label, out);
            } else { rows(x, add(P::I(i)), depth, "•", out); }
            if let Some(r) = out.get_mut(at) { r.item = Some((path.clone(), i)); }
        },
        Val::Obj(o) => for (k, x) in o { rows(x, add(P::K(k.clone())), depth, &nice(k), out); },
        _ => {}
    }
}

impl Tui {
    pub fn new(root: PathBuf, file: Option<String>) -> R<Tui> {
        let engine = std::sync::Arc::new(Engine::new());
        let (jobs, rx) = channel::<(PathBuf, String, String)>();
        let (tx, done) = channel();
        let e = engine.clone();
        std::thread::spawn(move || while let Ok(mut j) = rx.recv() {
            while let Ok(n) = rx.try_recv() { j = n; }
            let s = match e.preview(&j.0, &j.1, &j.2, 0.2) {
                Ok(p) => format!("{} page{}", p.pages.len(), if p.pages.len() == 1 { "" } else { "s" }),
                Err(d) => d.first().map_or("Error".into(), |d| format!("Error{}: {}", d.offset.map_or(String::new(), |o| format!(" at line {}", crate::typ::line_of(&j.2, o))), d.message)),
            };
            if tx.send(s).is_err() { return; }
        });
        let list = files::list(&root);
        let main = ["Shivam_SDE.typ", "Shivam_CV.typ"];
        let pick = file.or_else(|| list.iter().filter(|f| f["ext"] == "typ").max_by_key(|f| (main.contains(&f["path"].as_str().unwrap_or("")), f["folder"] == "", f["modified"].as_u64())).and_then(|f| f["path"].as_str().map(String::from)))
            .ok_or(format!("No .typ resumes in {}", root.display()))?;
        let mut t = Tui { engine, root, files: list, path: String::new(), src: String::new(), saved: String::new(), stamp: String::new(), crlf: false, doc: doc::open("")?, broken: None, undo: vec![], redo: vec![], sec: 0, row: 0,
            right: false, view: View::Form, scroll: 0, mode: Mode::Normal, note: "Press ? for help".into(), bad: false, page: String::new(), jobs, done, quit: false };
        t.open(&pick)?;
        Ok(t)
    }
    fn open(&mut self, p: &str) -> R<()> {
        let r = files::read(&self.root, p)?;
        let s = |k: &str| r[k].as_str().unwrap_or("").to_string();
        (self.path, self.src, self.saved, self.stamp, self.crlf) = (p.into(), s("text"), s("text"), s("stamp"), r["crlf"] == true);
        (self.undo, self.redo, self.sec, self.row, self.right, self.scroll) = (vec![], vec![], 0, 0, false, 0);
        self.parse();
        Ok(())
    }
    fn parse(&mut self) {
        match doc::open(&self.src) { Ok(d) => { self.doc = d; self.broken = None; } Err(e) => self.broken = Some(e) }
        self.sec = self.sec.min(self.doc.sections.len());
        self.row = self.row.min(self.rows().len().saturating_sub(1));
        let _ = self.jobs.send((self.root.clone(), self.path.clone(), self.src.clone()));
    }
    fn say(&mut self, t: impl Into<String>) { (self.note, self.bad) = (t.into(), false); }
    fn commit(&mut self, next: R<String>) -> bool {
        match next.and_then(|n| doc::open(&n).map(|_| n)) {
            Ok(n) => { if n != self.src { self.undo.push(std::mem::replace(&mut self.src, n)); self.redo.clear(); } self.parse(); true }
            Err(e) => { (self.note, self.bad) = (e, true); false }
        }
    }
    /// 0 is the header; sections start at 1.
    fn target(&self) -> Target { if self.sec == 0 { Target::Header } else { Target::Sec(self.sec - 1) } }
    fn data(&self) -> Option<&Val> { if self.sec == 0 { self.doc.header.as_ref().map(|h| &h.data) } else { self.doc.sections.get(self.sec - 1).map(|s| &s.data) } }
    fn rows(&self) -> Vec<Row> {
        let mut out = vec![];
        if let Some(s) = self.sec.checked_sub(1).and_then(|i| self.doc.sections.get(i)) { if let Some(t) = &s.title { out.push(Row { depth: 0, label: "Heading".into(), text: t.clone(), path: Some(at_!["#title"]), item: None, list: false }); } }
        if let Some(d) = self.data() { rows(d, vec![], 0, if d.as_str().is_some() { "Text" } else { "Item" }, &mut out); }
        out
    }
    fn code(&self) -> String { match self.view { View::Latex => latex::to_latex(&self.src, self.path.trim_end_matches(".typ")).map_or_else(|e| e, |t| t.0), _ => self.src.clone() } }

    fn save(&mut self, overwrite: bool) -> bool {
        let stamp = self.stamp.clone();
        let o = save::Options { pdf: true, tex: true, replace_tex: false, crlf: self.crlf, expect: (!overwrite).then_some(&stamp) };
        match save::save(&self.engine, &self.root, &self.path, &self.src, o) {
            Ok(save::Outcome::Saved { stamp, wrote, problems }) => {
                (self.saved, self.stamp) = (self.src.clone(), stamp);
                if problems.is_empty() { self.say(format!("Saved {}", wrote.join(", "))); } else { (self.note, self.bad) = (problems.join("  "), true); }
                true
            }
            Ok(save::Outcome::Conflict) => { self.mode = Mode::Conflict; false }
            Err(e) => { (self.note, self.bad) = (e, true); false }
        }
    }
    fn shift(&mut self, d: isize) {
        if !self.right {
            let (i, n) = (self.sec as isize - 1, self.doc.sections.len() as isize);
            if i < 0 || i + d < 0 || i + d >= n { return; }
            if self.commit(doc::apply(&self.src, self.target(), &Op::SecMove(i as usize, (i + d) as usize))) { self.sec = (self.sec as isize + d) as usize; }
        } else if let Some((list, i)) = self.rows().get(self.row).and_then(|r| r.item.clone()) {
            let n = self.data().and_then(|v| doc::at_path(v, &list)).map_or(0, |v| v.arr().len()) as isize;
            let to = i as isize + d;
            if to < 0 || to >= n { return; }
            if self.commit(doc::apply(&self.src, self.target(), &Op::Move(list.clone(), i, to as usize))) { if let Some(k) = self.rows().iter().position(|r| r.item == Some((list.clone(), to as usize))) { self.row = k; } }
        }
    }
    fn add(&mut self) {
        if !self.right || self.sec == 0 && self.rows().get(self.row).is_none_or(|r| r.item.is_none()) { self.mode = Mode::Add(0); return; }
        let at = self.rows().get(self.row).and_then(|r| r.item.clone());
        let sec = self.sec.checked_sub(1).and_then(|i| self.doc.sections.get(i)).cloned();
        let (list, i, v) = match (at, &sec) {
            (Some((l, i)), _) if !l.is_empty() => { let like = self.data().and_then(|d| doc::at_path(d, &l)).and_then(|v| v.arr().get(i).cloned());
                (l, i + 1, match like { Some(Val::Obj(_)) => Val::Obj(vec![("label".into(), Val::str("New")), ("href".into(), Val::str("https://"))]), Some(Val::Arr(_)) => Val::Arr(vec![Val::str("https://"), Val::str("Link")]), _ => Val::str("New point") }) }
            (at, Some(s)) if s.data.is_arr() => (vec![], at.map_or(s.data.arr().len(), |x| x.1 + 1), doc::fit(doc::new_item(s), s, &self.doc.sigs)),
            _ => { self.say("Nothing to add here"); return; }
        };
        if self.commit(doc::apply(&self.src, self.target(), &Op::Insert(list.clone(), i, v))) { if let Some(k) = self.rows().iter().position(|r| r.item == Some((list.clone(), i))) { self.row = k; } self.say("Added. Press Enter to edit it, u to undo"); }
    }
    fn remove(&mut self) {
        if self.right {
            let Some((l, i)) = self.rows().get(self.row).and_then(|r| r.item.clone()) else { return self.say("Select a bullet, link or entry to remove it") };
            if self.commit(doc::apply(&self.src, self.target(), &Op::Remove(l, i))) { self.say("Removed. Press u to undo"); }
        } else if self.sec > 0 && self.commit(doc::apply(&self.src, self.target(), &Op::SecRemove)) { self.say("Section removed. Press u to undo"); }
    }
    fn history(&mut self, back: bool) {
        let s = if back { self.undo.pop() } else { self.redo.pop() };
        if let Some(s) = s { let now = std::mem::replace(&mut self.src, s); if back { self.redo.push(now) } else { self.undo.push(now) } self.parse(); }
    }
    fn finish_edit(&mut self, path: doc::Path, list: bool, title: bool, text: String) -> bool {
        let next = if title { doc::apply(&self.src, self.target(), &Op::SecTitle(text)) } else {
            let v = if !list { Some(Val::Str(text)) } else if matches!(path.last(), Some(P::K(k)) if k == "from" || k == "to") {
                let mut p = text.split(['/', ' ']).filter_map(|x| x.trim().parse::<i64>().ok());
                match (p.next(), p.next()) { (Some(m @ 1..=12), Some(y @ 1950..=2100)) => Some(Val::from_date(m, y)), _ if text.trim().is_empty() && path.last() == Some(&"to".into()) => None, _ => { (self.note, self.bad) = ("Write a date as month/year, for example 5/2026".into(), true); return false; } }
            } else { Some(Val::Arr(crate::typ::split_list(&text).into_iter().map(Val::Str).collect())) };
            doc::apply(&self.src, self.target(), &Op::Set(path, v)).map(|s| if s.contains("#link(") { doc::with_blue_links(&s) } else { s })
        };
        self.commit(next)
    }

    pub fn key(&mut self, k: KeyEvent) {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        match std::mem::replace(&mut self.mode, Mode::Normal) {
            Mode::Edit { path, list, title, mut chars, mut at } => {
                match k.code {
                    KeyCode::Esc => return,
                    KeyCode::Enter => { if self.finish_edit(path.clone(), list, title, chars.iter().collect()) { self.say("Changed. Press s to save, u to undo"); return; } }
                    KeyCode::Char('k') if ctrl && !title && !list => {
                        // The word under the cursor becomes the link text.
                        let word = |c: char| !c.is_whitespace() && !"*_`[]#(),.".contains(c);
                        let (mut a, mut b) = (at, at);
                        while a > 0 && word(chars[a - 1]) { a -= 1; }
                        while b < chars.len() && word(chars[b]) { b += 1; }
                        if a < b { self.mode = Mode::Link { path, chars, from: a, to: b, url: String::new() }; } else { self.say("Put the cursor on a word first"); self.mode = Mode::Edit { path, list, title, chars, at }; }
                        return;
                    }
                    KeyCode::Char(c) if !ctrl => { chars.insert(at, c); at += 1; }
                    KeyCode::Backspace if at > 0 => { at -= 1; chars.remove(at); }
                    KeyCode::Delete if at < chars.len() => { chars.remove(at); }
                    KeyCode::Left if ctrl => { while at > 0 && chars[at - 1] == ' ' { at -= 1; } while at > 0 && chars[at - 1] != ' ' { at -= 1; } }
                    KeyCode::Right if ctrl => { while at < chars.len() && chars[at] != ' ' { at += 1; } while at < chars.len() && chars[at] == ' ' { at += 1; } }
                    KeyCode::Left => at = at.saturating_sub(1),
                    KeyCode::Right => at = (at + 1).min(chars.len()),
                    KeyCode::Home => at = 0,
                    KeyCode::End => at = chars.len(),
                    _ => {}
                }
                self.mode = Mode::Edit { path, list, title, chars, at };
            }
            Mode::Link { path, mut chars, from, to, mut url } => {
                match k.code {
                    KeyCode::Esc => { self.mode = Mode::Edit { path, list: false, title: false, chars, at: to }; return; }
                    KeyCode::Enter if !url.trim().is_empty() => {
                        let label: String = chars[from..to].iter().collect();
                        let new: Vec<char> = doc::text_link(&url, &label).chars().collect();
                        let at = from + new.len();
                        chars.splice(from..to, new);
                        self.mode = Mode::Edit { path, list: false, title: false, chars, at };
                        return;
                    }
                    KeyCode::Char(c) if !ctrl => url.push(c),
                    KeyCode::Backspace => { url.pop(); }
                    _ => {}
                }
                self.mode = Mode::Link { path, chars, from, to, url };
            }
            Mode::Files(mut i) => {
                let list = self.typ_files();
                match k.code {
                    KeyCode::Up | KeyCode::Char('k') => i = i.saturating_sub(1),
                    KeyCode::Down | KeyCode::Char('j') => i = (i + 1).min(list.len().saturating_sub(1)),
                    KeyCode::Enter => { if self.src != self.saved { return self.say("Save (s) or undo your changes before opening another file"); } if let Some(p) = list.get(i) { if let Err(e) = self.open(p) { (self.note, self.bad) = (e, true); } } return; }
                    KeyCode::Esc | KeyCode::Char('q') => return,
                    _ => {}
                }
                self.mode = Mode::Files(i);
            }
            Mode::Add(mut i) => {
                match k.code {
                    KeyCode::Up | KeyCode::Char('k') => i = i.saturating_sub(1),
                    KeyCode::Down | KeyCode::Char('j') => i = (i + 1).min(TEMPLATES.len() - 1),
                    KeyCode::Enter => {
                        let (kind, _, title) = TEMPLATES[i];
                        let index = self.sec;
                        if self.commit(doc::apply(&self.src, self.target(), &Op::SecAdd { kind, title: title.into(), index, data: None })) { (self.sec, self.row, self.right) = (index + 1, 0, true); self.say("Section added. Press Enter to change its heading"); }
                        return;
                    }
                    KeyCode::Esc | KeyCode::Char('q') => return,
                    _ => {}
                }
                self.mode = Mode::Add(i);
            }
            Mode::Help => {}
            Mode::Quit => match k.code { KeyCode::Char('s') => self.quit = self.save(false), KeyCode::Char('d') => self.quit = true, KeyCode::Esc | KeyCode::Char('c') => {} _ => self.mode = Mode::Quit },
            Mode::Conflict => match k.code { KeyCode::Char('m') => { self.save(true); } KeyCode::Char('l') => { let p = self.path.clone(); if let Err(e) = self.open(&p) { (self.note, self.bad) = (e, true); } } KeyCode::Esc | KeyCode::Char('c') => {} _ => self.mode = Mode::Conflict },
            Mode::Normal => self.normal(k),
        }
    }
    fn typ_files(&self) -> Vec<String> { self.files.iter().filter(|f| f["ext"] == "typ").filter_map(|f| f["path"].as_str().map(String::from)).collect() }
    fn normal(&mut self, k: KeyEvent) {
        self.bad = false;
        let n = if self.right { self.rows().len() } else { self.doc.sections.len() + 1 };
        let step = |x: usize, d: isize| (x as isize + d).clamp(0, n.saturating_sub(1) as isize) as usize;
        let go = |t: &mut Tui, d: isize| if t.view != View::Form && t.right { t.scroll = (t.scroll as isize + d).max(0) as u16 } else if t.right { t.row = step(t.row, d) } else { t.sec = step(t.sec, d); t.row = 0 };
        if self.broken.is_some() && !matches!(k.code, KeyCode::Char('u' | 'q' | 'o' | '?')) { return; }
        match k.code {
            KeyCode::Down | KeyCode::Char('j') => go(self, 1),
            KeyCode::Up | KeyCode::Char('k') => go(self, -1),
            KeyCode::PageDown => go(self, 15),
            KeyCode::PageUp => go(self, -15),
            KeyCode::Tab | KeyCode::Left | KeyCode::Right | KeyCode::Char('l') => self.right = !self.right,
            KeyCode::Char('J') => self.shift(1),
            KeyCode::Char('K') => self.shift(-1),
            KeyCode::Enter if !self.right => { self.right = true; self.row = 0; }
            KeyCode::Enter => if let Some(r) = self.rows().get(self.row).cloned() { if let Some(p) = r.path { let chars: Vec<char> = r.text.chars().collect(); let title = p == at_!["#title"]; self.mode = Mode::Edit { path: p, list: r.list, title, at: chars.len(), chars }; } },
            KeyCode::Char('a') => self.add(),
            KeyCode::Char('x') | KeyCode::Delete => self.remove(),
            KeyCode::Char('h') if self.sec > 0 => { let r = doc::apply(&self.src, self.target(), &Op::SecHide); self.commit(r); }
            KeyCode::Char(' ') if self.right && self.sec > 0 => {
                // The entry the cursor is in.
                let rows = self.rows();
                let n = rows[..rows.len().min(self.row + 1)].iter().rev().find_map(|r| match &r.item { Some((l, i)) if l.is_empty() => Some(*i), _ => None });
                let s = &self.doc.sections[self.sec - 1];
                if let (Some(n), Type::Entries) = (n, s.kind) {
                    let on = !doc::printed(&s.data.arr()[n]);
                    let r = doc::apply(&self.src, self.target(), &Op::Show(n, on));
                    if self.commit(r) { self.say(if on { "Printed again" } else { "Kept in the stash, not printed" }); }
                }
            }
            KeyCode::Char('t') => if let Some(s) = self.sec.checked_sub(1).and_then(|i| self.doc.sections.get(i)) { let on = !s.heading; let r = doc::apply(&self.src, self.target(), &Op::SecHeading(on)); if self.commit(r) { self.say(if on { "Heading shown" } else { "Heading hidden" }); } },
            KeyCode::Char('d') => match self.sec.checked_sub(1).and_then(|i| self.doc.sections.get(i)).and_then(|s| doc::dates_shown(s, &self.doc.sigs)) {
                Some(on) => { let r = doc::apply(&self.src, self.target(), &Op::SecDates(!on)); if self.commit(r) { self.say(if on { "Dates hidden" } else { "Dates shown" }); } }
                None => self.say("This section has no dates"),
            },
            KeyCode::Char('u') => self.history(true),
            KeyCode::Char('r') => self.history(false),
            KeyCode::Char('f') => { if self.commit(doc::switch_format(&self.src)) { self.say(if self.doc.format == Format::Inline { "Sections are now written inline" } else { "Content is now in one data block" }); } }
            KeyCode::Char('i') => { let on = doc::icons(&self.src, &self.doc) != Some(true); if self.commit(doc::set_icons(&self.src, on)) { self.say(if on { "Links are now icons" } else { "Links are now labels" }); } }
            KeyCode::Char('v') => { self.view = match self.view { View::Form => View::Code, View::Code => View::Latex, _ => View::Form }; self.scroll = 0; self.right = self.view != View::Form; }
            KeyCode::Char('c') => { let t = self.code(); print!("\x1b]52;c;{}\x07", base64(t.as_bytes())); let _ = std::io::Write::flush(&mut std::io::stdout()); self.say(if self.view == View::Latex { "LaTeX copied" } else { "Typst code copied" }); }
            KeyCode::Char('o') => { self.files = files::list(&self.root); let i = self.typ_files().iter().position(|p| *p == self.path).unwrap_or(0); self.mode = Mode::Files(i); }
            KeyCode::Char('s') => { self.save(false); }
            KeyCode::Char('p') => match files::inside(&self.root, &self.path).map(|p| p.with_extension("pdf")).and_then(|p| files::open_file(&p)) { Ok(()) => self.say("Opened the saved PDF"), Err(e) => (self.note, self.bad) = (e, true) },
            KeyCode::Char('?') => self.mode = Mode::Help,
            KeyCode::Char('q') => if self.src == self.saved { self.quit = true } else { self.mode = Mode::Quit },
            _ => {}
        }
    }

    pub fn draw(&mut self, f: &mut Frame) {
        let [top, mid, foot] = Layout::vertical([Constraint::Length(1), Constraint::Min(3), Constraint::Length(2)]).areas(f.area());
        let [left, right] = Layout::horizontal([Constraint::Length(30), Constraint::Min(20)]).areas(mid);
        let dirty = if self.src == self.saved { "" } else { " (not saved)" };
        let style = match self.doc.format { Format::Renderer => "Data + renderer", Format::Inline => "Inline", _ => "Code only" };
        let links = if doc::icons(&self.src, &self.doc) == Some(true) { "icon links" } else { "label links" };
        f.render_widget(Line::from(vec![Span::styled(" PepeResume ", Style::new().bg(BLUE).fg(Color::Black).bold()), format!(" {}{dirty} ", self.path).bold(), format!(" {style}, {links}   {}", self.page).dim()]), top);
        let edge = |on: bool| Style::new().fg(if on { BLUE } else { Color::DarkGray });
        let pick = Style::new().bg(Color::Rgb(45, 52, 100)).fg(Color::White);
        let items: Vec<ListItem> = std::iter::once(ListItem::new("Name and contact")).chain(self.doc.sections.iter().map(|s| if s.hidden { ListItem::new(format!("{} (hidden)", s.name())).dim() } else { ListItem::new(s.name().to_string()) })).collect();
        f.render_stateful_widget(List::new(items).block(Block::bordered().title(" Sections ").border_style(edge(!self.right))).highlight_style(pick), left, &mut ListState::default().with_selected(Some(self.sec)));
        let block = |t: &str| Block::bordered().title(format!(" {t} ")).border_style(edge(self.right));
        if let Some(b) = &self.broken { f.render_widget(Paragraph::new(format!("The code can’t be read: {b}\n\nPress u to undo.")).wrap(Wrap { trim: false }).block(block("Problem")), right); }
        else if self.view != View::Form {
            let t = self.code();
            self.scroll = self.scroll.min(t.lines().count().saturating_sub(5) as u16);
            f.render_widget(Paragraph::new(t).scroll((self.scroll, 0)).block(block(if self.view == View::Code { "Typst code (c copies it)" } else { "LaTeX for Overleaf (c copies it)" })), right);
        } else {
            let w = right.width.saturating_sub(4) as usize;
            let list: Vec<ListItem> = self.rows().iter().map(|r| {
                let pad = "  ".repeat(r.depth);
                let head = if r.path.is_none() || r.label == "•" { format!("{pad}{} ", r.label) } else { format!("{pad}{}: ", r.label) };
                let room = w.saturating_sub(head.chars().count()).max(10);
                let body = Style::new().add_modifier(if r.path.is_none() { Modifier::BOLD } else { Modifier::empty() });
                let mut lines: Vec<Line> = wrap(&r.text, room).into_iter().enumerate().map(|(i, t)| Line::from(vec![Span::styled(if i == 0 { head.clone() } else { " ".repeat(head.chars().count()) }, Style::new().fg(BLUE)), Span::styled(t, body)])).collect();
                if r.label == "•" { let n = r.text.chars().filter(|c| !"*`\\".contains(*c)).count(); if n > prompts::BULLET_MAX { if let Some(l) = lines.last_mut() { l.push_span(Span::styled(format!("  {n} characters"), Style::new().fg(Color::Yellow))); } } }
                ListItem::new(lines)
            }).collect();
            let title = self.sec.checked_sub(1).and_then(|i| self.doc.sections.get(i)).map_or("Name and contact", |s| s.name()).to_string();
            f.render_stateful_widget(List::new(list).block(block(&title)).highlight_style(if self.right { pick } else { Style::new() }), right, &mut ListState::default().with_selected(Some(self.row)));
        }
        f.render_widget(Paragraph::new(vec![Line::styled(format!(" {}", self.note), if self.bad { Style::new().fg(Color::LightRed) } else { Style::new() }), Line::from(" ↑↓ move  Tab switch  Enter edit  a add  x remove  J/K reorder  h hide  v code  u undo  s save  o open  ? help  q quit").dim()]), foot);
        let popup = |f: &mut Frame, h: u16, title: &str| { let a = f.area(); let w = a.width.saturating_sub(6).min(96); let h = h.min(a.height); let r = Rect::new((a.width - w) / 2, (a.height - h) / 2, w, h); f.render_widget(Clear, r); let b = Block::bordered().title(format!(" {title} ")).border_style(Style::new().fg(BLUE)); let inner = b.inner(r); f.render_widget(b, r); inner };
        let pickers = |f: &mut Frame, title: &str, l: Vec<String>, i: usize| { let r = popup(f, l.len() as u16 + 2, title); f.render_stateful_widget(List::new(l).highlight_style(pick), r, &mut ListState::default().with_selected(Some(i))); };
        match &self.mode {
            Mode::Normal => {}
            Mode::Help => { let r = popup(f, 15, "Help"); f.render_widget(Paragraph::new(HELP), r); }
            Mode::Quit => { let r = popup(f, 4, "Not saved"); f.render_widget(Paragraph::new("Your changes are not saved.\ns  save and quit    d  quit without saving    c  cancel"), r); }
            Mode::Conflict => { let r = popup(f, 4, "The file changed on disk"); f.render_widget(Paragraph::new("Another program changed this file since you opened it.\nm  keep my version    l  load the other version    c  cancel"), r); }
            Mode::Files(i) => pickers(f, "Open a resume", self.typ_files(), *i),
            Mode::Add(i) => pickers(f, "Add a section", TEMPLATES.iter().map(|t| t.1.to_string()).collect(), *i),
            Mode::Link { chars, from, to, url, .. } => { let r = popup(f, 5, "Add a link"); f.render_widget(Paragraph::new(format!("Text: {}\nAddress: {url}▏\nEnter adds it, Esc goes back", chars[*from..*to].iter().collect::<String>())), r); }
            Mode::Edit { chars, at, .. } => {
                let r = popup(f, 10, "Edit: *bold*  _italic_  Ctrl+K link");
                let w = r.width.max(1) as usize;
                let text: Vec<Line> = chars.chunks(w).map(|c| Line::from(c.iter().collect::<String>())).collect();
                f.render_widget(Paragraph::new(text), r);
                let n = chars.iter().filter(|c| !"*`\\".contains(**c)).count();
                f.render_widget(Line::from(format!("{n} characters. Enter keeps the change, Esc cancels.")).dim(), Rect { y: r.y + r.height - 1, height: 1, ..r });
                f.set_cursor_position((r.x + (at % w) as u16, r.y + ((at / w) as u16).min(r.height.saturating_sub(2))));
            }
        }
    }
}

fn wrap(t: &str, w: usize) -> Vec<String> {
    let (mut out, mut line) = (vec![], String::new());
    for word in t.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > w { out.push(std::mem::take(&mut line)); }
        if !line.is_empty() { line.push(' '); }
        line += word;
    }
    out.push(line);
    out
}
fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    b.chunks(3).flat_map(|c| { let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32; (0..4).map(move |i| if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    #[test]
    fn edits_and_saves_from_the_keyboard() {
        let Some(from) = std::env::var_os("RESUMES").map(PathBuf::from) else { return };
        let dir = std::env::temp_dir().join(format!("pepe-resume-test-tui-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["Shivam_SDE.typ", "Shivam_CV.typ", "Elbert_CV_Template.typ"] { std::fs::copy(from.join(f), dir.join(f)).unwrap(); }
        let mut t = Tui::new(dir.clone(), Some("Shivam_SDE.typ".into())).unwrap();
        let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
        let press = |t: &mut Tui, term: &mut Terminal<TestBackend>, c: KeyCode, m: KeyModifiers| { t.key(KeyEvent::new(c, m)); term.draw(|f| t.draw(f)).unwrap(); };
        let mut k = |t: &mut Tui, s: &str| for c in s.chars() { press(t, &mut term, match c { '\n' => KeyCode::Enter, '\t' => KeyCode::Tab, '\x1b' => KeyCode::Esc, '\x0b' => KeyCode::Char('k'), c => KeyCode::Char(c) }, if c == '\x0b' { KeyModifiers::CONTROL } else { KeyModifiers::NONE }); };
        let names = |t: &Tui| t.doc.sections.iter().map(|s| s.name().to_string()).collect::<Vec<_>>();
        let first = names(&t);
        k(&mut t, "jJ"); assert_eq!(names(&t)[1], first[0]); k(&mut t, "u"); assert_eq!(names(&t), first);
        // Achievements, first bullet: type, then turn the last word into a link
        t.sec = 1 + first.iter().position(|n| n == "Achievements").unwrap();
        k(&mut t, "\nj\n Issue\x0bgithub.com/a/b/issues/1\n\n");
        assert!(t.src.contains("#link(\\\"https://github.com/a/b/issues/1\\\")[Issue]"), "{}", t.note);
        assert!(doc::blue_links(&t.src));
        k(&mut t, "a"); assert_eq!(t.doc.sections[t.sec - 1].data.arr().len(), 4);
        k(&mut t, "x"); assert_eq!(t.doc.sections[t.sec - 1].data.arr().len(), 3);
        k(&mut t, "f"); assert_eq!(t.doc.format, Format::Inline);
        k(&mut t, "fi"); assert_eq!(doc::icons(&t.src, &t.doc), Some(true));
        k(&mut t, "vvv?\x1bo\x1ba\n"); assert!(names(&t).contains(&"About".to_string()));
        k(&mut t, "u"); k(&mut t, "s");
        assert_eq!(t.src, t.saved, "{}", t.note);
        assert!(dir.join("Shivam_SDE.pdf").exists() && dir.join("latex/Shivam_SDE.tex").exists());
        for f in ["Shivam_CV.typ", "Elbert_CV_Template.typ"] { t.open(f).unwrap(); for s in 0..=t.doc.sections.len() { (t.sec, t.right) = (s, true); k(&mut t, "jjjjk\n\x1b"); } assert_eq!(t.src, t.saved); }
        k(&mut t, "q"); assert!(t.quit);
        assert_eq!(base64(b"Hello"), "SGVsbG8=");
        let _ = std::fs::remove_dir_all(dir);
    }
}
