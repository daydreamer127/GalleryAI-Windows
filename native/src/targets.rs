// Optional, release-specific targets. Manual targets always take precedence.
use std::{io, path::PathBuf};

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
    assert!(profile("fuji_x100vi").is_none());
}
