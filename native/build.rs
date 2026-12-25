use std::{env, path::Path};
fn main() {
    println!("cargo:rerun-if-changed=gallery.manifest");
    println!("cargo:rerun-if-changed=gallery.rc");
    if env::var("TARGET").unwrap() == "x86_64-pc-windows-gnu" {
        let obj = Path::new(&env::var("OUT_DIR").unwrap()).join("manifest.o");
        assert!(
            std::process::Command::new("x86_64-w64-mingw32-windres")
                .args(["gallery.rc", "-O", "coff", "-o"])
                .arg(&obj)
                .status()
                .unwrap()
                .success()
        );
        println!("cargo:rustc-link-arg={}", obj.display());
    } else if env::var("TARGET").unwrap().ends_with("windows-msvc") {
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg=/MANIFESTINPUT={}/gallery.manifest",
            env::var("CARGO_MANIFEST_DIR").unwrap()
        );
    }
}
