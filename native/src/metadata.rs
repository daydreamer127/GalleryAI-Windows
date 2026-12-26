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
