// PepeResume in the terminal: pepe-resume-tui [folder or file.typ]
fn main() {
    if let Err(e) = pepe_resume::tui::run(std::env::args_os().nth(1).map(Into::into)) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
