// Resumes as JSON: the shape the AI prompts ask for. Reads it into either style,
// and writes the open resume in it, so prompts can include it.
use crate::doc::{self, *};
use crate::typ::{Val, R};
use serde_json::{json, Map, Value};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style { Sde, Cv }
pub fn template(s: Style) -> &'static str { match s { Style::Sde => include_str!("../assets/templates/sde.typ"), Style::Cv => include_str!("../assets/templates/cv.typ") } }

/// Finds the JSON object in an answer, with or without a code block and text around it.
pub fn find_json(text: &str) -> R<Value> {
    let none = "No resume found in that text. Paste the whole JSON block, from { to the last }.";
    let (a, b) = (text.find('{').ok_or(none)?, text.rfind('}').ok_or(none)?);
    if b < a { return Err(none.into()); }
    let v: Value = serde_json::from_str(&text[a..=b]).map_err(|e| format!("The JSON has a mistake near line {} of the block: {e}. Ask the assistant to reply with valid JSON.", e.line()))?;
    if !["name", "experience", "projects", "education", "skills"].iter().any(|k| !v[*k].is_null()) { return Err("That JSON is not a resume. It needs fields such as name, experience and projects.".into()); }
    Ok(v)
}
fn s(v: &Value) -> String { match v { Value::String(s) => s.trim().to_string(), Value::Number(n) => n.to_string(), _ => String::new() } }
fn plain(v: &Value) -> Val { Val::Str(s(v).replace(['*', '`'], "")) }
/// Text that will be read as Typst markup: single asterisks stay bold, everything else is taken literally.
pub fn safe(t: &str) -> String {
    let t = t.replace("**", "*").replace(['\n', '\r'], " ");
    let odd = t.matches('*').count() % 2 == 1;
    let (mut out, mut esc) = (String::new(), false);
    for c in t.trim().chars() {
        if esc { out.push(c); esc = false; continue; }
        match c { '\\' => { out.push(c); esc = true; } '#' | '$' | '@' | '<' | '[' | ']' | '~' => { out.push('\\'); out.push(c); } '_' | '`' => { out.push('\\'); out.push(c); } '*' if odd => {} c => out.push(c) }
    }
    if esc { out.push('\\'); }
    out
}
fn mark(v: &Value) -> Val { Val::Str(safe(&s(v))) }
fn list(v: &Value) -> Vec<Value> { match v { Value::Array(a) => a.iter().filter(|x| !x.is_null()).cloned().collect(), Value::Null => vec![], x => vec![x.clone()] } }
/// "2026-05", "05/2026", "May 2026", "2026" or [5, 2026]
fn date(v: &Value) -> Option<Val> {
    if let [m, y] = &list(v)[..] { if let (Some(m), Some(y)) = (m.as_i64(), y.as_i64()) { return Some(Val::from_date(m, y)); } }
    let t = s(v).to_lowercase();
    let year = t.split(|c: char| !c.is_ascii_digit()).find(|x| x.len() == 4)?.parse().ok()?;
    let month = crate::latex::MONTHS.iter().position(|m| t.contains(&m.to_lowercase())).map(|i| i as i64 + 1)
        .or_else(|| t.split(|c: char| !c.is_ascii_digit()).filter(|x| matches!(x.len(), 1 | 2)).find_map(|x| x.parse().ok()).filter(|m| (1..=12).contains(m))).unwrap_or(1);
    Some(Val::from_date(month, year))
}
fn put(o: &mut Vec<(String, Val)>, k: &str, v: Val) { let empty = match &v { Val::Str(s) => s.is_empty(), Val::Arr(a) => a.is_empty(), Val::Null => true, _ => false }; if !empty { o.push((k.into(), v)); } }
fn entry(e: &Value) -> Val {
    let mut o = vec![];
    for k in ["type", "title", "href", "subtitle"] { put(&mut o, k, plain(&e[k])); }
    if o.iter().all(|x| x.0 != "title") { o.insert(0, ("title".into(), Val::str("Untitled"))); }
    // The templates always print a subtitle, so an entry without one gets an empty one.
    if o.iter().all(|x| x.0 != "subtitle") { o.push(("subtitle".into(), Val::str(""))); }
    for k in ["from", "to"] { if let Some(d) = date(&e[k]) { o.push((k.into(), d)); } }
    put(&mut o, "location", plain(&e["location"]));
    let links = list(&e["links"]).iter().filter_map(|l| { let (u, t) = if l.is_array() { (s(&l[0]), s(&l[1])) } else if l.is_string() { (s(l), String::new()) } else { (s(&l["href"]), s(&l["label"])) }; (!u.is_empty()).then(|| Val::Arr(vec![Val::Str(u), Val::Str(if t.is_empty() { "Link".into() } else { t })])) }).collect();
    o.push(("links".into(), Val::Arr(links)));
    let tech = match &e["tech"] { Value::String(t) => crate::typ::split_list(t).into_iter().map(Val::Str).collect(), t => list(t).iter().map(plain).collect() };
    put(&mut o, "tech", Val::Arr(tech));
    o.push(("bullets".into(), Val::Arr(list(&e["bullets"]).iter().map(mark).filter(|b| !b.text().is_empty()).collect())));
    Val::Obj(o)
}

/// What goes into a new resume, already as Typst values.
pub struct Parts { pub name: Val, pub contact: Vec<Val>, pub summary: String, pub lists: Vec<(&'static str, Vec<Val>)>, pub other: Vec<(String, Vec<Val>)> }

/// Fills a template. Sections without content are left out.
pub fn assemble(style: Style, p: Parts, notes: &mut Vec<String>) -> R<String> {
    let mut src = template(style).replace("\r\n", "\n");
    let step = |src: &mut String, t: Target, op: Op| -> R<()> { *src = doc::apply(src, t, &op)?; Ok(()) };
    let at = |src: &str, key: &str| doc::open(src).ok().and_then(|d| d.sections.iter().position(|s| s.key() == key)).map(Target::Sec);
    if !p.name.text().is_empty() { step(&mut src, Target::Header, Op::Set(vec!["name".into()], Some(p.name)))?; }
    if !p.contact.is_empty() { step(&mut src, Target::Header, Op::Set(vec!["contact".into()], Some(Val::Arr(p.contact.chunks(3).map(|r| Val::Arr(r.to_vec())).collect()))))?; }
    for (key, mut v) in p.lists {
        if key == "projects" && style == Style::Cv {
            let mut order: Vec<Val> = vec![];
            for p in &mut v { if !p.has("type") { p.set("type", Val::str("Other")); } let t = p.get("type").unwrap().clone(); if !order.contains(&t) { order.push(t); } }
            if !order.is_empty() { if let Some(t) = at(&src, "projects") { step(&mut src, t, Op::Set(vec!["project_order".into()], Some(Val::Arr(order))))?; } }
        }
        let Some(t) = at(&src, key) else { continue };
        if v.is_empty() { step(&mut src, t, Op::SecRemove)?; continue; }
        if ["experience", "projects"].contains(&key) { for e in &mut v { if !e.has("subtitle") { e.set("subtitle", Val::str("")); } } }
        // The section learns to print several schools, or entries without dates.
        let undated = v.iter().any(|e| !e.has("from"));
        if key == "education" || (["experience", "open_source"].contains(&key) && undated) { step(&mut src, t, Op::SecDates(true))?; }
        step(&mut src, t, Op::Set(vec![], Some(Val::Arr(v))))?;
    }
    match (at(&src, "summary"), p.summary.is_empty()) {
        (Some(t), false) => step(&mut src, t, Op::Set(vec![], Some(Val::Str(p.summary))))?,
        (Some(t), true) => step(&mut src, t, Op::SecRemove)?,
        (None, false) => {
            step(&mut src, Target::Header, Op::SecAdd { kind: Type::Text, title: "Summary".into(), index: 1, data: Some(Val::Str(p.summary)) })?;
            if let Some(t) = at(&src, "summary") { step(&mut src, t, Op::SecHide)?; notes.push("The SDE style has no summary, so yours is kept hidden".into()); }
        }
        _ => {}
    }
    for (title, b) in p.other {
        if title.is_empty() || b.is_empty() { continue; }
        let n = doc::open(&src)?.sections.len();
        step(&mut src, Target::Header, Op::SecAdd { kind: Type::Bullets, title, index: n, data: Some(Val::Arr(b)) })?;
    }
    Ok(src)
}

/// Builds a resume in one of the two styles. Also reports what needed a decision.
pub fn from_json(j: &Value, style: Style) -> R<(String, Vec<String>)> {
    let mut notes = vec![];
    // AI tools do not always keep to the field names they were given.
    let first = |c: &Value, keys: &[&str]| keys.iter().map(|k| s(&c[*k])).find(|t| !t.is_empty()).unwrap_or_default();
    let rows = match &j["contact"] { Value::Object(m) if !m.contains_key("label") && !m.contains_key("href") => m.values().flat_map(list).collect(), v => list(v) };
    let contact: Vec<Val> = rows.iter().filter_map(|c| {
        let (l, h) = if c.is_string() { (s(c), String::new()) } else { (first(c, &["label", "text", "name", "value"]), first(c, &["href", "url", "link"])) };
        let l = if l.is_empty() { h.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("mailto:").trim_start_matches("tel:").trim_end_matches('/').to_string() } else { l };
        let h = if !h.is_empty() { h } else if l.contains('@') { format!("mailto:{l}") } else if l.starts_with('+') { format!("tel:{}", l.replace([' ', '-', '(', ')'], "")) } else if l.contains('.') { format!("https://{l}") } else { return None };
        Some(Val::Obj(vec![("label".into(), Val::Str(l)), ("href".into(), Val::Str(h))]))
    }).collect();
    if contact.is_empty() { notes.push("No contact details were found. Replace the sample ones under Name and contact".into()); }
    let entries = |k: &str| list(&j[k]).iter().map(entry).collect::<Vec<_>>();
    let marks = |k: &str| list(&j[k]).iter().map(mark).filter(|v| !v.text().is_empty()).collect::<Vec<_>>();
    let education: Vec<Val> = list(&j["education"]).iter().map(|e| Val::Obj(vec![("institution".into(), plain(&e["institution"])), ("from".into(), date(&e["from"]).unwrap_or(Val::from_date(1, doc::year()))), ("to".into(), date(&e["to"]).or(date(&e["from"])).unwrap_or(Val::from_date(1, doc::year()))), ("degree".into(), plain(&e["degree"])), ("score".into(), plain(&e["score"]))])).collect();
    if list(&j["education"]).iter().any(|e| date(&e["from"]).is_none() || date(&e["to"]).is_none()) { notes.push("Check the education dates: some were missing".to_string()); }
    let positions: Vec<Val> = list(&j["positions"]).iter().map(|p| { let mut o = vec![]; put(&mut o, "text", if p.is_string() { mark(p) } else { mark(&p["text"]) }); put(&mut o, "href", plain(&p["href"])); if o.len() > 1 { o.push(("label".into(), if s(&p["label"]).is_empty() { Val::str("Link") } else { plain(&p["label"]) })); } Val::Obj(o) }).filter(|p| p.has("text")).collect();
    let skills: Vec<Val> = match &j["skills"] { Value::Object(m) => m.iter().map(|(k, v)| (Val::str(k), v.clone())).collect::<Vec<_>>(), v => list(v).iter().map(|x| (plain(&x["category"]), x["items"].clone())).collect() }
        .into_iter().map(|(c, i)| Val::Obj(vec![("category".into(), c), ("items".into(), Val::Arr(match &i { Value::String(t) => crate::typ::split_list(t).into_iter().map(Val::Str).collect(), i => list(i).iter().map(plain).collect() }))])).collect();
    let lists = vec![("highlights", marks("highlights")), ("education", education), ("experience", entries("experience")), ("open_source", entries("open_source")), ("projects", entries("projects")), ("achievements", marks("achievements")), ("positions", positions), ("skills", skills)];
    let other = list(&j["other"]).iter().map(|o| (s(&o["title"]), list(&o["bullets"]).iter().map(mark).filter(|v| !v.text().is_empty()).collect())).collect();
    let src = assemble(style, Parts { name: plain(&j["name"]), contact, summary: safe(&s(&j["summary"])), lists, other }, &mut notes)?;
    if src.contains("UNREADABLE") { notes.push("Some parts of the old resume were unreadable. Search for UNREADABLE and fill them in".into()); }
    doc::open(&src)?;
    Ok((src, notes))
}

/// The open resume in the same shape, for prompts that start from it.
pub fn to_json(d: &Doc) -> Value {
    fn unsafe_(t: &str) -> String { let mut o = String::new(); let mut e = false; for c in t.chars() { if c == '\\' && !e { e = true; } else { o.push(c); e = false; } } o }
    fn val(v: &Val) -> Value { match v { Val::Str(s) => json!(unsafe_(s)), Val::Bool(b) => json!(b), Val::Num(n) => json!(n), Val::Arr(a) => Value::Array(a.iter().map(val).collect()), Val::Obj(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), val(v))).collect()), Val::Null | Val::Raw(_) => Value::Null } }
    let when = |v: Option<&Val>| v.and_then(Val::date).map(|(m, y)| json!(format!("{y}-{m:02}")));
    let ent = |e: &Val| { let mut m = Map::new(); for (k, v) in e.obj() { match k.as_str() { "from" | "to" => { m.insert(k.clone(), when(Some(v)).unwrap_or(Value::Null)); } "links" => { m.insert(k.clone(), v.arr().iter().filter_map(|l| if let [u, t] = l.arr() { Some(json!({ "label": crate::latex::name_of(t.text()), "href": u.text() })) } else { None }).collect()); } "visible" => {} _ => { m.insert(k.clone(), val(v)); } } } Value::Object(m) };
    let mut out = Map::new();
    if let Some(h) = &d.header {
        out.insert("name".into(), h.data.get("name").map_or(Value::Null, val));
        let c = h.data.get("contact").map_or(&[][..], Val::arr);
        out.insert("contact".into(), c.iter().flat_map(|r| if r.is_arr() { r.arr().to_vec() } else { vec![r.clone()] }).map(|c| json!({ "label": c.get("label").map_or("", Val::text), "href": c.get("href").map_or("", Val::text) })).collect());
    }
    for s in d.sections.iter().filter(|s| !s.hidden && !s.loose) {
        let name = format!("{} {}", s.key(), s.name()).to_lowercase();
        let (key, v): (&str, Vec<Value>) = match s.kind {
            Type::Text => { out.insert("summary".into(), val(&s.data)); continue; }
            Type::Tags => ("highlights", s.data.arr().iter().map(val).collect()),
            Type::Education => ("education", if s.data.is_arr() { s.data.arr().to_vec() } else { vec![s.data.clone()] }.iter().map(|e| { let mut m = ent(e); if let Some(g) = e.get("gpa") { m["score"] = val(g); if let Some(o) = m.as_object_mut() { o.remove("gpa"); } } m }).collect()),
            Type::Skills => ("skills", s.data.arr().iter().map(val).collect()),
            Type::Positions => ("positions", s.data.arr().iter().map(|p| if p.is_obj() { ent(p) } else { json!({ "text": val(p) }) }).collect()),
            Type::Entries => (if name.contains("project") { "projects" } else if name.contains("open") { "open_source" } else { "experience" }, s.data.arr().iter().filter(|e| printed(e)).map(|e| { let mut m = ent(e); if let (Some(g), None) = (&s.group, e.get("type")) { m["type"] = json!(g); } m }).collect()),
            Type::Bullets if name.contains("achiev") => ("achievements", s.data.arr().iter().map(val).collect()),
            Type::Bullets => ("other", vec![json!({ "title": s.name(), "bullets": s.data.arr().iter().map(val).collect::<Vec<_>>() })]),
            Type::Other => continue,
        };
        if let Value::Array(a) = out.entry(key).or_insert_with(|| json!([])) { a.extend(v); }
    }
    Value::Object(out)
}
/// The text to copy for a prompt, with the open resume filled in where it asks for it.
pub fn fill(text: &str, d: &Doc) -> String { if text.contains("{RESUME}") { text.replace("{RESUME}", &serde_json::to_string_pretty(&to_json(d)).unwrap_or_default()) } else { text.into() } }
