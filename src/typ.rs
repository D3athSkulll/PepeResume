// Minimal Typst expression/markup scanner. Every node carries [s, e) byte
// offsets, so edits are spliced in without touching the surrounding text.

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    /// Source text that is kept as it is.
    Raw(String),
    Arr(Vec<Val>),
    Obj(Vec<(String, Val)>),
}

impl Val {
    pub fn str(s: impl Into<String>) -> Val { Val::Str(s.into()) }
    pub fn as_str(&self) -> Option<&str> { if let Val::Str(s) = self { Some(s) } else { None } }
    pub fn text(&self) -> &str { self.as_str().unwrap_or("") }
    pub fn arr(&self) -> &[Val] { if let Val::Arr(a) = self { a } else { &[] } }
    pub fn is_arr(&self) -> bool { matches!(self, Val::Arr(_)) }
    pub fn obj(&self) -> &[(String, Val)] { if let Val::Obj(o) = self { o } else { &[] } }
    pub fn is_obj(&self) -> bool { matches!(self, Val::Obj(_)) }
    /// A field that exists and is not `none`.
    pub fn get(&self, k: &str) -> Option<&Val> { self.obj().iter().find(|(n, _)| n == k).map(|(_, v)| v).filter(|v| **v != Val::Null) }
    pub fn has(&self, k: &str) -> bool { self.obj().iter().any(|(n, _)| n == k) }
    pub fn set(&mut self, k: &str, v: Val) {
        if let Val::Obj(o) = self {
            match o.iter_mut().find(|(n, _)| n == k) { Some(x) => x.1 = v, None => o.push((k.into(), v)) }
        }
    }
    pub fn unset(&mut self, k: &str) { if let Val::Obj(o) = self { o.retain(|(n, _)| n != k); } }
    /// (month, year)
    pub fn date(&self) -> Option<(i64, i64)> { if let [Val::Num(m), Val::Num(y)] = self.arr() { Some((*m as i64, *y as i64)) } else { None } }
    pub fn from_date(m: i64, y: i64) -> Val { Val::Arr(vec![Val::Num(m as f64), Val::Num(y as f64)]) }
}

#[derive(Clone, Debug)]
pub enum Kind { Str(String), Num(f64), Const(String), Call(String, Vec<Arg>), Dict(Vec<Arg>), Arr(Vec<Arg>), Raw }
#[derive(Clone, Debug)]
pub struct Node { pub s: usize, pub e: usize, pub kind: Kind }
#[derive(Clone, Debug)]
pub struct Arg { pub name: Option<String>, pub spread: bool, pub node: Node, pub s: usize, pub e: usize, pub comma: Option<usize> }

impl Node {
    pub fn items(&self) -> &[Arg] { match &self.kind { Kind::Dict(a) | Kind::Arr(a) => a, _ => &[] } }
    pub fn is_dict(&self) -> bool { matches!(self.kind, Kind::Dict(_)) }
    pub fn is_arr(&self) -> bool { matches!(self.kind, Kind::Arr(_)) }
    pub fn call(&self) -> Option<(&str, &[Arg])> { if let Kind::Call(f, a) = &self.kind { Some((f, a)) } else { None } }
    pub fn str(&self) -> Option<&str> { if let Kind::Str(s) = &self.kind { Some(s) } else { None } }
}

pub type R<T> = Result<T, String>;

fn id_start(c: Option<char>) -> bool { c.is_some_and(|c| c.is_alphabetic() || c == '_') }
fn id_char(c: Option<char>) -> bool { c.is_some_and(|c| c.is_alphabetic() || c.is_numeric() || c == '_' || c == '-') }
fn at(src: &str, i: usize) -> Option<char> { src.get(i..)?.chars().next() }
fn byte(src: &str, i: usize) -> u8 { *src.as_bytes().get(i).unwrap_or(&0) }
fn is(src: &str, i: usize, p: &str) -> bool { src.as_bytes().get(i..).is_some_and(|b| b.starts_with(p.as_bytes())) }
fn ident_end(src: &str, mut i: usize) -> usize { while id_char(at(src, i)) { i += at(src, i).unwrap().len_utf8(); } i }
fn find(src: &str, p: &str, from: usize) -> Option<usize> { src.get(from..)?.find(p).map(|n| n + from) }
pub fn line_of(src: &str, i: usize) -> usize { src.as_bytes()[..i.min(src.len())].iter().filter(|b| **b == b'\n').count() + 1 }
pub fn line_start(src: &str, i: usize) -> usize { src[..i].rfind('\n').map_or(0, |n| n + 1) }

pub fn skip_trivia(src: &str, mut i: usize) -> usize {
    loop {
        while byte(src, i).is_ascii_whitespace() { i += 1; }
        if is(src, i, "//") { i = find(src, "\n", i).unwrap_or(src.len()); }
        else if is(src, i, "/*") { i = find(src, "*/", i + 2).map_or(src.len(), |n| n + 2); }
        else { return i; }
    }
}
pub fn skip_string(src: &str, i: usize) -> R<usize> {
    let mut j = i + 1;
    while j < src.len() {
        match byte(src, j) { b'\\' => j += 2, b'"' => return Ok(j + 1), _ => j += 1 }
    }
    Err(format!("Unterminated text in quotes at line {}", line_of(src, i)))
}
fn skip_raw(src: &str, i: usize) -> usize {
    let n = src.as_bytes()[i..].iter().take_while(|b| **b == b'`').count();
    if n == 2 { return i + 2; }
    find(src, &"`".repeat(n), i + n).map_or(src.len(), |c| c + n)
}
/// `i` is at an opening ( or {; returns the offset after its partner.
pub fn skip_code(src: &str, start: usize) -> R<usize> {
    let mut i = start + 1;
    while i < src.len() {
        i = match byte(src, i) {
            b'"' => skip_string(src, i)?,
            b'`' => skip_raw(src, i),
            b'/' if is(src, i, "//") || is(src, i, "/*") => skip_trivia(src, i),
            b'(' | b'{' => skip_code(src, i)?,
            b'[' => skip_content(src, i)?,
            b')' | b'}' => return Ok(i + 1),
            _ => i + 1,
        };
    }
    Err(format!("Unclosed {} at line {}", byte(src, start) as char, line_of(src, start)))
}
/// `i` is at "#": skips the embedded code expression.
pub fn skip_hash(src: &str, hash: usize) -> R<usize> {
    let mut i = hash + 1;
    match byte(src, i) {
        b'{' | b'(' => return skip_code(src, i),
        b'[' => return skip_content(src, i),
        b'"' => return skip_string(src, i),
        _ => {}
    }
    if !id_start(at(src, i)) { return Ok(i); }
    let s = i;
    i = ident_end(src, i);
    let word = &src[s..i];
    if ["for", "while", "if"].contains(&word) {
        loop {
            while i < src.len() && !matches!(byte(src, i), b'{' | b'[' | b'\n') {
                i = match byte(src, i) { b'(' => skip_code(src, i)?, b'"' => skip_string(src, i)?, _ => i + 1 };
            }
            if byte(src, i) == b'{' { i = skip_code(src, i)?; } else if byte(src, i) == b'[' { i = skip_content(src, i)?; }
            let mut j = i;
            while byte(src, j).is_ascii_whitespace() { j += 1; }
            if !is(src, j, "else") || byte(src, j + 4).is_ascii_alphanumeric() { return Ok(i); }
            i = j + 4;
        }
    }
    if ["let", "set", "show", "import", "include"].contains(&word) {
        while i < src.len() && !matches!(byte(src, i), b'\n' | b';') {
            i = match byte(src, i) {
                b'(' | b'{' => skip_code(src, i)?,
                b'[' => skip_content(src, i)?,
                b'"' => skip_string(src, i)?,
                b'/' if is(src, i, "//") => break,
                _ => i + 1,
            };
        }
        return Ok(i);
    }
    loop {
        match byte(src, i) {
            b'(' => i = skip_code(src, i)?,
            b'[' => i = skip_content(src, i)?,
            b'.' if id_start(at(src, i + 1)) => i = ident_end(src, i + 1),
            _ => return Ok(i),
        }
    }
}
/// `i` is at "["; returns the offset after the matching "]".
pub fn skip_content(src: &str, start: usize) -> R<usize> {
    let mut i = start + 1;
    while i < src.len() {
        i = match byte(src, i) {
            b'\\' => i + 1 + at(src, i + 1).map_or(1, char::len_utf8),
            b'`' => skip_raw(src, i),
            b'/' if (is(src, i, "//") || is(src, i, "/*")) && byte(src, i - 1) != b':' => skip_trivia(src, i),
            b'[' => skip_content(src, i)?,
            b']' => return Ok(i + 1),
            b'#' => skip_hash(src, i)?,
            _ => i + 1,
        };
    }
    Err(format!("Unclosed [ at line {}", line_of(src, start)))
}

fn unescape(s: &str) -> String {
    let (mut out, mut it) = (String::new(), s.chars().peekable());
    while let Some(c) = it.next() {
        if c != '\\' { out.push(c); continue; }
        match it.next() {
            Some('n') => out.push('\n'), Some('t') => out.push('\t'), Some('r') => out.push('\r'),
            Some('u') if it.peek() == Some(&'{') => {
                it.next();
                let hex: String = it.by_ref().take_while(|c| *c != '}').collect();
                if let Some(c) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) { out.push(c); }
            }
            Some(c) => out.push(c), None => {}
        }
    }
    out
}

pub fn parse_expr(src: &str, i: usize) -> R<Node> {
    let s = skip_trivia(src, i);
    if let Ok(Some(n)) = primary(src, s) {
        let j = skip_trivia(src, n.e);
        if j >= src.len() || b",)]};:#".contains(&byte(src, j)) { return Ok(n); }
    }
    // Anything more complicated is preserved verbatim.
    let mut i = s;
    while i < src.len() && !b",)]}".contains(&byte(src, i)) {
        i = match byte(src, i) {
            b'"' => skip_string(src, i)?,
            b'(' | b'{' => skip_code(src, i)?,
            b'[' => skip_content(src, i)?,
            b'/' if is(src, i, "//") => skip_trivia(src, i),
            _ => i + 1,
        };
    }
    Ok(Node { s, e: s + src[s..i].trim_end().len(), kind: Kind::Raw })
}
/// A call or literal at exactly `i`, regardless of what follows.
pub fn parse_prefix(src: &str, i: usize) -> Option<Node> { primary(src, i).ok().flatten() }

fn primary(src: &str, s: usize) -> R<Option<Node>> {
    let node = |e, kind| Ok(Some(Node { s, e, kind }));
    let c = byte(src, s);
    if c == b'"' {
        let e = skip_string(src, s)?;
        return node(e, Kind::Str(unescape(&src[s + 1..e - 1])));
    }
    if c == b'[' { return node(skip_content(src, s)?, Kind::Raw); }
    let d = s + (c == b'-') as usize;
    if byte(src, d).is_ascii_digit() {
        let mut e = d;
        while byte(src, e).is_ascii_digit() { e += 1; }
        if byte(src, e) == b'.' && byte(src, e + 1).is_ascii_digit() { e += 1; while byte(src, e).is_ascii_digit() { e += 1; } }
        if id_char(at(src, e)) || byte(src, e) == b'%' { return Ok(None); } // a length: keep as raw
        return node(e, Kind::Num(src[s..e].parse().unwrap_or(0.0)));
    }
    if c == b'(' { return paren(src, s); }
    if id_start(at(src, s)) {
        let i = ident_end(src, s);
        let name = &src[s..i];
        if ["none", "true", "false", "auto"].contains(&name) && byte(src, i) != b'(' { return node(i, Kind::Const(name.into())); }
        if byte(src, i) != b'(' { return Ok(None); }
        let (a, mut e) = args(src, i)?;
        while byte(src, e) == b'[' { e = skip_content(src, e)?; }
        return node(e, Kind::Call(name.into(), a));
    }
    Ok(None)
}

/// Parses the "(…)" at `i` as an argument or element list.
pub fn args(src: &str, i: usize) -> R<(Vec<Arg>, usize)> {
    let mut out: Vec<Arg> = vec![];
    let mut j = skip_trivia(src, i + 1);
    while byte(src, j) != b')' {
        if j >= src.len() { return Err(format!("Unclosed ( at line {}", line_of(src, i))); }
        let s = j;
        let (mut name, mut spread) = (None, false);
        if is(src, j, "..") { spread = true; j += 2; }
        else {
            let e = if byte(src, j) == b'"' { skip_string(src, j)? } else if id_start(at(src, j)) { ident_end(src, j) } else { j };
            let mut k = e;
            while byte(src, k).is_ascii_whitespace() { k += 1; }
            if e > j && byte(src, k) == b':' { name = Some(src[j..e].trim_matches('"').to_string()); j = k + 1; }
        }
        let node = parse_expr(src, j)?;
        let e = node.e;
        out.push(Arg { name, spread, node, s, e, comma: None });
        j = skip_trivia(src, e);
        if byte(src, j) == b',' { out.last_mut().unwrap().comma = Some(j); j = skip_trivia(src, j + 1); }
        else if byte(src, j) != b')' { return Err(format!("Expected , or ) at line {}", line_of(src, j))); }
    }
    Ok((out, j + 1))
}

fn paren(src: &str, s: usize) -> R<Option<Node>> {
    let c = skip_trivia(src, s + 1);
    if byte(src, c) == b':' {
        let e = skip_trivia(src, c + 1);
        if byte(src, e) == b')' { return Ok(Some(Node { s, e: e + 1, kind: Kind::Dict(vec![]) })); }
    }
    let (mut a, e) = args(src, s)?;
    if a.iter().any(|a| a.spread) { return Ok(None); }
    if !a.is_empty() && a.iter().all(|a| a.name.is_some()) { return Ok(Some(Node { s, e, kind: Kind::Dict(a) })); }
    if a.iter().any(|a| a.name.is_some()) { return Ok(None); }
    if a.len() == 1 && a[0].comma.is_none() { return Ok(Some(Node { s, e, kind: a.remove(0).node.kind })); }
    Ok(Some(Node { s, e, kind: Kind::Arr(a) }))
}

pub fn value(src: &str, n: &Node) -> Val {
    match &n.kind {
        Kind::Str(s) => Val::Str(s.clone()),
        Kind::Num(x) => Val::Num(*x),
        Kind::Const(c) => match c.as_str() { "none" => Val::Null, "true" => Val::Bool(true), "false" => Val::Bool(false), c => Val::Raw(c.into()) },
        Kind::Arr(a) => Val::Arr(a.iter().map(|a| value(src, &a.node)).collect()),
        Kind::Dict(a) => Val::Obj(a.iter().map(|a| (a.name.clone().unwrap_or_default(), value(src, &a.node))).collect()),
        _ => Val::Raw(src[n.s..n.e].into()),
    }
}

pub fn q(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace("\r\n", "\n").replace('\n', "\\n").replace('\t', "\\t"))
}
pub fn plain_name(k: &str) -> bool { id_start(k.chars().next()) && k.chars().all(|c| id_char(Some(c))) }

/// Writes a value as Typst source. `ind` is the indentation of the line it starts on.
pub fn ser(v: &Val, ind: &str, key: &str) -> String {
    let inn = format!("{ind}  ");
    let many = |parts: &[String]| format!("(\n{}{ind})", parts.iter().map(|p| format!("{inn}{p},\n")).collect::<String>());
    match v {
        Val::Null => "none".into(),
        Val::Bool(b) => b.to_string(),
        Val::Num(n) => n.to_string(),
        Val::Str(s) => q(s),
        Val::Raw(r) => r.clone(),
        Val::Arr(a) if a.is_empty() => "()".into(),
        Val::Arr(a) => {
            let parts: Vec<_> = a.iter().map(|x| ser(x, &inn, "")).collect();
            let one = format!("({}{})", parts.join(", "), if parts.len() == 1 { "," } else { "" });
            let (len, flat) = (one.chars().count(), a.iter().all(|x| matches!(x, Val::Null | Val::Bool(_) | Val::Num(_) | Val::Str(_))));
            let short = ["tech", "items", "from", "to", "project_order"].contains(&key) || (flat && len < 90 && key != "bullets") || (key == "links" && len < 100);
            if !one.contains('\n') && short { return one; }
            if flat && a.len() == 2 && (a[0].text().starts_with("http:") || a[0].text().starts_with("https:")) { return one; }
            many(&parts)
        }
        Val::Obj(o) if o.is_empty() => "(:)".into(),
        Val::Obj(o) => {
            let parts: Vec<_> = o.iter().map(|(k, v)| format!("{}: {}", if plain_name(k) { k.clone() } else { q(k) }, ser(v, &inn, k))).collect();
            let one = format!("({})", parts.join(", "));
            if !one.contains('\n') && !v.has("bullets") && (one.chars().count() < 150 || v.has("items")) { return one; }
            many(&parts)
        }
    }
}
pub fn indent_at(src: &str, i: usize) -> &str {
    let l = &src[line_start(src, i)..];
    &l[..l.len() - l.trim_start_matches([' ', '\t']).len()]
}

/// Splits "A, B (c, d)" at commas outside brackets.
pub fn split_list(s: &str) -> Vec<String> {
    let (mut out, mut depth) = (vec![String::new()], 0);
    for c in s.chars() {
        match c { '(' | '[' => depth += 1, ')' | ']' => depth -= 1, _ => {} }
        if (c == ',' && depth <= 0) || c == '\n' { out.push(String::new()); } else { out.last_mut().unwrap().push(c); }
    }
    out.into_iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}
