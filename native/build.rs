use std::{env, fs, path::Path};
fn collect(root: &Path, path: &Path, out: &mut String) {
    for file in fs::read_dir(path).unwrap() {
        let p = file.unwrap().path();
        if p.is_dir() {
            collect(root, &p, out);
            continue;
        }
        let key = p
            .strip_prefix(root)
            .unwrap()
            .to_str()
            .unwrap()
            .replace('\\', "/");
        out.push_str(&format!("\"/{key}\"=>Some(include_bytes!({:?})),\n", p));
    }
}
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

    println!("cargo:rerun-if-changed=../dist");
    let root = Path::new("../dist")
        .canonicalize()
        .expect("run npm run build first");
    let mut out = "fn asset(key:&str)->Option<&'static [u8]>{match key {".to_string();
    collect(&root, &root, &mut out);
    out.push_str("_=>None}}");
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("assets.rs"),
        out,
    )
    .unwrap();
}
