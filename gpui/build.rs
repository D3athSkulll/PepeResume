// Embeds the icon and version info.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    println!("cargo:rerun-if-changed=../assets/app.rc");
    println!("cargo:rerun-if-changed=../assets/icon.ico");
    let res = format!("{}/app.o", std::env::var("OUT_DIR").unwrap());
    let ok = std::process::Command::new("windres").current_dir("..").args(["assets/app.rc", "-O", "coff", "-o", &res]).status().is_ok_and(|s| s.success());
    if ok { println!("cargo:rustc-link-arg-bins={res}"); } else { println!("cargo:warning=windres not found: the exe will have no icon"); }
}
