//! On Windows the program carries its icon in itself.
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../../packaging/icon/erle.ico");
    let is = |name: &str, what: &str| std::env::var(name).is_ok_and(|v| v == what);
    if !is("CARGO_CFG_TARGET_OS", "windows") || !is("CARGO_CFG_TARGET_ENV", "gnu") {
        return;
    }
    let out = std::env::var("OUT_DIR").expect("cargo says where");
    let (rc, res) = (format!("{out}/erle.rc"), format!("{out}/erle.res.o"));
    let icon = std::fs::canonicalize("../../packaging/icon/erle.ico").expect("the icon is in the repository");
    let icon = icon.display().to_string().replace(r"\\?\", "").replace('\\', "/");
    std::fs::write(&rc, format!("1 ICON \"{icon}\"\n")).expect("the build folder can be written in");
    // Its name when it is not built on Windows, and when it is.
    let made = ["x86_64-w64-mingw32-windres", "windres"].iter().any(|windres| Command::new(windres).args([&rc, "-O", "coff", "-o", &res]).status().is_ok_and(|s| s.success()));
    if made {
        println!("cargo:rustc-link-arg-bins={res}");
    } else {
        println!("cargo:warning=windres is not here, so Erle.exe has no icon");
    }
}
