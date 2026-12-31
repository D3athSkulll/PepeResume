// cargo run --example knob -- <in.typ> <out.typ> key=value …      Changes layout settings from the command line.
use pepe_resume::layout::{all, set, Set, Unit, knob};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = std::fs::read_to_string(&a[1]).unwrap().replace("\r\n", "\n");
    if a.len() < 3 { for (k, v) in all(&s) { println!("{:16} {:?}", k.key, v); } return; }
    for kv in &a[3..] { let (k, v) = kv.split_once('=').unwrap(); let v = if matches!(knob(k).unwrap().unit, Unit::Colour | Unit::Font | Unit::Paper) { Set::Text(v.into()) } else { Set::Num(v.parse().unwrap()) }; s = set(&s, k, &v).unwrap(); }
    std::fs::write(&a[2], s).unwrap();
}
