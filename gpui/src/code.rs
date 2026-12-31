//! Colours and completion of the code editor, on top of `pepe_resume::syntax`.
use crate::*;
use gpui_kit::base::input::{CompletionProvider, FoldRange, HighlightStyleResolver, InputEdit, InputHighlighter};
use gpui_kit::component::{Rope, RopeExt};
use lsp_types::{CompletionContext, CompletionItem, CompletionItemKind, CompletionResponse, CompletionTextEdit, CompletionTriggerKind, InsertTextFormat, Range as Span, TextEdit};
use pepe_resume::syntax::{self, Kind};
use std::{cell::RefCell, ops::Range};

/// The file around the piece shown, so that one section is read as part of the whole.
#[derive(Default, Clone, PartialEq)]
pub struct Around { pub before: String, pub after: String, pub tex: bool, pub dark: bool, pub root: PathBuf, pub file: String }
#[derive(Clone, Default)]
pub struct Shared(Rc<RefCell<Around>>);

impl Shared {
    /// True when the colours may differ although the text is the same.
    pub fn set(&self, a: Around) -> bool {
        let old = self.0.replace(a);
        let now = self.0.borrow();
        old.tex != now.tex || old.dark != now.dark
    }
    pub fn recolour(&self, code: &Entity<EditorState>, cx: &mut App) { let me = self.clone(); code.update(cx, |c, cx| c.set_highlighter_factory(me.factory(), cx)); }
    fn factory(&self) -> Rc<dyn Fn(&str) -> Option<Box<dyn InputHighlighter>>> { let me = self.clone(); Rc::new(move |_| Some(Box::new(Colours { at: me.clone(), parts: vec![] }))) }
}

pub fn attach(code: &Entity<EditorState>, engine: Arc<Engine>, cx: &mut App) -> Shared {
    let at = Shared::default();
    at.recolour(code, cx);
    let provider = Rc::new(Completer { at: at.clone(), engine });
    code.update(cx, |c, _| c.lsp_mut().completion_provider = Some(provider));
    at
}

struct Colours { at: Shared, parts: Vec<(Range<usize>, Kind)> }

impl InputHighlighter for Colours {
    fn language(&self) -> SharedString { "typst".into() }
    fn update(&mut self, _: Option<InputEdit>, text: &Rope, _: bool, _: &mut Window, _: &mut Context<EditorState>) {
        let (a, text) = (self.at.0.borrow(), text.to_string());
        if a.tex { self.parts = syntax::latex(&text); return; }
        let (s, n) = (a.before.len(), text.len());
        self.parts = syntax::typst(&format!("{}{text}{}", a.before, a.after)).into_iter()
            .filter(|(r, _)| r.end > s && r.start < s + n).map(|(r, k)| (r.start.max(s) - s..(r.end - s).min(n), k)).collect();
    }
    fn styles(&self, range: &Range<usize>, _: &dyn HighlightStyleResolver) -> Vec<(Range<usize>, HighlightStyle)> {
        let dark = self.at.0.borrow().dark;
        let (mut out, mut i) = (vec![], range.start);
        let first = self.parts.partition_point(|p| p.0.end <= range.start);
        for (r, k) in self.parts[first..].iter().take_while(|p| p.0.start < range.end) {
            let (s, e) = (r.start.max(i), r.end.min(range.end));
            if s >= e { continue; }
            if s > i { out.push((i..s, HighlightStyle::default())); }
            out.push((s..e, style(*k, dark)));
            i = e;
        }
        if i < range.end { out.push((i..range.end, HighlightStyle::default())); }
        out
    }
    fn fold_ranges(&self, _: &Rope) -> Vec<FoldRange> { vec![] }
}

fn style(k: Kind, dark: bool) -> HighlightStyle {
    let (light, night) = match k {
        Kind::Plain => return HighlightStyle::default(),
        Kind::Comment => (0x6b7280, 0x7f86a0), Kind::Text => (0x1b6e3c, 0x8fd3a4), Kind::Strong => (0x0f4a27, 0xc4f0d0), Kind::Keyword => (0x7a2ba8, 0xd3a0f2),
        Kind::Number => (0xa8500c, 0xf0b27a), Kind::Name => (0x1c49a8, 0x93b4ff), Kind::Field => (0x0b5f7a, 0x7fd0e8), Kind::Markup => (0x8a2f6b, 0xf09ccb), Kind::Error => (0xb3261e, 0xff9d94),
    };
    HighlightStyle { color: Some(rgb(if dark { night } else { light }).into()), font_weight: (k == Kind::Strong).then_some(FontWeight::BOLD), font_style: (k == Kind::Comment).then_some(FontStyle::Italic), ..Default::default() }
}

struct Completer { at: Shared, engine: Arc<Engine> }

impl CompletionProvider for Completer {
    fn completions(&self, text: &Rope, offset: usize, why: CompletionContext, _: &mut Window, cx: &mut App) -> Task<anyhow::Result<CompletionResponse>> {
        let (a, engine, rope) = (self.at.0.borrow().clone(), self.engine.clone(), text.clone());
        if a.tex { return Task::ready(Ok(CompletionResponse::Array(vec![]))); }
        let asked = why.trigger_kind == CompletionTriggerKind::INVOKED;
        cx.background_spawn(async move {
            let skip = a.before.len();
            let (from, list) = engine.complete(&a.root, &a.file, &format!("{}{rope}{}", a.before, a.after), skip + offset, asked);
            let from = from.saturating_sub(skip);
            let range = Span { start: rope.offset_to_position(from), end: rope.offset_to_position(offset) };
            Ok(CompletionResponse::Array(list.into_iter().map(|s| CompletionItem {
                kind: Some(match s.kind { "function" => CompletionItemKind::FUNCTION, "field" => CompletionItemKind::FIELD, "type" => CompletionItemKind::CLASS, "file" => CompletionItemKind::FILE, "constant" | "symbol" => CompletionItemKind::CONSTANT, "syntax" => CompletionItemKind::SNIPPET, _ => CompletionItemKind::VALUE }),
                detail: (!s.detail.is_empty()).then_some(s.detail), label: s.label, insert_text_format: Some(InsertTextFormat::SNIPPET),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit { range, new_text: s.insert })), ..Default::default()
            }).collect()))
        })
    }
    fn is_completion_trigger(&self, _: usize, new: &str, _: &mut App) -> bool {
        let mut c = new.chars();
        matches!((c.next(), c.next()), (Some(x), None) if x.is_alphanumeric() || "#._-@\"".contains(x))
    }
}
