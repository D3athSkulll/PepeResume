// Generates a LaTeX twin of a resume. Spacing follows Typst's layout model
// (cap-height line boxes + 0.65em leading + 1.2em paragraph gaps), so every
// baseline lands where Typst puts it with pdfLaTeX (Overleaf's default), XeLaTeX or LuaLaTeX.
use crate::doc::*;
use crate::{layout, re};
use crate::typ::{Val, R};
use fancy_regex::Captures;

const CAP: f64 = 0.658; // Libertinus Serif cap heights: regular, bold
const BCAP: f64 = 0.645;

fn n(x: f64) -> String { let r = (x * 1e4 + 0.5).floor() / 1e4; if r == 0.0 { "0".into() } else { r.to_string() } }
fn bp(x: f64) -> String { n(x) + "bp" }

fn esc_char(c: char, out: &mut String) {
    match c {
        '\\' => out.push_str("\\textbackslash{}"), '^' => out.push_str("\\textasciicircum{}"), '~' => out.push_str("\\textasciitilde{}"), '\u{a0}' => out.push('~'),
        '{' | '}' | '$' | '&' | '#' | '_' | '%' => { out.push('\\'); out.push(c) }
        c => out.push(c),
    }
}
pub fn esc(s: &str) -> String { let mut o = String::new(); s.chars().for_each(|c| esc_char(c, &mut o)); o }
fn url(s: &str) -> String { re!(r"([%#&{}\\])").replace_all(s, r"\$1").into_owned() }
/// "google-drive" → \faGoogleDrive
fn icon(s: &str) -> String { format!("\\fa{}", s.split('-').map(|w| w[..1].to_uppercase() + &w[1..]).collect::<String>()) }

pub fn markup(src: &str, blue: bool, warn: &mut Vec<String>) -> String {
    let link = |u: &str, t: String| if blue { format!("\\textlink{{accent}}{{{t}}}{{{}}}", url(u)) } else { format!("\\href{{{}}}{{{t}}}", url(u)) };
    let (mut out, mut i, mut bold, mut ital) = (String::new(), 0, false, false);
    while i < src.len() {
        let rest = &src[i..];
        let c = rest.chars().next().unwrap();
        let (prev, next) = (src[..i].chars().next_back(), rest.chars().nth(1));
        let mut step = c.len_utf8();
        if c == '\\' {
            if next.is_none_or(char::is_whitespace) { out += "\\\\\n"; step = (1 + next.map_or(0, char::len_utf8)).min(rest.len()); step += rest[step..].len() - rest[step..].trim_start().len(); }
            else if let Some(m) = cap(re!(r"^\\u\{([0-9a-fA-F]+)\}"), rest) { if let Some(c) = u32::from_str_radix(&m[1], 16).ok().and_then(char::from_u32) { esc_char(c, &mut out); } step = m[0].len(); }
            else { esc_char(next.unwrap(), &mut out); step = 1 + next.unwrap().len_utf8(); }
        } else if c == '`' {
            match cap(re!(r"^(`+)([\s\S]*?)\1"), rest) { Some(m) => { out += &format!("\\code{{{}}}", esc(&m[2])); step = m[0].len(); } None => out.push('`') }
        } else if c == '*' || c == '_' {
            let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
            if word(prev) && word(next) { esc_char(c, &mut out); }
            else if c == '*' { out += if bold { "}" } else { "\\textbf{" }; bold = !bold; }
            else { out += if ital { "}" } else { "\\ital{" }; ital = !ital; }
        } else if let Some(m) = cap(re!(r"^https?://[^\s\])]+"), rest) { out += &format!("\\href{{{}}}{{{}}}", url(&m[0]), esc(&m[0])); step = m[0].len(); }
        else if c == '#' {
            let num = |m: &Captures, k: usize| m.get(k).and_then(|x| x.as_str().parse::<i64>().ok()).unwrap_or(0);
            if let Some(m) = cap(re!(r"^#h\((-?[\d.]+)pt\)"), rest) { if out.ends_with(' ') { out.pop(); } out += &format!("\\hspace*{{{}bp}}", &m[1]); step = m[0].len(); }
            else if rest.starts_with("#h(1fr)") { out += "\\hfill{}"; step = 7; }
            else if let Some(m) = cap(re!(r"^#v\((-?[\d.]+)pt\)"), rest) { out += &format!("\\vspace{{{}bp}}", &m[1]); step = m[0].len(); }
            else if let Some(m) = cap(re!(r#"^#link\("([^"]*)"\)\[((?:[^\]\\]|\\.)*)\]"#), rest) { out += &link(&m[1], markup(&m[2], blue, warn)); step = m[0].len(); }
            else if let Some(m) = cap(re!(r#"^#link\("([^"]*)",\s*"([^"]*)"\)"#), rest) { out += &link(&m[1], esc(&m[2])); step = m[0].len(); }
            else if let Some(m) = cap(re!(r#"^#text\(weight: "bold"\)\[((?:[^\]\\]|\\.)*)\]"#), rest) { out += &format!("\\textbf{{{}}}", markup(&m[1], blue, warn)); step = m[0].len(); }
            else if let Some(m) = cap(re!(r"^#format\(date\((\d+), ?(\d+)\)(?:, to: date\((\d+), ?(\d+)\))?\)"), rest) { out += &dates(Some((num(&m, 1), num(&m, 2))), m.get(3).map(|_| (num(&m, 3), num(&m, 4)))); step = m[0].len(); }
            else if let Some(m) = cap(re!(r"^#\{\s*datetime\.today\(\)\.year\(\)\s*-\s*(\d+)\s*\}"), rest) { out += &format!("\\the\\numexpr\\year-{}\\relax{{}}", &m[1]); step = m[0].len(); }
            else if rest.starts_with("#pagebreak()") { out += "\\newpage{}"; step = 12; }
            else {
                step = cap(re!(r"^#[A-Za-z0-9_.-]*"), rest).unwrap()[0].len();
                let w = format!("Typst code “{}…” has no LaTeX equivalent and was skipped", rest.chars().take(40).collect::<String>().split('\n').next().unwrap());
                if !warn.contains(&w) { warn.push(w); }
            }
        } else if rest.starts_with("---") { out.push('—'); step = 3; }
        else if rest.starts_with("--") { out.push('–'); step = 2; }
        else if rest.starts_with("...") { out.push('…'); step = 3; }
        else if c == '~' { out.push('~'); }
        else if c == '"' || c == '\'' {
            let opening = prev.is_none_or(|p| p.is_whitespace() || "([{–—-".contains(p));
            out.push(match (c, opening) { ('"', true) => '“', ('"', _) => '”', (_, true) => '‘', _ => '’' });
        } else if c.is_whitespace() {
            step = rest.len() - rest.trim_start().len();
            out += if hit(re!(r"\n\s*\n"), &rest[..step]) { "\n\n" } else { " " };
        } else { esc_char(c, &mut out); }
        i += step;
    }
    if bold { out.push('}'); }
    if ital { out.push('}'); }
    out.trim().to_string()
}

pub const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
pub fn dates(a: Option<(i64, i64)>, b: Option<(i64, i64)>) -> String {
    let day = |d: (i64, i64)| format!("{} {}", MONTHS.get((d.0 - 1) as usize).unwrap_or(&"?"), d.1);
    match (a, b) { (None, _) => String::new(), (Some(a), None) => format!("{} – Present", day(a)), (Some(a), Some(b)) if a == b => day(a), (Some(a), Some(b)) => format!("{} – {}", day(a), day(b)) }
}

// ───────── style extraction from the Typst helpers ─────────
fn pt(s: Option<&str>, d: f64) -> f64 {
    let Some(m) = s.and_then(|s| cap(re!(r"^(-?[\d.]+)\s*(pt|cm|mm|em)?"), s)) else { return d };
    m[1].parse::<f64>().unwrap_or(d) * match m.get(2).map(|u| u.as_str()) { Some("cm") => 72.0 / 2.54, Some("mm") => 72.0 / 25.4, _ => 1.0 }
}
/// `lead`, `par` and `item` are the gaps between lines, blocks and bullets, as a share of the font size.
struct Style { lead: f64, par: f64, item: f64, dot: f64, indent: f64, pad: f64, width: f64, entry: f64, base: f64, big: f64, mx: f64, my: f64, sides: bool, before: f64, after: f64, boxed: bool, dy: f64, entry_top: f64, name_size: f64, name_track: f64, name_top: f64, sec_track: f64, skill: f64, href_line: bool, title_gap: f64, icon_gap: f64, collapse: bool }
fn style_of(src: &str, doc: &Doc) -> Style {
    let g = |r, t: &str, d| pt(cap1(r, t).as_deref(), d);
    let body = |n: &str| doc.sigs.get(n).map_or("", |s| s.body.as_str());
    let base = g(re!(r"#set text\([^)]*?size:\s*([^,)\s]+)"), src, 11.0);
    let mg = cap1(re!(r"#set page\([^\n]*?margin:\s*(\([^)]*\)|[^,)\n]+)"), src).unwrap_or("2.5cm".into());
    let all = pt(Some(&mg), 28.35);
    let (sec, title) = (body("section"), body("titlesection"));
    let vs: Vec<f64> = re!(r"(?<![\w.])v\((-?[\d.]+)pt\)").captures_iter(sec).flatten().filter_map(|m| m[1].parse().ok()).collect();
    let sub = doc.sigs.0.iter().find(|s| s.name.ends_with("subsection")).map_or("", |s| &s.body);
    let set = |k: &str, d: f64| layout::get(src, k).map_or(d, |v| v.num());
    let lead = set("lineSpacing", 0.65);
    let title_size = g(re!(r"(?m)^#let big\s*=\s*(\S+)"), src, base);
    Style {
        lead, par: set("blockSpacing", 1.2), item: set("bulletSpacing", lead), dot: set("bulletGap", 0.5), indent: set("bulletIndent", 0.0), pad: set("contentPad", 8.0), width: set("ruleWidth", 1.0), entry: set("entrySize", title_size),
        base, big: set("sectionSize", title_size), mx: g(re!(r"x:\s*([\d.]+\w+)"), &mg, all), my: g(re!(r"y:\s*([\d.]+\w+)"), &mg, all),
        sides: sec.matches("line(length: 100%)").count() > 1, before: vs.first().copied().unwrap_or(0.0), after: vs.get(1).copied().unwrap_or(0.0),
        boxed: sec.contains("height: 1pt"), dy: g(re!(r"dy:\s*(-?[\d.]+)"), sec, 0.0), entry_top: g(re!(r"(?<![\w.])v\((-?[\d.]+)pt\)"), sub, 0.0),
        name_size: g(re!(r"size:\s*([\d.]+)pt"), title, 20.0), name_track: g(re!(r"tracking:\s*([\d.]+)pt"), title, 0.0), name_top: g(re!(r"#v\((-?[\d.]+)pt\)"), title, 0.0),
        sec_track: g(re!(r"tracking:\s*([\d.]+)pt"), sec, 0.0), skill: g(re!(r"skills\.join[^)]*\)[^)]*size:\s*([\d.]+)"), body("skillsection"), base), href_line: sub.contains("href.split"),
        // Older helpers put 6pt around the "|" before an icon link; link_mark and linklabels use 3pt.
        title_gap: set("entryLine", 3.0), icon_gap: g(re!(r#"in links \{\s*text\("\|"[^\n]*\)\s*h\(([\d.]+)pt\)"#), sub, 3.0), collapse: body("format").contains("to != from"),
    }
}

const ICONS: [(&str, &str); 9] = [("github.com", "github"), ("gitlab", "gitlab"), ("linkedin.com", "linkedin"), ("leetcode.com", "code"), ("drive.google.com", "google-drive"), ("behance.net", "behance"), ("youtu", "youtube"), ("mailto:", "envelope"), ("tel:", "phone")];
pub const NAMES: [(&str, &str); 9] = [("github", "GitHub"), ("gitlab", "GitLab"), ("google-drive", "Drive"), ("globe", "Website"), ("linkedin", "LinkedIn"), ("behance", "Behance"), ("youtube", "YouTube"), ("code", "Code"), ("link", "Link")];
pub fn name_of(l: &str) -> &str { NAMES.iter().find(|x| x.0 == l).map_or(l, |x| x.1) }
pub fn icon_for<'a>(u: &str, l: &'a str) -> &'a str {
    if NAMES.iter().any(|x| x.0 == l) { l } else { ICONS.iter().find(|p| u.contains(p.0)).map_or("globe", |p| p.1) }
}

pub fn to_latex(src: &str, name: &str) -> R<(String, Vec<String>)> {
    let doc = open(src)?;
    if doc.format == Format::Plain { return Err("Only resumes with a data block or #section(…) calls can be exported to LaTeX".into()); }
    let s = style_of(src, &doc);
    let icons = icons(src, &doc) == Some(true);
    let (cp, lead, par) = (CAP * s.base, s.lead * s.base, s.par * s.base);
    let grid = cp + lead;
    let head_gap = lead + if s.boxed { 1.0 } else { 0.0 } + par + s.after;
    let mut w = Writer { l: vec![], warn: vec![], s: &s, doc: &doc, icons, blue: blue_links(src), navy: doc.sigs.get("contact_item").map_or(true, |s| s.body.contains("label = text(fill: accent")), entry: None, edu: None, skill: None };
    if let Some(h) = &doc.header { w.header(h); }
    for sec in doc.sections.iter().filter(|s| !s.hidden) {
        if !sec.grouped { w.section(sec, sec.title.as_deref().unwrap_or(&sec.label), &sec.data); continue; }
        for k in sec.kinds() { w.section(sec, &format!("{k} Projects"), &Val::Arr(sec.data.arr().iter().filter(|e| printed(e) && kind_of(e) == k).cloned().collect())); }
    }
    let (body, warn) = (w.l.join("\n"), w.warn);
    let ((entry_gap, entry_end), edu, (skill_top, skill_row)) = (w.entry.unwrap_or((par + BCAP * s.entry, 0.0)), w.edu.unwrap_or(par - lead), w.skill.unwrap_or((0.0, 14.0)));
    let (big, sk) = (s.big, s.skill);
    let colour = |k: &str, d: &str| layout::get(src, k).map_or(d.to_string(), |v| v.text().to_string()).trim_start_matches('#').to_uppercase();
    let (paper, font) = (layout::get(src, "paper").map_or(String::new(), |v| v.text().into()), layout::get(src, "font").map_or(String::new(), |v| v.text().to_string()));
    let mut warn = warn;
    if font != "Libertinus Serif" { warn.push(format!("The LaTeX version uses Libertinus Serif, not {font}, so its lines break differently")); }
    let track = |t: f64, size: f64| n((1000.0 * t / size).round()); // microtype wants whole numbers
    let title = "\\size{\\sectionTitleFontSize}\\color{sgrey}\\scshape\\spaced{\\sectionLetterSpacing}{#1}";
    let rule = format!("{{{{\\color{{black}}\\leaders\\hrule height \\dimexpr\\secTitleRuleGap+{0}\\relax depth \\dimexpr{0}-\\secTitleRuleGap\\relax\\hfill}}}}", bp(s.width / 2.0));
    let slots: Vec<(&str, String)> = vec![
        ("person", esc(doc.header.as_ref().and_then(|h| h.data.get("name")).map_or("", Val::text))), ("file", esc(name)),
        ("fontawesome", if icons { "\\usepackage{fontawesome7}\n".into() } else { String::new() }), ("mx", bp(s.mx)), ("my", bp(s.my)), ("top", bp(s.my - lead)),
        ("name_size", bp(s.name_size)), ("big", bp(big)), ("entry_size", bp(s.entry)), ("base", bp(s.base)), ("skill", bp(sk)), ("code", bp(s.base * 0.8)),
        ("name_track", track(s.name_track, s.name_size)), ("sec_track", track(s.sec_track, big)), ("grid", bp(grid)),
        ("name_top", bp(lead + s.name_top + BCAP * s.name_size)), ("sec_top", bp(par + s.before + CAP * big)), ("rule", bp(if s.sides { big / 4.0 } else { -(lead + s.dy) })), ("pad", bp(s.pad)), ("list_indent", bp(s.indent)), ("item_gap", bp(CAP * s.base + s.item * s.base)),
        ("accent", colour("accent", "#000080")), ("sgrey", colour("sectionColour", "#444444")), ("ink", colour("textColour", "#000000")), ("paper", if paper == "us-letter" { "letterpaper" } else { "a4paper" }.into()), ("sec_rule", bp(head_gap + cp)),
        ("entry_gap", bp(entry_gap)), ("entry_end", bp(entry_end)), ("bullet", bp(s.base * (0.351 + s.dot))), ("edu_gap", bp(edu)), ("skill_top", bp(skill_top)), ("skill_row", bp(skill_row)),
        ("title", if s.sides { format!("{rule}\\kern{0}{{{title}}}\\kern{0}{rule}", bp(big / 4.0)) } else { format!("\\rlap{{\\raisebox{{\\dimexpr\\secTitleRuleGap-{0}\\relax}}[0pt][0pt]{{\\color{{black}}\\rule{{\\hsize}}{{{1}}}}}}}{title}\\hfil", bp(s.width / 2.0), bp(s.width)) }),
        ("para", bp(par - lead)), ("entry_first", bp(s.entry_top + BCAP * s.entry - cp)), ("title_height", bp(lead + BCAP * s.entry)), ("sub_gap", bp((BCAP - CAP) * s.base)), ("title_gap", bp(s.title_gap)), ("icon_gap", bp(s.icon_gap)),
        ("skill_grid", bp((CAP + s.lead) * sk)), ("skill_raise", bp((CAP - BCAP) * sk)), ("body", body),
    ];
    let tex = re!(r"@([a-z_]+)@").replace_all(include_str!("../assets/latex/template.tex"), |c: &Captures| slots.iter().find(|s| s.0 == &c[1]).map_or(c[0].to_string(), |s| s.1.clone())).into_owned();
    Ok((tex, warn))
}

struct Writer<'a> { l: Vec<String>, warn: Vec<String>, s: &'a Style, doc: &'a Doc, icons: bool, blue: bool, navy: bool, entry: Option<(f64, f64)>, edu: Option<f64>, skill: Option<(f64, f64)> }
impl Writer<'_> {
    fn mk(&mut self, v: Option<&Val>) -> String { markup(v.map_or("", Val::text), self.blue, &mut self.warn) }
    fn put(&mut self, s: impl Into<String>) { self.l.push(s.into()); }
    fn banner(&mut self, t: &str) { let b = format!("% {}", "=".repeat(60)); self.put(format!("\n{b}\n%  {}\n{b}", t.to_uppercase().replace('\n', " "))); }
    /// `after` is true when the list follows text directly; then its first bullet keeps the bullet gap too.
    fn list(&mut self, items: Vec<String>, after: bool) {
        if items.is_empty() { return; }
        self.put(if after { "\\begin{tightlist}" } else { "\\begin{tightlist}[0bp]" });
        for t in items { self.put(format!("  \\item {t}")); }
        self.put("\\end{tightlist}");
    }
    /// The first section of a kind fills the control panel; later ones only state what differs.
    fn lengths(&mut self, set: &[(&str, f64, f64)]) { for (name, now, want) in set { if (now - want).abs() > 1e-6 { self.put(format!("\\setlength{{\\{name}}}{{{}}}", bp(*want))); } } }
    fn header(&mut self, h: &Header) {
        let one = |c: &Val| {
            let (t, u) = (esc(c.get("label").map_or("", Val::text)), url(c.get("href").map_or("", Val::text)));
            if self.icons {
                let t = if h.style == Contact::Plain || h.style == Contact::Pill || !self.navy { t } else { format!("\\textcolor{{accent}}{{{t}}}") };
                let ic = icon(c.get("icon").map_or_else(|| icon_for(&u, ""), Val::text));
                return if u.is_empty() { format!("\\textcolor{{accent}}{{{ic}}}\\hspace{{4bp}}{t}") } else { format!("\\iconlink{{accent}}{{{ic}}}{{{t}}}{{{u}}}") };
            }
            match (u.is_empty(), h.style == Contact::Plain || !self.navy) { (true, true) => t, (true, _) => format!("\\textcolor{{accent}}{{{t}}}"), (_, true) => format!("\\href{{{u}}}{{{t}}}"), _ => format!("\\textlink{{accent}}{{{t}}}{{{u}}}") }
        };
        let none = Val::Arr(vec![]);
        let c = h.data.get("contact").unwrap_or(&none);
        let whole = [c.clone()];
        let rows = if c.arr().iter().any(Val::is_arr) { c.arr() } else { &whole[..] };
        let rows: Vec<String> = rows.iter().map(|r| format!("\\contactline{{%\n  {}}}", r.arr().iter().filter(|c| c.has("label")).map(one).collect::<Vec<_>>().join("\\headersep\n  "))).collect();
        self.banner("Header");
        self.put(format!("\\resumename{{{}}}", esc(h.data.get("name").map_or("", Val::text))));
        self.l.extend(rows);
    }
    fn section(&mut self, sec: &Section, title: &str, data: &Val) {
        let (s, icons) = (self.s, self.icons);
        let (lead, par, cp) = (s.lead * s.base, s.par * s.base, CAP * s.base);
        let txt = |v: &Val, k: &str| v.get(k).map_or("", Val::text).to_string();
        let len = |o: &Option<String>| pt(o.as_deref(), 0.0);
        self.banner(title);
        if sec.loose && data.text().trim() == "#pagebreak()" { self.put("\\newpage"); return; }
        match sec.kind {
            Type::Entries => {
                let ge = len(&sec.look.gap_entry);
                let want = (par + ge + s.entry_top + BCAP * s.entry, ge + len(&sec.look.gap_end));
                let now = *self.entry.get_or_insert(want);
                self.lengths(&[("entryGap", now.0, want.0), ("entryEndSpace", now.1, want.1)]);
                self.entry = self.entry.or(Some(want));
            }
            Type::Skills => {
                let gutter = pt(cap1(re!(r"row-gutter:\s*\(?\s*(-?[\d.]+)"), sec.look.table_head.as_deref().unwrap_or("")).as_deref(), 0.0);
                let want = (len(&sec.look.gap_top) + 5.0 - cp + CAP * s.skill, 10.0 + CAP * s.skill + gutter);
                let now = *self.skill.get_or_insert(want);
                self.lengths(&[("skillTopSpace", now.0, want.0), ("skillRowSep", now.1, want.1)]);
            }
            Type::Education => { let want = par + len(&sec.look.gap_edu) - lead; let now = *self.edu.get_or_insert(want); self.lengths(&[("eduGap", now, want)]); }
            _ => {}
        }
        if !sec.loose { self.put(if sec.heading { format!("\\sectiontitle{{{}}}", esc(title)) } else { "\\untitledsection".into() }); }
        self.put("\\begin{secbody}");
        match sec.kind {
            Type::Text => {
                let d = data.text();
                if hit(re!(r"(?m)^\s*- "), d) {
                    for (i, p) in re!(r"\n(?=\s*- )").split(d).flatten().enumerate() {
                        if let Some(b) = p.trim_start().strip_prefix("- ") { let t = self.mk(Some(&Val::str(b))); self.list(vec![t], i > 0); } else if !p.trim().is_empty() { let t = self.mk(Some(&Val::str(p))); self.put(t); }
                    }
                } else {
                    for (i, p) in re!(r"\n\s*\n").split(d).flatten().filter(|p| !p.trim().is_empty()).enumerate() { if i > 0 { self.put("\\paragraphgap"); } let t = self.mk(Some(&Val::str(p))); self.put(t); }
                }
            }
            Type::Tags => { let t: Vec<String> = data.arr().iter().map(|x| { let t = self.mk(Some(x)); if x.text().chars().count() < 70 { format!("\\mbox{{{t}}}") } else { t } }).collect(); self.put(t.join("\\tagsep\n")); }
            Type::Bullets => { let t = data.arr().iter().map(|x| self.mk(Some(x))).collect(); self.list(t, false); }
            Type::Positions => {
                let t = data.arr().iter().map(|p| {
                    let t = self.mk(if p.is_obj() { p.get("text") } else { Some(p) });
                    let (u, l) = (txt(p, "href"), p.get("label").map_or("Link", Val::text));
                    if u.is_empty() { t } else if icons { format!("{t}\\hspace*{{3bp}}\\textlink{{accent}}{{{}}}{{{}}}", icon(icon_for(&u, l)), url(&u)) } else { format!("{t}\\hspace*{{3bp}}\\boldlink{{{}}}{{{}}}", esc(l), url(&u)) }
                }).collect();
                self.list(t, false);
            }
            Type::Education => {
                let one = std::slice::from_ref(data);
                for (i, e) in (if data.is_arr() { data.arr() } else { one }).iter().enumerate() {
                    if i > 0 { self.put("\\down{\\eduGap}"); }
                    let (a, b) = (self.mk(e.get("institution")), self.mk(e.get("degree")));
                    self.put(format!("\\splitrow{{\\textbf{{{a}}}}}{{{}}}", if sec.look.no_dates { String::new() } else { dates(e.get("from").and_then(Val::date), e.get("to").and_then(Val::date)) }));
                    self.put(format!("\\splitrow{{{b}}}{{\\textbf{{\\ital{{{}}}}}}}", esc(e.get("score").or(e.get("gpa")).map_or("", Val::text))));
                }
            }
            Type::Entries => {
                let sig = sec.look.func.as_ref().and_then(|f| self.doc.sigs.get(f));
                let has = |f: &str| sig.is_none_or(|s| s.params.iter().any(|p| p.name == f));
                for (i, e) in data.arr().iter().filter(|e| printed(e)).enumerate() {
                    if i > 0 { self.put(""); }
                    let u = txt(e, "href");
                    let title = esc(&txt(e, "title"));
                    let t = if !u.is_empty() && !s.href_line { format!("\\href{{{}}}{{{title}}}", url(&u)) } else { title };
                    let mut extra: Vec<String> = e.get("links").filter(|_| has("links")).map_or(vec![], |l| l.arr().iter().filter_map(|l| if let [u, t] = l.arr() { Some((u.text(), t.text())) } else { None })
                        .map(|(u, t)| if icons { format!("\\entryicon{{{}}}{{{}}}", icon(icon_for(u, t)), url(u)) } else { format!("\\entrylink{{{}}}{{{}}}", esc(name_of(t)), url(u)) }).collect());
                    let tech = e.get("tech").filter(|_| has("tech")).map_or(String::new(), |t| if t.is_arr() { t.arr().iter().map(Val::text).collect::<Vec<_>>().join(", ") } else { t.text().into() });
                    if !tech.is_empty() { extra.push(format!("\\entrytools{{{}}}", esc(&tech))); }
                    let (a, b) = (e.get("from").and_then(Val::date), e.get("to").and_then(Val::date));
                    let d = match (a, b) { _ if !has("from") || sec.look.no_dates => String::new(), (Some(x), Some(y)) if x == y && !s.collapse => { let m = |d: (i64, i64)| dates(Some(d), Some(d)); format!("{} – {}", m(x), m(y)) } _ => dates(a, b) };
                    let sub = if has("subtitle") { esc(&txt(e, "subtitle")) } else { String::new() };
                    let loc = txt(e, "location");
                    let sub = if s.href_line && !loc.is_empty() && !sub.is_empty() { format!("{sub}\\mdseries\\hfill {}", esc(&loc)) } else { sub };
                    self.put(format!("\\entryheading{{{t}}}%\n  {{{}}}%\n  {{{d}}}%\n  {{{sub}}}", extra.join("%\n   ")));
                    if !u.is_empty() && s.href_line {
                        let l: Vec<String> = u.split('|').map(str::trim).map(|x| format!("\\textlink{{sgrey}}{{{}}}{{{}}}", esc(&re!(r"https?://|www\.").replace_all(x, "")), url(x))).collect();
                        self.put(format!("\\splitrow{{{}}}{{}}", l.join(" | ")));
                    }
                    let b = e.get("bullets").map_or(&[][..], Val::arr);
                    if sec.look.parbreak && !b.is_empty() { self.put("\\paragraphgap"); }
                    let t = b.iter().map(|x| self.mk(Some(x))).collect();
                    self.list(t, !sec.look.parbreak);
                }
            }
            Type::Skills => {
                self.put("\\begin{skilltable}");
                for x in data.arr() { let i = x.get("items").map_or(&[][..], Val::arr).iter().map(Val::text).collect::<Vec<_>>().join(", "); self.put(format!("  \\skill{{{}}}{{{}}}", esc(&txt(x, "category")), esc(&i))); }
                self.put("\\end{skilltable}");
            }
            Type::Other => self.warn.push(format!("“{}” uses custom render code and was left out of the LaTeX version", sec.label)),
        }
        self.put("\\end{secbody}");
    }
}
