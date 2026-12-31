// The layout settings, the central file, and the choice of highlights or summary.
// RESUMES=<folder with .typ files> cargo test
use pepe_resume::{doc::*, engine::Engine, hub::{self, Hub}, import::*, latex::to_latex, layout::*};
use serde_json::json;
use std::path::PathBuf;

fn resumes() -> Vec<(String, String)> {
    let mut all = vec![("sde.typ".to_string(), template(Style::Sde).replace("\r\n", "\n")), ("cv.typ".to_string(), template(Style::Cv).replace("\r\n", "\n"))];
    if let Some(dir) = std::env::var_os("RESUMES") {
        for f in std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|x| x == "typ")) {
            let s = std::fs::read_to_string(f.path()).unwrap().replace("\r\n", "\n");
            if open(&s).unwrap().format != Format::Plain { all.push((f.file_name().to_string_lossy().into(), s)); }
        }
    }
    all
}
fn other(k: &Knob, v: &Set) -> Set {
    match k.unit { Unit::Colour => Set::Text("#a11b2c".into()), Unit::Font => Set::Text("New Computer Modern".into()), Unit::Paper => Set::Text("us-letter".into()), Unit::Cm | Unit::Em => Set::Num(((v.num() + 0.25) * 100.0).round() / 100.0), _ => Set::Num(v.num() + 1.0) }
}
struct Dir(PathBuf);
impl Dir { fn new(n: &str) -> Dir { let d = std::env::temp_dir().join(format!("pepe-resume-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); Dir(d) } }
impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

/// Every setting can be changed in every resume and both code styles, changes nothing else, and still prints.
#[test]
fn every_setting_changes_only_itself() {
    let e = Engine::new();
    let mut n = 0;
    for (f, src) in resumes() { for src in [src.clone(), switch_format(&src).unwrap()] {
        let before = all(&src);
        assert!(before.len() >= 24, "{f}: {}", before.len());
        let d = open(&src).unwrap();
        for (k, v) in &before {
            assert_eq!(set(&src, k.key, v).unwrap(), src, "{f} {} set to itself", k.key);
            let to = other(k, v);
            let s = set(&src, k.key, &to).unwrap_or_else(|e| panic!("{f} {}: {e}", k.key));
            for (q, w) in all(&s) {
                let was = &before.iter().find(|b| b.0.key == q.key).unwrap().1;
                // Bullets follow the line spacing until they get their own.
                if q.key == "bulletSpacing" && k.key == "lineSpacing" { assert_eq!(w, to); continue; }
                assert_eq!(&w, if q.key == k.key { &to } else { was }, "{f}: {} changed {}", k.key, q.key);
            }
            let x = open(&s).unwrap();
            assert!(x.sections.len() == d.sections.len() && x.sections.iter().zip(&d.sections).all(|(a, b)| a.data == b.data), "{f} {} left the text alone", k.key);
            to_latex(&s, "x").unwrap();
            n += 1;
        }
        // all at once, on the page
        let m = before.iter().map(|(k, v)| (k.key.to_string(), other(k, v).json())).collect();
        let s = set_all(&src, &m).unwrap();
        e.preview(&std::env::temp_dir(), "a.typ", &s, 0.2).unwrap_or_else(|d| panic!("{f}: {}", d[0].message));
        assert!(to_latex(&s, "x").unwrap().0.contains("{HTML}{A11B2C}"));
        let back = before.iter().map(|(k, v)| (k.key.to_string(), v.json())).collect();
        assert_eq!(all(&set_all(&s, &back).unwrap()), before, "{f} goes back");
    } }
    println!("{n} changes");
    let s = &resumes()[0].1;
    for (k, v) in [("bodySize", Set::Num(200.0)), ("accent", Set::Text("banana".into())), ("font", Set::Text("a\"b".into())), ("paper", Set::Text("x".into())), ("lineSpacing", Set::Num(f64::NAN))] { assert!(set(s, k, &v).is_err(), "{k}"); }
    assert_eq!(get(&set(s, "accent", &Set::Text("abc".into())).unwrap(), "accent"), Some(Set::Text("#aabbcc".into())));
}

#[test]
fn fits_on_one_page() {
    let e = Engine::new();
    let pages = |s: &str| e.preview(&std::env::temp_dir(), "a.typ", s, 0.1).ok().map(|p| p.pages.len());
    let mut s = template(Style::Sde).replace("\r\n", "\n");
    assert_eq!(fit_one_page(&s, pages).unwrap(), s, "nothing to do");
    let i = open(&s).unwrap().sections.iter().position(|s| s.kind == Type::Bullets).unwrap();
    while pages(&s) == Some(1) { for _ in 0..2 { s = apply(&s, Target::Sec(i), &Op::Insert(vec![], 0, pepe_resume::typ::Val::str("One more point."))).unwrap(); } }
    let t = fit_one_page(&s, pages).unwrap();
    assert!(pages(&t) == Some(1) && open(&t).unwrap().sections[i].data == open(&s).unwrap().sections[i].data);
    for _ in 0..80 { s = apply(&s, Target::Sec(i), &Op::Insert(vec![], 0, pepe_resume::typ::Val::str("One more point."))).unwrap(); }
    assert!(fit_one_page(&s, pages).is_err());
}

#[test]
fn highlights_or_summary_under_the_name() {
    let e = Engine::new();
    for (f, src) in resumes() { for src in [src.clone(), switch_format(&src).unwrap()] {
        let mut s = src.clone();
        for want in [(true, false), (false, true), (true, true), (false, false), (true, false)] {
            s = set_intro(&s, want.0, want.1, (None, None)).unwrap_or_else(|e| panic!("{f} {want:?}: {e}"));
            assert_eq!(intro(&open(&s).unwrap()), want, "{f}");
            e.preview(&std::env::temp_dir(), "a.typ", &s, 0.1).unwrap_or_else(|d| panic!("{f} {want:?}: {}", d[0].message));
        }
        assert_eq!(set_intro(&s, true, false, (None, None)).unwrap(), s, "{f}: choosing the same again changes nothing");
    } }
}

#[test]
fn the_central_file_shares_layout_and_details() {
    let (e, d) = (Engine::new(), Dir::new("hub"));
    let at = |n: &str| d.0.join(n);
    let read = |n: &str| std::fs::read_to_string(at(n)).unwrap();
    let mine = |s| template(s).replace("\r\n", "\n").replace("+00 0000000000", "+12 3456789012").replace("+000000000000", "+123456789012").replace("you@example.com", "me@example.org").replace("github.com/you", "github.com/me").replace("Your project", "Widget").replace("Your Name", "A. Person");
    let (sde, cv) = (mine(Style::Sde), mine(Style::Cv));
    for (n, s) in [("a.typ", &sde), ("b.typ", &cv), ("own.typ", &sde)] { std::fs::write(at(n), s).unwrap(); }
    std::fs::create_dir(at("Sent")).unwrap(); std::fs::write(at("Sent/old.typ"), &sde).unwrap();
    let mut h = Hub::near(&d.0, "a.typ").unwrap();
    assert!(!h.exists());
    // layout
    h.set_own("own.typ", true);
    let new = set(&set(&sde, "accent", &Set::Text("#112233".into())).unwrap(), "bodySize", &Set::Num(9.0)).unwrap();
    let c = h.learn(&sde, &new);
    assert_eq!(c.len(), 2);
    assert_eq!(h.followers("a.typ"), ["b.typ"], "not itself, not the one with its own layout, not other folders");
    let (done, bad) = h.rewrite(&e, &h.followers("a.typ"), true, true, |s| set_all(s, &c));
    assert_eq!((done, bad), (vec!["b".to_string()], vec![]));
    assert!(get(&read("b.typ"), "accent") == Some(Set::Text("#112233".into())) && at("b.pdf").exists() && at("latex/b.tex").exists() && at(".pepe-resume/backups/b.typ").exists());
    assert_eq!((read("own.typ"), read("Sent/old.typ")), (sde.clone(), sde.clone()));
    // details
    h.gather(&["a.typ"]);
    h.write().unwrap();
    let h = Hub::near(&d.0, "Sent/old.typ").unwrap();
    assert!(h.exists() && !h.follows("Sent/old.typ") && !h.follows("own.typ") && h.follows("a.typ") && h.shared()["bodySize"] == json!(9.0));
    let m = h.as_resume().unwrap();
    e.preview(&d.0, "x.typ", &m, 0.2).map_err(|x| x[0].message.clone()).unwrap();
    let old = hub::collect(&open(&m).unwrap());
    assert_eq!(old["contact"], h.details()["contact"], "nothing is lost on the way");
    assert!(h.details()["contact"].as_array().unwrap().len() == 3 && h.details().get("achievements").is_none_or(|a| a.as_array().unwrap().is_empty()), "sample text stays out");
    // a new phone number and project title reach the resumes that still have the old ones
    let next = m.replace("+12 3456789012", "+11 1111111111").replace("+123456789012", "+111111111111").replace("title: \"Widget\"", "title: \"Renamed\"");
    let c = hub::changes(&old, &hub::collect(&open(&next).unwrap()));
    assert_eq!(c.len(), 3, "{c:?}");
    std::fs::write(at("own.typ"), sde.replace("+12 3456789012", "+99 tailored")).unwrap();
    let r = h.reach(&c);
    assert_eq!(r.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["a.typ", "b.typ", "own.typ"]);
    h.rewrite(&e, &["a.typ".into(), "own.typ".into()], false, false, |s| Ok(hub::apply(s, &c).0));
    assert!(read("a.typ").contains("+11 1111111111") && read("a.typ").contains("Renamed") && !read("b.typ").contains("Renamed"));
    assert!(read("own.typ").contains("+99 tailored") && read("own.typ").contains("Renamed"), "a tailored value stays");
    // a broken file is never overwritten
    std::fs::write(at(hub::FILE), "{ oops").unwrap();
    assert!(Hub::near(&d.0, "a.typ").is_err());
}

/// The real resumes go into the central file and out again without losing a word.
#[test]
fn details_survive_the_trip() {
    let e = Engine::new();
    for (f, src) in resumes() {
        let a = hub::collect(&open(&src).unwrap());
        let m = hub::as_resume(&a).unwrap_or_else(|e| panic!("{f}: {e}"));
        e.preview(&std::env::temp_dir(), "a.typ", &m, 0.1).unwrap_or_else(|d| panic!("{f}: {}", d[0].message));
        let b = hub::collect(&open(&m).unwrap());
        for k in ["name", "contact", "summary", "highlights", "achievements", "positions", "skills"] { assert_eq!(a.get(k), b.get(k), "{f} {k}"); }
        for k in ["experience", "open_source", "projects", "education"] { let (x, y) = (a.get(k).and_then(|x| x.as_array()).cloned().unwrap_or_default(), b.get(k).and_then(|x| x.as_array()).cloned().unwrap_or_default()); assert_eq!(x.len(), y.len(), "{f} {k}"); for (x, y) in x.iter().zip(&y) { for (q, v) in x.as_object().unwrap() { assert_eq!(v, &y[q], "{f} {k} {q}"); } } }
        assert!(hub::changes(&a, &a).is_empty());
    }
}
