//! Embed an Explorer icon when Windows SDK resource tools are available.
use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let src = dir.join("icon.rc");
    let out = dir.join("icon.res");
    fs::write(&src, r#"1 ICON "assets\\icon.ico""#).unwrap();
    let kits = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_default())
        .join("Windows Kits/10/bin");
    let mut rc: Vec<_> = fs::read_dir(kits)
        .into_iter()
        .flatten()
        .flatten()
        .map(|f| f.path().join("x64/rc.exe"))
        .filter(|f| f.is_file())
        .collect();
    rc.sort();
    if Command::new(rc.pop().unwrap_or("rc.exe".into()))
        .args(["/nologo", "/fo"])
        .arg(&out)
        .arg(&src)
        .status()
        .is_ok_and(|s| s.success())
    {
        println!("cargo:rustc-link-arg-bins={}", out.display());
    } else {
        println!("cargo:warning=Install Windows SDK to embed the Explorer icon");
    }
}
