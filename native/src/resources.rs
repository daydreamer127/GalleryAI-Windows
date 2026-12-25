// The browser can check known optional assets but cannot request arbitrary paths.
use std::path::Path;

pub fn installed(base: &Path) -> String {
    let root = base.join("film/data");
    let mut items = Vec::new();
    for dir in [
        "film",
        "film/oppo",
        "film/anycam",
        "film/fotufilm",
        "film/llog",
        "film/arri",
        "dcp",
    ] {
        if let Ok(files) = root.join(dir).read_dir() {
            for file in files.flatten() {
                let name = file.file_name();
                let Some(name) = name.to_str() else { continue };
                if name.len() <= 96
                    && (name.ends_with(".bin") || name.ends_with(".dcp"))
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                    && file.file_type().is_ok_and(|t| t.is_file())
                {
                    items.push(format!("{dir}/{name}"));
                }
            }
        }
    }
    if base
        .join("JTL-1.3.4/Jiangtherapee-to-Leica-1.3.4-Windows-x64.exe")
        .is_file()
    {
        items.push("jtl".into());
    }
    items.sort_unstable();
    items.join("\n")
}
