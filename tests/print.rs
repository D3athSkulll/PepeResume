// What ends up on the page, and what is written to disk. Runs on the two templates, and on your own resumes too with
// RESUMES=<folder with .typ files> cargo test
use pepe_resume::{doc::*, engine::{Engine, Preview}, files, import::*, latex::to_latex, pagemap, save};
use std::path::PathBuf;

fn resumes() -> Vec<(String, String)> {
    let mut all = vec![("sde".to_string(), template(Style::Sde).replace("\r\n", "\n")), ("cv".to_string(), template(Style::Cv).replace("\r\n", "\n"))];
    if let Some(dir) = std::env::var_os("RESUMES") {
        for f in std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|x| x == "typ")) {
            let s = std::fs::read_to_string(f.path()).unwrap().replace("\r\n", "\n");
            if open(&s).unwrap().format != Format::Plain { all.push((f.file_name().to_string_lossy().into(), s)); }
        }
    }
    all
}
fn print(e: &Engine, what: &str, src: &str) -> Preview { e.preview(&std::env::temp_dir(), "a.typ", src, 0.2).unwrap_or_else(|d| panic!("{what}: {}", d[0].message)) }
fn words(p: &Preview) -> String { p.pages.iter().flat_map(|p| p.text.iter().map(|r| r.text.as_str())).collect::<Vec<_>>().join("|") }
fn regions(p: &Preview, src: &str) -> Vec<pagemap::Region> { pagemap::regions(&open(src).unwrap(), &p.pages.iter().map(|p| &p.text[..]).collect::<Vec<_>>()) }
struct Dir(PathBuf);
impl Dir { fn new(n: &str) -> Dir { let d = std::env::temp_dir().join(format!("pepe-resume-{n}-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); Dir(d) } }
impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

/// Headings and dates can be hidden everywhere, and each section is still found on the page.
#[test]
fn headings_and_dates_print() {
    let e = Engine::new();
    for (f, src) in resumes() {
        for (i, s) in open(&src).unwrap().sections.iter().enumerate().filter(|(_, s)| !s.loose && !s.hidden) {
            let mut now = src.clone();
            for on in [false, true] {
                now = apply(&now, Target::Sec(i), &Op::SecHeading(on)).unwrap();
                let p = print(&e, &f, &now);
                assert!(regions(&p, &now).iter().any(|g| g.sec == Target::Sec(i)), "{f} {} is found on the page, heading {on}", s.name());
                if !s.grouped && s.name().len() > 9 { assert_eq!(words(&p).contains(s.name()), on, "{f} {}", s.name()); }
            }
            if dates_shown(s, &open(&src).unwrap().sigs).is_some() { for on in [false, true] { now = apply(&now, Target::Sec(i), &Op::SecDates(on)).unwrap(); print(&e, &f, &now); } }
        }
    }
}

#[test]
fn stash_prints_only_the_ticked_entries() {
    let e = Engine::new();
    for (f, src) in resumes() { for src in [src.clone(), switch_format(&src).unwrap()] {
        let d = open(&src).unwrap();
        let Some(i) = d.sections.iter().position(|s| s.kind == Type::Entries && s.data.arr().len() > 1) else { continue };
        let title = d.sections[i].data.arr()[1].get("title").unwrap().text().to_string();
        let count = |s: &str| words(&print(&e, &f, s)).matches(&title).count();
        let was = count(&src);
        assert!(was > 0, "{f} {title}");
        let off = apply(&src, Target::Sec(i), &Op::Show(1, false)).unwrap();
        assert_eq!(count(&off), was - 1, "{f} {title}");
        assert_eq!(count(&apply(&off, Target::Sec(i), &Op::Show(1, true)).unwrap()), was, "{f} {title}");
    } }
}

/// Switching between labels and icons must not move the lines.
#[test]
fn icons_keep_the_layout() {
    let e = Engine::new();
    for (f, src) in resumes() {
        let Some(was) = icons(&src, &open(&src).unwrap()) else { continue };
        let tops = |s: &str| regions(&print(&e, &f, s), s).iter().map(|g| (g.page, (g.y0 * 10.0).round())).collect::<Vec<_>>();
        assert_eq!(tops(&src), tops(&set_icons(&src, !was).unwrap()), "{f}");
    }
}

/// Every resume survives a trip through JSON into both styles, and the page still compiles.
#[test]
fn resumes_import_from_json() {
    let e = Engine::new();
    let own: Vec<_> = resumes().into_iter().filter(|r| r.0.ends_with(".typ") && !r.1.contains("you@example.com")).collect();
    for (f, src) in own { for style in [Style::Sde, Style::Cv] {
        let j = to_json(&open(&src).unwrap());
        let answer = format!("Here it is:\n```json\n{}\n```\nDone.", serde_json::to_string_pretty(&j).unwrap());
        let (new, _) = from_json(&find_json(&answer).unwrap(), style).unwrap();
        let (n, w) = (to_json(&open(&new).unwrap()), words(&print(&e, &f, &new)));
        for k in ["experience", "open_source", "achievements", "positions", "skills", "projects"] { assert_eq!(n[k].as_array().map_or(0, |a| a.len()), j[k].as_array().map_or(0, |a| a.len()), "{f} {style:?} {k}"); }
        for x in j["projects"].as_array().into_iter().chain(j["experience"].as_array()).flatten() { let x = x["title"].as_str().unwrap(); assert!(w.contains(x), "{f} {style:?}: {x} is printed"); }
        assert!(!w.contains("Your project") && !w.contains("example.com"), "{f} {style:?}: no placeholder is left {w}");
        to_latex(&new, "x").unwrap();
    } }
    // the untidy answers assistants give
    let messy = r#"{"name":"A B","contact":["a@b.co","+91 99999 00000",{"label":"","href":"https://github.com/ab"}],"summary":"C# & $5k @ 50% _x_ [y]","education":{"institution":"U","degree":"D","from":2023},"experience":[{"title":"Dev **@** X","from":"May 2026","to":null,"tech":"Rust, Go (net, http)","links":["https://x.y"],"bullets":["Cut cost by **40%** for #1 client *now","Used \"quotes\" and C:\\dir"]},{"title":"No dates","bullets":[]}],"skills":{"Languages":["C#","C++"]},"other":[{"title":"Certifications","bullets":["AWS"]}]}"#;
    for style in [Style::Sde, Style::Cv] {
        let w = words(&print(&e, "messy", &from_json(&find_json(messy).unwrap(), style).unwrap().0));
        for x in ["C#", "No dates", "Certifications", "AWS", "May 2026"] { assert!(w.contains(x), "{style:?} {x}: {w}"); }
    }
    for bad in ["", "hello", "{\"a\": 1}", "{\"name\": \"x\","] { assert!(find_json(bad).and_then(|j| from_json(&j, Style::Sde)).is_err(), "{bad}"); }
}

#[test]
fn saving_keeps_what_it_replaces() {
    let (e, d, src) = (Engine::new(), Dir::new("save"), template(Style::Sde).replace("\r\n", "\n"));
    let at = |p: &str| d.0.join(p);
    files::create(&d.0, "a.typ", &src).unwrap();
    let stamp = files::read(&d.0, "a.typ").unwrap()["stamp"].as_str().unwrap().to_string();
    let go = |expect: Option<&str>, replace_tex| save::save(&e, &d.0, "a.typ", &src, save::Options { pdf: true, tex: true, replace_tex, crlf: false, expect }).unwrap();
    assert!(matches!(go(Some(&stamp), false), save::Outcome::Saved { problems, .. } if problems.is_empty()));
    assert!(std::fs::read(at("a.pdf")).unwrap().starts_with(b"%PDF") && at("latex/a.tex").exists());
    // someone else edits the file
    std::fs::write(at("a.typ"), "x").unwrap();
    assert!(matches!(go(Some(&stamp), false), save::Outcome::Conflict));
    // a hand-edited LaTeX file is left alone
    std::fs::write(at("latex/a.tex"), "mine").unwrap();
    assert!(matches!(go(None, false), save::Outcome::Saved { .. }));
    assert_eq!(std::fs::read_to_string(at("latex/a.tex")).unwrap(), "mine");
    assert!(at(".pepe-resume/backups/a.typ").is_dir(), "the old version is kept");
}

#[test]
fn file_tree_works_like_a_project() {
    let d = Dir::new("tree");
    let r = &d.0;
    assert_eq!(files::new_project(r, "Google", template(Style::Sde)).unwrap(), "Google/main.typ");
    files::new_folder(r, "Google", "images").unwrap();
    assert_eq!(files::new_file(r, "Google", "cover", template(Style::Cv)).unwrap(), "Google/cover.typ");
    assert_eq!(files::rename(r, "Google", "Google 2027").unwrap(), "Google 2027");
    let names: Vec<_> = files::tree(r).into_iter().map(|i| i.path).collect();
    for n in ["Google 2027/images", "Google 2027/main.typ", "Google 2027/cover.typ"] { assert!(names.iter().any(|x| x == n), "{names:?}"); }
    for bad in ["", "../x", "a/b", "c:d"] { assert!(files::new_project(r, bad, "").is_err(), "{bad:?}"); }
    assert!(files::new_file(r, "Google 2027", "main.typ", "x").is_err(), "never overwrites");
    files::trash(r, "Google 2027").unwrap();
    assert!(!r.join("Google 2027").exists() && std::fs::read_dir(r.join(".pepe-resume/trash")).unwrap().count() == 1, "deleting keeps a copy");
}

/// A dot never ends or starts a line of highlights, however many there are.
#[test]
fn highlights_wrap_without_loose_dots() {
    let e = Engine::new();
    for (f, src) in resumes() { for src in [src.clone(), switch_format(&src).unwrap()] {
        let Some(i) = open(&src).unwrap().sections.iter().position(|s| s.kind == Type::Tags && !s.hidden) else { continue };
        let before = regions(&print(&e, &f, &src), &src);
        let mut s = src.clone();
        for n in 0..14 {
            s = apply(&s, Target::Sec(i), &Op::Insert(vec![], open(&s).unwrap().sections[i].data.arr().len(), pepe_resume::typ::Val::str(format!("Added item {n}")))).unwrap();
            let (p, d) = (print(&e, &f, &s), open(&s).unwrap());
            let g = *regions(&p, &s).iter().find(|g| g.sec == Target::Sec(i)).unwrap();
            let mut lines: Vec<(f32, Vec<(f32, String)>)> = vec![];
            for r in p.pages[g.page].text.iter().filter(|r| r.y > g.y0 + 14.0 && r.y < g.y1 + 2.0 && !r.text.trim().is_empty()) { match lines.iter_mut().find(|l| (l.0 - r.y).abs() < 1.0) { Some(l) => l.1.push((r.x, r.text.trim().into())), None => lines.push((r.y, vec![(r.x, r.text.trim().into())])) } }
            for l in &mut lines { l.1.sort_by(|a, b| a.0.total_cmp(&b.0)); assert!(!l.1[0].1.starts_with('•') && !l.1.last().unwrap().1.ends_with('•'), "{f} {n}: {:?}", l.1); }
            assert_eq!(d.sections[i].data.arr().last().unwrap().text(), format!("Added item {n}"));
        }
        // with the original items the page looks exactly as before
        for _ in 0..14 { let n = open(&s).unwrap().sections[i].data.arr().len(); s = apply(&s, Target::Sec(i), &Op::Remove(vec![], n - 1)).unwrap(); }
        let after = regions(&print(&e, &f, &s), &s);
        assert_eq!(before.iter().map(|g| (g.page, g.y0.round())).collect::<Vec<_>>(), after.iter().map(|g| (g.page, g.y0.round())).collect::<Vec<_>>(), "{f}");
        assert_eq!(open(&switch_format(&s).unwrap()).unwrap().sections[i].data, open(&src).unwrap().sections[i].data, "{f}");
    } }
}
