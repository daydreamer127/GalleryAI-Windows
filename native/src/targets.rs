// Optional, release-specific targets. Manual targets always take precedence.
use std::{io, path::PathBuf};

pub fn accepts_target(engine: &str) -> bool {
    matches!(
        engine,
        "fuji_x100vi"
            | "hasselblad_x2d"
            | "leica_m9"
            | "leica_m10r"
            | "leica_m240p"
            | "nikonz8"
            | "oppo_x9u_master"
    )
}

pub fn profile(engine: &str) -> Option<(&'static str, &'static [u8])> {
    match engine {
        #[cfg(bundled_targets)]
        "hasselblad_x2d" => Some((
            "Hasselblad 100-20-Coated6 Adobe Standard.dcp",
            include_bytes!("../targets/hasselblad_x2d.dcp"),
        )),
        #[cfg(bundled_targets)]
        "leica_m240p" => Some((
            "LEICA M (Typ 240) Adobe Standard.dcp",
            include_bytes!("../targets/leica_m240p.dcp"),
        )),
        #[cfg(bundled_targets)]
        "leica_m10r" => Some((
            "LEICA M10-R Adobe Standard.dcp",
            include_bytes!("../targets/leica_m10r.dcp"),
        )),
        #[cfg(bundled_targets)]
        "leica_m9" => Some((
            "M9 Digital Camera Adobe Standard.dcp",
            include_bytes!("../targets/leica_m9.dcp"),
        )),
        #[cfg(bundled_targets)]
        "nikonz8" => Some((
            "NIKON Z 8 Adobe Standard.dcp",
            include_bytes!("../targets/nikonz8.dcp"),
        )),
        #[cfg(bundled_targets)]
        "oppo_x9u_master" => Some((
            "OPPO Find X9 Ultra wide camera 23mm f1.5 Adobe Standard.dcp",
            include_bytes!("../targets/oppo_x9u_master.dcp"),
        )),
        #[cfg(bundled_targets)]
        "fuji_x100vi" => Some((
            "Fujifilm X100VI Adobe Standard.dcp",
            include_bytes!("../targets/fuji_x100vi.dcp"),
        )),
        _ => None,
    }
}

// Keep the canonical Adobe filename for the Z8 loader.
pub fn resolve(
    engine: &str,
    selected: Option<PathBuf>,
) -> io::Result<(Option<PathBuf>, Option<tempfile::TempDir>)> {
    if selected.is_none() {
        if let Some((name, data)) = profile(engine) {
            let dir = tempfile::tempdir()?;
            let path = dir.path().join(name);
            std::fs::write(&path, data)?;
            return Ok((Some(path), Some(dir)));
        }
    }
    Ok((selected, None))
}

#[test]
fn keeps_overrides_and_rejects_wrong_fuji() {
    let path = PathBuf::from("manual.dcp");
    assert_eq!(
        resolve("nikonz8", Some(path.clone())).unwrap().0,
        Some(path)
    );
    assert_eq!(profile("fuji_x100vi").is_some(), cfg!(bundled_targets));
    assert!(profile("fuji_x100").is_none());
}

#[cfg(all(test, bundled_targets))]
#[test]
fn embedded_fuji_is_scoped_to_the_render() {
    let (path, guard) = resolve("fuji_x100vi", None).unwrap();
    let path = path.unwrap();
    assert_eq!(
        path.file_name().unwrap(),
        "Fujifilm X100VI Adobe Standard.dcp"
    );
    assert_eq!(
        std::fs::read(&path).unwrap(),
        profile("fuji_x100vi").unwrap().1
    );
    drop(guard);
    assert!(!path.exists());
}
