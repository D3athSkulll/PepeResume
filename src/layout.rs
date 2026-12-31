//! Every colour, size and gap of a resume as a setting. Each one is a number that already stands in
//! the `.typ` file, or a `#set` rule that can be added to it. A change rewrites only that number, so
//! the file stays a normal Typst file and the PDF and LaTeX versions follow by themselves.
use crate::doc::{cap, signatures};
use crate::re;
use crate::typ::{args, q, Arg, R};
use fancy_regex::Regex;
use serde_json::{json, Map, Value};
use std::ops::Range;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unit { Pt, Cm, Em, Colour, Font, Paper }
#[derive(Debug, PartialEq)]
pub struct Knob { pub key: &'static str, pub group: &'static str, pub name: &'static str, pub note: &'static str, pub unit: Unit, pub min: f64, pub max: f64, pub step: f64 }
#[derive(Clone, PartialEq, Debug)]
pub enum Set { Num(f64), Text(String) }
impl Set {
    pub fn num(&self) -> f64 { if let Set::Num(n) = self { *n } else { 0.0 } }
    pub fn text(&self) -> &str { if let Set::Text(t) = self { t } else { "" } }
    pub fn json(&self) -> Value { match self { Set::Num(n) => json!(n), Set::Text(t) => json!(t) } }
    pub fn from_json(v: &Value) -> Option<Set> { v.as_f64().map(Set::Num).or_else(|| v.as_str().map(|s| Set::Text(s.into()))) }
}

pub const GROUPS: [&str; 5] = ["Page and font", "Colours", "Font sizes", "Spacing", "Bullets and skills"];
pub const PAPERS: [(&str, &str); 2] = [("a4", "A4"), ("us-letter", "US Letter")];
/// Fonts built into the program, so they work on every computer.
pub const FONTS: [&str; 2] = ["Libertinus Serif", "New Computer Modern"];
const fn k(key: &'static str, group: usize, name: &'static str, note: &'static str, unit: Unit, min: f64, max: f64, step: f64) -> Knob { Knob { key, group: GROUPS[group], name, note, unit, min, max, step } }
pub const KNOBS: [Knob; 32] = [
    k("paper", 0, "Paper", "", Unit::Paper, 0.0, 0.0, 0.0),
    k("marginX", 0, "Side margins", "", Unit::Cm, 0.0, 5.0, 0.05),
    k("marginY", 0, "Top and bottom margins", "", Unit::Cm, 0.0, 5.0, 0.05),
    k("font", 0, "Font", "", Unit::Font, 0.0, 0.0, 0.0),
    k("accent", 1, "Accent", "name, titles and links", Unit::Colour, 0.0, 0.0, 0.0),
    k("sectionColour", 1, "Section titles", "", Unit::Colour, 0.0, 0.0, 0.0),
    k("textColour", 1, "Text", "", Unit::Colour, 0.0, 0.0, 0.0),
    k("nameSize", 2, "Name", "", Unit::Pt, 8.0, 48.0, 0.5),
    k("sectionSize", 2, "Section titles", "", Unit::Pt, 6.0, 30.0, 0.1),
    k("entrySize", 2, "Entry titles", "jobs and projects", Unit::Pt, 6.0, 30.0, 0.1),
    k("bodySize", 2, "Body text", "", Unit::Pt, 6.0, 20.0, 0.1),
    k("skillSize", 2, "Technical skills", "", Unit::Pt, 6.0, 20.0, 0.1),
    k("nameTracking", 2, "Name letter spacing", "", Unit::Pt, 0.0, 10.0, 0.1),
    k("sectionTracking", 2, "Section title letter spacing", "", Unit::Pt, 0.0, 10.0, 0.1),
    k("lineSpacing", 3, "Between lines", "× font size", Unit::Em, 0.2, 2.0, 0.01),
    k("blockSpacing", 3, "Between paragraphs and blocks", "× font size", Unit::Em, 0.2, 4.0, 0.05),
    k("nameTop", 3, "Above the name", "", Unit::Pt, -20.0, 60.0, 0.5),
    k("sectionTop", 3, "Above section titles", "added to the normal gap", Unit::Pt, -20.0, 40.0, 0.5),
    k("rule", 3, "Section line, up or down", "", Unit::Pt, -10.0, 10.0, 0.25),
    k("ruleWidth", 3, "Section line thickness", "", Unit::Pt, 0.1, 5.0, 0.1),
    k("sectionGap", 3, "Below the section line", "added to the normal gap", Unit::Pt, -20.0, 40.0, 0.5),
    k("contentPad", 3, "Content indent, left and right", "", Unit::Pt, 0.0, 60.0, 0.5),
    k("entryTop", 3, "Above entry titles", "added to the normal gap", Unit::Pt, -20.0, 40.0, 0.5),
    k("entryGap", 3, "After each entry", "added to the normal gap", Unit::Pt, -20.0, 40.0, 0.5),
    k("entryEnd", 3, "After the last entry", "", Unit::Pt, -20.0, 40.0, 0.5),
    k("schoolGap", 3, "Between schools", "added to the normal gap", Unit::Pt, -20.0, 40.0, 0.5),
    k("bulletIndent", 4, "Bullet indent", "", Unit::Pt, 0.0, 60.0, 0.5),
    k("bulletGap", 4, "Bullet to its text", "× font size", Unit::Em, 0.1, 3.0, 0.05),
    k("bulletSpacing", 4, "Between bullets", "× font size", Unit::Em, 0.2, 3.0, 0.01),
    k("skillTop", 4, "Above the skills table", "added to the normal gap", Unit::Pt, -20.0, 40.0, 0.5),
    k("skillRow", 4, "Between skill rows", "added to the normal gap", Unit::Pt, -20.0, 40.0, 0.5),
    k("entryLine", 4, "Title to its links", "", Unit::Pt, 0.0, 30.0, 0.5),
];
pub fn knob(key: &str) -> Option<&'static Knob> { KNOBS.iter().find(|k| k.key == key) }

pub fn show(n: f64) -> String { let r = (n * 1000.0).round() / 1000.0; if r == 0.0 { "0".into() } else { r.to_string() } }

// ───────── finding the numbers ─────────
/// The text of `#let name…`, from its first letter to the end of its body.
fn helper(src: &str, name: &str) -> Option<Range<usize>> {
    let m = Regex::new(&format!(r"(?m)^#let {}(?=[\s(=])", fancy_regex::escape(name))).ok()?.find(src).ok().flatten()?;
    let rest = &src[m.end()..];
    let end = [rest.find("\n#let "), rest.find("\n#render("), rest.find("\n// ====")].into_iter().flatten().min().unwrap_or(rest.len());
    Some(m.start()..m.end() + end)
}
/// Where group 1 of `r` stands inside `at`.
fn inside(src: &str, at: Range<usize>, r: &Regex) -> Vec<Range<usize>> { r.captures_iter(&src[at.clone()]).flatten().filter_map(|m| m.get(1).map(|g| at.start + g.start()..at.start + g.end())).collect() }
fn in_helper(src: &str, name: &str, r: &Regex) -> Vec<Range<usize>> { helper(src, name).map_or(vec![], |h| inside(src, h, r)) }
fn in_entries(src: &str, r: &Regex) -> Vec<Range<usize>> { signatures(src).0.iter().filter(|s| s.name.ends_with("subsection")).flat_map(|s| in_helper(src, &s.name, r)).collect() }
/// The arguments of a top-level `#set what(…)`, and where they end.
fn rule(src: &str, what: &str) -> Option<(Vec<Arg>, usize)> {
    let m = Regex::new(&format!(r"(?m)^#set {what}\(")).ok()?.find(src).ok().flatten()?;
    args(src, m.end() - 1).ok()
}
fn rule_arg(src: &str, what: &str, name: &str) -> Option<Range<usize>> { rule(src, what)?.0.iter().find(|a| a.name.as_deref() == Some(name)).map(|a| a.node.s..a.node.e) }

fn pt_of(t: &str) -> Option<f64> {
    let m = cap(re!(r"^\s*(-?[\d.]+)\s*(pt|cm|mm|in|em)?\s*$"), t)?;
    Some(m[1].parse::<f64>().ok()? * match m.get(2).map(|u| u.as_str()) { Some("cm") => 72.0 / 2.54, Some("mm") => 72.0 / 25.4, Some("in") => 72.0, _ => 1.0 })
}
fn size_of(src: &str, t: &str) -> Option<f64> { if t.trim() == "big" { pt_of(&cap(re!(r"(?m)^#let big\s*=\s*(\S+)"), src)?[1]) } else { pt_of(t) } }
/// "#1a2b3c" for the ways a colour is written in these files.
pub fn hex(t: &str) -> Option<String> {
    if let Some(m) = cap(re!(r##"^\s*rgb\("#?([0-9a-fA-F]{3}|[0-9a-fA-F]{6})"\)\s*$"##), t) { let h = m[1].to_lowercase(); return Some(if h.len() == 3 { format!("#{}", h.chars().flat_map(|c| [c, c]).collect::<String>()) } else { format!("#{h}") }); }
    if let Some(m) = cap(re!(r"^\s*rgb\((\d+),\s*(\d+),\s*(\d+)\)\s*$"), t) { return Some(format!("#{:02x}{:02x}{:02x}", m[1].parse::<u8>().ok()?, m[2].parse::<u8>().ok()?, m[3].parse::<u8>().ok()?)); }
    if let Some(m) = cap(re!(r"^\s*color\.hsl\((-?[\d.]+)deg,\s*([\d.]+)%,\s*([\d.]+)%\)\s*$"), t) {
        let (h, s, l) = (m[1].parse::<f64>().ok()?.rem_euclid(360.0) / 30.0, m[2].parse::<f64>().ok()? / 100.0, m[3].parse::<f64>().ok()? / 100.0);
        let f = |n: f64| { let k = (n + h) % 12.0; ((l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round() as u8 };
        return Some(format!("#{:02x}{:02x}{:02x}", f(0.0), f(8.0), f(4.0)));
    }
    match t.trim() { "black" => Some("#000000".into()), "navy" => Some("#001f3f".into()), "blue" => Some("#0074d9".into()), "gray" => Some("#aaaaaa".into()), _ => None }
}
/// A colour as people type it: with or without #, three or six digits.
pub fn read_hex(t: &str) -> Option<String> { hex(&format!("rgb(\"{}\")", t.trim())) }

/// Where a setting stands in the file. Empty when it is not written there.
fn spots(src: &str, key: &str) -> Vec<Range<usize>> {
    let one = |r: Option<Range<usize>>| r.into_iter().collect::<Vec<_>>();
    let first = |v: Vec<Range<usize>>| v.into_iter().take(1).collect::<Vec<_>>();
    let whole = 0..src.len();
    let v = re!(r"(?<![\w.])v\((-?[\d.]+)pt\)");
    match key {
        "paper" => one(rule_arg(src, "page", "paper")), "font" => one(rule_arg(src, "text", "font")), "bodySize" => one(rule_arg(src, "text", "size")), "textColour" => one(rule_arg(src, "text", "fill")),
        "accent" => inside(src, whole, re!(r"(?m)^#let accent\s*=\s*([^\n]+?)\s*$")), "sectionColour" => inside(src, whole, re!(r"(?m)^#let grey\s*=\s*([^\n]+?)\s*$")),
        "nameSize" => first(in_helper(src, "titlesection", re!(r"text\(title[^\n]*?size:\s*([\d.]+pt)"))), "nameTracking" => first(in_helper(src, "titlesection", re!(r"tracking:\s*([\d.]+pt)"))), "nameTop" => first(in_helper(src, "titlesection", re!(r"#v\((-?[\d.]+pt)\)"))),
        "sectionSize" => first(in_helper(src, "section", re!(r"size:\s*(big|[\d.]+pt)"))), "sectionTracking" => first(in_helper(src, "section", re!(r"tracking:\s*([\d.]+pt)"))),
        "entrySize" => { let r = re!(r"text\(title,[^\n]*?size:\s*(big|[\d.]+pt)"); let mut a = in_helper(src, "titletext", r); a.extend(in_entries(src, r)); a }
        "skillSize" => in_helper(src, "skillsection", re!(r"size:\s*([\d.]+pt)")),
        "lineSpacing" => one(rule_arg(src, "par", "leading")), "blockSpacing" => one(rule_arg(src, "block", "spacing")),
        "sectionTop" => first(in_helper(src, "section", v)).into_iter().map(|r| r.start..r.end + 2).collect(),
        "sectionGap" => in_helper(src, "section", v).into_iter().skip(1).take(1).map(|r| r.start..r.end + 2).collect(),
        "rule" => first(in_helper(src, "section", re!(r"dy:\s*(-?[\d.]+pt)"))), "ruleWidth" => in_helper(src, "section", re!(r"line\(length: 100%, stroke: ([\d.]+pt)\)")),
        "contentPad" => { let mut a = first(in_helper(src, "section", re!(r"pad\(content, left:\s*([\d.]+pt)"))); a.extend(first(in_helper(src, "section", re!(r"pad\(content, left:\s*[\d.]+pt, right:\s*([\d.]+pt)")))); a }
        "entryTop" => signatures(src).0.iter().filter(|s| s.name.ends_with("subsection")).flat_map(|s| first(in_helper(src, &s.name, re!(r"\{\s*v\((-?[\d.]+pt)\)")))).collect(),
        "entryLine" => in_entries(src, re!(r#"(?:titletext\(title, \w+\)|weight: "bold"\))\s*h\(([\d.]+pt)\)"#)),
        "entryGap" => { let mut a = inside(src, whole.clone(), re!(r"(?m)^\s*v\((-?[\d.]+pt)\)\s*\n\s*\}\s*$")); a.extend(inside(src, whole, re!(r"(?m)^\s*- [^\n]*\n\s*#v\((-?[\d.]+pt)\)\s*$"))); a }
        "entryEnd" => { let mut a = inside(src, whole.clone(), re!(r"(?m)^\s*\}\s*\n\s*#v\((-?[\d.]+pt)\)\s*\n\s*\]")); a.extend(inside(src, whole, re!(r"(?m)^\s*#v\(-?[\d.]+pt\)\s*\n\s*#v\((-?[\d.]+pt)\)\s*\n\s*\]"))); a }
        "schoolGap" => inside(src, whole, re!(r"edu\.len\(\) - 1 \{ v\((-?[\d.]+pt)\)")),
        "bulletIndent" => one(rule_arg(src, "list", "indent")), "bulletGap" => one(rule_arg(src, "list", "body-indent")), "bulletSpacing" => one(rule_arg(src, "list", "spacing")),
        "skillTop" => inside(src, whole, re!(r"#v\((-?[\d.]+pt)\)\s*#table\(")), "skillRow" => inside(src, whole, re!(r"row-gutter:\s*\(?\s*(-?[\d.]+pt)")),
        _ => vec![],
    }
}
/// The page margins as (sides, top and bottom), in points.
fn margins(src: &str) -> (f64, f64) {
    let Some(r) = rule_arg(src, "page", "margin") else { return (70.87, 70.87) };
    let t = &src[r];
    let g = |n: &str| Regex::new(&format!(r"\b{n}:\s*([\d.]+\s*\w+)")).ok().and_then(|r| cap(&r, t).and_then(|m| pt_of(&m[1])));
    let all = pt_of(t).or(g("rest")).unwrap_or(28.35);
    (g("x").or(g("left")).unwrap_or(all), g("y").or(g("top")).unwrap_or(all))
}

/// What a setting is now. None when this resume is built in a way that has no such value.
pub fn get(src: &str, key: &str) -> Option<Set> {
    let at = spots(src, key);
    let t = at.first().map(|r| &src[r.clone()]);
    let em = |d: f64| t.map_or(Some(d), |t| t.trim().strip_suffix("em")?.parse().ok()).map(Set::Num);
    let has_line = || helper(src, "section").is_some_and(|h| src[h].contains("line(length: 100%"));
    match key {
        "paper" => Some(Set::Text(t.map_or("a4".into(), |t| t.trim_matches('"').into()))),
        "font" => Some(Set::Text(t.map_or("Libertinus Serif".into(), |t| t.trim_matches('"').into()))),
        "textColour" => t.map_or(Some("#000000".into()), hex).map(Set::Text),
        "accent" | "sectionColour" => t.and_then(hex).map(Set::Text),
        "marginX" | "marginY" => { rule_arg(src, "page", "margin")?; let m = margins(src); Some(Set::Num(((if key == "marginX" { m.0 } else { m.1 }) * 2.54 / 72.0 * 1000.0).round() / 1000.0)) }
        "bodySize" => Some(Set::Num(t.map_or(Some(11.0), pt_of)?)),
        "lineSpacing" => em(0.65), "blockSpacing" => em(1.2), "bulletGap" => em(0.5),
        "bulletSpacing" => if t.is_some() { em(0.65) } else { get(src, "lineSpacing") },
        "bulletIndent" => Some(Set::Num(t.map_or(Some(0.0), pt_of)?)),
        "ruleWidth" => if has_line() { Some(Set::Num(t.map_or(Some(1.0), pt_of)?)) } else { None },
        _ => size_of(src, t?).map(Set::Num),
    }
}
/// Every setting this resume has, with its value.
pub fn all(src: &str) -> Vec<(&'static Knob, Set)> { KNOBS.iter().filter_map(|k| get(src, k.key).map(|v| (k, v))).collect() }

fn swap(src: &str, at: &[Range<usize>], to: &str) -> String { let mut out = src.to_string(); let mut at = at.to_vec(); at.sort_by_key(|r| r.start); at.dedup(); for r in at.into_iter().rev() { out.replace_range(r, to); } out }
/// Writes one argument of a `#set` rule, adding the argument or the whole rule when it is missing.
fn put_rule(src: &str, what: &str, name: &str, to: &str) -> R<String> {
    if let Some(r) = rule_arg(src, what, name) { return Ok(swap(src, &[r], to)); }
    if let Some((a, end)) = rule(src, what) { let close = end - 1; let sep = if a.is_empty() { "" } else { ", " }; return Ok(format!("{}{sep}{name}: {to}{}", src[..close].trim_end().trim_end_matches(','), &src[close..])); }
    // Below the other page rules, so it applies to the whole resume.
    let after = ["text", "page"].iter().find_map(|w| rule(src, w)).map(|r| r.1).ok_or("This resume has no page settings to add this to")?;
    let eol = src[after..].find('\n').map_or(src.len(), |i| after + i);
    Ok(format!("{}\n#set {what}({name}: {to}){}", &src[..eol], &src[eol..]))
}

/// Changes one setting. Everything else in the file stays as it is.
pub fn set(src: &str, key: &str, v: &Set) -> R<String> {
    let kb = knob(key).ok_or("Unknown layout setting")?;
    let now = get(src, key).ok_or_else(|| format!("This resume has no “{}” setting", kb.name))?;
    if now == *v { return Ok(src.into()); }
    let bad = || format!("{} can’t be “{}”", kb.name, match v { Set::Num(n) => show(*n), Set::Text(t) => t.clone() });
    let num = || match v { Set::Num(n) if n.is_finite() && *n >= kb.min - 1e-9 && *n <= kb.max + 1e-9 => Ok(*n), _ => Err(bad()) };
    let out = match kb.unit {
        Unit::Colour => {
            let c = read_hex(v.text()).ok_or_else(bad)?;
            let c = format!("rgb({})", q(&c));
            if key == "textColour" { put_rule(src, "text", "fill", &c)? } else { swap(src, &spots(src, key), &c) }
        }
        Unit::Font => { let f = v.text().trim(); if f.is_empty() || f.contains(['"', '\\', '\n']) { return Err(bad()); } put_rule(src, "text", "font", &q(f))? }
        Unit::Paper => { if !PAPERS.iter().any(|p| p.0 == v.text()) { return Err(bad()); } put_rule(src, "page", "paper", &q(v.text()))? }
        Unit::Cm => {
            let (x, y) = margins(src);
            let cm = |p: f64| format!("{}cm", show(p * 2.54 / 72.0));
            let (x, y) = if key == "marginX" { (format!("{}cm", show(num()?)), cm(y)) } else { (cm(x), format!("{}cm", show(num()?))) };
            put_rule(src, "page", "margin", &format!("(x: {x}, y: {y})"))?
        }
        Unit::Em => { let to = format!("{}em", show(num()?)); match key { "lineSpacing" => put_rule(src, "par", "leading", &to)?, "blockSpacing" => { let s = put_rule(src, "block", "spacing", &to)?; put_rule(&s, "par", "spacing", &to)? } "bulletGap" => put_rule(src, "list", "body-indent", &to)?, _ => put_rule(src, "list", "spacing", &to)? } }
        Unit::Pt => {
            let to = format!("{}pt", show(num()?));
            match key {
                "bodySize" => put_rule(src, "text", "size", &to)?, "bulletIndent" => put_rule(src, "list", "indent", &to)?,
                "ruleWidth" if spots(src, key).is_empty() => { let h = helper(src, "section").ok_or_else(bad)?; format!("{}{}{}", &src[..h.start], src[h.clone()].replace("line(length: 100%)", &format!("line(length: 100%, stroke: {to})")), &src[h.end..]) }
                _ => swap(src, &spots(src, key), &to),
            }
        }
    };
    crate::doc::open(&out)?;
    Ok(out)
}
/// Applies several settings; ones this resume does not have are passed over.
pub fn set_all(src: &str, m: &Map<String, Value>) -> R<String> {
    let mut out = src.to_string();
    for (k, v) in m { if let (Some(v), Some(_)) = (Set::from_json(v), get(&out, k)) { out = set(&out, k, &v)?; } }
    Ok(out)
}

/// Tightens a resume step by step until `pages` says it fits on one. Sizes stay readable.
pub fn fit_one_page(src: &str, mut pages: impl FnMut(&str) -> Option<usize>) -> R<String> {
    let full = |p: &mut dyn FnMut(&str) -> Option<usize>, s: &str| p(s).ok_or_else(|| "The resume has an error, so its length is unknown".to_string());
    if full(&mut pages, src)? <= 1 { return Ok(src.into()); }
    // (setting, how far it may go, share of the way it goes)
    const ROOM: [(&str, f64); 8] = [("lineSpacing", 0.5), ("blockSpacing", 0.9), ("sectionTop", -7.0), ("entryGap", -6.0), ("entryEnd", 0.0), ("marginY", 0.3), ("marginX", 0.8), ("bodySize", 9.0)];
    let at = |f: f64| -> R<String> { let mut s = src.to_string(); for (k, to) in ROOM { if let Some(n) = get(src, k).map(|v| v.num()).filter(|n| *n > to) { s = set(&s, k, &Set::Num(((n + (to - n) * f) * 100.0).round() / 100.0))?; } } Ok(s) };
    if full(&mut pages, &at(1.0)?)? > 1 { return Err("It is too long to fit on one page with readable text. Untick some projects or bullets first".into()); }
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..6 { let m = (lo + hi) / 2.0; if full(&mut pages, &at(m)?)? > 1 { lo = m } else { hi = m } }
    at(hi)
}
