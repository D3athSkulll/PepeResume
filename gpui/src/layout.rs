// The Layout pane, the central file, and the buttons for highlights or a summary under the name.
use super::form::Kind;
use super::*;
use pepe_resume::hub::{self, Hub};
use pepe_resume::layout::{self as lay, Knob, Set, Unit};

const SWATCHES: [&str; 8] = ["#000080", "#000000", "#444444", "#1f4e79", "#0f6e6e", "#2f7d4f", "#8a2f2f", "#6b2f8a"];

impl Studio {
    pub fn is_details(&self) -> bool { hub::is_hub(&self.path) }
    /// Reads the central file again. A file with a mistake in it is reported once and left alone.
    pub fn load_hub(&mut self) {
        self.hub = Hub::near(&self.root, &self.path).ok();
        self.peers = self.hub.as_ref().map_or(vec![], |h| h.followers(&self.path)).iter().map(|p| p.rsplit('/').next().unwrap_or(p).trim_end_matches(".typ").to_string()).collect();
    }
    /// The central file, filled from the resumes beside it the first time.
    fn hub_ready(&self) -> Result<Hub, String> { let mut h = Hub::near(&self.root, &self.path)?; if !h.exists() { h.gather(&MAIN); } Ok(h) }
    pub fn open_layout(&mut self, cx: &mut Cx) {
        let on = !self.layout_open;
        if on && self.full_code() { self.code_mode(false, false, cx); }
        self.layout_open = on;
        if on { self.load_hub(); self.form_scroll.set_offset(point(px(0.), px(0.))); }
        cx.notify();
    }
    /// Selects a section and leaves the Layout pane.
    pub fn pick(&mut self, t: Target) { self.layout_open = false; self.select(t); }

    // ───────── after a save ─────────
    pub fn after_save(&mut self, before: String, w: &mut Window, cx: &mut Cx) {
        if self.broken.is_some() || self.doc.format == doc::Format::Plain { return; }
        let mut h = match self.hub_ready() { Ok(h) => h, Err(e) => return self.fail(e, w, cx) };
        h.add_from(&self.doc);
        let changed = if h.follows(&self.path) { h.learn(&before, &self.src) } else { Default::default() };
        if let Err(e) = h.write() { return self.fail(format!("The central file was not updated: {e}"), w, cx); }
        let to = if changed.is_empty() { vec![] } else { h.followers(&self.path) };
        self.load_hub();
        self.rewrite(h, to, move |s| lay::set_all(s, &changed), "Shared layout also saved in", w, cx);
    }
    fn rewrite(&self, h: Hub, to: Vec<String>, f: impl Fn(&str) -> Result<String, String> + Send + 'static, what: &'static str, w: &mut Window, cx: &mut Cx) {
        if to.is_empty() { return; }
        let (engine, pdf, tex) = (self.engine.clone(), self.on("pdf", true), self.on("tex", true));
        cx.spawn_in(w, async move |me, cx| {
            let (done, bad) = cx.background_spawn(async move { h.rewrite(&engine, &to, pdf, tex, f) }).await;
            let _ = me.update_in(cx, |t, w, cx| { if !done.is_empty() { t.say(format!("{what} {}", done.join(", ")), w, cx); } for b in bad { t.fail(b, w, cx); } t.files = files::list(&t.root); t.refresh_tree(); cx.notify(); });
        }).detach();
    }

    // ───────── my details ─────────
    pub fn details_path(&self) -> String { self.hub.as_ref().map_or(hub::FILE.to_string(), Hub::path) }
    /// Opens the central file with the usual forms.
    pub fn open_details(&mut self, p: &str) -> Result<(), String> {
        let mut h = Hub::near(&self.root, p)?;
        h.gather(&MAIN);
        h.write()?;
        let src = h.as_resume()?;
        (self.path, self.src, self.saved, self.stamp, self.crlf) = (h.path(), src.clone(), src, String::new(), false);
        Ok(())
    }
    pub fn save_details(&mut self, w: &mut Window, cx: &mut Cx) -> bool {
        if let Some(b) = &self.broken { let b = b.clone(); self.fail(format!("The details can’t be read right now: {b}"), w, cx); return false; }
        let r = (|| { let mut h = Hub::near(&self.root, &self.path)?; let old = hub::collect(&doc::open(&self.saved)?); let new = hub::collect(&self.doc); let c = hub::changes(&old, &new); h.set_details(hub::own(&self.doc)); h.write()?; Ok::<_, String>((h, c)) })();
        let (h, c) = match r { Ok(r) => r, Err(e) => { self.fail(e, w, cx); return false; } };
        self.saved = self.src.clone();
        self.say("Saved your details", w, cx);
        let reach = h.reach(&c);
        self.hub = Some(h);
        if !reach.is_empty() { self.reach_dialog(reach, c, w, cx); }
        cx.notify();
        true
    }
    /// Asks which resumes should get the changed details.
    fn reach_dialog(&mut self, reach: Vec<(String, Vec<String>)>, c: Vec<hub::Change>, w: &mut Window, cx: &mut Cx) {
        let me = cx.entity().downgrade();
        let on: Rc<RefCell<HashSet<usize>>> = Rc::new(RefCell::new((0..reach.len()).collect()));
        let (reach, c) = (Rc::new(reach), Rc::new(c));
        w.open_dialog(cx, move |d, _, cx| {
            let rows: Vec<_> = reach.iter().enumerate().map(|(i, (p, what))| { let set = on.clone(); let more = what.len().saturating_sub(4); let list = what.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
                v_flex().child(Checkbox::new(("reach", i)).label(p.trim_end_matches(".typ").to_string()).checked(on.borrow().contains(&i)).on_click(move |v: &bool, w, _| { if *v { set.borrow_mut().insert(i); } else { set.borrow_mut().remove(&i); } w.refresh(); }))
                    .child(div().pl_6().text_sm().text_color(cx.theme().muted_foreground).child(if more > 0 { format!("{list} and {more} more") } else { list })) }).collect();
            let (r, c, set) = (reach.clone(), c.clone(), on.clone());
            d.title("Update your resumes too?").w(px(560.)).child(v_flex().gap_3().child("These resumes still have the old text. Anything you wrote differently in a resume stays as it is.").child(div().max_h(px(340.)).child(v_flex().gap_2().children(rows).overflow_y_scrollbar())))
                .footer(h_flex().gap_2().child(Button::new("reach-go").primary().label("Update ticked").on_click(Self::after(&me, move |t, w, cx| {
                    let to: Vec<String> = r.iter().enumerate().filter(|(i, _)| set.borrow().contains(i)).map(|(_, x)| x.0.clone()).collect();
                    let c = (*c).clone();
                    if let Some(h) = t.hub.clone() { t.rewrite(h, to, move |s| Ok(hub::apply(s, &c).0), "Updated", w, cx); }
                }))).child(Button::new("reach-no").label("Not now").on_click(|_, w, cx| w.close_dialog(cx))))
        });
    }

    // ───────── highlights or summary ─────────
    pub fn intro_row(&self, cx: &mut Cx) -> AnyElement {
        if self.doc.header.is_none() || self.broken.is_some() { return div().into_any_element(); }
        let now = doc::intro(&self.doc);
        h_flex().w_full().pl_5().gap_1().children([("Highlights", (true, false)), ("Summary", (false, true)), ("Both", (true, true))].into_iter().enumerate().map(|(i, (l, to))| Button::new(("intro", i)).small().label(l).selected(now == to)
            .tooltip(if now == to { "Click again to print neither" } else { "Print this under the name. The other stays in the file, hidden" })
            .on_click(cx.listener(move |t, _, w, cx| {
                let to = if doc::intro(&t.doc) == to { (false, false) } else { to };
                let d = t.hub.as_ref().map(Hub::details).unwrap_or_default();
                let words = d.get("highlights").and_then(Value::as_array).filter(|a| !a.is_empty()).map(|a| Val::Arr(a.iter().filter_map(Value::as_str).map(Val::str).collect()));
                let text = d.get("summary").and_then(Value::as_str).filter(|s| !s.is_empty()).map(Val::str);
                match doc::set_intro(&t.src, to.0, to.1, (words, text)) { Ok(s) => { t.fields.clear(); t.commit(s, None, None, cx) } Err(e) => t.fail(e, w, cx) }
            }))).collect::<Vec<_>>()).into_any_element()
    }

    // ───────── the pane ─────────
    fn put_layout(&mut self, key: &'static str, v: Set, w: &mut Window, cx: &mut Cx) { match lay::set(&self.src, key, &v) { Ok(s) => self.commit(s, Some(format!("layout {key}")), None, cx), Err(e) => self.fail(e, w, cx) } }
    fn nudge(&mut self, k: &'static Knob, by: f64, w: &mut Window, cx: &mut Cx) {
        let Some(Set::Num(n)) = lay::get(&self.src, k.key) else { return };
        let v = ((n + by * k.step) * 1000.).round() / 1000.;
        self.put_layout(k.key, Set::Num(v.clamp(k.min, k.max)), w, cx);
    }
    fn replace_layout(&mut self, m: &serde_json::Map<String, Value>, w: &mut Window, cx: &mut Cx) { match lay::set_all(&self.src, m) { Ok(s) => self.commit(s, None, None, cx), Err(e) => self.fail(e, w, cx) } }
    fn follow(&mut self, shared: bool, w: &mut Window, cx: &mut Cx) {
        let mut h = match self.hub_ready() { Ok(h) => h, Err(e) => return self.fail(e, w, cx) };
        h.set_own(&self.path, !shared);
        if let Err(e) = h.write() { return self.fail(e, w, cx); }
        if shared { self.replace_layout(&h.shared(), w, cx); }
        self.load_hub();
        cx.notify();
    }
    fn fit(&mut self, w: &mut Window, cx: &mut Cx) {
        let (engine, root, rel, src) = (self.engine.clone(), self.root.clone(), self.path.clone(), self.src.clone());
        self.say("Trying to fit it on one page…", w, cx);
        cx.spawn_in(w, async move |me, cx| {
            let was = src.clone();
            let r = cx.background_spawn(async move { lay::fit_one_page(&src, |s| engine.preview(&root, &rel, s, 0.05).ok().map(|p| p.pages.len())) }).await;
            let _ = me.update_in(cx, |t, w, cx| { if t.src != was { return; } match r { Ok(s) if s == was => t.say("It already fits on one page", w, cx), Ok(s) => { t.commit(s, None, None, cx); t.say("It fits on one page now. Ctrl+Z goes back", w, cx) } Err(e) => t.fail(e, w, cx) } });
        }).detach();
    }
    pub fn layout_form(&mut self, w: &mut Window, cx: &mut Cx) -> AnyElement {
        let quiet = cx.theme().muted_foreground;
        let all = lay::all(&self.src);
        let own_folder = self.hub.as_ref().is_some_and(|h| h.path().rsplit_once('/').map_or("", |x| x.0) == self.path.rsplit_once('/').map_or("", |x| x.0));
        let shared = own_folder && self.hub.as_ref().is_some_and(|h| h.follows(&self.path));
        let mut out = v_flex().w_full().gap_3().child(h_flex().w_full().gap_2().child(div().flex_1().text_xl().font_semibold().child("Layout"))
            .child(Button::new("fit1").label("Fit on one page").tooltip("Tightens spacing, margins and text a little, as far as it stays readable").on_click(cx.listener(|t, _, w, cx| t.fit(w, cx))))
            .child(Button::new("lay-back").label("Undo changes").tooltip("Back to the layout this file had when it was last saved").disabled(lay::all(&self.saved) == all).on_click(cx.listener(|t, _, w, cx| { let m = lay::all(&t.saved).iter().map(|(k, v)| (k.key.to_string(), v.json())).collect(); t.replace_layout(&m, w, cx); })))
            .child(Button::new("lay-x").ghost().icon(IconName::Close).tooltip("Close").on_click(cx.listener(|t, _, _, cx| { t.layout_open = false; cx.notify(); }))));
        if own_folder {
            out = out.child(h_flex().gap_2().child(Button::new("lay-shared").label("Shared layout").selected(shared).on_click(cx.listener(move |t, _, w, cx| if !shared { t.follow(true, w, cx) }))).child(Button::new("lay-own").label("Only this resume").selected(!shared).on_click(cx.listener(move |t, _, w, cx| if shared { t.follow(false, w, cx) }))))
                .child(div().text_sm().text_color(quiet).child(if !shared { "Changes stay in this resume.".to_string() } else if self.peers.is_empty() { "No other resume in this folder shares the layout yet.".into() } else { format!("When you save, what you change here also changes: {}. Each file is backed up first.", self.peers.join(", ")) }));
        } else { out = out.child(div().text_sm().text_color(quiet).child("This resume is in its own folder, so its layout is its own.")); }
        for g in lay::GROUPS {
            let list: Vec<_> = all.iter().filter(|(k, _)| k.group == g).cloned().collect();
            if list.is_empty() { continue; }
            out = out.child(div().pt_2().font_semibold().child(g));
            for (k, v) in list { out = out.child(self.layout_row(k, v, w, cx)); }
        }
        out.child(div().pt_2().text_sm().text_color(quiet).child("Every value is stored in the resume itself, so the PDF and the LaTeX version use it too.")).into_any_element()
    }
    fn layout_row(&mut self, k: &'static Knob, v: Set, w: &mut Window, cx: &mut Cx) -> AnyElement {
        let (quiet, line) = (cx.theme().muted_foreground, cx.theme().border);
        let path: doc::Path = vec!["#layout".into(), k.key.into()];
        let name = v_flex().flex_1().min_w_0().child(k.name).when(!k.note.is_empty(), |d| d.child(div().text_xs().text_color(quiet).child(k.note)));
        let row = h_flex().w_full().gap_2().child(name);
        match k.unit {
            Unit::Paper => row.children(lay::PAPERS.iter().enumerate().map(|(i, (p, l))| Button::new(("paper", i)).small().label(*l).selected(v.text() == *p).on_click(cx.listener(move |t, _, w, cx| t.put_layout("paper", Set::Text(p.to_string()), w, cx)))).collect::<Vec<_>>()).into_any_element(),
            Unit::Font => { let f = self.field(&path, v.text(), Kind::Layout, false, w, cx); v_flex().w_full().gap_1().child(row.child(div().w(px(210.)).child(f)))
                .child(h_flex().w_full().gap_1().justify_end().children(lay::FONTS.iter().enumerate().map(|(i, f)| Button::new(("font", i)).small().label(*f).selected(v.text() == *f).on_click(cx.listener(move |t, _, w, cx| t.put_layout("font", Set::Text(f.to_string()), w, cx)))).collect::<Vec<_>>()))
                .when(v.text() != lay::FONTS[0], |d| d.child(div().text_xs().text_color(quiet).child("The LaTeX version keeps Libertinus Serif. A font that is not installed is replaced on the page."))).into_any_element() }
            Unit::Colour => {
                let dot = |id: (&'static str, usize), c: &str, on: bool| div().id(id).size(px(20.)).rounded_full().border_2().border_color(if on { cx.theme().primary } else { line }).bg(hex(c)).cursor_pointer();
                let dots: Vec<_> = SWATCHES.iter().enumerate().map(|(i, c)| dot((k.key, i), c, v.text() == *c)).collect();
                let dots: Vec<_> = dots.into_iter().zip(SWATCHES).map(|(d, c)| d.on_click(cx.listener(move |t, _, w, cx| t.put_layout(k.key, Set::Text(c.into()), w, cx)))).collect();
                let big = div().size(px(28.)).rounded_md().border_1().border_color(line).bg(hex(v.text()));
                let f = self.field(&path, v.text(), Kind::Layout, false, w, cx);
                v_flex().w_full().gap_1().child(row.child(big).child(div().w(px(110.)).child(f))).child(h_flex().w_full().gap_1().justify_end().children(dots)).into_any_element()
            }
            _ => {
                let unit = match k.unit { Unit::Cm => "cm", Unit::Em => "×", _ => "pt" };
                let f = self.field(&path, &lay::show(v.num()), Kind::Layout, false, w, cx);
                let by = |id: &'static str, l: &'static str, n: f64, cx: &mut Cx| Button::new((id, lay::KNOBS.iter().position(|x| x.key == k.key).unwrap_or(0))).small().label(l).on_click(cx.listener(move |t, e: &ClickEvent, w, cx| t.nudge(k, if e.modifiers().shift { n * 10. } else { n }, w, cx)));
                row.child(by("less", "−", -1., cx)).child(div().w(px(76.)).child(f)).child(by("more", "+", 1., cx)).child(div().w(px(20.)).text_sm().text_color(quiet).child(unit)).into_any_element()
            }
        }
    }
}
fn hex(c: &str) -> Hsla { rgb(u32::from_str_radix(c.trim_start_matches('#'), 16).unwrap_or(0)).into() }
