use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=packaging/CCloud.rc");
    println!("cargo:rerun-if-changed=assets/CCloud.ico");
    let target = env::var("TARGET").unwrap();
    if target.ends_with("-apple-darwin") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/../Frameworks");
    }
    if !target.contains("windows") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let path = out.join(if target.ends_with("gnu") {
        "app.o"
    } else {
        "app.res"
    });
    let result = if target.ends_with("gnu") {
        Command::new(if cfg!(windows) {
            "windres"
        } else {
            "x86_64-w64-mingw32-windres"
        })
        .args(["-I.", "-i", "packaging/CCloud.rc", "-O", "coff", "-o"])
        .arg(&path)
        .status()
    } else {
        Command::new("rc.exe")
            .args(["/nologo", "/I.", "/fo"])
            .arg(&path)
            .arg("packaging/CCloud.rc")
            .status()
    };
    match result{ Ok(status) if status.success()=>println!("cargo:rustc-link-arg={}",path.display()), _=>println!("cargo:warning=Windows icon resource compiler unavailable. Use Visual Studio Developer PowerShell or MinGW.") }
}
