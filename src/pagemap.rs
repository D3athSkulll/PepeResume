// Connects the printed page with the document: where each section is, and which
// field a clicked word belongs to. Shared by the windows.
use crate::doc::*;
use crate::engine::Run;
use crate::typ::Val;

#[derive(Clone, Copy, Debug)]
pub struct Region { pub sec: Target, pub page: usize, pub y0: f32, pub y1: f32 }
/// What was clicked. `caret` counts characters into the field's text.
#[derive(Clone, Debug)]
pub struct Hit { pub sec: Target, pub path: Path, pub caret: usize }

fn norm(s: &str) -> String { s.to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == '+' || *c == '#').collect() }
fn strip(s: &str) -> String {
    let t = crate::re!(r"#\w[\w.-]*\([^)]*\)").replace_all(s, "");
    norm(&crate::re!(r"\\(.)").replace_all(&t, "$1"))
}
fn leaves(v: &Val, path: Path, out: &mut Vec<(Path, String)>) {
    let add = |p: P| { let mut x = path.clone(); x.push(p); x };
    match v {
        Val::Str(s) => out.push((path, s.clone())),
        Val::Arr(a) => for (i, x) in a.iter().enumerate() { leaves(x, add(P::I(i)), out); },
        Val::Obj(o) => for (k, x) in o { if k != "icon" { leaves(x, add(P::K(k.clone())), out); } },
        _ => {}
    }
}

/// Finds where each section heading was printed, from the text on the pages.
pub fn regions(doc: &Doc, pages: &[&[Run]]) -> Vec<Region> {
    let mut out: Vec<Region> = vec![];
    if pages.is_empty() { return out; }
    let all: Vec<(usize, &Run, bool)> = pages.iter().enumerate().flat_map(|(n, p)| p.iter().enumerate().map(move |(i, t)| (n, t, i == 0 || (p[i - 1].y - t.y).abs() > 1.0))).collect();
    let (mut marks, mut at): (Vec<(Target, usize, f32)>, usize) = (vec![], 0);
    if doc.header.is_some() { marks.push((Target::Header, 0, 0.0)); }
    for (n, s) in doc.sections.iter().enumerate().filter(|(_, s)| !s.hidden) {
        let titles = if s.grouped { s.kinds().iter().map(|k| format!("{k} Projects")).collect() } else { vec![s.title.clone().unwrap_or_default()] };
        if !s.heading {
            // No title to look for: find where the first words of the section were printed.
            let lead = if s.kind == Type::Entries { s.data.arr().iter().find(|e| printed(e)).and_then(|e| e.get("title")) } else { None };
            let mut first = vec![];
            leaves(lead.unwrap_or(&s.data), vec![], &mut first);
            let want = first.iter().map(|x| strip(&x.1)).find(|x| !x.is_empty()).unwrap_or_default();
            let enough = want.len().clamp(1, 8);
            let hit = (at..all.len()).filter(|&i| all[i].2 && !want.is_empty()).find(|&i| {
                let mut acc = String::new();
                for r in all[i..].iter().take_while(|r| (r.1.y - all[i].1.y).abs() < 1.0) {
                    acc += &strip(&r.1.text);
                    if !want.starts_with(&acc) { return false; }
                    if acc.len() >= enough { return true; }
                }
                false
            });
            if let Some(i) = hit { marks.push((Target::Sec(n), all[i].0, all[i].1.y - all[i].1.size)); at = i + 1; }
            continue;
        }
        for want in titles.iter().map(|t| norm(t)).filter(|t| !t.is_empty()) {
            for i in at..all.len() {
                if !all[i].2 { continue; }
                let (mut acc, mut j) = (String::new(), i);
                while j < all.len() && acc != want && (all[j].1.y - all[i].1.y).abs() < 1.0 { acc += &norm(&all[j].1.text); j += 1; if !want.starts_with(&acc) { break; } }
                if acc == want { marks.push((Target::Sec(n), all[i].0, all[i].1.y - all[i].1.size * 0.85)); at = j; break; }
            }
        }
    }
    for (i, m) in marks.iter().enumerate() {
        let next = marks.get(i + 1).map_or((pages.len().saturating_sub(1), f32::MAX), |n| (n.1, n.2));
        for p in m.1..=next.0 {
            let last = pages[p].iter().map(|t| t.y).fold(0.0, f32::max) + 7.0;
            let (y0, y1) = (if p == m.1 { m.2 } else { 0.0 }, if p == next.0 { next.1.min(last) } else { last });
            if y1 - y0 < 4.0 { continue; }
            match out.last_mut() { Some(r) if r.sec == m.0 && r.page == p => r.y1 = y1, _ => out.push(Region { sec: m.0, page: p, y0, y1 }) }
        }
    }
    out
}

/// The printed words at a point, in points from the page's top left corner.
pub fn run_at<'a>(page: &'a [Run], x: f32, y: f32) -> Option<&'a Run> {
    page.iter().find(|t| x >= t.x - 1.0 && x <= t.x + t.w + 1.0 && y <= t.y + t.size * 0.35 && y >= t.y - t.size * 0.95)
}
/// Finds the field a click belongs to. An empty path means only the section is known.
pub fn click(d: &Doc, pages: &[&[Run]], regions: &[Region], n: usize, x: f32, y: f32) -> Option<Hit> {
    let run = run_at(pages.get(n)?, x, y);
    let region = regions.iter().find(|g| g.page == n && y >= g.y0 && y < g.y1).map(|g| g.sec);
    let hit = run.and_then(|t| {
        let word = strip(&t.text);
        if word.is_empty() { return None; }
        let near: Vec<String> = pages[n].iter().filter(|o| (o.y - t.y).abs() < 16.0).map(|o| strip(&o.text)).filter(|x| x.len() > 2).collect();
        let find = |at: Target| -> Option<(Target, Path, String)> {
            let data = match at { Target::Header => &d.header.as_ref()?.data, Target::Sec(i) => &d.sections.get(i)?.data };
            let mut entry = None;
            if matches!(at, Target::Sec(i) if d.sections[i].kind == Type::Entries) {
                // The entry whose title was printed last before the click.
                let before: Vec<String> = pages[..=n].iter().enumerate().flat_map(|(k, p)| p.iter().filter(move |o| k < n || o.y <= t.y + 1.0)).map(|o| strip(&o.text)).collect();
                entry = data.arr().iter().enumerate().filter(|(_, e)| printed(e)).filter_map(|(k, e)| { let w = strip(e.get("title").map_or("", Val::text)); before.iter().rposition(|b| !b.is_empty() && (*b == w || (b.len() > 5 && w.starts_with(b.as_str())))).map(|j| (j, k)) }).max().map(|x| x.1);
            }
            let mut all = vec![];
            leaves(data, vec![], &mut all);
            let mut best: Option<(f32, Path, String)> = None;
            for (p, v) in all {
                if entry.is_some_and(|e| p.first() != Some(&P::I(e))) { continue; }
                let w = strip(&v);
                if !w.contains(&word) { continue; }
                let s = 1.0 + near.iter().filter(|x| w.contains(x.as_str())).count() as f32 + if w == word { 3.0 } else { 0.0 } - if v.starts_with("http") { 0.5 } else { 0.0 };
                if best.as_ref().is_none_or(|b| s > b.0) { best = Some((s, p, v)); }
            }
            best.map(|b| (at, b.1, b.2)).or(entry.map(|e| (at, crate::at_![e], String::new())))
        };
        region.and_then(find).or_else(|| (0..d.sections.len()).filter(|i| d.sections[*i].loose && !d.sections[*i].hidden).find_map(|i| find(Target::Sec(i))))
    });
    let sec = hit.as_ref().map(|h| h.0).or(region)?;
    let only = |path| Some(Hit { sec, path, caret: 0 });
    let (Some((_, mut path, _)), Some(t)) = (hit, run) else { return only(vec![]) };
    // Tool and skill lists are edited as one field.
    if let Some(k) = path.iter().position(|p| *p == P::from("tech") || *p == P::from("items")) { path.truncate(k + 1); }
    let data = match sec { Target::Header => d.header.as_ref().map(|h| &h.data), Target::Sec(i) => d.sections.get(i).map(|s| &s.data) };
    let text = match data.and_then(|v| at_path(v, &path)) { Some(Val::Str(s)) => s.clone(), Some(Val::Arr(a)) => a.iter().map(Val::text).collect::<Vec<_>>().join(", "), _ => return only(path) };
    let word = t.text.trim();
    let caret = text.find(word).map_or(text.chars().count(), |b| text[..b].chars().count() + (((x - t.x) / t.w.max(1.0)).clamp(0.0, 1.0) * word.chars().count() as f32).round() as usize);
    Some(Hit { sec, path, caret })
}
/// Where a clicked word is written in the source: near its entry when there are several, else in its section.
pub fn in_source(src: &str, section: (usize, usize), d: &Doc, hit: &Hit, word: &str) -> usize {
    let (s, e) = section;
    let title = if let (Target::Sec(i), Some(P::I(n))) = (hit.sec, hit.path.first()) { d.sections.get(i).and_then(|x| x.data.arr().get(*n)).and_then(|x| x.get("title")).map(|t| crate::typ::q(t.text())) } else { None };
    let from = title.and_then(|t| src[s..e].find(&t)).map_or(s, |n| s + n);
    if word.is_empty() { return from; }
    src[from..e].find(word).map(|n| from + n).or_else(|| src[s..e].find(word).map(|n| s + n)).unwrap_or(from)
}
