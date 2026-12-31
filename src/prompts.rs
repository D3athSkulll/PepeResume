// Prompts for AI assistants. The numbers in them were
// measured from the project bullets in Shivam_SDE.typ and Shivam_CV.typ.
use crate::doc::Doc;
use crate::latex::{icon_for, name_of, NAMES};
use crate::typ::{parse_prefix, split_list, value, Val, R};

pub const BULLET_MIN: usize = 105;
pub const BULLET_MAX: usize = 125;
pub struct Prompt { pub group: &'static str, pub name: &'static str, pub at: &'static str, pub text: &'static str }
pub const GROUPS: [&str; 3] = ["Import a resume", "Add a project", "Tailor and improve"];
pub const PROMPTS: &[Prompt] = &[
    Prompt { group: "Import a resume", name: "1. Any resume to JSON", at: "Copies everything exactly. Attach the PDF or Word file, or paste the text below the prompt.", text: include_str!("../assets/prompts/import-1-parse.txt") },
    Prompt { group: "Import a resume", name: "2. Into the SDE format", at: "One dense page for software roles. Paste your resume or the JSON from step 1 below it.", text: include_str!("../assets/prompts/import-2-sde.txt") },
    Prompt { group: "Import a resume", name: "2. Into the CV format", at: "The full record, with a summary and projects grouped by type. Paste your resume or the JSON below it.", text: include_str!("../assets/prompts/import-3-cv.txt") },
    Prompt { group: "Add a project", name: "1. Update the README", at: "Paste it into an AI coding assistant that has the project’s source code open.", text: include_str!("../assets/prompts/project-1-readme.txt") },
    Prompt { group: "Add a project", name: "2. Turn the README into a project", at: "Paste it into any AI chat, then add the README below it.", text: include_str!("../assets/prompts/project-2-points.txt") },
    Prompt { group: "Add a project", name: "3. Fix the style of existing points", at: "Paste it into any AI chat, then add your rough points below it.", text: include_str!("../assets/prompts/project-3-style.txt") },
    Prompt { group: "Tailor and improve", name: "Match a job description", at: "Your open resume is filled in for you. Paste the job description at the end.", text: include_str!("../assets/prompts/tailor-1-job.txt") },
    Prompt { group: "Tailor and improve", name: "Polish the writing", at: "Your open resume is filled in for you. The answer is a new version to import.", text: include_str!("../assets/prompts/tailor-2-polish.txt") },
    Prompt { group: "Tailor and improve", name: "Get a strict review", at: "Your open resume is filled in for you. The answer is advice to read, not to import.", text: include_str!("../assets/prompts/tailor-3-review.txt") },
];

/// Reads the "( title: …, bullets: (…) )" block an assistant replied with.
pub fn read_project(text: &str) -> R<Val> {
    let none = "No project found in that text. Paste the whole block, from ( to the last ).";
    let at = crate::re!(r"\(\s*(?://[^\n]*\s*)*title\s*:").find(text).ok().flatten().ok_or(none)?.start();
    let mut e = value(text, &parse_prefix(text, at).ok_or(none)?);
    if e.get("title").and_then(Val::as_str).is_none() { return Err(none.into()); }
    if let Some(Val::Str(s)) = e.get("bullets").cloned() { e.set("bullets", Val::Arr(vec![Val::Str(s)])); }
    if !e.get("bullets").is_some_and(|b| b.is_arr() && b.arr().iter().all(|x| x.as_str().is_some())) { return Err("The project has no readable list of bullets".into()); }
    if e.has("links") && !e.get("links").is_some_and(|l| l.arr().iter().all(|l| l.arr().len() == 2 && l.arr().iter().all(|x| x.as_str().is_some()))) { e.unset("links"); }
    for k in ["from", "to"] { if e.has(k) && !e.get(k).and_then(Val::date).is_some_and(|d| (1..=12).contains(&d.0)) { e.unset(k); } }
    if let Some(Val::Str(t)) = e.get("tech").cloned() { e.set("tech", Val::Arr(split_list(&t).into_iter().map(Val::Str).collect())); }
    Ok(Val::Obj(e.obj().iter().filter(|(_, v)| !matches!(v, Val::Null | Val::Raw(_))).cloned().collect()))
}
pub fn bullets_outside_range(e: &Val) -> usize {
    e.get("bullets").map_or(0, |b| b.arr().iter().filter(|b| !(BULLET_MIN..=BULLET_MAX).contains(&b.text().chars().filter(|c| !"*`\\".contains(*c)).count())).count())
}
/// Link texts and icon names are different things in files without the link switch.
pub fn adapt(src: &str, doc: &Doc, mut e: Val) -> Val {
    if src.contains("\n#let link_style") { return e; }
    let icons = crate::doc::icons(src, doc) == Some(true);
    if let Some(l) = e.get("links").cloned() {
        e.set("links", Val::Arr(l.arr().iter().map(|l| match l.arr() {
            [u, t] => Val::Arr(vec![u.clone(), Val::str(if icons { NAMES.iter().find(|n| n.1 == t.text()).map_or_else(|| icon_for(u.text(), t.text()), |n| n.0) } else { name_of(t.text()) })]),
            _ => l.clone(),
        }).collect()));
    }
    e
}
