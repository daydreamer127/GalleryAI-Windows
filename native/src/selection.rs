// Relative detail and clipping measurements on equal-size proxies.
pub fn quality(im: &image::RgbImage) -> u8 {
    let gray = image::imageops::grayscale(im);
    let (w, h) = gray.dimensions();
    if w < 3 || h < 3 {
        return 0;
    }
    let mut total = 0f32;
    let mut clipped = 0;
    let get = |x, y| gray.get_pixel(x, y)[0] as f32;
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let p = get(x, y);
            let lap = 4. * p - get(x - 1, y) - get(x + 1, y) - get(x, y - 1) - get(x, y + 1);
            total += lap.abs().min(60.);
            if !(5.0..=250.).contains(&p) {
                clipped += 1
            }
        }
    }
    let n = ((w - 2) * (h - 2)) as f32;
    let detail = total / n;
    (100. * detail / (detail + 7.) * (1. - clipped as f32 / n)).round() as u8
}
pub fn combine(score: u8, nima: f32) -> u8 {
    if !nima.is_finite() || !(1.0..=10.).contains(&nima) {
        return score;
    }
    (0.4 * score as f32 + 6. * nima).round() as u8
}
#[test]
fn selection_prefers_edges() {
    let im = image::RgbImage::from_fn(32, 32, |x, _| {
        image::Rgb([if x % 4 < 2 { 40 } else { 180 }; 3])
    });
    assert!(quality(&im) > quality(&image::imageops::blur(&im, 2.)));
    assert_eq!(combine(60, 8.), 72);
    assert_eq!(combine(60, f32::NAN), 60);
}

// Expand only known phrases. Literal filenames and OCR text keep priority.
pub fn matches(query: &str, text: &str, rating: u8, favorite: bool) -> bool {
    query.split_whitespace().all(|word| {
        if text.contains(word) {
            return true;
        }
        let mut part = word
            .strip_prefix("帮我找")
            .or_else(|| word.strip_prefix("找出"))
            .unwrap_or(word);
        if part != "照片" {
            part = part.strip_suffix("照片").unwrap_or(part);
        }
        let mut used = false;
        while !part.is_empty() {
            if used && part.starts_with('的') {
                part = &part['的'.len_utf8()..];
                continue;
            }
            let Some(token) = [
                "去年夏天",
                "去年冬天",
                "去年",
                "今年",
                "今天",
                "昨天",
                "收藏",
                "五星",
                "四星",
                "三星",
                "二星",
                "一星",
                "猫咪",
                "小猫",
                "小狗",
                "狗狗",
                "宠物",
                "动物",
                "美食",
                "食物",
                "自然风光",
                "风景",
                "风光",
                "人像",
                "人物",
                "汽车",
                "花草",
                "植物",
                "猫",
                "狗",
                "鸟",
            ]
            .into_iter()
            .find(|s| part.starts_with(s)) else {
                return used && text.contains(part);
            };
            let found = match token {
                "收藏" => favorite,
                "五星" | "四星" | "三星" | "二星" | "一星" => {
                    ["", "一星", "二星", "三星", "四星", "五星"].get(rating as usize)
                        == Some(&token)
                }
                "美食" => text.contains("食物"),
                "花草" => text.contains("植物"),
                "小猫" | "猫咪" => text.contains('猫'),
                "小狗" | "狗狗" => text.contains('狗'),
                "风光" | "自然风光" => text.contains("风景"),
                "人物" => text.contains("人像"),
                _ => text.contains(token),
            };
            if !found {
                return false;
            }
            part = &part[token.len()..];
            used = true;
        }
        used
    })
}
#[test]
fn chinese_photo_queries() {
    assert!(matches(
        "帮我找昨天收藏的五星猫咪照片",
        "昨天 猫 宠物",
        5,
        true
    ));
    assert!(!matches("昨天的猫咪", "今天 猫", 0, false));
    assert!(matches("raw_001 北京", "raw_001.nef 北京", 0, false));
    assert!(!matches("照片", "abc", 0, false));
}

// Luminance differences plus mean colour distinguish flat scenes with identical hashes.
#[derive(Clone, Copy)]
pub struct Signature(u64, [u8; 3]);
pub fn signature(image: &image::RgbImage) -> Signature {
    let tiny = image::imageops::thumbnail(image, 9, 8);
    let gray = image::imageops::grayscale(&tiny);
    let mut hash = 0u64;
    let mut sum = [0u32; 3];
    for y in 0..8 {
        for x in 0..8 {
            hash = (hash << 1) | u64::from(gray[(x, y)][0] > gray[(x + 1, y)][0]);
            for c in 0..3 {
                sum[c] += tiny[(x, y)][c] as u32;
            }
        }
    }
    Signature(hash, sum.map(|v| (v / 64) as u8))
}
// Compare a bounded neighbourhood in source order, never modify files or ratings.
pub fn shortlist(mut rows: Vec<(usize, u8, Signature)>) -> Vec<usize> {
    rows.sort_by_key(|r| r.0);
    let mut groups: Vec<(usize, u8, Signature)> = vec![];
    for (i, score, s) in rows {
        if let Some(row) = groups.iter_mut().rev().take(16).find(|(_, _, g)| {
            (g.0 ^ s.0).count_ones() <= 6 && (0..3).all(|c| g.1[c].abs_diff(s.1[c]) <= 18)
        }) {
            if score > row.1 {
                row.0 = i;
                row.1 = score;
            }
        } else {
            groups.push((i, score, s))
        }
    }
    groups.into_iter().map(|r| r.0).collect()
}
#[test]
fn shortlist_prefers_best_without_merging_different_colors() {
    let a = Signature(15, [120, 120, 120]);
    assert_eq!(
        shortlist(vec![
            (3, 70, a),
            (1, 40, a),
            (4, 95, Signature(15, [255, 0, 0]))
        ]),
        vec![3, 4]
    );
}
