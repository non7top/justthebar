use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("TARGET").as_deref() != Ok("x86_64-pc-windows-gnu") {
        return;
    }
    // thorvg-sys asks for the C++ runtime as a DLL; a folder with only the archive wins the search.
    let compiler = std::env::var("CXX_x86_64_pc_windows_gnu")
        .unwrap_or_else(|_| "x86_64-w64-mingw32-g++".into());
    let found = Command::new(compiler)
        .arg("-print-file-name=libstdc++.a")
        .output()
        .expect("asking the C++ compiler for libstdc++.a");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("static");
    std::fs::create_dir_all(&out).unwrap();
    let archive = String::from_utf8_lossy(&found.stdout);
    std::fs::copy(archive.trim(), out.join("libstdc++.a")).expect("copying libstdc++.a");
    println!("cargo:rustc-link-search=native={}", out.display());
}
