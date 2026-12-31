//! The central file of a folder, `pepe-resume.json`: the shared layout, which resumes have their own,
//! and every detail (contacts, jobs, projects …) collected from the resumes beside it.
use crate::doc::{self, Doc, Format, Op, Section, Target, Type, P};
use crate::import::{assemble, Parts, Style};
use crate::typ::{Val, R};
use crate::{files, layout, save};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub const FILE: &str = "pepe-resume.json";
/// The kinds of detail, with the names people see.
pub const KINDS: [(&str, &str); 9] = [("highlights", "Highlights"), ("education", "Education"), ("experience", "Experience"), ("open_source", "Open Source"), ("projects", "Projects"), ("achievements", "Achievements"), ("positions", "Positions"), ("skills", "Skills"), ("other", "Other")];

#[derive(Clone)]
pub struct Hub { root: PathBuf, /** Folder of the file, inside the root; empty for the root itself. */ pub folder: String, v: Map<String, Value> }

fn folder_of(rel: &str) -> &str { rel.rsplit_once('/').map_or("", |x| x.0) }
fn join(folder: &str, name: &str) -> String { if folder.is_empty() { name.into() } else { format!("{folder}/{name}") } }
pub fn is_hub(rel: &str) -> bool { rel.rsplit('/').next() == Some(FILE) }

impl Hub {
    /// The central file a resume belongs to: the nearest one above it, or a new one in the root.
    pub fn near(root: &Path, rel: &str) -> R<Hub> {
        let mut f = folder_of(rel);
        while !f.is_empty() && !root.join(f).join(FILE).exists() { f = folder_of(f); }
        let p = root.join(f).join(FILE);
        let v = if p.exists() {
            let t = std::fs::read_to_string(&p).map_err(|e| format!("{FILE} can’t be read: {e}"))?;
            serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok().and_then(|v| if let Value::Object(m) = v { Some(m) } else { None }).ok_or_else(|| format!("{FILE} has a typing mistake, so it was left alone"))?
        } else { Map::new() };
        Ok(Hub { root: root.into(), folder: f.into(), v })
    }
    pub fn path(&self) -> String { join(&self.folder, FILE) }
    pub fn exists(&self) -> bool { self.root.join(self.path()).exists() }
    pub fn write(&self) -> R<()> {
        let mut m = Map::new();
        m.insert("about".into(), json!("The central file of this folder, kept by PepeResume. Layout is shared by the resumes beside it. Details are collected from them."));
        for k in ["layout", "details"] { m.insert(k.into(), self.v.get(k).cloned().unwrap_or(json!({}))); }
        for (k, v) in &self.v { if !m.contains_key(k) { m.insert(k.clone(), v.clone()); } }
        let t = serde_json::to_string_pretty(&Value::Object(m)).map_err(|e| e.to_string())? + "\n";
        let p = self.root.join(self.path());
        if std::fs::read_to_string(&p).is_ok_and(|old| old == t) { return Ok(()); }
        files::write_with_backup(&self.root, &p, t.as_bytes())
    }
    fn part(&mut self, a: &str, b: &str, empty: Value) -> &mut Value {
        let m = self.v.entry(a).or_insert_with(|| json!({}));
        if !m.is_object() { *m = json!({}); }
        m.as_object_mut().unwrap().entry(b).or_insert(empty)
    }

    // ───────── layout ─────────
    pub fn shared(&self) -> Map<String, Value> { self.v.get("layout").and_then(|l| l["shared"].as_object()).cloned().unwrap_or_default() }
    /// Resumes in the same folder follow the shared layout unless they were given their own.
    pub fn follows(&self, rel: &str) -> bool { folder_of(rel) == self.folder && !self.v.get("layout").and_then(|l| l["own"].as_array()).is_some_and(|a| a.iter().any(|x| x.as_str() == rel.rsplit('/').next())) }
    pub fn set_own(&mut self, rel: &str, own: bool) {
        let name = rel.rsplit('/').next().unwrap_or(rel).to_string();
        let l = self.part("layout", "own", json!([]));
        let mut a: Vec<Value> = l.as_array().cloned().unwrap_or_default();
        a.retain(|x| x.as_str() != Some(&name));
        if own { a.push(json!(name)); }
        *l = Value::Array(a);
    }
    /// The resumes beside this file, by path.
    pub fn resumes(&self) -> Vec<String> {
        let mut l: Vec<String> = std::fs::read_dir(self.root.join(&self.folder)).into_iter().flatten().flatten().filter(|e| e.path().is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.to_lowercase().ends_with(".typ")).map(|n| join(&self.folder, &n)).collect();
        l.sort();
        l.retain(|p| self.open(p).is_some());
        l
    }
    fn open(&self, rel: &str) -> Option<(String, Doc)> { let s = std::fs::read_to_string(self.root.join(rel)).ok()?.replace("\r\n", "\n"); let d = doc::open(&s).ok().filter(|d| d.format != Format::Plain)?; Some((s, d)) }
    pub fn followers(&self, but: &str) -> Vec<String> { self.resumes().into_iter().filter(|p| p != but && self.follows(p)).collect() }
    /// Remembers what changed between two versions of a resume, and returns just that.
    pub fn learn(&mut self, old: &str, new: &str) -> Map<String, Value> {
        let was = layout::all(old);
        let changed: Map<String, Value> = layout::all(new).into_iter().filter(|(k, v)| was.iter().find(|(q, _)| q.key == k.key).is_some_and(|(_, o)| o != v)).map(|(k, v)| (k.key.to_string(), v.json())).collect();
        if let Value::Object(m) = self.part("layout", "shared", json!({})) { for (k, v) in &changed { m.insert(k.clone(), v.clone()); } }
        changed
    }

    // ───────── details ─────────
    pub fn details(&self) -> Map<String, Value> { self.v.get("details").and_then(Value::as_object).cloned().unwrap_or_default() }
    pub fn set_details(&mut self, d: Map<String, Value>) { self.v.insert("details".into(), Value::Object(d)); }
    /// Adds what these resumes have and the central file does not. Nothing already in it changes.
    pub fn gather(&mut self, main: &[&str]) {
        let mut l = self.resumes();
        l.sort_by_key(|p| main.iter().position(|m| p.ends_with(m)).unwrap_or(main.len()));
        let mut d = self.details();
        for p in l { if let Some((_, x)) = self.open(&p) { merge(&mut d, own(&x)); } }
        self.set_details(d);
    }
    pub fn add_from(&mut self, d: &Doc) { let mut all = self.details(); merge(&mut all, own(d)); self.set_details(all); }
    /// The details as a resume, so they can be edited with the usual forms.
    pub fn as_resume(&self) -> R<String> { as_resume(&self.details()) }
    /// Which resumes a change of the details would reach, and what it would change in each.
    pub fn reach(&self, c: &[Change]) -> Vec<(String, Vec<String>)> { self.resumes().into_iter().filter_map(|p| { let (s, _) = self.open(&p)?; let (_, l) = apply(&s, c); (!l.is_empty()).then_some((p, l)) }).collect() }
    /// Rewrites other resumes and saves them with their PDF and LaTeX. Returns what was done and what went wrong.
    pub fn rewrite(&self, engine: &crate::engine::Engine, paths: &[String], pdf: bool, tex: bool, f: impl Fn(&str) -> R<String>) -> (Vec<String>, Vec<String>) {
        let (mut done, mut bad) = (vec![], vec![]);
        for p in paths {
            let name = p.rsplit('/').next().unwrap_or(p).trim_end_matches(".typ").to_string();
            let r = files::read(&self.root, p).and_then(|r| {
                let old = r["text"].as_str().unwrap_or("").to_string();
                let new = f(&old)?;
                if new == old { return Ok(false); }
                match save::save(engine, &self.root, p, &new, save::Options { pdf, tex, replace_tex: false, crlf: r["crlf"] == true, expect: r["stamp"].as_str() })? { save::Outcome::Saved { problems, .. } => { bad.extend(problems.into_iter().map(|e| format!("{name}: {e}"))); Ok(true) } save::Outcome::Conflict => Err("it changed on disk just now".into()) }
            });
            match r { Ok(true) => done.push(name), Ok(false) => {} Err(e) => bad.push(format!("{name} was not updated: {e}")) }
        }
        (done, bad)
    }
}

// ───────── resume values as readable JSON, without losing anything ─────────
fn enc(v: &Val, key: &str) -> Value {
    match v {
        Val::Str(s) => json!(s), Val::Num(n) => if n.fract() == 0.0 { json!(*n as i64) } else { json!(n) }, Val::Bool(b) => json!(b), Val::Null => Value::Null, Val::Raw(r) => json!({ "code": r }),
        Val::Arr(_) if matches!(key, "from" | "to") => v.date().map_or(Value::Null, |(m, y)| json!(format!("{y}-{m:02}"))),
        Val::Arr(a) if key == "links" => a.iter().map(|l| if let [u, t] = l.arr() { json!({ "label": t.text(), "href": u.text() }) } else { enc(l, "") }).collect(),
        Val::Arr(a) => a.iter().map(|x| enc(x, "")).collect(),
        Val::Obj(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), enc(x, k))).collect()),
    }
}
fn dec(v: &Value, key: &str) -> Val {
    match v {
        Value::Null => Val::Null, Value::Bool(b) => Val::Bool(*b), Value::Number(n) => Val::Num(n.as_f64().unwrap_or(0.0)),
        Value::String(s) if matches!(key, "from" | "to") => s.split_once('-').and_then(|(y, m)| Some(Val::from_date(m.parse().ok()?, y.parse().ok()?))).unwrap_or(Val::Null),
        Value::String(s) => Val::str(s.as_str()),
        Value::Array(a) if key == "links" => Val::Arr(a.iter().map(|l| if l.is_object() { Val::Arr(vec![dec(&l["href"], ""), dec(&l["label"], "")]) } else { dec(l, "") }).collect()),
        Value::Array(a) => Val::Arr(a.iter().map(|x| dec(x, "")).collect()),
        Value::Object(m) if m.len() == 1 && m.contains_key("code") => Val::Raw(m["code"].as_str().unwrap_or("").into()),
        Value::Object(m) => Val::Obj(m.iter().map(|(k, x)| (k.clone(), dec(x, k))).filter(|(_, v)| *v != Val::Null).collect()),
    }
}
/// Which kind of detail a section holds.
pub fn bucket(s: &Section) -> Option<&'static str> {
    let name = format!("{} {}", s.key(), s.name()).to_lowercase();
    if s.loose { return None; }
    Some(match s.kind {
        Type::Text => if name.contains("summary") || name.contains("objective") || name.contains("about") { "summary" } else { return None },
        Type::Tags => "highlights", Type::Education => "education", Type::Skills => "skills", Type::Positions => "positions",
        Type::Entries => if name.contains("project") { "projects" } else if name.contains("open") { "open_source" } else { "experience" },
        Type::Bullets => if name.contains("achiev") { "achievements" } else { "other" }, Type::Other => return None,
    })
}
fn rows(d: &Doc) -> Vec<(doc::Path, Val)> {
    let c = d.header.as_ref().and_then(|h| h.data.get("contact")).map_or(&[][..], Val::arr);
    let base = P::K("contact".into());
    if c.iter().any(Val::is_arr) { c.iter().enumerate().flat_map(|(i, r)| r.arr().iter().enumerate().map({ let b = base.clone(); move |(j, x)| (vec![b.clone(), P::I(i), P::I(j)], x.clone()) }).collect::<Vec<_>>()).collect() } else { c.iter().enumerate().map(|(i, x)| (vec![base.clone(), P::I(i)], x.clone())).collect() }
}
/// Everything a resume says, stashed and hidden parts included.
pub fn collect(d: &Doc) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(h) = &d.header {
        out.insert("name".into(), h.data.get("name").map_or(json!(""), |v| enc(v, "")));
        out.insert("contact".into(), rows(d).iter().filter(|r| r.1.has("label")).map(|r| enc(&r.1, "")).collect());
    }
    for s in &d.sections {
        let Some(b) = bucket(s) else { continue };
        if b == "summary" { out.entry(b).or_insert_with(|| enc(&s.data, "")); continue; }
        let one = std::slice::from_ref(&s.data);
        let items: Vec<Value> = if b == "other" { vec![json!({ "title": s.name(), "bullets": enc(&s.data, "") })] } else {
            (if s.data.is_arr() { s.data.arr() } else { one }).iter().map(|e| {
                let mut v = enc(e, "");
                if b == "positions" && v.is_string() { v = json!({ "text": v }); }
                if let Value::Object(m) = &mut v { m.remove("visible"); if let Some(g) = m.remove("gpa") { m.entry("score").or_insert(g); } if b == "projects" && !m.contains_key("type") { if let Some(g) = &s.group { m.insert("type".into(), json!(g)); } } }
                v
            }).collect()
        };
        if let Value::Array(a) = out.entry(b).or_insert_with(|| json!([])) { a.extend(items); }
    }
    out
}

/// What a resume says, without the sample text of the templates.
pub fn own(d: &Doc) -> Map<String, Value> {
    let samples: Vec<Map<String, Value>> = [Style::Sde, Style::Cv].iter().filter_map(|s| doc::open(&crate::import::template(*s).replace("\r\n", "\n")).ok()).map(|d| collect(&d)).collect();
    let sample = |k: &str, v: &Value| samples.iter().any(|s| match s.get(k) { Some(Value::Array(a)) => a.contains(v), Some(x) => x == v, None => false });
    let mut m = collect(d);
    for (k, v) in m.iter_mut() { if let Value::Array(a) = v { a.retain(|x| !sample(k, x)); } else if sample(k, v) { *v = json!(""); } }
    m
}

/// The words a detail is recognised by.
fn id(v: &Value) -> String { ["title", "institution", "category", "text", "label"].iter().find_map(|k| v[*k].as_str()).or(v.as_str()).unwrap_or("").to_string() }
fn norm(s: &str) -> String { s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect() }
/// "Mail", "Phone" or the site of a contact.
fn channel(c: &Value) -> String { let h = c["href"].as_str().unwrap_or(""); if h.starts_with("mailto:") { "mail".into() } else if h.starts_with("tel:") { "phone".into() } else { h.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.").trim_end_matches('/').to_lowercase() } }
fn same(kind: &str, a: &Value, b: &Value) -> bool {
    if kind == "contact" { return channel(a) == channel(b); }
    let (x, y) = (id(a), id(b));
    if norm(&x) == norm(&y) { return true; }
    // Two versions of one sentence.
    if !matches!(kind, "achievements" | "positions" | "highlights") { return false; }
    let w = |t: &str| t.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1).map(str::to_lowercase).collect::<std::collections::HashSet<_>>();
    let (x, y) = (w(&x), w(&y));
    x.intersection(&y).count() * 2 > x.union(&y).count()
}
fn merge(into: &mut Map<String, Value>, from: Map<String, Value>) {
    for (k, v) in from {
        let blank = |v: &Value| v.as_str().is_none_or(str::is_empty) && v.as_array().is_none_or(Vec::is_empty);
        match (into.get_mut(&k), v) {
            (Some(Value::Array(a)), Value::Array(new)) => for n in new {
                match a.iter_mut().find(|o| same(&k, o, &n)) {
                    None => a.push(n),
                    // A skill group collects the skills of every resume.
                    Some(o) if k == "skills" => if let (Some(x), Some(y)) = (o["items"].as_array_mut(), n["items"].as_array()) { for s in y { if !x.iter().any(|t| norm(t.as_str().unwrap_or("")) == norm(s.as_str().unwrap_or(""))) { x.push(s.clone()); } } },
                    _ => {}
                }
            },
            (Some(old), v) => if blank(old) { *old = v; },
            (None, v) => { into.insert(k, v); }
        }
    }
}

pub fn as_resume(d: &Map<String, Value>) -> R<String> {
    let l = |k: &str| d.get(k).and_then(Value::as_array).map_or(vec![], |a| a.iter().map(|x| dec(x, "")).collect::<Vec<Val>>());
    let t = |k: &str| d.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let other = d.get("other").and_then(Value::as_array).into_iter().flatten().map(|o| (o["title"].as_str().unwrap_or("").to_string(), dec(&o["bullets"], "").arr().to_vec())).collect();
    let p = Parts { name: Val::str(t("name")), contact: l("contact"), summary: t("summary"), lists: KINDS[..8].iter().map(|(k, _)| (*k, l(k))).collect(), other };
    let src = assemble(Style::Cv, p, &mut vec![])?;
    doc::open(&src)?;
    Ok(src)
}

// ───────── one change, everywhere it still says the old thing ─────────
#[derive(Clone, Debug, PartialEq)]
pub struct Change { kind: String, who: Value, field: String, old: Value, new: Value }

/// Matches items by name first, then by place, so a renamed project is still the same project.
fn pairs<'a>(kind: &str, a: &'a [Value], b: &'a [Value]) -> Vec<(&'a Value, &'a Value)> {
    let key = |v: &Value| if kind == "contact" { channel(v) } else { norm(&id(v)) };
    let mut out = vec![];
    let (mut ra, mut used) = (vec![], vec![false; b.len()]);
    for x in a { match b.iter().enumerate().find(|(i, y)| !used[*i] && key(x) == key(y)) { Some((i, y)) => { used[i] = true; out.push((x, y)); } None => ra.push(x) } }
    let rb: Vec<&Value> = b.iter().enumerate().filter(|(i, _)| !used[*i]).map(|x| x.1).collect();
    if ra.len() == rb.len() { out.extend(ra.into_iter().zip(rb)); }
    out
}
pub fn changes(old: &Map<String, Value>, new: &Map<String, Value>) -> Vec<Change> {
    let mut out = vec![];
    let none: Vec<Value> = vec![];
    for (k, n) in new {
        let Some(o) = old.get(k) else { continue };
        if let (Some(a), Some(b)) = (o.as_array(), n.as_array()) {
            for (x, y) in pairs(k, a, b) {
                let mut add = |field: &str, old: &Value, new: &Value| if old != new { out.push(Change { kind: k.clone(), who: x.clone(), field: field.into(), old: old.clone(), new: new.clone() }); };
                let (Some(mx), Some(my)) = (x.as_object(), y.as_object()) else { add("", x, y); continue };
                for f in mx.keys().chain(my.keys().filter(|f| !mx.contains_key(*f))) {
                    let (a, b) = (&x[f.as_str()], &y[f.as_str()]);
                    if f == "bullets" { let (a, b) = (a.as_array().unwrap_or(&none), b.as_array().unwrap_or(&none)); if a.len() == b.len() { for (p, q) in a.iter().zip(b) { add("bullets", p, q); } continue; } }
                    add(f, a, b);
                }
            }
        } else if o != n { out.push(Change { kind: k.clone(), who: Value::Null, field: String::new(), old: o.clone(), new: n.clone() }); }
    }
    out
}
/// Makes the changes in one resume. A field is only touched where it still holds the old value.
pub fn apply(src: &str, c: &[Change]) -> (String, Vec<String>) {
    let (mut src, mut said) = (src.to_string(), vec![]);
    for c in c {
        let Ok(d) = doc::open(&src) else { break };
        let new = |k: &str| if c.new.is_null() { None } else { Some(dec(&c.new, k)) };
        let mut todo: Vec<(Target, doc::Path, Option<Val>, String)> = vec![];
        if c.kind == "name" { if d.header.as_ref().and_then(|h| h.data.get("name")).is_some_and(|v| enc(v, "") == c.old) { todo.push((Target::Header, vec![P::K("name".into())], new(""), "name".into())); } }
        else if c.kind == "contact" { for (p, x) in rows(&d) { if x.get(&c.field).is_some_and(|v| enc(v, "") == c.old) { let mut p = p; p.push(P::K(c.field.clone())); todo.push((Target::Header, p, new(""), if c.new.is_string() { format!("contact {}", c.new.as_str().unwrap_or("")) } else { "contact".into() })); } } }
        else { for (n, s) in d.sections.iter().enumerate().filter(|(_, s)| bucket(s) == Some(&c.kind[..])) {
            if c.kind == "summary" { if enc(&s.data, "") == c.old { todo.push((Target::Sec(n), vec![], new(""), "summary".into())); } continue; }
            let single = s.data.is_obj();
            let one = std::slice::from_ref(&s.data);
            for (i, e) in (if single { one } else { s.data.arr() }).iter().enumerate() {
                let at = |rest: Vec<P>| if single { rest } else { std::iter::once(P::I(i)).chain(rest).collect() };
                let v = enc(e, "");
                if c.field.is_empty() { if v == c.old { todo.push((Target::Sec(n), at(vec![]), new(""), KINDS.iter().find(|k| k.0 == c.kind).map_or("text", |k| k.1).to_lowercase())); } continue; }
                if norm(&id(&v)) != norm(&id(&c.who)) { continue; }
                let what = format!("{} ({})", crate::hub::id(&c.who).chars().take(40).collect::<String>(), c.field.replace('_', " "));
                if c.field == "bullets" && c.old.is_string() { if let Some(j) = v["bullets"].as_array().and_then(|a| a.iter().position(|b| *b == c.old)) { todo.push((Target::Sec(n), at(vec![P::K("bullets".into()), P::I(j)]), new(""), what)); } continue; }
                if c.field == "text" && e.as_str().is_some() { if v == c.old { todo.push((Target::Sec(n), at(vec![]), new(""), what)); } continue; }
                let f = if c.field == "score" && e.has("gpa") { "gpa" } else { &c.field };
                if v[f] == c.old { todo.push((Target::Sec(n), at(vec![P::K(f.into())]), new(f), what)); }
            }
        } }
        for (t, p, v, what) in todo.into_iter().rev() { if let Ok(s) = doc::apply(&src, t, &Op::Set(p, v)) { if s != src { src = s; if !said.contains(&what) { said.push(what); } } } }
    }
    (src, said)
}
