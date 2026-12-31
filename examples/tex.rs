// cargo run --example tex -- <in.typ> [out.tex]
// Without an output file it writes latex/<name>.tex beside the resume, as saving in the program does.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p = std::path::Path::new(&a[1]);
    let src = std::fs::read_to_string(p).unwrap().replace("\r\n", "\n");
    let (tex, warn) = pepe_resume::latex::to_latex(&src, &p.file_stem().unwrap().to_string_lossy()).unwrap();
    warn.iter().for_each(|w| println!("  {w}"));
    match a.get(2) {
        Some(out) => std::fs::write(out, tex).unwrap(),
        None => println!("{}", pepe_resume::files::save_twin(p.parent().unwrap(), &p.file_name().unwrap().to_string_lossy(), &tex, false).unwrap()),
    }
}
