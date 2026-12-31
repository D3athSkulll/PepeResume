// Dialogs: files, links, saving, settings, packages, AI prompts and reuse.
use super::*;
use pepe_resume::prompts::{self, GROUPS, PROMPTS};

#[derive(Clone)]
pub enum Then { Open(String), Folder, Close }

impl Studio {
    fn go(&mut self, then: Then, w: &mut Window, cx: &mut Cx) {
        match then {
            Then::Open(p) => self.open_file(&p, w, cx),
            Then::Close => { self.saved = self.src.clone(); w.remove_window(); }
            Then::Folder => {
                let start = self.root.clone();
                cx.spawn_in(w, async move |me, cx| { if let Some(p) = rfd::AsyncFileDialog::new().set_directory(start).pick_folder().await { let _ = me.update_in(cx, |t, w, cx| { files::remember_root(p.path()); t.root = p.path().into(); t.saved = t.src.clone(); t.open_default(w, cx); }); } }).detach();
            }
        }
    }
    pub fn leave(&mut self, then: Then, w: &mut Window, cx: &mut Cx) { if self.dirty() { self.ask_save(then, w, cx) } else { self.go(then, w, cx) } }
    /// Closes the open dialog, then runs `f` on the window's state.
    pub fn after(me: &WeakEntity<Studio>, f: impl Fn(&mut Studio, &mut Window, &mut Cx) + 'static) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static { let me = me.clone(); move |_, w, cx| { w.close_dialog(cx); let _ = me.update(cx, |t, cx| f(t, w, cx)); } }
    pub fn ask_save(&mut self, then: Then, w: &mut Window, cx: &mut Cx) {
        let (me, name) = (cx.entity().downgrade(), self.name());
        w.open_dialog(cx, move |d, _, _| { let (a, b) = (then.clone(), then.clone()); d.title("Save changes?").child(format!("{name} has changes that are not saved.")).footer(h_flex().gap_2()
            .child(Button::new("save-yes").primary().label("Save").on_click(Self::after(&me, move |t, w, cx| if t.save(false, false, w, cx) { t.go(a.clone(), w, cx) })))
            .child(Button::new("save-no").label("Don’t save").on_click(Self::after(&me, move |t, w, cx| { t.saved = t.src.clone(); t.go(b.clone(), w, cx) }))).child(Button::new("save-back").label("Cancel").on_click(|_, w, cx| w.close_dialog(cx)))) });
    }
    pub fn conflict_dialog(&mut self, w: &mut Window, cx: &mut Cx) {
        let (me, name) = (cx.entity().downgrade(), self.name());
        w.open_dialog(cx, move |d, _, _| d.title("This file changed on disk").child(format!("{name} was changed by another program since you opened it.")).footer(h_flex().gap_2()
            .child(Button::new("mine").label("Keep my version").on_click(Self::after(&me, |t, w, cx| { t.save(true, false, w, cx); }))).child(Button::new("disk").label("Load the disk version").on_click(Self::after(&me, |t, w, cx| { let p = t.path.clone(); t.open_file(&p, w, cx) }))).child(Button::new("conf-back").label("Cancel").on_click(|_, w, cx| w.close_dialog(cx)))));
    }
    pub fn files_dialog(&mut self, w: &mut Window, cx: &mut Cx) {
        self.files = files::list(&self.root);
        let (me, root, cur) = (cx.entity().downgrade(), self.root.display().to_string(), self.path.clone());
        let mut list: Vec<String> = self.files.iter().filter(|f| f["ext"] == "typ").filter_map(|f| f["path"].as_str().map(String::from)).collect();
        list.sort_by_key(|p| (!MAIN.contains(&&p[..]), p.contains('/'), p.clone()));
        if list.is_empty() {
            let new = |style| Self::after(&me, move |t: &mut Studio, w: &mut Window, cx: &mut Cx| {
                let made = std::fs::create_dir_all(&t.root).map_err(|e| e.to_string()).and_then(|_| files::new_file(&t.root, "", "My_Resume", pepe_resume::import::template(style)));
                match made { Ok(p) => t.open_file(&p, w, cx), Err(e) => t.fail(e, w, cx) }
            });
            let (sde, cv, folder) = (Rc::new(new(pepe_resume::import::Style::Sde)), Rc::new(new(pepe_resume::import::Style::Cv)), Rc::new(Self::after(&me, |t, w, cx| t.leave(Then::Folder, w, cx))));
            w.open_dialog(cx, move |d, _, cx| { let (sde, cv, folder) = (sde.clone(), cv.clone(), folder.clone()); d.title("Welcome to PepeResume").w(px(560.)).child(v_flex().gap_3()
                .child("Open the folder that holds your .typ resumes.")
                .child(h_flex().child(Button::new("folder").primary().label("Choose folder…").on_click(move |e, w, cx| folder(e, w, cx))))
                .child("Or start a new resume from a template.")
                .child(h_flex().gap_2().child(Button::new("sde").label("One page (SDE)").on_click(move |e, w, cx| sde(e, w, cx))).child(Button::new("cv").label("Full CV").on_click(move |e, w, cx| cv(e, w, cx))))
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(format!("New resumes are saved in {root}")))) });
            return;
        }
        let name = cx.new(|cx| InputState::new(w, cx).default_value(format!("{}_copy", self.stem())));
        w.open_dialog(cx, move |d, _, cx| d.title("Open a resume").w(px(560.)).child(v_flex().gap_1().child(div().text_sm().text_color(cx.theme().muted_foreground).child(root.clone()))
            .child(div().h(px(320.)).child(v_flex().gap_1().children(list.iter().enumerate().map(|(i, p)| { let q = p.clone(); Button::new(("file", i)).ghost().w_full().selected(*p == cur).child(crate::left(p.clone())).on_click(Self::after(&me, move |t, w, cx| t.leave(Then::Open(q.clone()), w, cx))) })).overflow_y_scrollbar()))
            .child(h_flex().gap_2().child(div().flex_1().child(Input::new(&name))).child(Button::new("mkcopy").label("Copy this resume").on_click({ let name = name.clone(); Self::after(&me, move |t, w, cx| t.copy_file(name.read(cx).value().to_string(), w, cx)) })))
            .child(h_flex().child(Button::new("folder").label("Other folder…").on_click(Self::after(&me, |t, w, cx| t.leave(Then::Folder, w, cx))))))) ;
    }
    fn copy_file(&mut self, n: String, w: &mut Window, cx: &mut Cx) {
        let n = n.trim().trim_end_matches(".typ");
        if n.is_empty() || n.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) { return self.fail("Type a name without \\ / : * ? \" < > |", w, cx); }
        let p = format!("{}{n}.typ", self.path.rsplit_once('/').map_or(String::new(), |x| format!("{}/", x.0)));
        match files::create(&self.root, &p, &if self.crlf { self.src.replace('\n', "\r\n") } else { self.src.clone() }) { Ok(_) => self.open_file(&p, w, cx), Err(e) => self.fail(e, w, cx) }
    }
    pub fn link_dialog(&mut self, w: &mut Window, cx: &mut Cx) {
        let Some((path, text, r)) = self.selection(cx) else { return self.fail("Click into a bullet and select the words to link", w, cx) };
        let old = doc::link_at(&text, r.start);
        let (r, label, url, old) = match old { Some(l) => (l.range, l.label, l.url, true), None => (r.clone(), text[r].to_string(), String::new(), false) };
        let (a, b) = (cx.new(|cx| InputState::new(w, cx).default_value(label).placeholder("Words to show")), cx.new(|cx| InputState::new(w, cx).default_value(url).placeholder("https://github.com/…/issues/…")));
        b.update(cx, |b, cx| b.focus(w, cx));
        let me = cx.entity().downgrade();
        w.open_dialog(cx, move |d, _, _| {
            let put = |link: bool| { let (path, text, r, a, b) = (path.clone(), text.clone(), r.clone(), a.clone(), b.clone()); Self::after(&me, move |t, w, cx| {
                let (l, u) = (a.read(cx).value().to_string(), b.read(cx).value().to_string());
                if l.trim().is_empty() || link && u.trim().is_empty() || l.contains(['[', ']']) { return t.fail("A link needs words to show and an address", w, cx); }
                let new = if link { doc::text_link(&u, &l) } else { l };
                let next = doc::apply(&t.src, t.sel, &Op::Set(path.clone(), Some(Val::Str(format!("{}{new}{}", &text[..r.start], &text[r.end..]))))).and_then(|s| doc::open(&s).map(|_| s));
                match next { Ok(s) => { t.fields.clear(); t.commit(doc::with_blue_links(&s), None, None, cx) } Err(e) => t.fail(e, w, cx) }
            }) };
            let mut buttons = h_flex().gap_2().child(Button::new("link-ok").primary().label(if old { "Update" } else { "Add link" }).on_click(put(true)));
            if old { buttons = buttons.child(Button::new("link-rm").label("Remove link").on_click(put(false))); }
            d.title(if old { "Edit link" } else { "Add a link" }).child(v_flex().gap_2().child("Text").child(Input::new(&a)).child("Address").child(Input::new(&b))).footer(buttons.child(Button::new("link-back").label("Cancel").on_click(|_, w, cx| w.close_dialog(cx))))
        });
    }
    pub fn settings_dialog(&mut self, w: &mut Window, cx: &mut Cx) {
        let me = cx.entity().downgrade();
        w.open_dialog(cx, move |d, _, cx| {
            let Some(t) = me.upgrade() else { return d };
            let set = t.read(cx).set.clone();
            let put = |k: &'static str, v: Value| { let me = me.clone(); move |_: &ClickEvent, w: &mut Window, cx: &mut App| { let v = v.clone(); let _ = me.update(cx, |t, cx| { t.set[k] = v; t.remember(); t.apply_theme(w, cx); files::BACKUPS.store(t.set["backups"].as_u64().unwrap_or(30) as usize, std::sync::atomic::Ordering::Relaxed); t.draw(cx); cx.notify(); }); w.refresh(); } };
            let pick = |name: &'static str, k: &'static str, now: Value, all: Vec<(&'static str, Value)>| h_flex().gap_2().child(div().w(px(170.)).child(name)).children(all.into_iter().enumerate().map(|(i, (l, v))| Button::new((k, i)).label(l).selected(now == v).on_click(put(k, v))));
            let or = |k: &str, d: Value| if set[k].is_null() { d } else { set[k].clone() };
            let tick = |k: &'static str, l: &'static str| { let me = me.clone(); Checkbox::new(k).label(l).checked(set[k].as_bool().unwrap_or(k != "code")).on_click(move |on: &bool, w, cx| { let on = *on; let _ = me.update(cx, |t, cx| { t.set[k] = json!(on); t.remember(); cx.notify(); }); w.refresh(); }) };
            d.title("Settings").w(px(600.)).child(v_flex().gap_3()
                .child(pick("Theme", "theme", or("theme", json!("System")), vec![("System", json!("System")), ("Light", json!("Light")), ("Dark", json!("Dark")), ("Pepe", json!("Pepe"))]))
                .when(set["theme"] != "Pepe", |d| d.child(pick("Accent colour", "accent", or("accent", json!([47, 125, 79])), vec![("Green", json!([47, 125, 79])), ("Blue", json!([44, 58, 168])), ("Teal", json!([15, 110, 110])), ("Plum", json!([138, 47, 107])), ("Rust", json!([168, 74, 18])), ("Slate", json!([61, 74, 92]))])))
                .child(pick("Text size", "size", json!(or("size", json!(14.0)).as_f64()), vec![("Small", json!(12.5)), ("Normal", json!(14.0)), ("Large", json!(16.0)), ("Larger", json!(18.0))]))
                .child(tick("count", "Show the length of each bullet")).child(tick("outline", "Outline the selected section on the page")).child(tick("reopen", "Open the last file when the program starts")).child(tick("pdf", "Update the PDF each time I save")).child(tick("tex", "Update the LaTeX file each time I save"))
                .child(pick("Backups kept per file", "backups", or("backups", json!(30)), vec![("10", json!(10)), ("30", json!(30)), ("100", json!(100))]))
                .child(pick("LaTeX compiler", "engine", or("engine", json!("pdflatex")), vec![("pdfLaTeX", json!("pdflatex")), ("XeLaTeX", json!("xelatex")), ("LuaLaTeX", json!("lualatex"))]))
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child("Pepe the Frog was created by Matt Furie and is © Matt Furie. PepeResume is a fan project and is not affiliated with him. Icons by Font Awesome.")))
        });
    }
    pub fn packages_dialog(&mut self, w: &mut Window, cx: &mut Cx) {
        let (engine, root) = (self.engine.clone(), self.root.clone());
        self.say("Checking what is installed…", w, cx);
        cx.spawn_in(w, async move |_, cx| {
            let v = cx.background_executor().spawn(async move { files::packages(&root, engine.families()) }).await;
            let mut rows: Vec<(String, String)> = vec![("Typst".into(), v["engine"].as_str().unwrap_or("").into())];
            for (k, n) in [("pdflatex", "pdfLaTeX"), ("xelatex", "XeLaTeX"), ("lualatex", "LuaLaTeX")] { rows.push((n.into(), v[k].as_str().unwrap_or("Not installed").into())); }
            for k in ["fonts", "latexFiles"] { for f in v[k].as_array().into_iter().flatten() { rows.push((f["name"].as_str().unwrap_or("").into(), if f["ok"] == true { "Installed" } else { "Missing" }.into())); } }
            for f in v["imports"].as_array().into_iter().flatten() { rows.push((f["path"].as_str().unwrap_or("").into(), f["uses"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", "))); }
            let _ = cx.update(|w, cx| w.open_dialog(cx, move |d, _, cx| d.title("Packages").w(px(680.)).child(div().h(px(440.)).child(v_flex().gap_1().children(rows.iter().map(|(a, b)| h_flex().gap_2().child(div().w(px(250.)).child(a.clone())).child(div().flex_1().text_color(cx.theme().muted_foreground).child(b.clone())))).overflow_y_scrollbar()))));
        }).detach();
    }
    pub fn prompts_dialog(&mut self, w: &mut Window, cx: &mut Cx) {
        let paste = cx.new(|cx| TextareaState::new(w, cx).placeholder("Paste the answer here"));
        let name = cx.new(|cx| InputState::new(w, cx).default_value("Imported"));
        let (me, group) = (cx.entity().downgrade(), Rc::new(std::cell::Cell::new(0usize)));
        w.open_dialog(cx, move |d, _, cx| {
            let now = group.get();
            let tabs = GROUPS.iter().enumerate().map(|(i, g)| { let group = group.clone(); Button::new(("group", i)).label(*g).selected(i == now).on_click(move |_, w, _| { group.set(i); w.refresh(); }) }).collect::<Vec<_>>();
            let rows = PROMPTS.iter().enumerate().filter(|(_, p)| p.group == GROUPS[now]).map(|(i, p)| { let me = me.clone(); h_flex().gap_3()
                .child(Button::new(("prompt", i)).primary().label("Copy prompt").on_click(move |_, w, cx| { let Some(t) = me.upgrade() else { return }; let text = pepe_resume::import::fill(p.text, &t.read(cx).doc); cx.write_to_clipboard(ClipboardItem::new_string(text)); w.push_notification(Notification::success("Prompt copied"), cx); }))
                .child(v_flex().flex_1().min_w_0().child(div().font_semibold().child(p.name)).child(div().text_sm().text_color(cx.theme().muted_foreground).child(p.at))) }).collect::<Vec<_>>();
            // Runs on the pasted text and closes the dialog when it worked.
            let done = |f: fn(&mut Studio, &str, &str, &mut Window, &mut Cx) -> bool| { let (me, p, n) = (me.clone(), paste.clone(), name.clone()); move |_: &ClickEvent, w: &mut Window, cx: &mut App| { let (text, name) = (p.read(cx).value().to_string(), n.read(cx).value().to_string()); if me.update(cx, |t, cx| f(t, &text, &name, w, cx)).unwrap_or(false) { w.close_dialog(cx); } } };
            let buttons = if now == 1 { h_flex().child(Button::new("paste").primary().label("Add to this resume").on_click(done(|t, s, _, w, cx| t.paste_project(s, w, cx)))) } else {
                h_flex().gap_2().child("Save as").child(div().w(px(170.)).child(Input::new(&name)))
                    .child(Button::new("sde").primary().label("Create in SDE format").on_click(done(|t, s, n, w, cx| t.import_resume(s, n, pepe_resume::import::Style::Sde, w, cx)))).child(Button::new("cv").primary().label("Create in CV format").on_click(done(|t, s, n, w, cx| t.import_resume(s, n, pepe_resume::import::Style::Cv, w, cx))))
            };
            d.title("AI prompts").w(px(680.)).child(v_flex().gap_3().child(h_flex().gap_2().children(tabs)).children(rows).child(div().h(px(150.)).child(Textarea::new(&paste).h_full())).child(buttons))
        });
    }
    fn import_resume(&mut self, text: &str, name: &str, style: pepe_resume::import::Style, w: &mut Window, cx: &mut Cx) -> bool {
        let made = pepe_resume::import::find_json(text).and_then(|j| pepe_resume::import::from_json(&j, style)).and_then(|(src, notes)| files::new_file(&self.root, "", name, &src).map(|p| (p, notes)));
        match made { Ok((p, notes)) => { self.say(format!("Created {p}"), w, cx); for n in notes { self.fail(n, w, cx); } self.leave(Then::Open(p), w, cx); true } Err(e) => { self.fail(e, w, cx); false } }
    }
    fn paste_project(&mut self, s: &str, w: &mut Window, cx: &mut Cx) -> bool {
        let e = match prompts::read_project(s) { Ok(e) => e, Err(e) => { self.fail(e, w, cx); return false; } };
        let is = |s: &doc::Section| s.kind == Type::Entries && format!("{} {} {}", s.key(), s.name(), s.label).to_lowercase().contains("project");
        let kind = e.get("type").and_then(Val::as_str);
        let Some(i) = self.section().filter(|s| is(s)).and(if let Target::Sec(i) = self.sel { Some(i) } else { None }).or_else(|| self.doc.sections.iter().position(|s| is(s) && s.group.as_deref().is_none_or(|g| Some(g) == kind))).or_else(|| self.doc.sections.iter().position(is)) else { self.fail("This resume has no projects section. Add an entries section called Projects first.", w, cx); return false };
        let off = prompts::bullets_outside_range(&e);
        let ok = self.add_entry(e, i, w, cx);
        if ok && off > 0 { self.fail(format!("{off} of its bullets are outside {}–{} characters", prompts::BULLET_MIN, prompts::BULLET_MAX), w, cx); }
        ok
    }
    fn add_entry(&mut self, e: Val, i: usize, w: &mut Window, cx: &mut Cx) -> bool {
        let d = self.doc.clone();
        let mut v = doc::fit(prompts::adapt(&self.src, &d, e), &d.sections[i], &d.sigs);
        if d.sections[i].grouped && !v.has("type") { v.set("type", Val::str(d.sections[i].order.first().map_or("Other", |x| x))); }
        let ok = self.edit(Target::Sec(i), Op::Insert(vec![], 0, v), Some(Target::Sec(i)), w, cx);
        if ok { self.fields.clear(); self.open = HashSet::from([0]); }
        ok
    }
    pub fn library_dialog(&mut self, w: &mut Window, cx: &mut Cx) {
        let mut rows: Vec<(String, String, Result<Val, doc::Section>)> = vec![];
        let mut seen = HashSet::new();
        for f in files::list(&self.root) {
            let p = f["path"].as_str().unwrap_or("").to_string();
            if f["ext"] != "typ" || p == self.path { continue; }
            let Some(d) = files::read(&self.root, &p).ok().and_then(|r| doc::open(r["text"].as_str()?).ok()) else { continue };
            for s in d.sections.iter().filter(|s| s.kind != Type::Other && !s.loose) {
                if s.kind == Type::Entries { for e in s.data.arr() { if seen.insert(pepe_resume::typ::ser(e, "", "")) { rows.push((e.get("title").map_or("", Val::text).into(), format!("Entry from {}, {p}", s.name()), Ok(e.clone()))); } } }
                if seen.insert(s.name().to_string() + &pepe_resume::typ::ser(&s.data, "", "")) { rows.push((s.name().into(), format!("Section from {p}"), Err(s.clone()))); }
            }
        }
        let (rows, me, q) = (Rc::new(rows), cx.entity().downgrade(), cx.new(|cx| InputState::new(w, cx).placeholder("Search titles and files")));
        w.open_dialog(cx, move |d, _, cx| { let find = q.read(cx).value().to_lowercase(); d.title("Add from another resume").w(px(640.)).child(v_flex().gap_2().child(Input::new(&q)).child(div().h(px(400.)).child(v_flex().gap_1().children(rows.iter().enumerate().filter(|(_, r)| find.split_whitespace().all(|x| format!("{} {}", r.0, r.1).to_lowercase().contains(x))).take(150).map(|(i, r)| { let rows = rows.clone();
            h_flex().gap_2().child(Button::new(("lib", i)).small().label("Add").on_click(Self::after(&me, move |t, w, cx| t.reuse(rows[i].2.clone(), w, cx)))).child(v_flex().flex_1().min_w_0().child(div().font_semibold().child(r.0.clone())).child(div().text_sm().text_color(cx.theme().muted_foreground).child(r.1.clone()))) })).overflow_y_scrollbar()))) });
    }
    fn reuse(&mut self, item: Result<Val, doc::Section>, w: &mut Window, cx: &mut Cx) {
        match item {
            Ok(e) => { let is = |s: &doc::Section| s.kind == Type::Entries; let i = self.section().filter(|s| is(s)).and(if let Target::Sec(i) = self.sel { Some(i) } else { None }).or_else(|| self.doc.sections.iter().position(is)); match i { Some(i) => { self.add_entry(e, i, w, cx); } None => self.fail("Add an entries section first, then add this entry to it", w, cx) } }
            Err(s) => {
                let (mut kind, mut data, sigs) = (s.kind, s.data.clone(), self.doc.sigs.clone());
                if kind == Type::Positions && sigs.get("pos_item").is_none() { kind = Type::Bullets; data = Val::Arr(data.arr().iter().map(|p| p.get("text").cloned().unwrap_or(p.clone())).collect()); }
                if kind == Type::Skills && sigs.get("skillsection").is_none() { return self.fail("This resume has no skills table style to add that to", w, cx); }
                if kind == Type::Education && data.is_obj() { data = Val::Arr(vec![data]); }
                if kind == Type::Entries { data = Val::Arr(data.arr().iter().map(|e| prompts::adapt(&self.src, &self.doc, e.clone())).collect()); }
                self.add_section(kind, None, Some(s.name().into()), Some(data), w, cx)
            }
        }
    }
}
