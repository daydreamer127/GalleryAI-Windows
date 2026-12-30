use chrono::{Datelike, Local, NaiveDate};
use std::{
    collections::HashMap,
    fs,
    io::BufReader,
    path::{Path, PathBuf},
};

pub type Records = HashMap<PathBuf, (chrono::NaiveDateTime, String)>;
pub fn video(path: &Path) -> bool {
    matches!(
        crate::film::ext(path).as_str(),
        "mp4" | "m4v" | "mov" | "webm" | "avi" | "mkv" | "wmv" | "mpg" | "mpeg"
    )
}
pub fn read(path: &Path) -> (chrono::NaiveDateTime, String) {
    let fallback = path
        .metadata()
        .and_then(|m| m.modified())
        .map(|v| chrono::DateTime::<Local>::from(v).naive_local())
        .unwrap_or(chrono::NaiveDateTime::MIN);
    if video(path) {
        return (fallback, "视频 video".into());
    }
    let Some(exif) = fs::File::open(path).ok().and_then(|f| {
        exif::Reader::new()
            .read_from_container(&mut BufReader::new(f))
            .ok()
    }) else {
        return (fallback, String::new());
    };
    let field = |tag| {
        exif.get_field(tag, exif::In::PRIMARY)
            .and_then(|f| match &f.value {
                exif::Value::Ascii(v) => v
                    .first()
                    .map(|b| String::from_utf8_lossy(b).trim().to_string()),
                _ => None,
            })
            .unwrap_or_default()
    };
    let date = [
        exif::Tag::DateTimeOriginal,
        exif::Tag::DateTimeDigitized,
        exif::Tag::DateTime,
    ]
    .into_iter()
    .find_map(|t| {
        chrono::NaiveDateTime::parse_from_str(field(t).get(..19)?, "%Y:%m:%d %H:%M:%S").ok()
    })
    .unwrap_or(fallback);
    (
        date,
        format!(
            "{} {} {}",
            field(exif::Tag::Make),
            field(exif::Tag::Model),
            field(exif::Tag::LensModel)
        ),
    )
}
pub fn dates(date: NaiveDate, today: NaiveDate) -> String {
    let month = date.month();
    let season = match month {
        3..=5 => "春天 春季",
        6..=8 => "夏天 夏季",
        9..=11 => "秋天 秋季",
        _ => "冬天 冬季",
    };
    let (full, short) = season.split_once(' ').unwrap();
    let year = match today.year() - date.year() {
        0 => "今年",
        1 => "去年",
        2 => "前年",
        _ => "",
    };
    let day = match (today - date).num_days() {
        0 => "今天",
        1 => "昨天",
        2 => "前天",
        _ => "",
    };
    format!(
        "{date} {}年{}月{}日 {}月 {day} {season} {year}{} {year}{} {year}{month}月",
        date.year(),
        month,
        date.day(),
        date.format("%m"),
        full,
        short
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar() {
        let d = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        let today = d(2026, 1, 1);
        assert!(dates(d(2025, 12, 31), today).contains("昨天"));
        let summer = dates(d(2025, 7, 3), today);
        for q in ["去年夏天", "去年夏季", "2025-07", "2025年7月"] {
            assert!(summer.contains(q))
        }
        assert!(!summer.contains("今天"));
    }
}
#[cfg(test)]
mod file_tests {
    use super::*;
    use image::ImageEncoder;

    #[test]
    fn exif_camera_and_shot_time() {
        let temp = tempfile::tempdir().unwrap();
        let photo = temp.path().join("camera.jpg");
        let mut data = b"II*\0\x08\0\0\0\x02\0".to_vec();
        for (tag, n, offset) in [(272u16, 10u32, 38u32), (306, 20, 48)] {
            data.extend(tag.to_le_bytes());
            data.extend(2u16.to_le_bytes());
            data.extend(n.to_le_bytes());
            data.extend(offset.to_le_bytes());
        }
        data.extend([0; 4]);
        data.extend(b"TEST X100\x002024:07:11 12:34:56\0");
        let mut enc = image::codecs::jpeg::JpegEncoder::new(fs::File::create(&photo).unwrap());
        enc.set_exif_metadata(data).unwrap();
        enc.encode_image(&image::RgbImage::new(64, 32)).unwrap();
        drop(enc);
        let (when, camera) = read(&photo);
        assert_eq!(when.to_string(), "2024-07-11 12:34:56");
        assert!(camera.contains("TEST X100"));
    }
}

// DNG UniqueCameraModel (50708). Read just the first IFD header and model string.
pub fn profile_model(path: &Path) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = BufReader::new(fs::File::open(path).ok()?);
    let mut h = [0; 8];
    f.read_exact(&mut h).ok()?;
    let le = match &h[..2] {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let number = |bytes: &[u8]| {
        bytes.iter().enumerate().fold(0usize, |v, (i, b)| {
            v | ((*b as usize) << (8 * if le { i } else { bytes.len() - 1 - i }))
        })
    };
    if !matches!(number(&h[2..4]), 42 | 0x4352) {
        return None;
    }
    f.seek(SeekFrom::Start(number(&h[4..]) as u64)).ok()?;
    let mut count = [0; 2];
    f.read_exact(&mut count).ok()?;
    for _ in 0..number(&count).min(4096) {
        let mut tag = [0; 12];
        f.read_exact(&mut tag).ok()?;
        if number(&tag[..2]) != 50708 || number(&tag[2..4]) != 2 {
            continue;
        }
        let n = number(&tag[4..8]);
        if !(1..=512).contains(&n) {
            return None;
        }
        let mut buf = vec![0; n];
        if n <= 4 {
            buf.copy_from_slice(&tag[8..8 + n])
        } else {
            f.seek(SeekFrom::Start(number(&tag[8..]) as u64)).ok()?;
            f.read_exact(&mut buf).ok()?;
        }
        return Some(
            String::from_utf8(buf)
                .ok()?
                .trim_end_matches('\0')
                .trim()
                .to_owned(),
        );
    }
    None
}
fn normalized(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}
fn matching_profiles(profiles: &[PathBuf], keys: &[String], lens: &str) -> Vec<usize> {
    let mut matches = vec![];
    for (i, p) in profiles.iter().enumerate() {
        let Some(model) = profile_model(p) else {
            continue;
        };
        let model = normalized(&model);
        if model.len() >= 3 && keys.contains(&model) {
            matches.push(i)
        }
    }
    if matches.len() > 1 && lens.len() >= 5 {
        matches.retain(|&i| {
            profiles[i]
                .file_stem()
                .is_some_and(|s| normalized(&s.to_string_lossy()).contains(lens))
        })
    }
    matches
}
fn unique_profile(profiles: &[PathBuf], keys: &[String], lens: &str) -> Option<usize> {
    let matches = matching_profiles(profiles, keys, lens);
    if matches.len() == 1 {
        Some(matches[0] + 1)
    } else {
        None
    }
}
fn camera_keys(path: &Path) -> Option<(Vec<String>, String)> {
    let info = exif::Reader::new()
        .read_from_container(&mut BufReader::new(fs::File::open(path).ok()?))
        .ok()?;
    let get = |tag| {
        info.get_field(tag, exif::In::PRIMARY)
            .and_then(|f| match &f.value {
                exif::Value::Ascii(v) => v.first().map(|s| normalized(&String::from_utf8_lossy(s))),
                _ => None,
            })
            .unwrap_or_default()
    };
    let model = get(exif::Tag::Model);
    let make = get(exif::Tag::Make);
    let unique = get(exif::Tag(exif::Context::Tiff, 50708));
    let mut keys = vec![unique];
    if !model.is_empty() {
        keys.push(format!("{make}{model}"));
        keys.push(model)
    }
    Some((keys, get(exif::Tag::LensModel)))
}
pub fn match_dcp(path: &Path, profiles: &[PathBuf], discover: bool) -> Option<PathBuf> {
    let (keys, lens) = camera_keys(path)?;
    if let Some(i) = unique_profile(profiles, &keys, &lens) {
        return Some(profiles[i - 1].clone());
    }
    if !discover || matching_profiles(profiles, &keys, "").len() > 1 {
        return None;
    }
    let user = std::env::var_os("ANYCAM_ADOBE_DIR").map(PathBuf::from);
    let system = std::env::var_os("ProgramData")
        .map(|p| PathBuf::from(p).join("Adobe/CameraRaw/CameraProfiles/Adobe Standard"));
    discover_profile(&keys, &lens, [user, system].into_iter().flatten())
}
fn discover_profile(
    keys: &[String],
    lens: &str,
    roots: impl Iterator<Item = PathBuf>,
) -> Option<PathBuf> {
    for root in roots {
        if !root.is_absolute() {
            continue;
        }
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        let files: Vec<_> = entries
            .flatten()
            .map(|f| f.path())
            .filter(|p| p.extension().is_some_and(|s| s.eq_ignore_ascii_case("dcp")) && p.is_file())
            .collect();
        let ids = matching_profiles(&files, keys, lens);
        if ids.len() > 1 {
            return None;
        }
        if let Some(&i) = ids.first() {
            return Some(files[i].clone());
        }
    }
    None
}
#[test]
fn dcp_match_refuses_ambiguous_bodies() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("X2D.dcp");
    let mut data = b"IIRC\x08\0\0\0\x01\0".to_vec();
    data.extend(50708u16.to_le_bytes());
    data.extend(2u16.to_le_bytes());
    data.extend(7u32.to_le_bytes());
    data.extend(22u32.to_le_bytes());
    data.extend(b"X2D II\0");
    fs::write(&f, data).unwrap();
    let keys = [normalized("X2D-II")];
    assert_eq!(unique_profile(&[f.clone()], &keys, ""), Some(1));
    let roots = || std::iter::once(dir.path().to_path_buf());
    assert_eq!(discover_profile(&keys, "", roots()), Some(f.clone()));
    fs::copy(&f, dir.path().join("duplicate.DCP")).unwrap();
    assert_eq!(discover_profile(&keys, "", roots()), None);
    assert_eq!(unique_profile(&[f.clone(), f], &keys, ""), None);
}

pub fn baseline(path: &Path) -> Option<f32> {
    let mut f = BufReader::new(fs::File::open(path).ok()?);
    let ex = exif::Reader::new().read_from_container(&mut f).ok()?;
    let tag = exif::Tag(exif::Context::Tiff, 50730);
    ex.fields()
        .filter(|field| field.tag == tag)
        .find_map(|field| {
            let v = match &field.value {
                exif::Value::SRational(v) => v.first()?.to_f64(),
                exif::Value::Rational(v) => v.first()?.to_f64(),
                _ => return None,
            };
            ((-16.0..=16.0).contains(&v) && v != 0.).then_some(v as f32)
        })
}

// Inspect the first IFD only, without materializing tables or following data offsets.
pub fn dcp_summary(data: &[u8]) -> Option<String> {
    let le = match data.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let word = |i: usize| -> Option<u16> {
        let a = data.get(i..i + 2)?.try_into().ok()?;
        Some(if le {
            u16::from_le_bytes(a)
        } else {
            u16::from_be_bytes(a)
        })
    };
    if !matches!(word(2)?, 42 | 0x4352) {
        return None;
    }
    let buf = data.get(4..8)?.try_into().ok()?;
    let offset = if le {
        u32::from_le_bytes(buf)
    } else {
        u32::from_be_bytes(buf)
    } as usize;
    let count = word(offset)? as usize;
    if count > 4096 || offset < 8 || offset + 2 + count * 12 > data.len() {
        return None;
    }
    let mut tags = std::collections::BTreeSet::new();
    for i in 0..count {
        match word(offset + 2 + i * 12)? {
            50721 | 50722 => {
                tags.insert("颜色矩阵");
            }
            50964 | 50965 => {
                tags.insert("前向矩阵");
            }
            50938 | 50939 => {
                tags.insert("色相表");
            }
            50940 => {
                tags.insert("曲线");
            }
            50982 => {
                tags.insert("外观表");
            }
            _ => {}
        }
    }
    Some(tags.into_iter().collect::<Vec<_>>().join(" / "))
}
#[test]
fn dcp_tags() {
    for le in [true, false] {
        let mut b = if le {
            b"II*\0\x08\0\0\0".to_vec()
        } else {
            b"MM\0*\0\0\0\x08".to_vec()
        };
        for n in [1u16, 50721] {
            b.extend(if le { n.to_le_bytes() } else { n.to_be_bytes() })
        }
        assert_eq!(dcp_summary(&b), None);
        b.extend([0; 10]);
        assert_eq!(dcp_summary(&b).as_deref(), Some("颜色矩阵"));
    }
}
