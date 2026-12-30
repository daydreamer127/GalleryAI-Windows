use std::{collections::BTreeMap, fs, io, path::PathBuf};
// Preserve legacy timestamps for stale-file checks, but refresh tags once for face detection.
pub const LEGACY: u128 = 1 << 63;
pub type Index = BTreeMap<PathBuf, (u64, u128, String)>;
fn location() -> Option<PathBuf> {
    super::favorites_file().map(|p| p.with_file_name("mobilenet-v2-scenes.json"))
}
pub fn load() -> Index {
    let mut tags: Index = location()
        .and_then(|p| fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    for file in ["mobilenet-v2-face.json", "mobilenet-v2.json"] {
        if let Some(old) = super::favorites_file()
            .and_then(|p| fs::read(p.with_file_name(file)).ok())
            .and_then(|b| serde_json::from_slice::<Index>(&b).ok())
        {
            for (path, mut record) in old {
                record.1 |= LEGACY;
                tags.entry(path).or_insert(record);
            }
        }
    }
    tags
}
fn save(index: &Index) -> io::Result<()> {
    let path = location().ok_or_else(|| io::Error::other("本地数据目录不可用"))?;
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut file, index)?;
    file.persist(path).map_err(|e| e.error)?;
    Ok(())
}
fn label(i: usize, classes: &[&str], zh: &serde_json::Value) -> String {
    let group = match i {
        0..=6 => "鱼 动物 水下",
        25..=68 => "爬行动物 两栖动物",
        69..=79 => "昆虫 蜘蛛",
        101..=126 => "动物",
        286..=397 => "动物 野生动物",
        970 | 972..=980 => "风景 自然 户外 landscape",
        984..=990 => "植物 自然",
        436 | 468 | 511 | 609 | 627 | 656 | 661 | 705 | 717 | 751 | 817 | 864 | 867 => {
            "汽车 交通工具 car"
        }
        7..=24 | 80..=100 | 127..=146 => "鸟",
        151..=268 => "狗 宠物 动物",
        281..=285 => "猫 宠物 动物",
        924..=969 => "食物",
        _ => "",
    };
    let name = classes[i];
    let mut key = name.to_owned();
    key[..1].make_ascii_uppercase();
    format!("{} {} {}", group, zh[&key].as_str().unwrap_or(""), name)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
pub fn classify(
    paths: Vec<PathBuf>,
    mut index: Index,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> io::Result<(Index, usize)> {
    let root = std::env::current_exe()?.with_file_name("film");
    let model = root.join("mobilenet.onnx");
    let classes: Vec<_> = include_str!("../../public/classes.txt").lines().collect();
    let zh = serde_json::from_str(include_str!("../data/label_zh.json"))?;
    let mut failed = 0;
    let mut pending = 0;
    let result = (|| -> io::Result<()> {
        for p in paths {
            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }
            if crate::metadata::video(&p) {
                continue;
            }
            let Ok(meta) = p.metadata() else {
                failed += 1;
                continue;
            };
            let time = meta
                .modified()?
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            if index
                .get(&p)
                .is_some_and(|(size, stamp, _)| (*size, *stamp) == (meta.len(), time))
            {
                continue;
            }
            let Ok(photo) = crate::film::preview(&p) else {
                failed += 1;
                continue;
            };
            let size = photo.size(0);
            let (w, h) = (size.width.0 as u32, size.height.0 as u32);
            let Some(bytes) = photo.as_bytes(0) else {
                failed += 1;
                continue;
            };
            let Some(frame) = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(w, h, bytes)
                .filter(|_| w > 0 && h > 0)
            else {
                failed += 1;
                continue;
            };
            // Resize borrowed BGRA first. Channel permutation commutes with averaging.
            let Some(proxy) = crate::composition::preview_proxy(bytes, w, h) else {
                failed += 1;
                continue;
            };
            let face = crate::composition::face(&proxy).is_some();
            let thumb = image::imageops::thumbnail(&frame, 224, 224);
            let rgb = image::RgbImage::from_fn(224, 224, |x, y| {
                let [b, g, r, _] = thumb.get_pixel(x, y).0;
                image::Rgb([r, g, b])
            });
            drop(photo);
            let line =
                crate::inference::predict(&model, "labels", &rgb, &[]).map_err(io::Error::other)?;
            let ids: Vec<_> = line
                .split_whitespace()
                .filter_map(|n| n.parse::<usize>().ok())
                .filter(|&i| i < classes.len())
                .collect();
            if ids.len() < 3 {
                return Err(io::Error::other("AI 分类器未返回标签，请检查模型和运行库"));
            }
            let text = ids
                .into_iter()
                .map(|i| label(i, &classes, &zh))
                .collect::<Vec<_>>()
                .join(" · ");
            index.insert(
                p,
                (
                    meta.len(),
                    time,
                    if face {
                        format!("人像 人脸 face · {text}")
                    } else {
                        text
                    },
                ),
            );
            pending += 1;
            if pending == 256 {
                save(&index)?;
                pending = 0;
            }
        }
        save(&index)
    })();
    if result.is_err() && pending > 0 {
        save(&index)?;
    }
    result?;
    Ok((index, failed))
}
