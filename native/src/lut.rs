#[path = "lut_feedback.rs"]
mod feedback;
#[path = "lut_profile.rs"]
mod profile;
use super::{color::Grid, composition, intelligence, library};
use base64::{Engine, engine::general_purpose::STANDARD};
use profile::{Profile, Scene};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
};
const FILE: &str = "lut-feedback-v2.json";
type Event = (PathBuf, String, String, i32);
fn history() -> Vec<Event> {
    serde_json::from_value(library::read(FILE)).unwrap_or_default()
}
pub fn clear() -> io::Result<()> {
    library::store(FILE, &serde_json::json!([]))
}
#[derive(Default)]
pub struct Ranking {
    pub rows: Vec<(PathBuf, i32, String)>,
    pub scene: String,
    pub message: String,
}
fn update(events: &mut Vec<Event>, file: &Path, scene: &str, image: &str, value: i32) {
    if let Some(e) = events.iter_mut().find(|e| e.0 == file && e.2 == image) {
        if value >= 0 {
            e.3 = value
        }
        return;
    }
    events.push((file.to_owned(), scene.into(), image.into(), value));
    if events.len() > 2048 {
        events.remove(0);
    }
}
pub fn record(photo: &Path, rank: &Ranking, adoption: Option<(&Path, i32)>) -> io::Result<()> {
    if rank.scene.is_empty() {
        return Ok(());
    }
    let key = format!("{:x}", Sha256::digest(photo.to_string_lossy().as_bytes()));
    let mut events = history();
    if let Some((file, v)) = adoption {
        if !rank.rows.iter().any(|r| r.0 == file) {
            return Ok(());
        }
        update(&mut events, file, &rank.scene, &key, v);
    } else {
        for (file, _, _) in &rank.rows {
            update(&mut events, file, &rank.scene, &key, -1)
        }
    }
    library::store(FILE, &serde_json::to_value(events)?)
}
#[test]
fn adoption_is_unique_and_keeps_adjustment() {
    let mut events = vec![];
    for v in [-1, 65, 71, -1] {
        update(&mut events, Path::new("a"), "GENERAL", "p", v)
    }
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].3, 71);
}
struct Candidate {
    path: PathBuf,
    score: f32,
    strength: i32,
    reason: String,
    preview: image::RgbImage,
    fingerprint: [f32; 5],
}
fn subject_mask(path: Option<&Path>, im: &image::RgbImage) -> Option<Vec<u8>> {
    let response = intelligence::model(path.filter(|x| x.is_file())?, "subject", im).ok()?;
    let bytes = STANDARD.decode(response.split_whitespace().nth(2)?).ok()?;
    (bytes.len() == 6400 && bytes.iter().all(|&x| x <= 16)).then_some(bytes)
}
fn catalog(path: &Path) -> Option<(&'static str, &'static str)> {
    let stem = path.file_stem()?.to_str()?;
    include_str!("../../lut/catalog.tsv")
        .lines()
        .find_map(|line| {
            let mut row = line.split('\t');
            let id = row.next()?;
            let label = row.next()?;
            let kind = row.next()?;
            id.eq_ignore_ascii_case(stem).then_some((label, kind))
        })
}

pub fn rank(
    im: &image::RgbImage,
    files: &[PathBuf],
    model: Option<&Path>,
    subject: Option<&Path>,
    protect: bool,
) -> Option<Ranking> {
    if im.is_empty() {
        return None;
    }
    let faces = composition::faces(im);
    let area = faces
        .iter()
        .map(|p| p.2 * p.2 / (im.width() * im.height()) as f32)
        .fold(0., f32::max);
    let mask = subject_mask(subject, im);
    let small = image::imageops::thumbnail(im, im.width().min(96), im.height().min(96));
    let w = small.width() as usize;
    let h = small.height() as usize;
    let pixels: Vec<_> = small
        .pixels()
        .map(|p| p.0.map(|v| v as f32 / 255.))
        .collect();
    let scene = Scene::analyze(&pixels, w, faces.len(), area);
    // Align mask cell centres with the image once for the entire library.
    let weights: Vec<f32> = (0..pixels.len())
        .map(|i| {
            mask.as_ref().map_or(0., |m| {
                let row = (2 * (i / w) + 1) * 40 / h;
                let col = (2 * (i % w) + 1) * 40 / w;
                m[row * 80 + col] as f32 / 16.
            })
        })
        .collect();
    let foreground = weights.iter().sum::<f32>().max(0.05 * pixels.len() as f32);
    let mut stats: HashMap<PathBuf, (feedback::Stats, feedback::Stats)> = HashMap::new();
    let mut total = feedback::Stats::default();
    for (file, kind, _, v) in history() {
        let pair = stats.entry(file).or_default();
        pair.0.add(v);
        total.add(v);
        if kind == scene.id {
            pair.1.add(v)
        }
    }
    let mut best = Vec::<Candidate>::new();
    let mut valid = 0;
    let mut seen = std::collections::HashSet::new();
    for file in files {
        if !seen.insert(file) {
            continue;
        }
        let Ok(grid) = Grid::cube(file) else { continue };
        let Some(p) = Profile::probe(&grid) else {
            continue;
        };
        valid += 1;
        if !scene.accepts(&p) {
            continue;
        }
        let (global, local) = stats.entry(file.clone()).or_default();
        let strength = global.amount(p.limit, scene.clipped || scene.saturated);
        let mix = strength as f32 / 100.;
        let mut mean = 0.;
        let mut square = 0.;
        let mut clipping = 0.;
        let mut movement = 0.;
        let mut subject_shift = 0.;
        for (i, &input) in pixels.iter().enumerate() {
            let q = grid.grade(input, mix, protect);
            let l = q[0] * 0.299 + q[1] * 0.587 + q[2] * 0.114;
            mean += l;
            square += l * l;
            let weight = weights[i];
            for (a, b) in input.into_iter().zip(q) {
                if (0.01..0.99).contains(&a) && !(0.01..0.99).contains(&b) {
                    clipping += 1.;
                }
                movement += (a - b).abs();
                subject_shift += weight * (a - b).abs();
            }
        }
        let n = pixels.len() as f32;
        mean /= n;
        let contrast = (square / n - mean * mean).max(0.).sqrt();
        let target = scene.contrast.clamp(0.16, 0.26);
        let info = catalog(file);
        let bonus = if info.is_some_and(|(_, s)| s == scene.id && s != "GENERAL") {
            0.04
        } else {
            0.
        };
        let fidelity = (1.
            + 4. * clipping / n
            + 2. * (mean - scene.mean).powi(2)
            + 3. * (contrast - target).powi(2))
        .recip();
        let score = 0.6 * fidelity + bonus + global.adjustment(local, &total)
            - (mean - scene.mean.clamp(0.28, 0.72)).abs() * 0.3
            - (contrast - target).abs()
            - clipping / n * 0.25
            - movement / n * 0.15
            - subject_shift / foreground * if scene.id == "PORTRAIT" { 0.32 } else { 0.16 }
            - p.skin * mix * if scene.id == "PORTRAIT" { 0.018 } else { 0.001 }
            - p.tint.abs() * 0.25
            - p.hues[scene.hue].abs() * 0.035;
        if !score.is_finite() || best.len() == 8 && best[7].score >= score {
            continue;
        }
        let preview = image::RgbImage::from_fn(im.width(), im.height(), |x, y| {
            let c = im.get_pixel(x, y).0.map(|v| v as f32 / 255.);
            image::Rgb(
                grid.grade(c, mix, protect)
                    .map(|v| (v.clamp(0., 1.) * 255.).round() as u8),
            )
        });
        // Only the highest-ranked version of an identical preview enters NIMA.
        if let Some(index) = best.iter().position(|c| c.preview == preview) {
            if best[index].score >= score {
                continue;
            }
            best.remove(index);
        }
        let label = info.map_or("", |(label, _)| label);
        best.push(Candidate {
            path: file.clone(),
            score,
            strength,
            preview,
            reason: format!(
                "{} · {}{}，建议强度 {}%",
                scene.name,
                label,
                p.description(),
                strength
            ),
            fingerprint: [p.warmth, p.tint, p.saturation, p.contrast, p.shadow],
        });
        best.sort_by(|a, b| b.score.total_cmp(&a.score));
        best.truncate(8);
    }
    let mut ai = false;
    if let Some(path) = model.filter(|path| path.is_file() && !best.is_empty()) {
        let frames: Vec<_> = std::iter::once(im.clone())
            .chain(best.iter_mut().map(|c| std::mem::take(&mut c.preview)))
            .collect();
        if let Ok(output) = intelligence::batch(path, "nima", &frames) {
            let scores: Vec<_> = output
                .lines()
                .filter_map(|s| s.parse::<f32>().ok())
                .collect();
            if scores.len() == frames.len() && scores.iter().all(|x| (1.0..=10.).contains(x)) {
                ai = true;
                for (c, v) in best.iter_mut().zip(&scores[1..]) {
                    c.score += 0.12 * (v - scores[0]).clamp(-1., 1.)
                }
            }
        }
    }
    let mut rows = vec![];
    while !best.is_empty() && rows.len() < 3 {
        best.sort_by(|a, b| b.score.total_cmp(&a.score));
        let winner = best.remove(0);
        for other in &mut best {
            let d = winner
                .fingerprint
                .iter()
                .zip(other.fingerprint)
                .map(|(x, y)| (x - y).abs())
                .sum::<f32>();
            other.score -= 0.04 * (1. - d / 0.18).max(0.);
        }
        rows.push((winner.path, winner.strength, winner.reason));
    }
    let message = format!(
        "{} · {} · 已分析 {}/{}{}",
        scene.name,
        if ai { "NIMA + 色彩" } else { "本地色彩" },
        valid,
        files.len(),
        if rows.is_empty() {
            " · 无合适候选"
        } else {
            ""
        }
    );
    Some(Ranking {
        scene: scene.id.into(),
        message,
        rows,
    })
}

#[test]
fn recommendation_fixture() {
    let dir = tempfile::tempdir().unwrap();
    let files = ["自然.cube", "warm.cube", "invalid.cube", "missing.cube"]
        .map(|name| dir.path().join(name));
    for (file, s) in files.iter().zip([0.0, 0.05]) {
        let mut cube = String::from("LUT_3D_SIZE 2\n");
        for b in [0., 1.] {
            for g in [0., 1.] {
                for r in [0., 1.] {
                    cube.push_str(&format!("{} {g} {}\n", r * (1. - s) + s, b * (1. - s)));
                }
            }
        }
        std::fs::write(file, cube).unwrap();
    }
    std::fs::write(&files[2], "bad").unwrap();
    let im = image::RgbImage::from_fn(128, 128, |x, y| {
        image::Rgb([(x + 60) as u8, (y + 40) as u8, (x / 2 + y / 2 + 55) as u8])
    });
    let duplicate = dir.path().join("copy.cube");
    std::fs::copy(&files[0], &duplicate).unwrap();
    let mut extra = files.to_vec();
    extra.push(duplicate);
    let result = rank(&im, &extra, None, None, true).unwrap();
    assert_eq!(result.rows.len(), 2);
    for ((file, strength, reason), expected) in result.rows.iter().zip(&files) {
        assert_eq!(file, expected);
        assert_eq!(*strength, 50);
        assert!(!reason.is_empty());
    }
    if let Some(root) = std::env::var_os("GA_MODEL_TEST") {
        let root = PathBuf::from(root);
        let mask = root.join("u2netp.onnx");
        let target = image::RgbImage::from_fn(320, 320, |x, y| {
            image::Rgb(if (80..240).contains(&x) && (80..240).contains(&y) {
                [220, 150, 35]
            } else {
                [40; 3]
            })
        });
        assert!(subject_mask(Some(&mask), &target).is_some());
        let scored = rank(
            &im,
            &files,
            Some(&root.join("nima.onnx")),
            Some(&mask),
            true,
        )
        .unwrap();
        assert!(scored.message.contains("NIMA"));
        assert_eq!(scored.rows.len(), 2);
    }
}

#[test]
fn profile_distinguishes_cast_mono_and_clipping() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profile.cube");
    let probe = |map: fn(f32, f32, f32) -> [f32; 3]| {
        let mut cube = String::from("LUT_3D_SIZE 2\n");
        for b in [0., 1.] {
            for g in [0., 1.] {
                for r in [0., 1.] {
                    let [x, y, z] = map(r, g, b);
                    cube.push_str(&format!("{x} {y} {z}\n"));
                }
            }
        }
        std::fs::write(&path, cube).unwrap();
        Profile::probe(&Grid::cube(&path).unwrap())
    };
    let natural = probe(|r, g, b| [r, g, b]).unwrap();
    assert!(natural.neutral && !natural.mono && natural.skin < 0.001);
    let cast = probe(|r, g, b| [0.8 * r + 0.2, g, b * 0.8]).unwrap();
    assert!(!cast.neutral && cast.skin > natural.skin && cast.limit < natural.limit);
    assert!(probe(|r, g, b| [(r + g + b) / 3.; 3]).unwrap().mono);
    assert!(probe(|_, _, _| [1.; 3]).is_none());
    assert!(probe(|r, g, b| [1. - r, 1. - g, 1. - b]).is_none());
}
