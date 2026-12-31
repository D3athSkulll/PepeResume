//! Code colours and completion for the code editor. Typst's own parser and its
//! `typst-ide` library do the work, so both match the compiler exactly.
use std::collections::BTreeSet;
use std::ops::Range;
use typst::syntax::{highlight, LinkedNode, Source, SyntaxKind, Tag};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Plain, Comment, Text, Strong, Keyword, Number, Name, Field, Markup, Error }

fn kind(t: Tag) -> Kind {
    match t {
        Tag::Comment => Kind::Comment,
        Tag::String | Tag::Raw => Kind::Text,
        Tag::Strong | Tag::Heading | Tag::ListTerm => Kind::Strong,
        Tag::Keyword | Tag::Operator => Kind::Keyword,
        Tag::Number | Tag::Escape => Kind::Number,
        Tag::Function | Tag::Interpolated => Kind::Name,
        Tag::Emph | Tag::Link | Tag::Label | Tag::Ref | Tag::ListMarker | Tag::MathDelimiter | Tag::MathOperator => Kind::Markup,
        Tag::Error => Kind::Error,
        _ => Kind::Plain,
    }
}

/// Coloured pieces of Typst code, in order. Anything left out is plain.
pub fn typst(text: &str) -> Vec<(Range<usize>, Kind)> {
    fn walk(text: &str, n: &LinkedNode, over: Kind, out: &mut Vec<(Range<usize>, Kind)>) {
        let key = n.kind() == SyntaxKind::Ident && n.parent_kind() == Some(SyntaxKind::Named) && n.index() == 0;
        let k = if key { Kind::Field } else { highlight(n).map(kind).filter(|k| *k != Kind::Plain).unwrap_or(over) };
        if n.children().next().is_some() { for c in n.children() { walk(text, &c, k, out); } return; }
        if k == Kind::Plain || n.range().is_empty() { return; }
        if n.kind() != SyntaxKind::Str { out.push((n.range(), k)); return; }
        // The *bold* words inside a bullet.
        let (s, base) = (&text[n.range()], n.range().start);
        let (mut from, mut open) = (0, None);
        for (i, _) in s.match_indices('*').filter(|(i, _)| !s[..*i].ends_with('\\')) {
            match open.take() {
                None => open = Some(i),
                Some(a) => { if a > from { out.push((base + from..base + a, k)); } out.push((base + a..base + i + 1, Kind::Strong)); from = i + 1; }
            }
        }
        if from < s.len() { out.push((base + from..base + s.len(), k)); }
    }
    let src = Source::detached(text);
    let mut out = vec![];
    walk(text, &LinkedNode::new(src.root()), Kind::Plain, &mut out);
    out
}

/// Coloured pieces of LaTeX code.
pub fn latex(text: &str) -> Vec<(Range<usize>, Kind)> {
    let re = crate::re!(r"((?<!\\)%[^\n]*)|(\$[^$\n]*\$)|(\\(?:begin|end|newcommand|renewcommand|documentclass|usepackage|setlength|newlength|definecolor|item)\b)|(\b\d+(?:\.\d+)?(?:pt|bp|cm|mm|em|ex|in)?\b)|(\\[a-zA-Z@]+)");
    let kinds = [Kind::Comment, Kind::Text, Kind::Keyword, Kind::Number, Kind::Name];
    re.captures_iter(text).flatten().filter_map(|m| (1..=5).find_map(|k| m.get(k).map(|g| (g.start()..g.end(), kinds[k - 1])))).collect()
}

/// One suggestion. `insert` uses the editor's `${1:name}` placeholders.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion { pub label: String, pub insert: String, pub detail: String, pub kind: &'static str }

/// Typst writes placeholders as `${name}`; editors want `${1:name}`.
pub(crate) fn snippet(s: &str) -> String {
    let (mut out, mut n, mut rest) = (String::new(), 0, s);
    let plain = |t: &str| t.replace('\\', "\\\\").replace('$', "\\$").replace('}', "\\}");
    while let Some((a, b)) = rest.split_once("${") {
        let (name, after) = b.split_once('}').unwrap_or((b, ""));
        n += 1;
        out += &format!("{}${{{n}:{}}}", plain(a), plain(name));
        rest = after;
    }
    out + &plain(rest)
}

/// Field names of the resume's data, offered where a new `name: value` can start.
pub(crate) fn fields(src: &Source, cursor: usize) -> Vec<Suggestion> {
    let text = src.text();
    let start = word(text, cursor);
    let before = text[..start].trim_end();
    if !before.ends_with(['(', ',']) { return vec![]; }
    let root = LinkedNode::new(src.root());
    let mut at = root.leaf_at(before.len(), typst::syntax::Side::Before);
    while let Some(n) = &at {
        match n.kind() {
            SyntaxKind::Dict | SyntaxKind::Array | SyntaxKind::Parenthesized => break,
            SyntaxKind::Args | SyntaxKind::Params | SyntaxKind::Str | SyntaxKind::ContentBlock => return vec![],
            _ => at = n.parent().cloned(),
        }
    }
    if at.is_none() { return vec![]; }
    let mut names = BTreeSet::new();
    fn collect(text: &str, n: &LinkedNode, cursor: usize, names: &mut BTreeSet<String>) {
        if n.kind() == SyntaxKind::Named && n.parent_kind() == Some(SyntaxKind::Dict) {
            if let Some(k) = n.children().next().filter(|k| k.kind() == SyntaxKind::Ident && !(k.range().start <= cursor && cursor <= k.range().end)) { names.insert(text[k.range()].to_string()); }
        }
        for c in n.children() { collect(text, &c, cursor, names); }
    }
    collect(text, &root, cursor, &mut names);
    let tail = if text[cursor..].trim_start_matches(|c: char| c.is_alphanumeric() || c == '_' || c == '-').starts_with(':') { "" } else { ": " };
    names.into_iter().map(|n| Suggestion { insert: format!("{n}{tail}"), label: n, detail: "Resume field".into(), kind: "field" }).collect()
}

/// Where the word that ends at `cursor` starts.
pub(crate) fn word(text: &str, cursor: usize) -> usize {
    text[..cursor].char_indices().rev().take_while(|(_, c)| c.is_alphanumeric() || *c == '_' || *c == '-').last().map_or(cursor, |(i, _)| i)
}
