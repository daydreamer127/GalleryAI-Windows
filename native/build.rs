use std::{env, path::Path};
fn main() {
    println!("cargo:rustc-check-cfg=cfg(bundled_targets)");
    println!("cargo:rerun-if-env-changed=GALLERY_TARGETS");
    if env::var("GALLERY_TARGETS").as_deref() == Ok("1") {
        println!("cargo:rustc-cfg=bundled_targets");
    }
    if env::var("TARGET").unwrap().contains("windows") {
        println!("cargo:rerun-if-changed=display.cpp");
        let mut build = cc::Build::new();
        if env::var("TARGET").unwrap().ends_with("windows-gnu")
            && env::var("HOST").unwrap().contains("linux")
        {
            build.flag("--target=x86_64-w64-windows-gnu");
        }
        build
            .cpp(true)
            .cpp_link_stdlib(None)
            .flag_if_supported("-fno-exceptions")
            .file("display.cpp")
            .compile("gallery_display");
        for name in ["dxgi", "d3d11", "d3dcompiler", "mscms", "gdi32", "user32"] {
            println!("cargo:rustc-link-lib={name}");
        }
    }
    println!("cargo:rerun-if-changed=gallery.manifest");
    println!("cargo:rerun-if-changed=gallery.rc");
    println!("cargo:rerun-if-changed=gallery.ico");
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
        let res = Path::new(&env::var("OUT_DIR").unwrap()).join("gallery.res");
        assert!(std::process::Command::new("rc.exe")
            .args(["/nologo", "/fo"]).arg(&res)
            .arg("gallery.rc").status().expect("Run from a Windows SDK Developer shell").success());
        println!("cargo:rustc-link-arg=/MANIFEST:NO");
        println!("cargo:rustc-link-arg={}", res.display());
    }
}
