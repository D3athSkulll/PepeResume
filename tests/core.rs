// Every kind of edit, on every resume, in both code styles. Nothing else in the file may move.
// RESUMES=<folder with .typ files> cargo test
use pepe_resume::{doc::*, latex::to_latex, typ::Val};

fn others(d: &Doc, skip: usize) -> Vec<(Option<String>, Val, bool)> { d.sections.iter().enumerate().filter(|(i, _)| *i != skip).map(|(_, s)| (s.title.clone(), s.data.clone(), s.hidden)).collect() }

#[test]
fn edits_touch_only_their_target() {
    let Some(dir) = std::env::var_os("RESUMES") else { return };
    let mut n = 0;
    for f in std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|x| x == "typ")) {
        let orig = std::fs::read_to_string(f.path()).unwrap().replace("\r\n", "\n");
        if open(&orig).unwrap().format == Format::Plain { continue; }
        for src in [orig.clone(), switch_format(&orig).unwrap()] {
            let (d, name) = (open(&src).unwrap(), f.file_name());
            let len = d.sections.len();
            let run = |t: Target, op: Op| { let s = apply(&src, t, &op).unwrap_or_else(|e| panic!("{name:?} {t:?} {op:?}: {e}")); (open(&s).unwrap(), s) };
            to_latex(&src, "x").unwrap();
            for (i, s) in d.sections.iter().enumerate() {
                let (t, what) = (Target::Sec(i), format!("{name:?} {:?} {}", d.format, s.label));
                let (h, hs) = run(t, Op::SecHide);
                assert!(h.sections[i].hidden != s.hidden && others(&h, i) == others(&d, i), "{what} hide");
                assert_eq!(open(&apply(&hs, t, &Op::SecHide).unwrap()).unwrap().sections[i].data, s.data, "{what} show again");
                assert_eq!(run(t, Op::SecRemove).0.sections.len(), len - 1, "{what} remove");
                let to = (i + 1) % len;
                assert_eq!(run(t, Op::SecMove(i, to)).0.sections[to].data, s.data, "{what} move");
                if s.title.is_some() { let (x, _) = run(t, Op::SecTitle("A \"new\" title".into())); assert!(x.sections[i].title.as_deref() == Some("A \"new\" title") && others(&x, i) == others(&d, i), "{what} title"); }
                if s.data.is_arr() && s.kind != Type::Other {
                    for at in [0, s.data.arr().len()] {
                        let (x, xs) = run(t, Op::Insert(vec![], at, new_item(s)));
                        assert!(x.sections[i].data.arr().len() == s.data.arr().len() + 1 && others(&x, i) == others(&d, i), "{what} insert");
                        assert_eq!(open(&apply(&xs, t, &Op::Remove(vec![], at)).unwrap()).unwrap().sections[i].data, s.data, "{what} insert, remove");
                    }
                }
                n += 1;
            }
            for (kind, ..) in TEMPLATES { for index in [0, len] {
                let (x, s) = run(Target::Header, Op::SecAdd { kind, title: "Brand new".into(), index, data: None });
                assert!(x.sections.len() == len + 1 && x.sections[index].kind == kind, "{name:?} add {kind:?}");
                assert!(open(&switch_format(&s).unwrap()).unwrap().sections.iter().any(|s| s.name() == "Brand new" && s.kind == kind), "{name:?} add {kind:?}, switch");
            } }
        }
    }
    println!("{n} sections checked");
    assert!(n > 0);
}

#[test]
fn links_inside_text() {
    let t = format!("Fixed {} today", text_link("github.com/a/b/issues/1", "*LLVM* Issue"));
    assert_eq!(t, "Fixed #link(\"https://github.com/a/b/issues/1\")[*LLVM* Issue] today");
    let l = link_at(&t, 20).unwrap();
    assert_eq!((l.url.as_str(), l.label.as_str(), &t[l.range]), ("https://github.com/a/b/issues/1", "*LLVM* Issue", &t[6..t.len() - 6]));
    assert!(link_at(&t, 2).is_none());
}

#[test]
fn headings_and_dates_switch() {
    let Some(dir) = std::env::var_os("RESUMES") else { return };
    for f in std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|x| x == "typ")) {
        let orig = std::fs::read_to_string(f.path()).unwrap().replace("\r\n", "\n");
        if open(&orig).unwrap().format == Format::Plain { continue; }
        for src in [orig.clone(), switch_format(&orig).unwrap()] {
            let d = open(&src).unwrap();
            for (i, s) in d.sections.iter().enumerate() {
                let (t, what) = (Target::Sec(i), format!("{:?} {:?} {}", f.file_name(), d.format, s.label));
                if !s.loose {
                    let off = apply(&src, t, &Op::SecHeading(false)).unwrap_or_else(|e| panic!("{what}: {e}"));
                    let o = open(&off).unwrap();
                    assert!(!o.sections[i].heading && o.sections[i].title == s.title && o.sections[i].data == s.data && others(&o, i) == others(&d, i), "{what} heading off");
                    let sw = open(&switch_format(&off).unwrap()).unwrap();
                    if s.group.is_none() { assert!(sw.sections.iter().any(|x| !x.heading), "{what} heading survives the style switch"); }
                    assert!(to_latex(&off, "x").unwrap().0.contains("\n\\untitledsection") || s.hidden, "{what} latex");
                    assert!(open(&apply(&off, t, &Op::SecHeading(true)).unwrap()).unwrap().sections[i].heading, "{what} heading on");
                }
                if dates_shown(s, &d.sigs).is_none() { continue; }
                for on in [false, true] {
                    let x = apply(&src, t, &Op::SecDates(on)).unwrap_or_else(|e| panic!("{what} dates {on}: {e}"));
                    let o = open(&x).unwrap();
                    assert_eq!(dates_shown(&o.sections[i], &o.sigs), Some(on), "{what} dates {on}");
                    assert!(o.sections[i].data == s.data && others(&o, i) == others(&d, i), "{what} dates {on} keep the data");
                    if s.group.is_none() && !s.grouped { let sw = open(&switch_format(&x).unwrap()).unwrap(); let y = sw.sections.iter().find(|y| y.key == s.key).unwrap(); assert_eq!(dates_shown(y, &sw.sigs), Some(on), "{what} dates {on} after switching"); }
                }
            }
        }
    }
}

#[test]
fn stashed_entries_stay_in_the_file() {
    let Some(dir) = std::env::var_os("RESUMES") else { return };
    let mut n = 0;
    for f in std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|x| x == "typ")) {
        let orig = std::fs::read_to_string(f.path()).unwrap().replace("\r\n", "\n");
        if open(&orig).unwrap().format == Format::Plain { continue; }
        for src in [orig.clone(), switch_format(&orig).unwrap()] {
            let d = open(&src).unwrap();
            for (i, s) in d.sections.iter().enumerate().filter(|(_, s)| s.kind == Type::Entries) {
                let (t, len, what) = (Target::Sec(i), s.data.arr().len(), format!("{:?} {:?} {}", f.file_name(), d.format, s.label));
                if len == 1 { assert!(apply(&src, t, &Op::Show(0, false)).is_err(), "{what} keeps one"); continue; }
                let title = s.data.arr()[1].get("title").unwrap().text().to_string();
                let off = apply(&src, t, &Op::Show(1, false)).unwrap_or_else(|e| panic!("{what}: {e}"));
                let o = open(&off).unwrap();
                assert!(o.sections[i].kind == Type::Entries && o.sections[i].data.arr().len() == len && o.sections[i].printed() == len - 1 && others(&o, i) == others(&d, i), "{what} stash");
                let sw = open(&switch_format(&off).unwrap()).unwrap();
                let find = |d: &Doc| d.sections.iter().flat_map(|s| s.data.arr().to_vec()).find(|e| e.get("title").map(Val::text) == Some(&title)).unwrap_or_else(|| panic!("{what}: {title} is lost"));
                let (a, b) = (find(&o), find(&sw));
                assert!(!printed(&a) && !printed(&b) && a.get("bullets") == b.get("bullets") && a.get("from") == b.get("from"), "{what} stash survives the style switch");
                assert!(to_latex(&off, "x").unwrap().0.matches("\\entryheading{").count() + 1 == to_latex(&src, "x").unwrap().0.matches("\\entryheading{").count() || s.hidden, "{what} latex");
                let on = open(&apply(&off, t, &Op::Show(1, true)).unwrap()).unwrap();
                assert_eq!(on.sections[i].data, s.data, "{what} back again");
                n += 1;
            }
        }
    }
    assert!(n > 0);
}

#[test]
fn rules_before_the_content_stay_in_the_preamble() {
    let src = "#let accent = blue\n#show link: underline\n#set text(size: 9pt)\n#let section(content, title: \"\") = {\n  title\n  pad(content)\n}\n#section(title: \"One\")[\n  Text\n]\n";
    let d = open(src).unwrap();
    assert_eq!(d.sections.iter().map(|s| s.name()).collect::<Vec<_>>(), ["One"]);
}

#[test]
fn colours_and_completion() {
    use pepe_resume::syntax::{self, Kind};
    let src = "// note\n#let data = (\n  title: \"Built *fast* tools\",\n  size: 11pt,\n  ti\n)\n#set text(fo)\n";
    let c = syntax::typst(src);
    let has = |t: &str, k: Kind| assert!(c.iter().any(|(r, x)| &src[r.clone()] == t && *x == k), "{t} {c:?}");
    has("// note", Kind::Comment); has("title", Kind::Field); has("*fast*", Kind::Strong); has("11pt", Kind::Number); has("let", Kind::Keyword);
    assert!(c.windows(2).all(|w| w[0].0.end <= w[1].0.start));
    assert!(syntax::latex("\\begin{a} 12pt % x").iter().any(|p| p.1 == Kind::Comment));
    let e = pepe_resume::engine::Engine::new();
    let root = std::env::temp_dir();
    let at = |after: &str| { let i = src.find(after).unwrap() + after.len(); let (from, l) = e.complete(&root, "a.typ", src, i, false); (src[from..i].to_string(), l) };
    let (w, l) = at("11pt,\n  ti"); assert_eq!((w.as_str(), l[0].label.as_str(), l[0].insert.as_str()), ("ti", "title", "title: "));
    let (w, l) = at("text(fo"); assert_eq!(w, "fo"); assert!(l.iter().any(|s| s.label == "font"), "{l:?}");
}

#[test]
fn sparse_imports_still_print() {
    use pepe_resume::import::{from_json, Style};
    let e = pepe_resume::engine::Engine::new();
    let j = serde_json::json!({ "name": "Test Person", "contact": [{ "text": "a@example.com", "url": "mailto:a@example.com" }], "summary": "Hello.",
        "experience": [{ "title": "Role" }], "open_source": [{ "title": "Lib", "from": "2026" }], "projects": [{ "title": "Widget", "bullets": ["Built *a thing* quickly."] }], "education": [{ "institution": "School" }], "positions": ["Lead"], "skills": { "Tools": "One, Two" } });
    for style in [Style::Sde, Style::Cv] {
        let (src, _) = from_json(&j, style).unwrap();
        assert!(src.contains("a@example.com") && !src.contains("you@example.com"));
        let p = e.preview(&std::env::temp_dir(), "a.typ", &src, 0.3).map_err(|d| d[0].message.clone()).unwrap();
        let text: String = p.pages.iter().flat_map(|p| &p.text).map(|t| t.text.as_str()).collect::<Vec<_>>().join(" ");
        for w in ["Widget", "Role", "Lib", "School", "Lead"] { assert!(text.contains(w), "{w} missing"); }
        let (_, notes) = from_json(&serde_json::json!({ "name": "X" }), style).unwrap();
        assert!(notes.iter().any(|n| n.contains("contact")));
        assert!(e.preview(&std::env::temp_dir(), "b.typ", &from_json(&serde_json::json!({ "name": "X" }), style).unwrap().0, 0.3).is_ok());
    }
}
