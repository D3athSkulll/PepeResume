// Embeds the icon and version info.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    let out = std::env::var("OUT_DIR").unwrap();
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc");
    let res = format!("{out}/app.{}", if msvc { "res" } else { "o" });
    let ok = std::process::Command::new("windres").args(["assets/app.rc", "-O", if msvc { "res" } else { "coff" }, "-o", &res]).status().is_ok_and(|s| s.success());
    if ok { println!("cargo:rustc-link-arg-bins={res}"); } else { println!("cargo:warning=windres not found: the exe will have no icon"); }
}
