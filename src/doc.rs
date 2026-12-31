// Document model for the two resume styles:
//   renderer – "#let resume_data = (…)" + "#let render(data) = {…}"
//   inline   – direct "#section(…)[…]" / "#subsection(…)" calls (Elbert style)
// The .typ source is always the source of truth. Every edit returns new source.
use crate::typ::*;
use fancy_regex::{Captures, Regex};

#[macro_export]
macro_rules! re {
    ($s:expr) => {{
        static X: std::sync::OnceLock<fancy_regex::Regex> = std::sync::OnceLock::new();
        X.get_or_init(|| fancy_regex::Regex::new($s).unwrap())
    }};
}
pub fn hit(r: &Regex, t: &str) -> bool { r.is_match(t).unwrap_or(false) }
pub fn cap<'a>(r: &Regex, t: &'a str) -> Option<Captures<'a>> { r.captures(t).ok().flatten() }
pub fn cap1(r: &Regex, t: &str) -> Option<String> { cap(r, t)?.get(1).map(|m| m.as_str().to_string()) }

const TAG_SEP: &str = "#h(1.5pt)•#h(1.5pt)";
const TABLE_HEAD: &str = "row-gutter: (-2.5pt),\ncolumns: (auto, auto),\nalign: (horizon, left),\nstroke: (x: none, y: none),";
const PARK: &str = "//|";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Format { Renderer, Inline, Plain }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Type { Text, Bullets, Tags, Entries, Education, Skills, Positions, Other }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Contact { Item, Pill, Accent, Plain }

#[derive(Clone, Default, Debug)]
pub struct Look {
    pub func: Option<String>, pub gap_entry: Option<String>, pub gap_end: Option<String>, pub gap_top: Option<String>,
    pub gap_edu: Option<String>, pub table_head: Option<String>, pub sep: Option<String>, pub parbreak: bool,
    /// Dates are kept in the file but not printed.
    pub no_dates: bool,
}
#[derive(Clone, Debug)]
pub struct Section {
    pub key: Option<String>, pub label: String, pub title: Option<String>, pub kind: Type, pub data: Val,
    pub hidden: bool, pub grouped: bool, pub order: Vec<String>, pub group: Option<String>, pub loose: bool, marked: bool,
    /// Print the title and its line.
    pub heading: bool,
    pub look: Look, pub span: (usize, usize), pub code: (usize, usize), live: String,
}
impl Section {
    fn new(kind: Type, data: Val, look: Look) -> Section {
        Section { key: None, label: String::new(), title: None, kind, data, hidden: false, grouped: false, order: vec![], group: None, loose: false,
            marked: false, heading: true, look, span: (0, 0), code: (0, 0), live: String::new() }
    }
    pub fn key(&self) -> &str { self.key.as_deref().unwrap_or("") }
    pub fn name(&self) -> &str { self.title.as_deref().unwrap_or(&self.label) }
    /// The entries that are printed; the others stay in the file as a stash.
    pub fn printed(&self) -> usize { self.data.arr().iter().filter(|e| printed(e)).count() }
    /// The headings a grouped section prints, in order.
    pub fn kinds(&self) -> Vec<String> {
        let mut present: Vec<String> = vec![];
        for e in self.data.arr().iter().filter(|e| printed(e)) { let k = kind_of(e); if !present.contains(&k) { present.push(k); } }
        let mut out: Vec<String> = self.order.iter().filter(|k| present.contains(k)).cloned().collect();
        out.extend(present.into_iter().filter(|k| !self.order.contains(k)));
        out
    }
}
pub fn printed(e: &Val) -> bool { e.get("visible") != Some(&Val::Bool(false)) }
pub fn kind_of(e: &Val) -> String { e.get("type").and_then(Val::as_str).unwrap_or("Other").to_string() }

#[derive(Clone, Debug)]
pub struct Header { pub data: Val, pub style: Contact, pub span: (usize, usize) }
#[derive(Clone, Debug)]
pub struct Param { pub name: String, pub named: bool }
#[derive(Clone, Debug)]
pub struct Sig { pub name: String, pub body: String, pub params: Vec<Param> }
#[derive(Clone, Debug)]
pub struct Sigs(pub Vec<Sig>);
impl Sigs { pub fn get(&self, n: &str) -> Option<&Sig> { self.0.iter().find(|s| s.name == n) } }

#[derive(Clone, Debug)]
struct DataBlock { var: String, node: Node, s: usize, e: usize, render_s: usize, render_close: usize, values: Val }
#[derive(Clone, Debug)]
pub struct Doc {
    pub format: Format, pub sections: Vec<Section>, pub header: Option<Header>, pub sigs: Sigs,
    data: Option<DataBlock>, notes: Vec<(usize, usize)>, parked: String, preamble_end: usize,
}
impl Doc {
    fn root(&self) -> &Node { &self.data.as_ref().unwrap().node }
    /// Source range of name + contact when they are neighbours in the data block.
    pub fn header_range(&self) -> Option<(usize, usize)> {
        let it = self.data.as_ref()?.node.items();
        let (i, j) = (it.iter().position(|a| a.name.as_deref() == Some("name"))?, it.iter().position(|a| a.name.as_deref() == Some("contact"))?);
        (i.abs_diff(j) == 1).then(|| (it[i.min(j)].s, it[i.max(j)].e))
    }
}

pub fn slug(s: &str) -> String {
    let mut o = String::new();
    for c in s.to_lowercase().chars() { if c.is_ascii_alphanumeric() { o.push(c) } else if !o.ends_with('_') { o.push('_') } }
    let o = o.trim_matches('_');
    if o.is_empty() { "section".into() } else if o.as_bytes()[0].is_ascii_digit() { format!("s{o}") } else { o.into() }
}
fn lead(l: &str) -> usize { l.len() - l.trim_start_matches([' ', '\t']).len() }
fn dedent(t: &str) -> String {
    let t = re!(r"^\s*\n").replace(t, "").trim_end().to_string();
    let m = t.split('\n').filter(|l| !l.trim().is_empty()).map(lead).min().unwrap_or(0);
    t.split('\n').map(|l| l.get(m..).unwrap_or("").trim_end()).collect::<Vec<_>>().join("\n")
}
fn map_lines(t: &str, f: impl Fn(&str) -> String) -> String { t.split('\n').map(f).collect::<Vec<_>>().join("\n") }
fn indent(t: &str, ind: &str) -> String { map_lines(t, |l| if l.trim().is_empty() { l.into() } else { format!("{ind}{l}") }) }
fn banner(t: &str) -> String { let b = format!("// {}", "=".repeat(60)); format!("{b}\n//  {t}\n{b}\n") }
fn splice(src: &str, s: usize, e: usize, t: &str) -> String { format!("{}{t}{}", &src[..s], &src[e..]) }
fn starts(src: &str, i: usize, p: &str) -> bool { src.as_bytes()[i.min(src.len())..].starts_with(p.as_bytes()) }
fn char_len(src: &str, i: usize) -> usize { src[i..].chars().next().map_or(1, char::len_utf8) }

// ───────── helper-function signatures ─────────

pub fn signatures(src: &str) -> Sigs {
    let mut out: Vec<Sig> = vec![];
    for m in re!(r"(?m)^#let\s+([\w-]+)\(").captures_iter(src).flatten() {
        let one = || -> R<Sig> {
            let (a, e) = args(src, m.get(0).unwrap().end() - 1)?;
            let eq = src[skip_trivia(src, e)..].find('=').ok_or("no body")? + skip_trivia(src, e);
            let b = skip_trivia(src, eq + 1);
            let end = if matches!(src.as_bytes().get(b), Some(b'(' | b'{')) { skip_code(src, b)? } else { src[b..].find('\n').map_or(src.len(), |n| n + b) };
            Ok(Sig { name: m[1].into(), body: src[b..end].into(), params: a.iter().map(|a| Param { name: a.name.clone().unwrap_or_else(|| src[a.node.s..a.node.e].into()), named: a.name.is_some() }).collect() })
        };
        if let Ok(s) = one() { out.retain(|x| x.name != s.name); out.push(s); }
    }
    Sigs(out)
}
/// The data field a helper parameter is filled from.
pub fn field_of(p: &str) -> &str { if p == "kind" { "type" } else { p } }
fn is_entry(s: &Sig) -> bool { let h = |n: &str| s.params.iter().any(|p| p.name == n); s.name.ends_with("subsection") && h("title") && (h("from") || h("tech") || h("subtitle")) }
fn pick_entry_fn(sigs: &Sigs, key: &str) -> Option<String> {
    let names: Vec<&str> = sigs.0.iter().filter(|s| is_entry(s)).map(|s| s.name.as_str()).collect();
    let exp = |n: &str| n.starts_with("exp") || n == "subsection";
    let pref = |n: &str| if key.contains("project") { n.starts_with("proj") } else if key.contains("open") { n.starts_with("open") } else { exp(n) };
    names.iter().find(|n| pref(n)).or_else(|| names.iter().find(|n| exp(n))).or(names.first()).map(|n| n.to_string())
}

// ───────── opening ─────────

pub fn open(src: &str) -> R<Doc> {
    if let Some(d) = open_renderer(src)? { return Ok(d); }
    if hit(re!(r"(?m)^#section\("), src) { return open_inline(src); }
    Ok(Doc { format: Format::Plain, sections: vec![], header: None, sigs: Sigs(vec![]), data: None, notes: vec![], parked: String::new(), preamble_end: 0 })
}

fn type_of(v: &Val, chunk: &str) -> Type {
    match v {
        Val::Str(_) => Type::Text,
        Val::Obj(_) => if v.has("institution") { Type::Education } else { Type::Other },
        Val::Arr(a) => {
            if a.iter().all(|x| x.as_str().is_some()) { return if chunk.contains("tagline(") || chunk.contains(".join(") && !chunk.contains("pos_item") { Type::Tags } else { Type::Bullets }; }
            let has = |k| a.iter().any(|x| x.has(k));
            if has("institution") { Type::Education } else if has("category") { Type::Skills } else if has("bullets") { Type::Entries } else if has("text") { Type::Positions } else { Type::Other }
        }
        _ => Type::Other,
    }
}

fn open_renderer(src: &str) -> R<Option<Doc>> {
    let mut data = None;
    for m in re!(r"(?m)^#let\s+([\w-]+)\s*=\s*(?=\()").captures_iter(src).flatten() {
        let node = parse_expr(src, m.get(0).unwrap().end())?;
        if node.is_dict() && node.items().iter().any(|a| a.name.as_deref() == Some("name")) { data = Some((m[1].to_string(), node, m.get(0).unwrap().start())); break; }
    }
    let rm = re!(r"(?m)^#let\s+render\s*\(\s*data\s*\)\s*=\s*\{").find(src).ok().flatten();
    let (Some((var, node, s)), Some(rm)) = (data, rm) else { return Ok(None) };
    let open = rm.end() - 1;
    let close = skip_code(src, open)? - 1;
    let values = value(src, &node);
    let marks: Vec<(usize, String)> = re!(r"(?m)^[ \t]*(?:// )?// — (.+?) —.*$").captures_iter(&src[open..close]).flatten().map(|m| (open + m.get(0).unwrap().start(), m[1].to_string())).collect();
    let (mut sections, mut header) = (vec![], None);
    for (i, (ms, mlabel)) in marks.iter().enumerate() {
        let text = src[*ms..marks.get(i + 1).map_or(close, |m| m.0)].trim_end();
        let span = (*ms, ms + text.len());
        let mut full = text.split('\n').filter(|l| !l.trim().is_empty()).peekable();
        let hidden = full.clone().count() > 1 && full.all(|l| l.trim().starts_with("//"));
        let live = if hidden { re!(r"(?m)^([ \t]*)// ?").replace_all(text, "$1").into_owned() } else { text.to_string() };
        if live.contains("titlesection(") {
            let get = |k: &str, d| values.get(k).cloned().unwrap_or(d);
            header = Some(Header { data: Val::Obj(vec![("name".into(), get("name", Val::str(""))), ("contact".into(), get("contact", Val::Arr(vec![])))]), style: contact_style(&live), span });
            continue;
        }
        let key = cap1(re!(r"\bdata\.(?!at\b)([\w-]+)"), &live);
        let title = cap1(re!(r#"section\(\s*title:\s*("(?:[^"\\]|\\.)*")\s*(?:,\s*heading:\s*\w+\s*)?\)"#), &live).and_then(|t| parse_prefix(&t, 0)).and_then(|n| n.str().map(String::from));
        let grouped = live.contains("for kind in");
        let found = key.as_ref().and_then(|k| values.obj().iter().find(|(n, _)| n == k)).map(|x| x.1.clone());
        let mut kind = found.as_ref().map_or(Type::Other, |v| type_of(v, &live));
        if kind == Type::Bullets && live.contains("pos_item") { kind = Type::Positions; }
        let mut sec = Section::new(kind, found.unwrap_or(Val::Null), look_from_chunk(&live));
        sec.label = re!(r"\s*\(.*\)$").replace(mlabel, "").into_owned();
        sec.hidden = hidden; sec.grouped = grouped; sec.loose = title.is_none() && !grouped; sec.title = title;
        if grouped { sec.order = values.get("project_order").map(|o| o.arr().iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(); }
        sec.span = key.as_ref().and_then(|k| node.items().iter().find(|a| a.name.as_ref() == Some(k))).map_or(span, |a| (a.s, a.e));
        sec.heading = !hit(re!(r"section\([^\n\[]*heading: false"), &live);
        sec.code = span; sec.key = key; sec.live = live;
        sections.push(sec);
    }
    let e = node.e;
    Ok(Some(Doc { format: Format::Renderer, sections, header, sigs: signatures(src), notes: vec![], parked: String::new(), preamble_end: 0,
        data: Some(DataBlock { var, node, s, e, render_s: rm.start(), render_close: close, values }) }))
}

fn look_from_chunk(t: &str) -> Look {
    Look {
        func: cap1(re!(r"\b([\w-]*subsection)\("), t),
        gap_entry: cap1(re!(r"for bullet in[^\[]*\[[\s\S]*?\n\s*\]\s*v\(([^)]+)\)"), t),
        gap_end: cap1(re!(r"\}\s*#v\(([^)]+)\)"), t),
        gap_top: cap1(re!(r"#v\(([^)]+)\)\s*#table\("), t),
        gap_edu: cap1(re!(r"if i < edu\.len\(\) - 1 \{ v\(([^)]+)\)"), t),
        table_head: cap1(re!(r"#table\(([\s\S]*?)\.\.data\."), t).map(|m| dedent(&format!("\n{m}"))),
        sep: cap1(re!(r"\.join\(\[\s*([\s\S]*?)\s*\]\)"), t),
        parbreak: t.contains("parbreak()"), no_dates: t.contains("dates: false") || t.contains("if false { format("),
    }
}
fn contact_style(t: &str) -> Contact {
    if t.contains("contact_item(") { Contact::Item } else if t.contains("aboutpill(") { Contact::Pill } else if t.contains("text(fill: accent") { Contact::Accent } else { Contact::Plain }
}

// ───────── inline format ─────────

fn unhide(t: &str) -> String { re!(r"(?m)^[ \t]*//~ ?").replace_all(t, "").into_owned() }
#[derive(Clone, Default)]
struct Mark { label: String, key: Option<String>, group: Option<String>, positions: bool }
fn read_mark(line: &str) -> Option<Mark> {
    let m = cap(re!(r"^// — (.+?) —(?:[ \t]*(\{.*\}))?[ \t]*$"), line)?;
    let j: serde_json::Value = m.get(2).and_then(|t| serde_json::from_str(t.as_str()).ok()).unwrap_or_default();
    let s = |k: &str| j[k].as_str().map(String::from);
    Some(Mark { label: m[1].into(), key: s("key"), group: s("group"), positions: j["type"] == "positions" })
}

fn open_inline(src: &str) -> R<Doc> {
    let mut d = Doc { format: Format::Inline, sections: vec![], header: None, sigs: signatures(src), data: None, notes: vec![], parked: String::new(), preamble_end: 0 };
    let (mut i, mut body, mut pre_end) = (0, false, 0);
    let mut mark: Option<(usize, Mark)> = None;
    let line_end = |p: usize| src[p..].find('\n').map_or(src.len(), |n| n + p);
    let next_line = |p: usize| src.len().min(line_end(p) + 1);
    let loose_key = |d: &Doc| format!("block_{}", d.sections.iter().filter(|s| s.loose).count() + 1);
    while i < src.len() {
        if src[i..].starts_with(char::is_whitespace) { i += char_len(src, i); continue; }
        if starts(src, i, PARK) {
            while starts(src, i, PARK) {
                let n = next_line(i);
                d.parked += src[i + 3..n].strip_prefix(' ').unwrap_or(&src[i + 3..n]);
                i = n;
            }
            continue;
        }
        if starts(src, i, "//~") {
            // One hidden block: its marker line up to the next hidden marker.
            let s = i;
            loop { i = next_line(i); if !starts(src, i, "//~") || starts(src, i, "//~ // — ") || starts(src, i, "//~// — ") { break; } }
            let text = src[s..i].trim_end();
            let live = unhide(text);
            let mk = read_mark(live.split('\n').next().unwrap_or(""));
            let span = (s, s + text.len());
            if let Some(at) = live.find("#section(") { add_inline(&mut d, &live, at, mk, span, true)?; }
            else if let Some(mk) = mk {
                let mut sec = Section::new(Type::Text, Val::str(live.split_once('\n').map_or("", |x| x.1)), Look::default());
                sec.key = Some(mk.key.unwrap_or_else(|| loose_key(&d))); sec.label = mk.label;
                (sec.loose, sec.marked, sec.hidden, sec.span, sec.code) = (true, true, true, span, span);
                d.sections.push(sec);
            }
            body = true; mark = None;
            continue;
        }
        if starts(src, i, "//") || starts(src, i, "/*") {
            let s = i;
            i = if starts(src, i, "//") { line_end(i) } else { skip_trivia(src, i) };
            mark = read_mark(&src[s..i]).map(|m| (s, m));
            if mark.is_none() && body { d.notes.push((s, i)); }
            continue;
        }
        let word: &str = if src.as_bytes()[i] == b'#' { let r = &src[i + 1..]; &r[..r.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-')).unwrap_or(r.len())] } else { "" };
        if !body && ["let", "set", "show", "import"].contains(&word) {
            i = line_end(skip_hash(src, i)?);
            pre_end = i;
            continue;
        }
        let s = mark.as_ref().map_or(i, |m| m.0);
        if !body {
            body = true; d.preamble_end = pre_end;
            if !src[pre_end..s].trim().is_empty() { d.notes.push((pre_end, s)); }
        }
        let mk = mark.take().map(|m| m.1);
        if word == "titlesection" {
            let e = skip_hash(src, i)?;
            d.header = Some(inline_header(src, i, (s, e)));
            i = e;
        } else if word == "section" {
            let e = skip_hash(src, i)?;
            add_inline(&mut d, src, i, mk, (s, e), false)?;
            i = e;
        } else {
            let mut e = i;
            while e < src.len() && !(starts(src, e, "#section(") || starts(src, e, "#titlesection(")) && !(e > 0 && src.as_bytes()[e - 1] == b'\n' && starts(src, e, "//")) {
                e = match src.as_bytes()[e] { b'#' => skip_hash(src, e)?, b'[' => skip_content(src, e)?, _ => e + char_len(src, e) };
            }
            let text = src[i..e].trim_end();
            e = i + text.len();
            let mut sec = Section::new(Type::Text, Val::str(dedent(&format!("\n{}", &src[line_start(src, i)..e]))), Look::default());
            sec.key = Some(mk.as_ref().and_then(|m| m.key.clone()).unwrap_or_else(|| loose_key(&d)));
            sec.marked = mk.is_some();
            sec.label = mk.map_or_else(|| if text.starts_with("#pagebreak") { "Page break".into() } else { "Loose text".into() }, |m| m.label);
            (sec.loose, sec.span, sec.code) = (true, (s, e), (s, e));
            d.sections.push(sec);
            i = e.max(i + 1);
        }
    }
    Ok(d)
}

fn inline_header(src: &str, at: usize, span: (usize, usize)) -> Header {
    fn item(src: &str, n: &Node) -> Val {
        let raw = || Val::Raw(src[n.s..n.e].into());
        if let Some(s) = n.str() { return Val::Obj(vec![("label".into(), Val::str(s))]); }
        let Some((f, a)) = n.call() else { return raw() };
        match f {
            "contact_item" if !a.is_empty() => value(src, &a[0].node),
            "link" if a.len() == 2 => {
                let l = &a[1].node;
                let lab = l.str().or_else(|| l.call().and_then(|(_, a)| a.iter().find_map(|x| x.node.str())));
                match (a[0].node.str(), lab) { (Some(h), Some(l)) => Val::Obj(vec![("label".into(), Val::str(l)), ("href".into(), Val::str(h))]), _ => raw() }
            }
            "aboutpill" if !a.is_empty() => {
                let mut o = item(src, &a[0].node);
                if let Some((_, ic)) = a.get(1).and_then(|x| x.node.call()) {
                    if let Some(name) = ic.first().and_then(|x| x.node.str()) {
                        o.set("icon", Val::str(name));
                        if ic.iter().any(|x| x.name.as_deref() == Some("solid") && matches!(&x.node.kind, Kind::Const(c) if c == "true")) { o.set("solid", Val::Bool(true)); }
                    }
                }
                o
            }
            _ => raw(),
        }
    }
    let call = parse_prefix(src, at + 1);
    let a = call.as_ref().and_then(|c| c.call()).map_or(&[][..], |c| c.1);
    let mut contact = vec![];
    if let Some(list) = a.get(1).and_then(|x| x.node.call()).and_then(|(_, x)| x.first()).filter(|l| l.node.is_arr()) {
        for x in list.node.items() { contact.push(if x.node.is_arr() { Val::Arr(x.node.items().iter().map(|y| item(src, &y.node)).collect()) } else { item(src, &x.node) }); }
    }
    let name = a.first().and_then(|x| x.node.str()).unwrap_or("");
    Header { data: Val::Obj(vec![("name".into(), Val::str(name)), ("contact".into(), Val::Arr(contact))]), style: contact_style(&src[span.0..span.1]), span }
}

fn add_inline(d: &mut Doc, src: &str, at: usize, mark: Option<Mark>, span: (usize, usize), hidden: bool) -> R<()> {
    let (a, e) = args(src, at + "#section".len())?;
    let title = a.iter().find(|a| a.name.as_deref() == Some("title")).and_then(|a| a.node.str()).unwrap_or("Section").to_string();
    let inner = if starts(src, e, "[") { &src[e + 1..skip_content(src, e)? - 1] } else { "" };
    let (kind, data, look) = parse_body(inner, &d.sigs);
    let mut sec = Section::new(kind, data, look);
    let mk = mark.clone().unwrap_or_default();
    sec.label = mark.map_or_else(|| title.clone(), |m| m.label);
    sec.key = Some(mk.key.unwrap_or_else(|| slug(&title)));
    (sec.title, sec.hidden, sec.span, sec.code, sec.group) = (Some(title), hidden, span, span, mk.group);
    sec.heading = !a.iter().any(|a| a.name.as_deref() == Some("heading") && matches!(&a.node.kind, Kind::Const(c) if c == "false"));
    if mk.positions && sec.kind == Type::Bullets {
        sec.kind = Type::Positions;
        sec.data = Val::Arr(sec.data.arr().iter().map(|t| Val::Obj(vec![("text".into(), t.clone())])).collect());
    }
    d.sections.push(sec);
    Ok(())
}

fn is_item(l: &str) -> bool { l.trim_start_matches([' ', '\t']).starts_with("- ") }
/// Reads "- item" lines from `i`; returns the items and the first line after them.
fn read_list(lines: &[&str], mut i: usize) -> (Vec<Val>, usize) {
    let (mut out, base) = (vec![], lead(lines[i]));
    while i < lines.len() {
        if is_item(lines[i]) && lead(lines[i]) == base {
            let mut t = lines[i].trim_start_matches([' ', '\t'])[2..].trim_end().to_string();
            i += 1;
            while i < lines.len() && !lines[i].trim().is_empty() && lead(lines[i]) > base { t = t + "\n" + lines[i].trim(); i += 1; }
            out.push(Val::Str(t));
        } else if lines[i].trim().is_empty() && lines.get(i + 1).is_some_and(|l| is_item(l)) { i += 1; } else { break; }
    }
    (out, i)
}

type Body = (Type, Val, Look);
fn parse_body(inner: &str, sigs: &Sigs) -> Body {
    let t = dedent(inner);
    if t.is_empty() { return (Type::Text, Val::Str(t), Look::default()); }
    try_table(&t).or_else(|| try_entries(&t, sigs)).or_else(|| try_bullets(&t)).or_else(|| try_education(&t)).or_else(|| try_tags(&t)).unwrap_or((Type::Text, Val::Str(t), Look::default()))
}
fn try_table(t: &str) -> Option<Body> {
    let m = cap(re!(r"^(?:#v\(([^)]+)\)\s*)?#table\("), t)?;
    let at = m.get(0)?.end();
    let (a, e) = args(t, at - 1).ok()?;
    let rows: Vec<&Arg> = a.iter().filter(|a| a.spread).collect();
    if !t[e..].trim().is_empty() || rows.is_empty() { return None; }
    let mut data = vec![];
    for r in &rows {
        let ("skillsection", [c, i]) = r.node.call()? else { return None };
        let (c, i) = (value(t, &c.node), value(t, &i.node));
        if c.as_str().is_none() || !i.is_arr() { return None; }
        data.push(Val::Obj(vec![("category".into(), c), ("items".into(), i)]));
    }
    let head = map_lines(t[at..rows[0].s].trim(), |l| l.trim().into());
    Some((Type::Skills, Val::Arr(data), Look { gap_top: m.get(1).map(|m| m.as_str().into()), table_head: Some(head), ..Default::default() }))
}
fn try_bullets(t: &str) -> Option<Body> {
    let lines: Vec<&str> = t.split('\n').collect();
    if !is_item(lines[0]) { return None; }
    let (out, i) = read_list(&lines, 0);
    if lines[i..].iter().any(|l| !l.trim().is_empty()) { return None; }
    if !out.iter().any(|x| x.text().starts_with("#pos_item(")) { return Some((Type::Bullets, Val::Arr(out), Look::default())); }
    let mut data = vec![];
    for x in &out {
        let s = x.text();
        if !s.starts_with("#pos_item(") { data.push(Val::Obj(vec![("text".into(), x.clone())])); continue; }
        let c = parse_prefix(s, 1)?;
        if !s[c.e..].trim().is_empty() { return None; }
        data.push(value(s, &c.call()?.1.first()?.node));
    }
    Some((Type::Positions, Val::Arr(data), Look::default()))
}
fn try_tags(t: &str) -> Option<Body> {
    if t.trim_start().starts_with("#tagline(") {
        let at = t.find('#')?;
        let c = parse_prefix(t, at + 1)?;
        if !t[c.e..].trim().is_empty() { return None; }
        let items = c.call()?.1.first()?.node.items().iter().map(|a| t[a.node.s..a.node.e].strip_prefix('[').and_then(|x| x.strip_suffix(']')).map(|x| Val::str(x.trim()))).collect::<Option<Vec<_>>>()?;
        return Some((Type::Tags, Val::Arr(items), Look { sep: Some(TAG_SEP.into()), ..Default::default() }));
    }
    if !t.contains(TAG_SEP) || t.contains("\n\n") { return None; }
    Some((Type::Tags, Val::Arr(t.split(TAG_SEP).map(|x| Val::str(x.trim())).collect()), Look { sep: Some(TAG_SEP.into()), ..Default::default() }))
}
fn try_education(mut t: &str) -> Option<Body> {
    let r = re!(r#"^#text\(weight: "bold"\)\[((?:[^\]\\]|\\.)*)\] #h\(1fr\) #(?:if false \{ )?format\(date\((\d+), ?(\d+)\), to: date\((\d+), ?(\d+)\)\)(?: \})? \\\n(.*?) #h\(1fr\) _\*(.*)\*_\s*(?:#v\(([^)]+)\)\s*)?"#);
    let (mut data, mut gap) = (vec![], None);
    let no_dates = t.contains("#if false { format(");
    while !t.is_empty() {
        let m = cap(r, t)?;
        let n = |i: usize| m[i].parse().unwrap_or(0);
        if format!("{}{}{}", &m[1], &m[6], &m[7]).contains(['*', '_', '#', '$', '\\', '`']) { return None; }
        data.push(Val::Obj(vec![("institution".into(), Val::str(&m[1])), ("from".into(), Val::from_date(n(2), n(3))), ("to".into(), Val::from_date(n(4), n(5))), ("degree".into(), Val::str(&m[6])), ("score".into(), Val::str(&m[7]))]));
        if gap.is_none() { gap = m.get(8).map(|g| g.as_str().to_string()); }
        t = &t[m.get(0)?.end()..];
    }
    Some((Type::Education, Val::Arr(data), Look { gap_edu: gap, no_dates, ..Default::default() }))
}
fn date_of(t: &str, n: &Node) -> Val {
    match n.call() { Some(("date", a)) if a.len() == 2 => Val::Arr(a.iter().map(|a| value(t, &a.node)).collect()), _ => value(t, n) }
}
fn try_entries(t: &str, sigs: &Sigs) -> Option<Body> {
    let (mut data, mut gaps, mut func, mut extra, mut parbreak): (Vec<Val>, Vec<Vec<String>>, Option<String>, Option<Val>, bool) = (vec![], vec![], None, None, false);
    let (mut i, mut no_dates) = (0, false);
    loop {
        i += t[i..].len() - t[i..].trim_start().len();
        if i >= t.len() { break; }
        if starts(t, i, "// @data ") {
            let c = parse_prefix(t, i + 9).filter(|c| c.is_dict())?;
            extra = Some(value(t, &c)); i = c.e; continue;
        }
        if starts(t, i, "// @stash ") {
            let c = parse_prefix(t, i + 10).filter(|c| c.is_dict())?;
            let mut e = value(t, &c);
            e.unset("visible"); e.set("visible", Val::Bool(false));
            data.push(e); i = c.e; continue;
        }
        let name = cap1(re!(r"^#([\w-]+)\("), &t[i..])?;
        if name == "v" {
            let e = skip_hash(t, i).ok()?;
            gaps.last_mut()?.push(t[i + 3..e - 1].into()); i = e; continue;
        }
        let sig = sigs.get(&name).filter(|s| is_entry(s))?;
        if func.as_ref().is_some_and(|f| *f != name) { return None; }
        func = Some(name);
        let c = parse_prefix(t, i + 1)?;
        let mut entry = Val::Obj(vec![]);
        let mut pos = sig.params.iter().filter(|p| !p.named);
        for a in c.call()?.1 {
            let f = a.name.clone().or_else(|| pos.next().map(|p| p.name.clone()))?;
            let v = date_of(t, &a.node);
            if f == "dates" { no_dates |= v == Val::Bool(false); continue; }
            if v != Val::Null { entry.set(field_of(&f), v); }
        }
        i = c.e;
        for (k, v) in extra.take().iter().flat_map(|x| x.obj()) { entry.set(k, v.clone()); }
        let mut bullets = vec![];
        let rest = &t[i..];
        let ws = &rest[..rest.len() - rest.trim_start().len()];
        if let Some(nl) = ws.rfind('\n').filter(|_| ws.trim_start_matches([' ', '\t']).starts_with('\n') && is_item(&rest[ws.rfind('\n').unwrap() + 1..])) {
            if hit(re!(r"\n[ \t]*\n"), ws) { parbreak = true; }
            let lines: Vec<&str> = rest[nl + 1..].split('\n').collect();
            let (b, n) = read_list(&lines, 0);
            bullets = b;
            i = t.len() - lines[n..].join("\n").len();
        }
        entry.unset("bullets"); entry.set("bullets", Val::Arr(bullets));
        data.push(entry); gaps.push(vec![]);
    }
    let (first, last) = (gaps.first()?.first().cloned(), gaps.last()?.get(1).cloned());
    let n = gaps.len();
    if gaps.iter().enumerate().any(|(k, g)| g.first() != first.as_ref() || g.len() > if k == n - 1 { 2 } else { 1 }) { return None; }
    Some((Type::Entries, Val::Arr(data), Look { func, gap_entry: first, gap_end: last, parbreak, no_dates, ..Default::default() }))
}

// ───────── emitting inline source ─────────

fn each_contact(contact: &Val, f: impl Fn(&Val) -> String) -> String {
    contact.arr().iter().map(|r| if r.is_arr() { format!("  (\n{}  ),\n", r.arr().iter().map(|c| format!("    {},\n", f(c))).collect::<String>()) } else { format!("  {},\n", f(r)) }).collect()
}
fn emit_inline_header(h: &Header) -> String {
    let one = |c: &Val| -> String {
        if let Val::Raw(r) = c { return r.clone(); }
        if h.style == Contact::Item { return format!("contact_item({})", ser(c, "", "")); }
        let label = q(c.get("label").map_or("", Val::text));
        let lab = if h.style == Contact::Accent { format!("text(fill: accent, {label})") } else { label };
        let l = match c.get("href").map(Val::text).filter(|h| !h.is_empty()) { Some(u) => format!("link({}, {lab})", q(u)), None => lab };
        if h.style != Contact::Pill { return l; }
        format!("aboutpill({l}, fa-icon({}{}))", q(c.get("icon").map_or("link", Val::text)), if c.get("solid") == Some(&Val::Bool(true)) { ", solid: true" } else { "" })
    };
    let none = Val::Arr(vec![]);
    format!("#titlesection({}, aboutsection((\n{})))", q(h.data.get("name").map_or("", Val::text)), each_contact(h.data.get("contact").unwrap_or(&none), one))
}
fn one_line(v: &Val) -> String { re!(r"\n\s*").replace_all(&ser(v, "", ""), " ").replace(", )", ",)") }
fn emit_bullet(t: &str, ind: &str) -> String { format!("{ind}- {}", t.replace('\n', &format!("\n{ind}  "))) }
fn optional_links(s: &Sig) -> bool { s.body.contains("links != none") }

/// The helper copes with entries that have no dates.
fn guarded(s: &Sig) -> bool { s.body.contains("from != none") }
fn title_args(sec: &Section) -> String { format!("title: {}{}", q(sec.title.as_deref().unwrap_or("")), if sec.heading { "" } else { ", heading: false" }) }

fn emit_call(sig: &Sig, e: &Val, no_dates: bool, ind: &str) -> String {
    let (mut used, mut parts) = (vec!["bullets".to_string()], String::new());
    for p in &sig.params {
        let f = field_of(&p.name);
        used.push(f.into());
        let v = match e.get(f) {
            Some(v) => v.clone(),
            None if p.named && !(p.name == "links" && !optional_links(sig)) => continue,
            None if p.name == "from" && guarded(sig) => Val::Null,
            None => match p.name.as_str() { "links" => Val::Arr(vec![]), "from" => Val::from_date(1, year()), _ => Val::str("") },
        };
        let s = if (f == "from" || f == "to") && v.is_arr() { format!("date({})", v.arr().iter().map(|x| ser(x, "", "")).collect::<Vec<_>>().join(", ")) } else { ser(&v, &format!("{ind}  "), f) };
        parts += &if p.named { format!("{ind}  {}: {s},\n", p.name) } else { format!("{ind}  {s},\n") };
    }
    if no_dates { parts += &format!("{ind}  dates: false,\n"); }
    let extra: Vec<_> = e.obj().iter().filter(|(k, _)| !used.contains(k)).cloned().collect();
    let note = if extra.is_empty() { String::new() } else { format!("{ind}// @data {}\n", one_line(&Val::Obj(extra))) };
    format!("{note}{ind}#{}(\n{parts}{ind})", sig.name)
}
fn jstr(s: &str) -> String { serde_json::Value::from(s).to_string() }
fn score(e: &Val) -> &str { e.get("score").or(e.get("gpa")).map_or("", Val::text) }
fn some<T>(o: &Option<T>, f: impl Fn(&T) -> String) -> String { o.as_ref().map(f).unwrap_or_default() }

fn emit_inline(sec: &Section, sigs: &Sigs) -> R<String> {
    let mut meta = format!("{{\"key\":{}", jstr(sec.key()));
    if let Some(g) = &sec.group { meta += &format!(",\"group\":{}", jstr(g)); }
    if sec.kind == Type::Positions { meta += ",\"type\":\"positions\""; }
    let mark = format!("// — {} — {meta}}}", sec.label);
    if sec.loose { return Ok(format!("{mark}\n{}", sec.data.text())); }
    let (l, ind, items) = (&sec.look, "  ", sec.data.arr());
    let join = |f: &dyn Fn(&Val) -> String| items.iter().map(f).collect::<Vec<_>>().join("\n");
    let b = match sec.kind {
        Type::Text => indent(sec.data.text(), ind),
        Type::Tags if sigs.get("tagline").is_some() => format!("{ind}#tagline((\n{}\n{ind}))", items.iter().map(|t| format!("{ind}  [{}],", t.text())).collect::<Vec<_>>().join("\n")),
        Type::Tags => format!("{ind}{}", items.iter().map(Val::text).collect::<Vec<_>>().join(&format!(" {} ", l.sep.as_deref().unwrap_or(TAG_SEP)))),
        Type::Bullets => join(&|t| emit_bullet(t.text(), ind)),
        Type::Positions => join(&|p| emit_bullet(&if p.obj().len() == 1 { p.get("text").map_or("", Val::text).into() } else if let Some(s) = p.as_str() { s.to_string() } else { format!("#pos_item({})", one_line(p)) }, ind)),
        Type::Skills => format!("{}{ind}#table(\n{}\n{}{ind})", some(&l.gap_top, |g| format!("{ind}#v({g})\n")), indent(l.table_head.as_deref().unwrap_or(TABLE_HEAD), "    "),
            items.iter().map(|s| format!("{ind}  ..skillsection({}, {}),\n", ser(s.get("category").unwrap_or(&Val::str("")), "", ""), ser(s.get("items").unwrap_or(&Val::Arr(vec![])), "", "items"))).collect::<String>()),
        Type::Education => {
            let one = std::slice::from_ref(&sec.data);
            let list = if sec.data.is_arr() { items } else { one };
            let d = |e: &Val, k| e.get(k).map_or(String::new(), |v| v.arr().iter().map(|x| ser(x, "", "")).collect::<Vec<_>>().join(", "));
            let t = |e: &Val, k| e.get(k).map_or(String::new(), |v| v.text().to_string());
            list.iter().enumerate().map(|(i, e)| format!("{ind}#text(weight: \"bold\")[{}] #h(1fr) #{}format(date({}), to: date({})){} \\\n{ind}{} #h(1fr) _*{}*_{}", t(e, "institution"), if l.no_dates { "if false { " } else { "" }, d(e, "from"), d(e, "to"), if l.no_dates { " }" } else { "" }, t(e, "degree"), score(e),
                if i + 1 < list.len() { some(&l.gap_edu, |g| format!("\n{ind}#v({g})")) } else { String::new() })).collect::<Vec<_>>().join("\n")
        }
        Type::Entries => {
            let sig = l.func.clone().or_else(|| pick_entry_fn(sigs, sec.key())).and_then(|f| sigs.get(&f)).ok_or("This file has no subsection helper to build entries with")?;
            let b = items.iter().map(|e| {
                if !printed(e) { let mut e = e.clone(); e.unset("visible"); return format!("{ind}// @stash {}", one_line(&e)); }
                let bl = e.get("bullets").map_or(&[][..], Val::arr);
                emit_call(sig, e, l.no_dates, ind) + if l.parbreak && !bl.is_empty() { "\n" } else { "" } + &bl.iter().map(|t| format!("\n{}", emit_bullet(t.text(), ind))).collect::<String>() + &some(&l.gap_entry, |g| format!("\n{ind}#v({g})"))
            }).collect::<Vec<_>>().join("\n\n");
            b + &some(&l.gap_end, |g| format!("\n{ind}#v({g})"))
        }
        Type::Other => return Err(format!("“{}” uses custom code that can't be written inline", sec.label)),
    };
    Ok(format!("{mark}\n#section({})[\n{b}\n]", title_args(sec)))
}
fn hide_inline(t: &str) -> String { map_lines(t, |l| format!("//~ {l}").trim_end().into()) }

// ───────── emitting renderer chunks ─────────

/// Every string inside a value, joined (used to find which helpers its markup calls).
fn all_text(v: &Val) -> String {
    match v { Val::Str(s) => s.clone() + "\n", Val::Arr(a) => a.iter().map(all_text).collect(), _ => String::new() }
}
fn eval_call(v: &str, text: &str, src: &str) -> String {
    let mut names: Vec<String> = vec![];
    if text.contains('#') {
        for m in re!(r"(?m)^#let\s+([\w-]+)").captures_iter(src).flatten() {
            let n = &m[1];
            let id = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            if text.match_indices(n).any(|(i, _)| !id(text[..i].chars().next_back()) && !id(text[i + n.len()..].chars().next())) { names.push(n.into()); }
        }
    }
    if text.contains("fa-icon") { names.push("fa-icon".into()); }
    let mut uniq: Vec<String> = vec![];
    for n in names { if !uniq.contains(&n) && n != "resume_data" && n != "render" { uniq.push(n); } }
    let scope = uniq.iter().map(|n| format!("{}: {n}", if n.contains('-') { q(n) } else { n.clone() })).collect::<Vec<_>>().join(", ");
    format!("eval({v}, mode: \"markup\"{})", if uniq.is_empty() { String::new() } else { format!(", scope: ({scope})") })
}

fn emit_chunk(sec: &Section, sigs: &Sigs, src: &str) -> R<String> {
    let (l, d) = (&sec.look, format!("data.{}", sec.key()));
    let mark = format!("  // — {} —", sec.label);
    let title = title_args(sec);
    let wrap = |b: String| Ok(format!("{mark}\n  section({title})[\n{b}\n  ]"));
    let text = all_text(&sec.data);
    match sec.kind {
        Type::Text if sec.loose => Ok(if sec.data.text().trim() == "#pagebreak()" { format!("{mark}\n  pagebreak()\n  let _ = {d}") } else { format!("{mark}\n  parbreak()\n  {}\n  parbreak()", eval_call(&d, &text, src)) }),
        Type::Text => wrap(format!("    #{}", eval_call(&d, &text, src))),
        Type::Tags if sigs.get("tagline").is_some() => wrap(format!("    #tagline({d}.map(item => {}))", eval_call("item", &text, src))),
        Type::Tags => wrap(format!("    #{d}.map(item => {}).join([ {} ])", eval_call("item", &text, src), l.sep.as_deref().unwrap_or(TAG_SEP))),
        Type::Bullets => wrap(format!("    #for item in {d} [\n      - #{}\n    ]", eval_call("item", &text, src))),
        Type::Positions => wrap(format!("    #for item in {d} [\n      - #pos_item(item)\n    ]")),
        Type::Skills => wrap(format!("{}    #table(\n{}\n      ..{d}.map(s => skillsection(s.category, s.items)).flatten()\n    )", some(&l.gap_top, |g| format!("    #v({g})\n")), indent(l.table_head.as_deref().unwrap_or(TABLE_HEAD), "      "))),
        Type::Education => { let dates = if l.no_dates { "if false { format(date(..e.from), to: date(..e.to)) }" } else { "format(date(..e.from), to: date(..e.to))" }; Ok(format!("{mark}\n  let edu = if type({d}) == dictionary {{ ({d},) }} else {{ {d} }}\n\n  section({title})[
    #for (i, e) in edu.enumerate() {{
      text(weight: \"bold\")[#e.institution]
      h(1fr)
      {dates}
      linebreak()
      e.degree
      h(1fr)
      text(style: \"italic\", weight: \"bold\", e.at(\"score\", default: e.at(\"gpa\", default: \"\")))
      if i < edu.len() - 1 {{ {} }}
    }}\n  ]", l.gap_edu.as_ref().map_or("parbreak()".into(), |g| format!("v({g})")))) }
        Type::Entries => {
            let sig = l.func.clone().or_else(|| pick_entry_fn(sigs, sec.key())).and_then(|f| sigs.get(&f)).ok_or("This file has no subsection helper to build entries with")?;
            let bullets: String = sec.data.arr().iter().filter_map(|e| e.get("bullets")).map(all_text).collect();
            if !sec.grouped { return wrap(format!("    #for entry in {d}.filter(e => e.at(\"visible\", default: true)) {{\n{}\n    }}{}", entry_loop("entry", sig, l, "      ", &bullets, src), some(&l.gap_end, |g| format!("\n    #v({g})")))); }
            Ok(format!("{} (one section per project type) —
  let shown = {d}.filter(p => p.at(\"visible\", default: true))
  let present = shown.map(p => p.at(\"type\", default: \"Other\")).dedup()
  let order = data.at(\"project_order\", default: ())
  let kinds = order.filter(k => k in present) + present.filter(k => k not in order)

  for kind in kinds {{
    let group = shown.filter(p => p.at(\"type\", default: \"Other\") == kind)

    section(title: kind + \" Projects\"{})[
      #for proj in group {{
{}
      }}{}
    ]
  }}", mark.strip_suffix(" —").unwrap_or(&mark), if sec.heading { "" } else { ", heading: false" }, entry_loop("proj", sig, l, "        ", &bullets, src), some(&l.gap_end, |g| format!("\n      #v({g})"))))
        }
        Type::Other => Err(format!("Cannot build “{}”: it uses custom code", sec.label)),
    }
}
fn entry_loop(v: &str, sig: &Sig, l: &Look, ind: &str, bullets: &str, src: &str) -> String {
    let a: String = sig.params.iter().filter(|p| p.name != "dates").map(|p| {
        let f = field_of(&p.name);
        let x = match (f, p.named) {
            ("from", false) if guarded(sig) => format!("if \"from\" in {v} {{ date(..{v}.from) }} else {{ none }}"),
            ("from", false) => format!("date(..{v}.from)"),
            ("from" | "to", _) => format!("{}: if \"{f}\" in {v} {{ date(..{v}.{f}) }} else {{ none }}", p.name),
            (_, false) => format!("{v}.at(\"{f}\", default: \"\")"),
            _ => format!("{}: {v}.at(\"{f}\", default: {})", p.name, if f == "links" && !optional_links(sig) { "()" } else { "none" }),
        };
        format!("{ind}  {x},\n")
    }).collect();
    let a = if l.no_dates { format!("{a}{ind}  dates: false,\n") } else { a };
    format!("{ind}{}(\n{a}{ind})\n{}{ind}for bullet in {v}.bullets [\n{ind}  - #{}\n{ind}]{}", sig.name, if l.parbreak { format!("{ind}parbreak()\n") } else { String::new() }, eval_call("bullet", bullets, src),
        match &l.gap_entry { Some(g) => format!("\n{ind}v({g})"), None if l.parbreak => format!("\n{ind}parbreak()"), None => String::new() })
}
fn emit_header_chunk(h: &Header) -> String {
    let it = match h.style {
        Contact::Item => "contact_item(c)", Contact::Accent => "link(c.href, text(fill: accent, c.label))", Contact::Plain => "if \"href\" in c { link(c.href, c.label) } else { c.label }",
        Contact::Pill => "aboutpill(
        if c.at(\"href\", default: none) != none {
          link(c.href, c.label)
        } else {
          c.label
        },
        fa-icon(c.icon, solid: c.at(\"solid\", default: false)),
      )",
    };
    if h.data.get("contact").is_some_and(|c| c.arr().iter().any(Val::is_arr)) { format!("  // — Header —\n  titlesection(data.name, aboutsection(\n    data.contact.map(row => row.map(c =>\n      {it}\n    ))\n  ))") }
    else { format!("  // — Header —\n  titlesection(data.name, aboutsection(\n    data.contact.map(c =>\n      {it}\n    )\n  ))") }
}
fn comment_out(t: &str) -> String { map_lines(t, |l| if l.trim().is_empty() { l.into() } else { let n = lead(l); format!("{}// {}", &l[..n], &l[n..]) }) }

// ───────── format switch ─────────

fn strip_banners(t: &str) -> String {
    re!(r"(?m)^// ={5,}\n(?://.*\n)+?// ={5,}[ \t]*\n?").replace_all(t, |c: &Captures| if hit(re!("CONTENT —|RENDER —|ENTRY POINT"), &c[0]) { String::new() } else { c[0].to_string() }).into_owned()
}
/// Comment runs inside the data block, e.g. projects that were commented out.
fn data_comments(src: &str, node: &Node) -> String {
    let (mut runs, mut cur, mut i): (Vec<String>, Vec<String>, usize) = (vec![], vec![], node.s + 1);
    let mut flush = |cur: &mut Vec<String>| if !cur.is_empty() { runs.push(dedent(&cur.join("\n"))); cur.clear(); };
    while i < node.e - 1 {
        if src.as_bytes()[i] == b'"' { i = skip_string(src, i).unwrap_or(node.e); flush(&mut cur); }
        else if starts(src, i, "//") {
            let n = src[i..].find('\n').map_or(src.len(), |n| n + i);
            cur.push(src[line_start(src, i)..i].chars().map(|c| if c.is_whitespace() { c } else { ' ' }).collect::<String>() + &src[i..n]);
            i = n;
        } else { if !src.as_bytes()[i].is_ascii_whitespace() { flush(&mut cur); } i += 1; }
    }
    flush(&mut cur);
    runs.join("\n\n")
}

pub fn to_inline(src: &str) -> R<String> {
    let doc = open(src)?;
    if doc.format != Format::Renderer { return Ok(src.into()); }
    if let Some(b) = doc.sections.iter().find(|s| s.kind == Type::Other) { return Err(format!("“{}” uses custom render code, so this file can't be switched automatically.", b.label)); }
    let d = doc.data.as_ref().unwrap();
    let mut tail = src[d.render_close + 1..].to_string();
    if let Ok(r) = Regex::new(&format!(r"(?m)^#render\({}\)[ \t]*$", fancy_regex::escape(&d.var))) { tail = r.replace(&tail, "").into_owned(); }
    let pre = strip_banners(&format!("{}\n{}", &src[..d.s], &src[d.e..d.render_s]));
    let mut blocks = vec![];
    if let Some(h) = &doc.header { blocks.push(format!("// — Header —\n{}", emit_inline_header(h))); }
    for sec in &doc.sections {
        let mut out = vec![];
        if sec.grouped {
            let kinds = sec.kinds();
            for k in &kinds {
                let mut s = sec.clone();
                s.title = Some(format!("{k} Projects")); s.label = format!("{k} Projects");
                s.data = Val::Arr(sec.data.arr().iter().filter(|e| kind_of(e) == *k || (k == &kinds[0] && !kinds.contains(&kind_of(e)))).cloned().collect());
                s.group = Some(k.clone());
                out.push(emit_inline(&s, &doc.sigs)?);
            }
        } else { out.push(emit_inline(sec, &doc.sigs)?); }
        blocks.extend(out.into_iter().map(|t| if sec.hidden { hide_inline(&t) } else { t }));
    }
    let known: Vec<&str> = ["name", "contact", "project_order"].into_iter().chain(doc.sections.iter().map(Section::key)).collect();
    let unused = d.values.obj().iter().filter(|(k, _)| !known.contains(&k.as_str())).map(|(k, v)| {
        let t = one_line(&Val::Obj(vec![("v".into(), v.clone())]));
        let n = t.chars().count();
        format!("// {k}: {},", t.chars().skip(4).take(n.saturating_sub(5)).collect::<String>())
    }).collect::<Vec<_>>().join("\n");
    let parked = [data_comments(src, &d.node), unused].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n");
    let tail = strip_banners(&(tail + "\n")).trim().to_string();
    Ok(format!("{}\n\n{}\n{}\n{}{}", pre.trim(), banner("CONTENT — sections are written inline, top to bottom"), blocks.join("\n\n"),
        if tail.is_empty() { String::new() } else { format!("\n{tail}\n") },
        if parked.is_empty() { String::new() } else { format!("\n// Notes kept from the data block; restored when you switch back.\n{}\n", map_lines(&parked, |l| format!("{PARK} {l}").trim_end().into())) }))
}

pub fn to_renderer(src: &str) -> R<String> {
    let doc = open(src)?;
    if doc.format != Format::Inline { return Ok(src.into()); }
    let pre = strip_banners(&format!("{}\n", &src[..doc.preamble_end]));
    let mut data = Val::Obj(vec![("name".into(), Val::str(""))]);
    let mut chunks = vec![];
    if let Some(h) = &doc.header {
        let c = h.data.get("contact").cloned().unwrap_or(Val::Arr(vec![]));
        let raw = |v: &Val| matches!(v, Val::Raw(_));
        if c.arr().iter().any(|x| raw(x) || x.arr().iter().any(raw)) { return Err("The header has custom contact code, so this file can't be switched automatically.".into()); }
        data = h.data.clone(); data.set("contact", c);
        chunks.push(emit_header_chunk(h));
    }
    let mut used: Vec<String> = ["name", "contact", "project_order", "at"].map(String::from).into();
    let mut groups: Vec<(usize, Section)> = vec![];
    for sec in &doc.sections {
        if let Some(g) = &sec.group {
            let rows = sec.data.arr().iter().map(|e| { let mut r = Val::Obj(vec![("type".into(), Val::str(g))]); for (k, v) in e.obj() { r.set(k, v.clone()); } r });
            if let Some((_, s)) = groups.iter_mut().find(|(_, s)| s.key == sec.key) {
                if let Val::Arr(a) = &mut s.data { a.extend(rows); }
                s.order.push(g.clone());
                // The groups become one block, so something is hidden only if it was hidden in all of them.
                s.heading |= sec.heading; s.look.no_dates &= sec.look.no_dates;
                continue;
            }
            let mut s = sec.clone();
            s.data = Val::Arr(rows.collect()); s.label = "Projects".into(); s.grouped = true; s.order = vec![g.clone()];
            used.push(sec.key().into());
            groups.push((chunks.len(), s));
            chunks.push(String::new());
            continue;
        }
        let (mut key, mut n) = (sec.key().to_string(), 2);
        while used.contains(&key) { key = format!("{}_{n}", sec.key()); n += 1; }
        used.push(key.clone());
        let mut s = sec.clone(); s.key = Some(key.clone());
        data.set(&key, s.data.clone());
        let c = emit_chunk(&s, &doc.sigs, src)?;
        chunks.push(if sec.hidden { comment_out(&c) } else { c });
    }
    for (slot, g) in groups {
        data.set("project_order", Val::Arr(g.order.iter().map(Val::str).collect()));
        data.set(g.key(), g.data.clone());
        let c = emit_chunk(&g, &doc.sigs, src)?;
        chunks[slot] = if g.hidden { comment_out(&c) } else { c };
    }
    let notes = doc.notes.iter().map(|n| &src[n.0..n.1]).collect::<Vec<_>>().join("\n") + "\n";
    let notes = re!(r"(?m)^// Notes kept from the data block.*$").replace_all(&strip_banners(&notes), "").trim().to_string();
    let parked = [if doc.parked.trim().is_empty() { String::new() } else { dedent(&doc.parked) }, notes].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n");
    let body = ser(&data, "", "");
    let extra = if parked.is_empty() { String::new() } else { format!("\n{}\n", indent(&parked, "  ")) };
    Ok(format!("{}\n#let resume_data = {}{extra})\n\n{}\n\n{}\n#let render(data) = {{\n\n{}\n}}\n\n{}\n#render(resume_data)\n", banner("CONTENT — edit only this section for content changes"), &body[..body.len() - 1], pre.trim(),
        banner("RENDER — picks content from the data object above and\n//  passes it to the rendering functions.\n//  Only edit this if you are changing layout/structure."), chunks.join("\n\n"), banner("ENTRY POINT — wire data into the renderer")))
}
pub fn switch_format(src: &str) -> R<String> { if open(src)?.format == Format::Renderer { to_inline(src) } else { to_renderer(src) } }

// ───────── edits ─────────

#[derive(Clone, Debug, PartialEq)]
pub enum P { K(String), I(usize) }
impl From<&str> for P { fn from(s: &str) -> P { P::K(s.into()) } }
impl From<usize> for P { fn from(i: usize) -> P { P::I(i) } }
pub type Path = Vec<P>;
#[macro_export]
macro_rules! at_ { ($($x:expr),* $(,)?) => { vec![$($crate::doc::P::from($x)),*] }; }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target { Header, Sec(usize) }
#[derive(Clone, Debug)]
pub enum Op {
    Set(Path, Option<Val>), Insert(Path, usize, Val), Remove(Path, usize), Move(Path, usize, usize),
    SecMove(usize, usize), SecHide,
    /// Print or leave out the title with its line; print or leave out the dates.
    SecHeading(bool), SecDates(bool),
    /// Print entry n, or keep it in the file without printing it.
    Show(usize, bool),
    SecTitle(String), SecRemove, SecAdd { kind: Type, title: String, index: usize, data: Option<Val> },
}

pub fn at_path<'a>(v: &'a Val, path: &[P]) -> Option<&'a Val> {
    path.iter().try_fold(v, |v, p| match p { P::K(k) => v.obj().iter().find(|(n, _)| n == k).map(|x| &x.1), P::I(i) => v.arr().get(*i) })
}
fn at_mut<'a>(v: &'a mut Val, path: &[P]) -> Option<&'a mut Val> {
    path.iter().try_fold(v, |v, p| match (p, v) { (P::K(k), Val::Obj(o)) => o.iter_mut().find(|(n, _)| n == k).map(|x| &mut x.1), (P::I(i), Val::Arr(a)) => a.get_mut(*i), _ => None })
}
fn node_at<'a>(n: &'a Node, path: &[P]) -> Option<&'a Node> {
    path.iter().try_fold(n, |n, p| match p { P::K(k) if n.is_dict() => n.items().iter().find(|a| a.name.as_ref() == Some(k)).map(|a| &a.node), P::I(i) if n.is_arr() => n.items().get(*i).map(|a| &a.node), _ => None })
}
fn permute(src: &str, spans: &[(usize, usize)], from: usize, to: usize) -> String {
    let mut texts: Vec<String> = spans.iter().map(|x| src[x.0..x.1].into()).collect();
    let t = texts.remove(from);
    texts.insert(to, t);
    let mut out = src.to_string();
    for (s, t) in spans.iter().zip(texts).rev() { out = splice(&out, s.0, s.1, &t); }
    out
}
fn insert_item(src: &str, node: &Node, index: usize, text: &str) -> String {
    let items = node.items();
    let Some(last) = items.last() else { let ind = indent_at(src, node.s); return splice(src, node.s, node.e, &format!("(\n{ind}  {text},\n{ind})")); };
    let multi = src[node.s..node.e].contains('\n');
    let gap = |at: usize| if multi { format!("\n{}", indent_at(src, at)) } else { " ".into() };
    if let Some(it) = items.get(index) { return splice(src, it.s, it.s, &format!("{text},{}", gap(it.s))); }
    let at = last.comma.map_or(last.e, |c| c + 1);
    splice(src, at, at, &format!("{}{}{text},", if last.comma.is_some() { "" } else { "," }, gap(last.s)))
}
fn remove_item(src: &str, node: &Node, index: usize) -> String {
    let it = &node.items()[index];
    let (mut s, mut e) = (it.s, it.comma.map_or(it.e, |c| c + 1));
    let ls = line_start(src, s);
    let rest = src[e..].trim_start_matches([' ', '\t']);
    if src[ls..s].trim().is_empty() && (rest.is_empty() || rest.starts_with('\n')) { s = ls; e = src[e..].find('\n').map_or(src.len(), |n| n + e + 1); }
    else { while starts(src, e, " ") { e += 1; } }
    let mut src = src.to_string();
    if node.is_arr() && node.items().len() == 2 {
        // "(a, b)" → "(a,)": keep one-element lists as lists
        let other = &node.items()[1 - index];
        if other.comma.is_none() { src = splice(&src, other.e, other.e, ","); if other.e <= s { s += 1; e += 1; } }
    }
    splice(&src, s, e, "")
}
fn edit_data(root: &Val, op: &Op) -> R<Val> {
    let (mut v, gone) = (root.clone(), "That item no longer exists");
    match op {
        Op::Set(path, val) => match path.split_last() {
            None => v = val.clone().ok_or(gone)?,
            Some((last, up)) => match (last, at_mut(&mut v, up).ok_or(gone)?) {
                (P::K(k), t) => match val { Some(x) => t.set(k, x.clone()), None => t.unset(k) },
                (P::I(i), Val::Arr(a)) => *a.get_mut(*i).ok_or(gone)? = val.clone().ok_or(gone)?,
                _ => return Err(gone.into()),
            },
        },
        Op::Insert(p, i, _) | Op::Remove(p, i) | Op::Move(p, i, _) => {
            let Some(Val::Arr(a)) = at_mut(&mut v, p) else { return Err(gone.into()) };
            match op {
                Op::Insert(_, _, x) => a.insert((*i).min(a.len()), x.clone()),
                _ if *i >= a.len() => return Err(gone.into()),
                Op::Move(_, _, to) => { let x = a.remove(*i); a.insert((*to).min(a.len()), x); }
                _ => { a.remove(*i); }
            }
        }
        _ => {}
    }
    Ok(v)
}

pub fn year() -> i64 { chrono::Datelike::year(&chrono::Local::now()) as i64 }
pub const TEMPLATES: [(Type, &str, &str); 6] = [
    (Type::Text, "Paragraph", "About"), (Type::Bullets, "Bullet list", "New list"), (Type::Tags, "Inline tags", "Highlights"),
    (Type::Entries, "Entries", "New section"), (Type::Education, "Education", "Education"), (Type::Skills, "Skills table", "Skills"),
];
fn obj(f: Vec<(&str, Val)>) -> Val { Val::Obj(f.into_iter().map(|(k, v)| (k.into(), v)).collect()) }
fn strs(a: &[&str]) -> Val { Val::Arr(a.iter().map(|s| Val::str(*s)).collect()) }
fn new_entry() -> Val {
    obj(vec![("title", Val::str("New entry")), ("subtitle", Val::str("One-line description")), ("from", Val::from_date(1, year())), ("links", Val::Arr(vec![])), ("tech", strs(&["Tool"])), ("bullets", strs(&["What you did and the *result*."]))])
}
pub fn sample(kind: Type) -> Val {
    match kind {
        Type::Text | Type::Other => Val::str("Write a short paragraph here. Use *bold* for emphasis."),
        Type::Bullets => strs(&["First point with a *highlight*."]),
        Type::Tags => strs(&["First item", "Second item"]),
        Type::Entries => Val::Arr(vec![new_entry()]),
        Type::Education => Val::Arr(vec![obj(vec![("institution", Val::str("Institution")), ("from", Val::from_date(8, 2023)), ("to", Val::from_date(4, 2027)), ("degree", Val::str("Degree")), ("score", Val::str("Score"))])]),
        Type::Skills => Val::Arr(vec![obj(vec![("category", Val::str("Category")), ("items", strs(&["Skill one", "Skill two"]))])]),
        Type::Positions => Val::Arr(vec![obj(vec![("text", Val::str("New position at *Organisation*."))])]),
    }
}
pub fn new_item(sec: &Section) -> Val {
    match sec.kind {
        Type::Entries => {
            let e = new_entry();
            if !sec.grouped { return e; }
            let mut o = vec![("type".to_string(), sec.data.arr().first().and_then(|x| x.get("type")).cloned().unwrap_or(Val::str("Other")))];
            o.extend(e.obj().iter().cloned());
            Val::Obj(o)
        }
        Type::Education | Type::Skills | Type::Positions => sample(sec.kind).arr()[0].clone(),
        _ => Val::str("New item"),
    }
}
/// Keeps what this section can print, and fills in what its helper requires.
pub fn fit(item: Val, sec: &Section, sigs: &Sigs) -> Val {
    let Some(sig) = sec.look.func.as_ref().and_then(|f| sigs.get(f)).filter(|_| sec.kind == Type::Entries) else { return item };
    let has = |k: &str| sig.params.iter().any(|p| field_of(&p.name) == k);
    let mut o = Val::Obj(item.obj().iter().filter(|(k, _)| has(k) || (k == "type" && sec.grouped)).cloned().collect());
    for p in sig.params.iter().filter(|p| !p.named) { if !o.has(&p.name) { o.set(&p.name, if p.name == "from" { Val::from_date(1, year()) } else { Val::str("") }); } }
    if has("links") && !o.has("links") { o.set("links", Val::Arr(vec![])); }
    o.set("bullets", item.get("bullets").cloned().unwrap_or(Val::Arr(vec![])));
    o
}

/// Loose text has no brackets around it, so it needs a marker line before blocks around it move.
fn mark_loose(src: &str) -> R<String> {
    let (doc, mut out) = (open(src)?, src.to_string());
    if doc.format == Format::Inline {
        for s in doc.sections.iter().filter(|s| s.loose && !s.marked).rev() {
            let ls = line_start(src, s.code.0);
            let at = if src[ls..s.code.0].trim().is_empty() { ls } else { s.code.0 };
            out = splice(&out, at, at, &format!("// — {} — {{\"key\":{}}}\n", s.label, jstr(s.key())));
        }
    }
    Ok(out)
}

/// Adds the helper that prints highlights, and uses it for the ones already there.
pub fn with_tagline(src: &str) -> R<String> {
    if signatures(src).get("tagline").is_some() { return Ok(src.into()); }
    let Some(m) = re!(r"(?m)^#let section\(").find(src).ok().flatten() else { return Ok(src.into()) };
    let helper = include_str!("../assets/tagline.typ").replace("\r\n", "\n");
    let mut out = format!("{}{helper}{}", &src[..m.start()], &src[m.start()..]);
    let d = open(&out)?;
    if d.format == Format::Renderer { return Ok(re!(r"#([\w.]+\.map\(item => eval\(item[^\n]*?\)\))\.join\(\[\s*#h\(1\.5pt\)•#h\(1\.5pt\)\s*\]\)").replace_all(&out, "#tagline($1)").into_owned()); }
    for s in d.sections.iter().rev().filter(|s| s.kind == Type::Tags && !s.hidden) { out = splice(&out, s.code.0, s.code.1, &emit_inline(s, &d.sigs)?); }
    open(&out)?;
    Ok(out)
}

/// Gives the section helper a switch for its title and line.
fn with_heading_switch(src: &str) -> R<String> {
    let sigs = signatures(src);
    let Some(sig) = sigs.get("section") else { return Err("This file has no section helper, so headings can't be hidden".into()) };
    if sig.params.iter().any(|p| p.name == "heading") { return Ok(src.into()); }
    let bad = "The section helper in this file is built differently, so headings can't be hidden";
    let m = re!(r"(?m)^#let section\(").find(src).ok().flatten().ok_or(bad)?;
    let close = args(src, m.end() - 1)?.1 - 1;
    let open = close + src[close..].find('{').ok_or(bad)? + 1;
    let end = skip_code(src, open - 1)?;
    let pad = open + src[open..end].rfind("\n  pad(").ok_or(bad)?;
    let start = src[open..pad].find(BLUE).map_or(open, |b| open + b + src[open + b..pad].find('\n').unwrap_or(0));
    let body = src[start..pad].trim_matches('\n');
    Ok(format!("{}, heading: true{}\n  if heading {{\n{}\n  }}{}", &src[..close], &src[close..start], indent(body, "  "), &src[pad..]))
}
/// Lets an entry helper print dates, leave them out, and cope with entries that have none.
fn with_date_switch(src: &str, name: &str) -> R<String> {
    let sigs = signatures(src);
    let sig = sigs.get(name).ok_or("This file has no helper that prints entries")?;
    let has = |n: &str| sig.params.iter().any(|p| p.name == n);
    if has("dates") && has("from") && guarded(sig) { return Ok(src.into()); }
    let m = Regex::new(&format!(r"(?m)^#let {}\(", fancy_regex::escape(name))).ok().and_then(|r| r.find(src).ok().flatten().map(|m| m.end())).ok_or("helper")?;
    let close = args(src, m - 1)?.1 - 1;
    let end = skip_code(src, close + src[close..].find('{').ok_or("helper")?)?;
    let (plain, safe) = ("text(format(from, to: to))", "if dates and from != none { text(format(from, to: to)) }");
    let body = &src[close..end];
    let body = if body.contains(plain) { body.replacen(plain, safe, 1) } else if !has("from") && body.contains("  h(1fr)\n") { body.replacen("  h(1fr)\n", &format!("  h(1fr)\n  {safe}\n"), 1) }
        else { return Err("This section prints its dates in its own way, so they can't be switched here".into()) };
    let extra: String = [("from", "none"), ("to", "none"), ("dates", "true")].iter().filter(|(n, _)| !has(n)).map(|(n, v)| format!(", {n}: {v}")).collect();
    Ok(format!("{}{extra}{body}{}", src[..close].trim_end().trim_end_matches(','), &src[end..]))
}
/// Whether a section prints dates now; None when it has none to print.
pub fn dates_shown(sec: &Section, sigs: &Sigs) -> Option<bool> {
    match sec.kind {
        Type::Education => Some(!sec.look.no_dates),
        Type::Entries => { let s = sigs.get(sec.look.func.as_ref()?)?; Some(!sec.look.no_dates && s.params.iter().any(|p| p.name == "from")) }
        _ => None,
    }
}
fn set_heading(src: &str, i: usize, on: bool) -> R<String> {
    let src = if on { src.to_string() } else { with_heading_switch(src)? };
    let doc = open(&src)?;
    let at = doc.sections.get(i).ok_or("That section no longer exists")?;
    if at.loose { return Err("Loose text has no heading".into()); }
    if at.heading == on { return Ok(src); }
    let t = &src[at.code.0..at.code.1];
    let s = t.find("section(title:").ok_or("This section's heading is written in its own way")? + 7;
    let line = &t[s..s + t[s..].find('\n').unwrap_or(t.len() - s)];
    let e = s + args(line, 0)?.1 - 1;
    let call = if on { re!(r",\s*heading:\s*\w+").replace(&t[s..e], "").into_owned() } else { format!("{}, heading: false", &t[s..e]) };
    Ok(splice(&src, at.code.0 + s, at.code.0 + e, &call))
}
fn set_dates(src: &str, i: usize, on: bool) -> R<String> {
    let doc = open(src)?;
    let gone = "That section no longer exists";
    let func = doc.sections.get(i).ok_or(gone)?.look.func.clone();
    let src = match func.filter(|_| doc.sections[i].kind == Type::Entries) { Some(f) => with_date_switch(src, &f)?, None if doc.sections[i].kind == Type::Education => src.to_string(), None => return Err("This section has no dates".into()) };
    let doc = open(&src)?;
    // Sections that share the helper must call it in the way it now expects.
    let same: Vec<usize> = (0..doc.sections.len()).filter(|k| *k == i || (doc.sections[*k].kind == Type::Entries && doc.sections[*k].look.func == doc.sections[i].look.func)).collect();
    let mut out = src.clone();
    for k in same.into_iter().rev() {
        let mut s = doc.sections[k].clone();
        if k == i { s.look.no_dates = !on; }
        let t = if doc.format == Format::Renderer { let c = emit_chunk(&s, &doc.sigs, &src)?; if s.hidden { comment_out(&c) } else { c } } else { let c = emit_inline(&s, &doc.sigs)?; if s.hidden { hide_inline(&c) } else { c } };
        out = splice(&out, s.code.0, s.code.1, &t);
    }
    Ok(out)
}

fn set_shown(src: &str, i: usize, n: usize, on: bool) -> R<String> {
    let doc = open(src)?;
    let gone = "That entry no longer exists";
    let s = doc.sections.get(i).filter(|s| s.kind == Type::Entries).ok_or(gone)?;
    let e = s.data.arr().get(n).ok_or(gone)?;
    if printed(e) == on { return Ok(src.into()); }
    if !on && s.printed() == 1 { return Err("At least one entry has to be printed. To leave them all out, hide the section instead.".into()); }
    let out = apply(src, Target::Sec(i), &Op::Set(vec![P::I(n), "visible".into()], if on { None } else { Some(Val::Bool(false)) }))?;
    if doc.format == Format::Inline || s.live.contains("at(\"visible\"") { return Ok(out); }
    // The section's loop learns to skip stashed entries the first time one is used.
    let doc = open(&out)?;
    let s = &doc.sections[i];
    let c = emit_chunk(s, &doc.sigs, &out)?;
    Ok(splice(&out, s.code.0, s.code.1, &if s.hidden { comment_out(&c) } else { c }))
}

pub fn apply(src: &str, target: Target, op: &Op) -> R<String> {
    // Highlights that wrap must not leave a dot at the end of the line.
    let tidy;
    let src = if matches!(op, Op::SecAdd { kind: Type::Tags, .. }) || matches!(op, Op::Set(..) | Op::Insert(..) | Op::Remove(..) | Op::Move(..)) && matches!(target, Target::Sec(i) if open(src)?.sections.get(i).is_some_and(|s| s.kind == Type::Tags && !s.hidden)) { tidy = with_tagline(src)?; &tidy[..] } else { src };
    if let (Op::Show(n, on), Target::Sec(i)) = (op, target) { return set_shown(src, i, *n, *on); }
    if let (Op::SecHeading(on) | Op::SecDates(on), Target::Sec(i)) = (op, target) {
        let src = mark_loose(src)?;
        return if matches!(op, Op::SecHeading(_)) { set_heading(&src, i, *on) } else { set_dates(&src, i, *on) };
    }
    let marked;
    let is_data = matches!(op, Op::Set(..) | Op::Insert(..) | Op::Remove(..) | Op::Move(..));
    let src = if is_data { src } else { marked = mark_loose(src)?; &marked };
    let doc = open(src)?;
    if doc.format == Format::Plain { return Err("This file can only be edited as code".into()); }
    let renderer = doc.format == Format::Renderer;
    let gone = "That section no longer exists";
    let sec = if let Target::Sec(i) = target { doc.sections.get(i) } else { None };
    if is_data {
        if matches!(op, Op::Move(_, a, b) if a == b) { return Ok(src.into()); }
        if !renderer {
            let (span, text) = if target == Target::Header {
                let mut h = doc.header.clone().ok_or(gone)?;
                h.data = edit_data(&h.data, op)?;
                (h.span, format!("// — Header —\n{}", emit_inline_header(&h)))
            } else {
                let mut s = sec.ok_or(gone)?.clone();
                s.data = edit_data(&s.data, op)?;
                let t = emit_inline(&s, &doc.sigs)?;
                (s.span, if s.hidden { hide_inline(&t) } else { t })
            };
            return Ok(splice(src, span.0, span.1, &text));
        }
        let root = doc.root();
        let (Op::Set(p, _) | Op::Insert(p, ..) | Op::Remove(p, _) | Op::Move(p, ..)) = op else { unreachable!() };
        let mut path = p.clone();
        if target != Target::Header && p.first() != Some(&P::from("project_order")) { path.insert(0, P::K(sec.and_then(|s| s.key.clone()).ok_or(gone)?)); }
        let n = node_at(root, &path);
        if let Op::Set(_, v) = op {
            let (last, up) = path.split_last().ok_or(gone)?;
            let key = if let P::K(k) = last { k.as_str() } else { "" };
            return Ok(match (n, v) {
                (Some(n), Some(v)) => splice(src, n.s, n.e, &ser(v, indent_at(src, n.s), key)),
                (Some(n), None) => { let up = node_at(root, up).ok_or(gone)?; remove_item(src, up, up.items().iter().position(|a| a.node.s == n.s).ok_or(gone)?) }
                (None, None) => src.into(),
                (None, Some(v)) => {
                    let up = node_at(root, up).filter(|u| u.is_dict() && !key.is_empty()).ok_or(gone)?;
                    let text = format!("{key}: {}", ser(v, indent_at(src, up.items().first().map_or(up.s, |a| a.s)), key));
                    insert_item(src, up, up.items().iter().position(|a| a.name.as_deref() == Some("bullets")).unwrap_or(up.items().len()), &text)
                }
            });
        }
        let n = n.filter(|n| n.is_arr()).ok_or(gone)?;
        let len = n.items().len();
        return match op {
            Op::Move(_, a, b) if *a < len && *b < len => Ok(permute(src, &n.items().iter().map(|x| (x.s, x.e)).collect::<Vec<_>>(), *a, *b)),
            Op::Remove(_, i) if *i < len => Ok(if len == 1 { splice(src, n.s, n.e, "()") } else { remove_item(src, n, *i) }),
            Op::Insert(_, i, v) => { let ind = n.items().first().map_or_else(|| format!("{}  ", indent_at(src, n.s)), |a| indent_at(src, a.s).into()); Ok(insert_item(src, n, *i, &ser(v, &ind, ""))) }
            _ => Err(gone.into()),
        };
    }
    match op {
        Op::SecMove(a, b) => {
            if a == b { return Ok(src.into()); }
            if *a.max(b) >= doc.sections.len() { return Err(gone.into()); }
            Ok(permute(src, &doc.sections.iter().map(|s| s.code).collect::<Vec<_>>(), *a, *b))
        }
        Op::SecHide => {
            let at = sec.ok_or(gone)?;
            let t = &src[at.code.0..at.code.1];
            Ok(splice(src, at.code.0, at.code.1, &match (renderer, at.hidden) { (true, true) => at.live.clone(), (true, false) => comment_out(t), (false, true) => unhide(t), _ => hide_inline(t) }))
        }
        Op::SecTitle(title) => {
            let at = sec.ok_or(gone)?;
            let t = &src[at.code.0..at.code.1];
            let mut n = re!(r#"(section\(\s*title:\s*)"(?:[^"\\]|\\.)*""#).replace(t, |c: &Captures| format!("{}{}", &c[1], q(title))).into_owned();
            if at.title.as_ref() == Some(&at.label) { n = re!(r"(// — )(.+?)( —)").replace(&n, |c: &Captures| format!("{}{}{}", &c[1], title.replace('—', "-"), &c[3])).into_owned(); }
            if !renderer && !hit(re!(r"// — .+? — \{"), t) {
                let rest = re!(r"^(//~ )?// — .+ —[ \t]*\n").replace(&n, "").into_owned();
                n = format!("{}// — {title} — {{\"key\":{}}}\n{rest}", if at.hidden { "//~ " } else { "" }, jstr(at.key()));
            }
            Ok(splice(src, at.code.0, at.code.1, &n))
        }
        Op::SecRemove => {
            let (Target::Sec(i), Some(at)) = (target, sec) else { return Err(gone.into()) };
            let mut out = re!(r"\n[ \t]*\n[ \t]*\n(?=\s*(// —|\}|#))").replace_all(&splice(src, at.code.0, at.code.1, ""), "\n\n").into_owned();
            if renderer && at.key.is_some() && !doc.sections.iter().enumerate().any(|(k, s)| k != i && s.key == at.key) {
                let d = open_renderer(&out)?.ok_or(gone)?;
                if let Some(k) = d.root().items().iter().position(|a| a.name == at.key) { out = remove_item(&out, d.root(), k); }
            }
            Ok(out)
        }
        Op::SecAdd { kind, title, index, data } => {
            let mut keys: Vec<String> = doc.sections.iter().map(|s| s.key().into()).collect();
            if let Some(d) = &doc.data { keys.extend(d.values.obj().iter().map(|x| x.0.clone())); }
            keys.extend(["at", "name", "contact"].map(String::from));
            let (mut key, mut n) = (slug(title), 2);
            while keys.contains(&key) { key = format!("{}_{n}", slug(title)); n += 1; }
            let mut s = Section::new(*kind, data.clone().unwrap_or_else(|| sample(*kind)), doc.sections.iter().find(|s| s.kind == *kind).map(|s| s.look.clone()).unwrap_or_default());
            (s.key, s.title, s.label) = (Some(key.clone()), Some(title.clone()), title.replace('—', "-"));
            s.look.no_dates = false;
            if *kind == Type::Entries {
                s.look.func = pick_entry_fn(&doc.sigs, &key);
                let sig = s.look.func.as_ref().and_then(|f| doc.sigs.get(f)).ok_or("This file has no subsection helper, so entry sections can't be added")?;
                if let Val::Arr(a) = &mut s.data {
                    for e in a.iter_mut() {
                        if !optional_links(sig) && e.get("links").is_none_or(|l| l.arr().is_empty()) { e.set("links", Val::Arr(vec![])); }
                        if let Val::Obj(o) = e { o.retain(|(k, _)| k == "bullets" || sig.params.iter().any(|p| p.name == *k)); }
                    }
                }
            }
            let text = if renderer { emit_chunk(&s, &doc.sigs, src)? } else { emit_inline(&s, &doc.sigs)? };
            let mut out = match doc.sections.get(*index) {
                Some(n) => splice(src, n.code.0, n.code.0, &format!("{text}\n\n")),
                None => { let e = doc.sections.last().map(|s| s.code.1).or(doc.header.as_ref().map(|h| h.span.1)).ok_or("This file has no header to add sections after")?; splice(src, e, e, &format!("\n\n{text}")) }
            };
            if renderer {
                let d = open_renderer(&out)?.ok_or(gone)?;
                out = insert_item(&out, d.root(), d.root().items().len(), &format!("{key}: {}", ser(&s.data, "  ", &key)));
            }
            Ok(out)
        }
        _ => unreachable!(),
    }
}

// ───────── links inside text ─────────

const BLUE: &str = "show link: set text(fill: accent)";
/// Links written in text, #link("url")[words], print in the accent colour.
pub fn blue_links(src: &str) -> bool { src.contains(BLUE) }
pub fn with_blue_links(src: &str) -> String {
    if blue_links(src) || !hit(re!(r"(?m)^#let accent\b"), src) { return src.into(); }
    let Some(m) = re!(r"(?m)^#let section\([^\n]*\) = \{[ \t]*$").find(src).ok().flatten() else { return src.into() };
    splice(src, m.end(), m.end(), &format!("\n  {BLUE} // links inside text"))
}
pub struct TextLink { pub range: std::ops::Range<usize>, pub url: String, pub label: String }
/// The #link("url")[words] around byte `at`, if any.
pub fn link_at(text: &str, at: usize) -> Option<TextLink> {
    text.match_indices("#link(\"").find_map(|(s, _)| {
        let e = skip_hash(text, s).ok().filter(|e| s <= at && at <= *e)?;
        let n = parse_prefix(text, s + 1)?;
        let url = n.call()?.1.first()?.node.str()?.to_string();
        let b = s + text[s..e].find(")[")? + 2;
        Some(TextLink { range: s..e, url, label: text[b..e - 1].into() })
    })
}
pub fn text_link(url: &str, label: &str) -> String {
    let url = url.trim();
    let url = if url.contains(':') { url.to_string() } else { format!("https://{url}") };
    format!("#link({})[{}]", q(&url.replace('"', "%22")), label.trim())
}

// ───────── link style: labels ⇄ icons ─────────

/// Some(true) = icons, Some(false) = underlined labels, None = not a resume.
pub fn icons(src: &str, doc: &Doc) -> Option<bool> {
    if let Some(m) = cap1(re!(r#"(?m)^#let link_style = "(\w+)""#), src) { return Some(m == "icons"); }
    if doc.format == Format::Plain { return None; }
    Some(doc.header.as_ref().is_some_and(|h| h.style == Contact::Pill) || src.contains("iconpill(\"\","))
}
pub fn set_icons(src: &str, on: bool) -> R<String> {
    let doc = open(src)?;
    if icons(src, &doc) == Some(on) { return Ok(src.into()); }
    let style = if on { "icons" } else { "labels" };
    let sw = re!(r#"(?m)^#let link_style = "\w+""#);
    if hit(sw, src) { return Ok(sw.replace(src, format!("#let link_style = \"{style}\"")).into_owned()); }
    let mut h = doc.header.clone().ok_or("This file has no resume header to restyle")?;
    if !hit(re!(r"(?m)^#let accent\b"), src) { return Err("This file has no accent colour, so link styles can't be switched".into()); }
    let pill = src.contains("iconpill(\"\",");
    let navy = h.style == Contact::Accent;
    // 1. header contacts go through contact_item
    h.style = Contact::Item;
    let mut out = splice(src, h.span.0, h.span.1, &if doc.format == Format::Renderer { emit_header_chunk(&h) } else { format!("// — Header —\n{}", emit_inline_header(&h)) });
    // 2. helper functions use link_mark
    for (r, t) in [
        (re!(r#"link\(url, underline\(offset: 2pt, ?text\(fill: accent, ?weight: ?"bold", label\)\)\)"#), "link(url, link_mark(url, label))"),
        (re!(r#"link\(url, iconpill\("", fa-icon\(icon\)\)\)"#), "link(url, link_mark(url, icon))"),
        (re!(r#"underline\(offset: 2pt, ?text\(fill: accent, ?weight: ?"bold", item\.at\("label", default: "Link"\)\)\)"#), "link_mark(item.href, item.at(\"label\", default: \"Link\"))"),
    ] { out = r.replace_all(&out, t).into_owned(); }
    // 3. the switch itself, defined before the first helper that uses it
    if !hit(re!(r#"(?m)^#import "@preview/fontawesome"#), &out) { out = format!("#import \"@preview/fontawesome:0.6.0\": *\n{out}"); }
    let acc = re!(r"(?m)^#let accent\b.*$").find(&out).ok().flatten().unwrap().end();
    let at = re!(r"(?m)^(?://.*\n)*#let (?:section|linklabels|iconpill|subsection|exp_subsection|pos_item)\(").find_iter(&out).flatten().map(|m| m.start()).find(|s| *s > acc).unwrap_or(acc + 1);
    let block = include_str!("../assets/link-style.typ").replace("${style}", style).replace("${gap}", if pill { "4pt" } else { "0pt" })
        .replace("${contact}", if navy { "text(fill: accent, c.label)" } else { "c.label" })
        // Files that started with icons keep their taller lines in both styles; the others keep their normal ones.
        .replace("${edges}", if pill { "" } else { ", top-edge: \"baseline\", bottom-edge: \"baseline\"" }).replace("${strut}", if pill { "box(width: 0pt, hide(fa-icon(\"link\")))" } else { "none" });
    Ok(splice(&out, at, at, &format!("{block}\n")))
}

/// Whether the line of highlights and the summary under the name are printed.
pub fn intro(d: &Doc) -> (bool, bool) { let on = |k| intro_at(d, k).is_some_and(|i| !d.sections[i].hidden); (on(Type::Tags), on(Type::Text)) }
fn intro_at(d: &Doc, k: Type) -> Option<usize> {
    let want = if k == Type::Tags { "highlight" } else { "summary" };
    d.sections.iter().position(|s| s.kind == k && !s.loose && format!("{} {}", s.key(), s.name()).to_lowercase().contains(want))
}
/// Prints highlights, a summary, both or neither under the name. A missing one is added with `data`, or a sample; the other is hidden, never deleted.
pub fn set_intro(src: &str, highlights: bool, summary: bool, data: (Option<Val>, Option<Val>)) -> R<String> {
    let mut out = src.to_string();
    for (kind, on, title, data) in [(Type::Tags, highlights, "Highlights", data.0), (Type::Text, summary, "Summary", data.1)] {
        let d = open(&out)?;
        match intro_at(&d, kind) {
            Some(i) if d.sections[i].hidden == on => out = apply(&out, Target::Sec(i), &Op::SecHide)?,
            None if on => { let index = if kind == Type::Text { intro_at(&d, Type::Tags).filter(|i| *i == 0).map_or(0, |i| i + 1) } else { 0 }; out = apply(&out, Target::Header, &Op::SecAdd { kind, title: title.into(), index, data })?; }
            _ => {}
        }
    }
    Ok(out)
}
