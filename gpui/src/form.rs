// The form for the selected section.
use super::*;
use pepe_resume::typ::split_list;

pub enum Box_ { Line(Entity<InputState>), Text(Entity<TextareaState>) }
/// How typed text becomes a value.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Text, Optional, List, Date, Title, Layout }
pub struct Field { boxed: Box_, path: doc::Path, kind: Kind, from_doc: String, pub held: Option<String>, _sub: Subscription }
impl Field {
    pub fn text(&self, cx: &App) -> String { match &self.boxed { Box_::Line(e) => e.read(cx).value().to_string(), Box_::Text(e) => e.read(cx).value().to_string() } }
    fn range(&self, cx: &App) -> std::ops::Range<usize> { match &self.boxed { Box_::Line(e) => e.read(cx).selected_range(), Box_::Text(e) => e.read(cx).selected_range() } }
    fn put(&self, t: &str, w: &mut Window, cx: &mut Cx) { let t = t.to_string(); match &self.boxed { Box_::Line(e) => e.update(cx, |e, cx| e.set_value(t, w, cx)), Box_::Text(e) => e.update(cx, |e, cx| e.set_value(t, w, cx)) } }
    fn focus(&self, r: std::ops::Range<usize>, w: &mut Window, cx: &mut Cx) { match &self.boxed { Box_::Line(e) => e.update(cx, |e, cx| { e.focus(w, cx); e.set_selected_range(r, cx) }), Box_::Text(e) => e.update(cx, |e, cx| { e.focus(w, cx); e.set_selected_range(r, cx) }) } }
}
fn key(p: &doc::Path) -> String { format!("{p:?}") }
fn join(p: &doc::Path, x: impl Into<P>) -> doc::Path { let mut p = p.clone(); p.push(x.into()); p }
fn bytes(t: &str, r: std::ops::Range<usize>) -> std::ops::Range<usize> { let b = |c| t.char_indices().nth(c).map_or(t.len(), |x| x.0); b(r.start)..b(r.end) }

impl Studio {
    /// The text box for one value, created on first use and refreshed when the document changes under it.
    pub fn field(&mut self, path: &doc::Path, value: &str, kind: Kind, multi: bool, w: &mut Window, cx: &mut Cx) -> AnyElement {
        let k = key(path);
        if !self.fields.contains_key(&k) {
            let (v, id) = (value.to_string(), k.clone());
            let on = move |t: &mut Studio, e: &InputEvent, w: &mut Window, cx: &mut Cx| match e {
                InputEvent::Change => t.typed(&id, cx),
                InputEvent::Focus => { t.active = Some(id.clone()); }
                InputEvent::Blur => if t.fields.get(&id).is_some_and(|f| f.held.is_some()) { t.fail(if kind == Kind::Layout { "That value can’t be used, so the previous one is back." } else { "That text would break the section, so the previous text is back." }, w, cx); t.fields.remove(&id); cx.notify(); },
                InputEvent::PressEnter { shift: false, .. } => t.enter(&id, w, cx),
                _ => {}
            };
            let (boxed, sub) = if multi {
                let e = cx.new(|cx| TextareaState::new(w, cx).auto_grow(1, 12).default_value(v).submit_on_enter(kind == Kind::Text && path.len() > 0));
                let s = cx.subscribe_in(&e, w, move |t: &mut Self, _, e: &InputEvent, w, cx| on(t, e, w, cx)); (Box_::Text(e), s)
            } else {
                let e = cx.new(|cx| InputState::new(w, cx).default_value(v));
                let s = cx.subscribe_in(&e, w, move |t: &mut Self, _, e: &InputEvent, w, cx| on(t, e, w, cx)); (Box_::Line(e), s)
            };
            self.fields.insert(k.clone(), Field { boxed, path: path.clone(), kind, from_doc: value.into(), held: None, _sub: sub });
        }
        let f = &self.fields[&k];
        if f.from_doc != value {
            let now = f.text(cx);
            let same = now.trim() == value.trim() || kind == Kind::Layout && (now.trim().parse::<f64>().is_ok_and(|n| value.parse() == Ok(n)) || pepe_resume::layout::read_hex(&now).is_some_and(|h| h == value));
            if !same { f.put(value, w, cx); }
            self.fields.get_mut(&k).unwrap().from_doc = value.into();
        }
        let wanted = self.focus.as_ref().is_some_and(|x| x.0 == *path);
        if wanted { let r = bytes(value, self.focus.take().unwrap().1); self.fields[&k].focus(r, w, cx); }
        let f = &self.fields[&k];
        let bad = f.held.is_some();
        let e = match &f.boxed { Box_::Line(e) => Input::new(e).into_any_element(), Box_::Text(e) => Textarea::new(e).into_any_element() };
        div().flex_1().min_w_0().rounded_md().when(bad, |d| d.border_1().border_color(cx.theme().danger)).child(e)
            .when(wanted, |d| { let s = self.form_scroll.clone(); d.relative().child(canvas(move |b, w, _| {
                // Bring the box into view, a little below the top of the pane.
                let v = s.bounds();
                if b.top() < v.top() || b.bottom() > v.bottom() { s.set_offset(point(s.offset().x, (s.offset().y - (b.top() - v.top() - px(120.))).min(px(0.)))); w.refresh(); }
            }, |_, _, _, _| {}).absolute().top_0().left_0().size_full()) }).into_any_element()
    }
    fn typed(&mut self, k: &str, cx: &mut Cx) {
        let Some(f) = self.fields.get(k) else { return };
        let (text, path, kind) = (f.text(cx), f.path.clone(), f.kind);
        if text == f.from_doc { return; }
        if kind == Kind::Layout {
            let Some(P::K(key)) = path.get(1) else { return };
            let v = if pepe_resume::layout::get(&self.src, key).is_some_and(|v| matches!(v, pepe_resume::layout::Set::Num(_))) { text.trim().replace(',', ".").parse().map(pepe_resume::layout::Set::Num).map_err(|_| "Type a number".to_string()) } else { Ok(pepe_resume::layout::Set::Text(text.trim().into())) };
            let next = v.and_then(|v| pepe_resume::layout::set(&self.src, key, &v));
            let f = self.fields.get_mut(k).unwrap();
            match next { Ok(n) => { f.held = None; let id = format!("layout {key}"); self.commit(n, Some(id), None, cx); } Err(e) => { f.held = Some(e); cx.notify(); } }
            return;
        }
        let squash = |v: Option<&Val>| v.map(|v| pepe_resume::typ::ser(v, "", "").replace("\\n", " ").split_whitespace().collect::<Vec<_>>().join(" ").replace(" \"", "\"")).unwrap_or_default();
        let val = match kind {
            Kind::Optional if text.is_empty() => Ok(None),
            Kind::List => { let l = split_list(&text); Ok(if l.is_empty() && path.last() == Some(&"tech".into()) { None } else { Some(Val::Arr(l.into_iter().map(Val::Str).collect())) }) }
            Kind::Date => { let n: Vec<i64> = text.split(['/', ' ']).filter_map(|x| x.parse().ok()).collect(); match n[..] { [m @ 1..=12, y @ 1950..=2100] => Ok(Some(Val::from_date(m, y))), _ => Err("Write a date as month/year, for example 5/2026".to_string()) } }
            _ => Ok(Some(Val::str(&text))),
        };
        let next = val.and_then(|val| {
            if kind == Kind::Title { return if text.trim().is_empty() { Err("A heading needs text. Untick “Show heading” to hide it".into()) } else { doc::apply(&self.src, self.sel, &Op::SecTitle(text.clone())) }; }
            let next = doc::apply(&self.src, self.sel, &Op::Set(path.clone(), val.clone()))?;
            if self.doc.format == doc::Format::Inline {
                let d = doc::open(&next)?;
                let same = d.sections.len() == self.doc.sections.len() && match self.sel { Target::Header => d.header.as_ref().map(|h| &h.data), Target::Sec(i) => (d.sections[i].kind == self.doc.sections[i].kind).then_some(&d.sections[i].data) }.is_some_and(|v| squash(doc::at_path(v, &path)) == squash(val.as_ref()));
                if !same { return Err("This text would break the section".into()); }
            }
            Ok(next)
        });
        let f = self.fields.get_mut(k).unwrap();
        match next { Ok(n) => { f.held = None; let id = format!("{:?}{k}", self.sel); self.commit(n, Some(id), None, cx); } Err(e) => { f.held = Some(e); cx.notify(); } }
    }
    /// Enter in a bullet starts the next one.
    fn enter(&mut self, k: &str, w: &mut Window, cx: &mut Cx) {
        let Some(mut p) = self.fields.get(k).map(|f| f.path.clone()) else { return };
        let obj = p.last() == Some(&"text".into());
        if obj { p.pop(); }
        if let Some(P::I(i)) = p.pop() { let data = self.section().and_then(|s| doc::at_path(&s.data, &p)); if data.is_some_and(Val::is_arr) { self.add_line(p, i + 1, obj, w, cx); } }
    }
    fn add_line(&mut self, list: doc::Path, i: usize, obj: bool, w: &mut Window, cx: &mut Cx) {
        let t = "New point";
        if self.edit(self.sel, Op::Insert(list.clone(), i, if obj { Val::Obj(vec![("text".into(), Val::str(t))]) } else { Val::str(t) }), None, w, cx) { self.fields.clear(); let p = join(&list, i); self.focus = Some((if obj { join(&p, "text") } else { p }, 0..t.len())); }
    }
    fn change(&mut self, op: Op, w: &mut Window, cx: &mut Cx) { if self.edit(self.sel, op, None, w, cx) { self.fields.clear(); } }
    pub fn wrap(&mut self, mark: &str, w: &mut Window, cx: &mut Cx) {
        let Some(f) = self.active.as_ref().and_then(|k| self.fields.get(k)).filter(|f| f.kind == Kind::Text) else { return };
        let (t, r) = (f.text(cx), f.range(cx));
        if r.is_empty() { return self.fail("Select some text first", w, cx); }
        let on = t[..r.start].ends_with(mark) && t[r.end..].starts_with(mark);
        let (t, r) = if on { (format!("{}{}{}", &t[..r.start - 1], &t[r.clone()], &t[r.end + 1..]), r.start - 1..r.end - 1) } else { (format!("{}{mark}{}{mark}{}", &t[..r.start], &t[r.clone()], &t[r.end..]), r.start + 1..r.end + 1) };
        f.put(&t, w, cx); f.focus(r, w, cx);
        let k = self.active.clone().unwrap(); self.typed(&k, cx);
    }
    /// (field path, its text, the bytes a link would replace)
    pub fn selection(&self, cx: &App) -> Option<(doc::Path, String, std::ops::Range<usize>)> { let f = self.fields.get(self.active.as_ref()?).filter(|f| f.kind == Kind::Text)?; Some((f.path.clone(), f.text(cx), f.range(cx))) }

    fn label(t: &str, note: &str, cx: &App) -> impl IntoElement { h_flex().gap_1().text_sm().text_color(cx.theme().muted_foreground).child(t.to_string()).when(!note.is_empty(), |d| d.child(format!("– {note}"))) }
    fn labelled(&mut self, t: &str, note: &str, p: doc::Path, v: &str, kind: Kind, multi: bool, w: &mut Window, cx: &mut Cx) -> AnyElement { let f = self.field(&p, v, kind, multi, w, cx); v_flex().w_full().gap_1().child(Self::label(t, note, cx)).child(h_flex().w_full().child(f)).into_any_element() }
    /// One row of a list that can be dragged, with a remove button.
    fn row(&mut self, list: &doc::Path, i: usize, name: String, inner: Vec<AnyElement>, cx: &mut Cx) -> AnyElement {
        let (id, l, line, card) = (key(list), list.clone(), cx.theme().primary, list.is_empty());
        let (id2, l2) = (id.clone(), list.clone());
        h_flex().id(SharedString::from(format!("row{id}{i}"))).w_full().gap_1().when(!card, |d| d.items_start()).border_t_2().border_color(transparent_black())
            .drag_over::<Drag>({ let id = id.clone(); move |s, d, _, _| if matches!(d, Drag::Item(x, _) if *x == id) { s.border_color(line) } else { s } })
            .on_drop(cx.listener(move |t, d: &Drag, w, cx| if let Drag::Item(x, from) = d { if *x == id2 && *from != i { let to = if i > *from { i - 1 } else { i }; t.change(Op::Move(l.clone(), *from, to), w, cx); t.open.clear(); } }))
            .child(dots(SharedString::from(format!("grip{id}{i}")), Drag::Item(id.clone(), i), name)).children(inner)
            .child(Button::new(SharedString::from(format!("x{id}{i}"))).ghost().small().icon(IconName::Close).tooltip("Remove").on_click(cx.listener(move |t, _, w, cx| { t.change(Op::Remove(l2.clone(), i), w, cx); if l2.is_empty() { t.open.clear(); } }))).into_any_element()
    }
    fn lines(&mut self, list: &doc::Path, data: &[Val], w: &mut Window, cx: &mut Cx) -> AnyElement {
        let mut out = v_flex().w_full().gap_1();
        let count = self.on("count", true) && list.last() == Some(&"bullets".into());
        for (i, x) in data.iter().enumerate() {
            let at = join(list, i);
            let obj = x.is_obj();
            let (p, t) = if obj { (join(&at, "text"), x.get("text").map_or("", Val::text)) } else { (at.clone(), x.text()) };
            let mut inner = vec![self.field(&p, t, Kind::Text, true, w, cx)];
            if count { let n = t.chars().filter(|c| !"*`\\".contains(*c)).count(); let ok = (pepe_resume::prompts::BULLET_MIN..=pepe_resume::prompts::BULLET_MAX).contains(&n); inner.push(div().w_8().text_sm().text_color(if ok { cx.theme().muted_foreground } else { cx.theme().warning }).child(n.to_string()).into_any_element()); }
            if obj { let (v, p) = (x.clone(), at.clone()); inner.push(Button::new(SharedString::from(format!("lk{p:?}"))).ghost().small().label(if x.has("href") { "Unlink" } else { "Link" }).on_click(cx.listener(move |t, _, w, cx| { let mut v = v.clone(); if v.has("href") { for k in ["href", "label", "icon"] { v.unset(k); } } else { v.set("href", Val::str("https://")); v.set("label", Val::str("Link")); } t.change(Op::Set(p.clone(), Some(v)), w, cx); })).into_any_element()); }
            out = out.child(self.row(list, i, t.chars().take(40).collect(), inner, cx));
            if x.has("href") { let (a, b) = (self.field(&join(&at, "href"), x.get("href").map_or("", Val::text), Kind::Text, false, w, cx), self.field(&join(&at, "label"), x.get("label").map_or("", Val::text), Kind::Text, false, w, cx)); out = out.child(h_flex().w_full().pl_6().gap_1().child(a).child(b)); }
        }
        let (l, n, obj) = (list.clone(), data.len(), data.first().is_some_and(Val::is_obj));
        out.child(h_flex().child(Button::new(SharedString::from(format!("add{list:?}"))).small().icon(IconName::Plus).label("Add").on_click(cx.listener(move |t, _, w, cx| t.add_line(l.clone(), n, obj, w, cx))))).into_any_element()
    }
    fn dates(&mut self, p: &doc::Path, e: &Val, present: bool, w: &mut Window, cx: &mut Cx) -> AnyElement {
        let show = |d: Option<(i64, i64)>| d.map(|(m, y)| format!("{m}/{y}"));
        let (from, to) = (show(e.get("from").and_then(Val::date)), show(e.get("to").and_then(Val::date)));
        let now = || { let y = doc::year(); Val::from_date(1, y) };
        let Some(from) = from else { let p = join(p, "from"); return h_flex().child(Button::new(SharedString::from(format!("d{p:?}"))).small().label("Add dates").on_click(cx.listener(move |t, _, w, cx| t.change(Op::Set(p.clone(), Some(now())), w, cx)))).into_any_element() };
        let mut row = h_flex().w_full().gap_2().child(self.field(&join(p, "from"), &from, Kind::Date, false, w, cx));
        if let Some(t) = &to { row = row.child("to").child(self.field(&join(p, "to"), t, Kind::Date, false, w, cx)); }
        if present {
            let (a, b, v) = (join(p, "to"), p.clone(), e.clone());
            row = row.child(Checkbox::new(SharedString::from(format!("p{p:?}"))).label("Present").checked(to.is_none()).on_click(cx.listener(move |t, on: &bool, w, cx| t.change(Op::Set(a.clone(), (!on).then(now)), w, cx))))
                .child(Button::new(SharedString::from(format!("dx{p:?}"))).ghost().small().icon(IconName::Close).tooltip("Remove the dates").on_click(cx.listener(move |t, _, w, cx| {
                    let mut v = v.clone(); v.unset("from"); v.unset("to");
                    let shown = t.section().and_then(|s| doc::dates_shown(s, &t.doc.sigs)).unwrap_or(false);
                    let r = (if shown { doc::apply(&t.src, t.sel, &Op::SecDates(true)) } else { Ok(t.src.clone()) }).and_then(|s| doc::apply(&s, t.sel, &Op::Set(b.clone(), Some(v))));
                    match r { Ok(s) => { t.fields.clear(); t.commit(s, None, None, cx) } Err(e) => t.fail(e, w, cx) }
                })));
        }
        row.into_any_element()
    }
    fn entry(&mut self, sec: &doc::Section, e: &Val, p: &doc::Path, w: &mut Window, cx: &mut Cx) -> AnyElement {
        let d = self.doc.clone();
        let sig = sec.look.func.as_ref().and_then(|f| d.sigs.get(f));
        let par = |k: &str| sig.and_then(|s| s.params.iter().find(|x| doc::field_of(&x.name) == k));
        let has = |k: &str| sig.is_none() || par(k).is_some() || e.has(k);
        let t = |k: &str| e.get(k).map_or("", Val::text).to_string();
        let mut out = v_flex().w_full().gap_3().p_3();
        for (k, l) in [("title", "Title"), ("subtitle", "Subtitle"), ("type", "Project type"), ("location", "Location"), ("href", "Title link")] {
            if !(has(k) || k == "type" && sec.grouped) || k == "type" && sig.is_none() { continue; }
            let note = if sig.is_some() && par(k).is_none() && !(k == "type" && sec.grouped) { "kept, but this section doesn’t print it" } else { "" };
            out = out.child(self.labelled(l, note, join(p, k), &t(k), if par(k).is_none_or(|x| x.named) { Kind::Optional } else { Kind::Text }, false, w, cx));
        }
        out = out.child(Self::label("Dates", if doc::dates_shown(sec, &d.sigs) == Some(true) { "optional, month/year" } else { "not printed, tick “Show dates” above" }, cx)).child(self.dates(p, e, true, w, cx));
        if has("tech") { let v = e.get("tech").map_or(String::new(), |v| if v.is_arr() { v.arr().iter().map(Val::text).collect::<Vec<_>>().join(", ") } else { v.text().into() }); out = out.child(self.labelled("Tools", "separate with commas", join(p, "tech"), &v, Kind::List, false, w, cx)); }
        if has("links") {
            let (list, links) = (join(p, "links"), e.get("links").map_or(vec![], |l| l.arr().to_vec()));
            out = out.child(Self::label("Links", "address, then text or icon name", cx));
            for (i, l) in links.iter().enumerate() { let at = join(&list, i); let v = |n: usize| l.arr().get(n).map_or("", Val::text).to_string(); let inner = vec![self.field(&join(&at, 0), &v(0), Kind::Text, false, w, cx), self.field(&join(&at, 1), &v(1), Kind::Text, false, w, cx)]; out = out.child(self.row(&list, i, v(1), inner, cx)); }
            let (n, exists) = (links.len(), e.get("links").is_some_and(Val::is_arr));
            out = out.child(h_flex().child(Button::new(SharedString::from(format!("al{p:?}"))).small().icon(IconName::Plus).label("Add link").on_click(cx.listener(move |t, _, w, cx| { let l = Val::Arr(vec![Val::str("https://"), Val::str(if doc::icons(&t.src, &t.doc) == Some(true) { "github" } else { "GitHub" })]); t.change(if exists { Op::Insert(list.clone(), n, l) } else { Op::Set(list.clone(), Some(Val::Arr(vec![l]))) }, w, cx); }))));
        }
        let b = e.get("bullets").map_or(vec![], |b| b.arr().to_vec());
        out.child(Self::label("Bullet points", "", cx)).child(self.lines(&join(p, "bullets"), &b, w, cx)).into_any_element()
    }
    fn school(&mut self, e: &Val, p: &doc::Path, w: &mut Window, cx: &mut Cx) -> AnyElement {
        let t = |k: &str| e.get(k).map_or("", Val::text).to_string();
        let k = if e.has("score") || !e.has("gpa") { "score" } else { "gpa" };
        let mut out = v_flex().w_full().gap_3().p_3();
        for (k, l) in [("institution", "Institution"), ("degree", "Degree"), (k, "Score")] { out = out.child(self.labelled(l, "", join(p, k), &t(k), Kind::Text, false, w, cx)); }
        out.child(Self::label("Dates", "month/year", cx)).child(self.dates(p, e, false, w, cx)).into_any_element()
    }
    fn cards(&mut self, sec: &doc::Section, w: &mut Window, cx: &mut Cx) -> AnyElement {
        let mut out = v_flex().w_full().gap_2();
        let (data, root, entries) = (sec.data.arr(), vec![], sec.kind == Type::Entries);
        if entries && data.len() > 1 { out = out.child(Self::label(&format!("{} of {} printed", sec.printed(), data.len()), "untick the ones to keep in your stash", cx)); }
        for (i, e) in data.iter().enumerate() {
            let open = self.open.contains(&i);
            let name = ["title", "institution", "category"].iter().find_map(|k| e.get(k)).map_or("Untitled", Val::text).to_string();
            let dates = latex::dates(e.get("from").and_then(Val::date), e.get("to").and_then(Val::date));
            let mut inner = vec![];
            if entries { inner.push(Checkbox::new(("on", i)).checked(doc::printed(e)).tooltip("Printed when ticked. Untick to keep it in this file without printing it").on_click(cx.listener(move |t, on: &bool, w, cx| { t.edit(t.sel, Op::Show(i, *on), None, w, cx); })).into_any_element()); }
            let copy = e.clone();
            inner.push(div().flex_1().min_w_0().child(Button::new(("card", i)).ghost().w_full().icon(if open { IconName::ChevronDown } else { IconName::ChevronRight }).child(crate::left(name.clone())).when(!doc::printed(e), |b| b.opacity(0.5)).on_click(cx.listener(move |t, _, _, cx| { if !t.open.remove(&i) { t.open.insert(i); } cx.notify(); }))).into_any_element());
            inner.push(div().text_sm().text_color(cx.theme().muted_foreground).child(dates).into_any_element());
            inner.push(Button::new(("dup", i)).ghost().small().icon(IconName::Copy).tooltip("Duplicate").on_click(cx.listener(move |t, _, w, cx| { t.change(Op::Insert(vec![], i + 1, copy.clone()), w, cx); t.open = HashSet::from([i + 1]); })).into_any_element());
            let mut card = v_flex().w_full().rounded_lg().border_1().border_color(cx.theme().border).bg(cx.theme().secondary).p_1().child(self.row(&root, i, name, inner, cx));
            if open { let p: doc::Path = vec![P::I(i)]; card = card.child(match sec.kind {
                Type::Entries => self.entry(sec, e, &p, w, cx), Type::Education => self.school(e, &p, w, cx),
                _ => { let items = e.get("items").map_or(String::new(), |v| v.arr().iter().map(Val::text).collect::<Vec<_>>().join(", ")); let (a, b) = (self.labelled("Category", "", join(&p, "category"), e.get("category").map_or("", Val::text), Kind::Text, false, w, cx), self.labelled("Skills", "separate with commas", join(&p, "items"), &items, Kind::List, true, w, cx)); v_flex().w_full().gap_3().p_3().child(a).child(b).into_any_element() }
            }); }
            out = out.child(card);
        }
        let n = data.len();
        out.child(h_flex().child(Button::new("add-card").icon(IconName::Plus).label("Add").on_click(cx.listener(move |t, _, w, cx| { let Some(s) = t.section() else { return }; let v = doc::fit(doc::new_item(s), s, &t.doc.sigs); t.change(Op::Insert(vec![], n, v), w, cx); t.open = HashSet::from([n]); })))).into_any_element()
    }
    fn header(&mut self, w: &mut Window, cx: &mut Cx) -> AnyElement {
        let d = self.doc.clone();
        let Some(h) = &d.header else { return div().into_any_element() };
        let mut out = v_flex().w_full().gap_3().child(div().text_xl().font_semibold().child("Name and contact")).child(self.labelled("Name", "", vec!["name".into()], h.data.get("name").map_or("", Val::text), Kind::Text, false, w, cx));
        let c = h.data.get("contact").map_or(vec![], |c| c.arr().to_vec());
        let base: doc::Path = vec!["contact".into()];
        let rows: Vec<(doc::Path, Vec<Val>)> = if c.iter().any(Val::is_arr) { c.iter().enumerate().map(|(i, r)| (join(&base, i), r.arr().to_vec())).collect() } else { vec![(base, c)] };
        for (n, (list, r)) in rows.into_iter().enumerate() {
            out = out.child(Self::label(&format!("Contact line {}", n + 1), "text shown, then its link", cx));
            for (i, x) in r.iter().enumerate() { let at = join(&list, i); let t = |k: &str| x.get(k).map_or("", Val::text).to_string(); let mut inner = vec![self.field(&join(&at, "label"), &t("label"), Kind::Text, false, w, cx), self.field(&join(&at, "href"), &t("href"), Kind::Optional, false, w, cx)]; if x.has("icon") { inner.push(self.field(&join(&at, "icon"), &t("icon"), Kind::Text, false, w, cx)); } out = out.child(self.row(&list, i, t("label"), inner, cx)); }
            let (len, pill) = (r.len(), h.style == doc::Contact::Pill);
            out = out.child(h_flex().child(Button::new(("addc", n)).small().icon(IconName::Plus).label("Add contact").on_click(cx.listener(move |t, _, w, cx| { let mut v = Val::Obj(vec![("label".into(), Val::str("New contact")), ("href".into(), Val::str("https://"))]); if pill { v.set("icon", Val::str("globe")); } t.change(Op::Insert(list.clone(), len, v), w, cx); }))));
        }
        out.into_any_element()
    }
    pub fn form(&mut self, w: &mut Window, cx: &mut Cx) -> impl IntoElement {
        let d = self.doc.clone();
        let body = if let Some(b) = &self.broken { div().child(format!("The code can’t be read right now: {b}. Fix it in the code pane, or press Ctrl+Z.")).into_any_element() } else if self.layout_open { self.layout_form(w, cx) } else if self.sel == Target::Header { self.header(w, cx) } else if let Target::Sec(i) = self.sel {
            let Some(sec) = d.sections.get(i) else { return div().id("form").into_any_element() };
            let mark = |id: &'static str, t: &'static str, tip: &'static str, m: &'static str, cx: &mut Cx| Button::new(id).ghost().label(t).tooltip(tip).on_click(cx.listener(move |t, _, w, cx| t.wrap(m, w, cx)));
            let title = match &sec.title { Some(t) => self.field(&vec!["#title".into()], t, Kind::Title, false, w, cx), None => div().flex_1().text_xl().font_semibold().child(sec.label.clone()).into_any_element() };
            let mut out = v_flex().w_full().gap_3().child(h_flex().w_full().gap_1().child(title).child(mark("b", "B", "Bold (Ctrl+B)", "*", cx)).child(mark("i", "I", "Italic (Ctrl+I)", "_", cx))
                .child(Button::new("link").ghost().label("Link").tooltip("Turn the selected words into a link (Ctrl+K)").on_click(cx.listener(|t, _, w, cx| t.link_dialog(w, cx))))
                .child(Button::new("up").ghost().icon(IconName::ArrowUp).tooltip("Move up").disabled(i == 0).on_click(cx.listener(move |t, _, w, cx| t.move_section(i, i - 1, w, cx)))).child(Button::new("down").ghost().icon(IconName::ArrowDown).tooltip("Move down").disabled(i + 1 >= d.sections.len()).on_click(cx.listener(move |t, _, w, cx| t.move_section(i, i + 1, w, cx))))
                .child(Button::new("rm").ghost().icon(Icon::empty().path("icons/trash.svg")).tooltip("Remove this section").on_click(cx.listener(move |t, _, w, cx| { if t.edit(Target::Sec(i), Op::SecRemove, None, w, cx) { t.fields.clear(); t.open.clear(); } }))));
            let mut opts = h_flex().gap_4();
            if !sec.loose { opts = opts.child(Checkbox::new("heading").label("Show heading").checked(sec.heading).on_click(cx.listener(move |t, on: &bool, w, cx| { t.edit(Target::Sec(i), Op::SecHeading(*on), None, w, cx); }))); }
            if let Some(on) = doc::dates_shown(sec, &d.sigs) { opts = opts.child(Checkbox::new("dates").label("Show dates").checked(on).on_click(cx.listener(move |t, on: &bool, w, cx| { t.edit(Target::Sec(i), Op::SecDates(*on), None, w, cx); }))); }
            out = out.child(opts).when(sec.hidden, |o| o.child(Self::label("Hidden: this section stays in the file but is not printed.", "", cx)));
            let root: doc::Path = vec![];
            out.child(match sec.kind {
                Type::Text => self.field(&root, sec.data.text(), Kind::Text, true, w, cx),
                Type::Bullets | Type::Tags | Type::Positions => self.lines(&root, sec.data.arr(), w, cx),
                Type::Education if sec.data.is_obj() => self.school(&sec.data, &root, w, cx),
                Type::Other => div().child("This section uses custom code, so it has no form. Use View code to edit it.").into_any_element(),
                _ => self.cards(sec, w, cx),
            }).into_any_element()
        } else { div().into_any_element() };
        div().relative().size_full().child(div().id("form").size_full().overflow_y_scroll().track_scroll(&self.form_scroll).child(div().p_4().pb_16().when(self.is_details(), |d| d.child(div().pb_3().text_sm().text_color(cx.theme().muted_foreground).child("Everything collected from your resumes. Change something here and save, then choose which resumes to update."))).child(body))).vertical_scrollbar(&self.form_scroll).into_any_element()
    }
}
