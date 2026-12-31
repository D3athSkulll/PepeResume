// cargo run --example hub -- <folder>      Fills the folder's central file and lists what is in it.
fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let mut h = pepe_resume::hub::Hub::near(std::path::Path::new(&dir), "").unwrap();
    h.gather(&["Shivam_CV.typ", "Shivam_SDE.typ"]);
    h.write().unwrap();
    println!("resumes: {:?}", h.resumes());
    for (k, v) in h.details() { match v.as_array() { Some(a) => { println!("{k}: {}", a.len()); for x in a { println!("   {}", ["title", "institution", "category", "text", "label"].iter().find_map(|k| x[*k].as_str()).or(x.as_str()).unwrap_or("?").chars().take(90).collect::<String>()); } } None => println!("{k}: {}", v.as_str().unwrap_or("").chars().take(80).collect::<String>()) } }
}
