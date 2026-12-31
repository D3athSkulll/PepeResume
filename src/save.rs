// Saving, shared by the window and the terminal version.
use crate::{doc, engine::Engine, files, latex, typ::R};
use std::path::Path;

pub struct Options<'a> { pub pdf: bool, pub tex: bool, pub replace_tex: bool, pub crlf: bool, /** What the file looked like when it was opened; None overwrites. */ pub expect: Option<&'a str> }
pub enum Outcome { /** Another program changed the file first; nothing was written. */ Conflict, Saved { stamp: String, wrote: Vec<String>, problems: Vec<String> } }

/// Writes the source, then the PDF and LaTeX beside it. Each replaced file is backed up first.
pub fn save(engine: &Engine, root: &Path, rel: &str, src: &str, o: Options) -> R<Outcome> {
    let text = if o.crlf { src.replace('\n', "\r\n") } else { src.to_string() };
    let r = files::save(root, rel, &text, o.expect)?;
    if r["conflict"] == true { return Ok(Outcome::Conflict); }
    let name = rel.rsplit('/').next().unwrap_or(rel);
    let (stem, typ) = (name.rsplit_once('.').map_or(name, |x| x.0), rel.to_lowercase().ends_with(".typ"));
    let (mut wrote, mut problems) = (vec![name.to_string()], vec![]);
    if typ && o.pdf {
        let target = files::inside(root, rel)?.with_extension("pdf");
        match engine.pdf(root, rel, src).and_then(|b| files::write_with_backup(root, &target, &b)) { Ok(()) => wrote.push(format!("{stem}.pdf")), Err(e) => problems.push(format!("The PDF was not updated: {e}")) }
    }
    if typ && o.tex && doc::open(src).is_ok_and(|d| d.format != doc::Format::Plain) {
        match latex::to_latex(src, stem).and_then(|t| files::save_twin(root, rel, &t.0, o.replace_tex)) { Ok(p) => wrote.push(p), Err(e) => problems.push(e) }
    }
    Ok(Outcome::Saved { stamp: r["stamp"].as_str().unwrap_or("").into(), wrote, problems })
}
