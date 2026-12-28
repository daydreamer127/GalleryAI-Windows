use super::{PathBuf, color, fs, intelligence, library, metadata, name};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
#[derive(Default)]
pub struct Assist {
    pub profiles: Vec<(usize, String)>,
    pub open: bool,
    pub busy: bool,
    pub generation: u64,
    pub suggestions: Vec<(PathBuf, i32)>,
}
const PREF: &str = "lut-preferences.json";
fn preferences() -> HashMap<PathBuf, u32> {
    serde_json::from_value(library::read(PREF)).unwrap_or_default()
}
fn profiles(files: &[PathBuf]) -> Vec<(usize, String)> {
    let mut seen = HashMap::new();
    files
        .iter()
        .enumerate()
        .map(|(i, file)| {
            let mut label = metadata::profile_model(file).unwrap_or_else(|| name(file));
            if let Ok(bytes) = fs::metadata(file).and_then(|m| {
                if m.len() <= 32_000_000 {
                    fs::read(file)
                } else {
                    Err(std::io::Error::other("size"))
                }
            }) {
                let hash = format!("{:x}", Sha256::digest(&bytes));
                let first = *seen.entry(hash.clone()).or_insert(i);
                let info = metadata::dcp_summary(&bytes).unwrap_or_else(|| "无效文件头".into());
                label = format!("{} · {} · {} · {}", label, name(file), info, &hash[..8]);
                if first != i {
                    label = format!("重复 #{} · {}", first + 1, label)
                }
            } else {
                label = format!("不可读 · {label}")
            }
            (i + 1, label)
        })
        .collect()
}
fn recommend(
    im: image::RgbImage,
    files: Vec<PathBuf>,
    model: Option<PathBuf>,
    skin: bool,
) -> (Vec<(PathBuf, i32)>, bool) {
    let pref = preferences();
    let mut pool = vec![];
    for file in files {
        let Ok(grid) = color::Grid::cube(&file) else {
            continue;
        };
        let mut candidates = vec![];
        for amount in [30, 55, 80, 100] {
            let (mut mean, mut sq, mut clip, mut drift) = (0f32, 0f32, 0f32, 0f32);
            let mut out = im.clone();
            for p in out.pixels_mut() {
                let src = p.0.map(|v| v as f32 / 255.);
                let q = grid.grade(src, amount as f32 / 100., skin);
                let y = q[0] * 0.2126 + q[1] * 0.7152 + q[2] * 0.0722;
                mean += y;
                sq += y * y;
                for (v, s) in q.into_iter().zip(src) {
                    if !(0.01..0.99).contains(&v) && (0.01..0.99).contains(&s) {
                        clip += 1.
                    }
                    drift += (v - s).abs();
                }
                p.0 = q.map(|v| (255. * v).round() as u8);
            }
            let n = im.len() as f32 / 3.;
            mean /= n;
            let contrast = (sq / n - mean * mean).max(0.).sqrt();
            let score = -(mean - 0.5).abs() * 0.45
                - (contrast - 0.23).abs()
                - clip / n * 0.6
                - (drift / n - 0.12).abs() * 0.2
                + pref.get(&file).copied().unwrap_or(0).min(8) as f32 * 0.006;
            candidates.push((score, file.clone(), amount, out));
        }
        candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
        pool.extend(candidates.into_iter().take(2));
        pool.sort_by(|a, b| b.0.total_cmp(&a.0));
        pool.truncate(12);
    }
    let mut used = false;
    if let Some(path) = model.filter(|_| !pool.is_empty()) {
        let samples: Vec<_> = pool.iter().map(|c| c.3.clone()).collect();
        if let Ok(s) = intelligence::batch(&path, "nima", &samples) {
            let scores: Vec<f32> = s.lines().filter_map(|l| l.parse().ok()).collect();
            if scores.len() == pool.len() {
                used = true;
                for (c, n) in pool.iter_mut().zip(scores) {
                    c.0 += 0.12 * n
                }
                pool.sort_by(|a, b| b.0.total_cmp(&a.0));
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    (
        pool.into_iter()
            .filter(|c| seen.insert(c.1.clone()))
            .take(3)
            .map(|c| (c.1, c.2))
            .collect(),
        used,
    )
}
impl super::Gallery {
    pub fn assist_action(&mut self, id: usize, cx: &mut super::Context<Self>) {
        match id {
            970_000_000 => {
                self.assist.open = !self.assist.open;
                if !self.assist.open {
                    return;
                }
                let files = self.profiles.clone();
                self.assist.profiles.clear();
                cx.spawn(async move |this, cx| {
                    let rows = cx
                        .background_executor()
                        .spawn(async move { profiles(&files) })
                        .await;
                    let _ = this.update(cx, |s, cx| {
                        s.assist.profiles = rows;
                        cx.notify()
                    });
                })
                .detach();
            }
            970_000_001 => {
                if self.assist.busy {
                    return;
                }
                let Some(pic) = self.preview.clone() else {
                    self.msg = "请先打开照片".into();
                    return;
                };
                let generation = self.generation;
                let files = self.cubes.clone();
                let model = self.lib.models[0].clone();
                let skin = self.edit.skin;
                self.assist.busy = true;
                self.assist.suggestions.clear();
                cx.spawn(async move |this, cx| {
                    let (items, used) = cx
                        .background_executor()
                        .spawn(async move {
                            recommend(
                                intelligence::photo(&pic).thumbnail(160, 160).to_rgb8(),
                                files,
                                model,
                                skin,
                            )
                        })
                        .await;
                    let _ = this.update(cx, |s, cx| {
                        s.assist.busy = false;
                        if s.generation == generation {
                            s.assist.generation = generation;
                            s.assist.suggestions = items;
                            s.msg = if s.assist.suggestions.is_empty() {
                                "没有可读取的 LUT"
                            } else if used {
                                "NIMA 与色调联合推荐"
                            } else {
                                "色调推荐 · NIMA 不可用"
                            }
                            .into();
                        }
                        cx.notify()
                    });
                })
                .detach();
            }
            970_000_002 => {
                self.assist.suggestions.clear();
                self.msg = if library::store(PREF, &serde_json::json!({})).is_ok() {
                    "已清空 LUT 偏好"
                } else {
                    "清空失败"
                }
                .into();
            }
            970_000_010..=970_000_012 => {
                if self.generation != self.assist.generation {
                    return;
                }
                let Some((file, amount)) = self.assist.suggestions.get(id - 970_000_010).cloned()
                else {
                    return;
                };
                if !self.cubes.contains(&file) {
                    return;
                }
                self.edit.cube = Some(file.clone());
                self.edit.values[5] = amount;
                let mut pref = preferences();
                let n = pref.entry(file).or_default();
                *n = n.saturating_add(1);
                if library::store(PREF, &serde_json::json!(pref)).is_err() {
                    self.msg = "无法保存 LUT 偏好".into()
                }
                self.remember();
                self.schedule_preview(cx)
            }
            971_000_000..=972_999_999 => {
                let index = id % 1_000_000;
                if index > self.profiles.len() {
                    return;
                }
                if id < 972_000_000 {
                    self.source = index
                } else {
                    self.target = index
                }
                self.remember();
                self.schedule_preview(cx)
            }
            _ => {}
        }
    }
}

#[test]
fn recommendation_skips_broken_and_duplicate_files() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("identity.cube");
    fs::write(
        &file,
        "LUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n",
    )
    .unwrap();
    let im = image::RgbImage::from_pixel(4, 4, image::Rgb([100, 80, 60]));
    let (items, used) = recommend(
        im,
        vec![file.clone(), file.clone(), temp.path().join("bad")],
        None,
        true,
    );
    assert!(!used);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].0, file);
    assert!([30, 55, 80, 100].contains(&items[0].1));
}
#[test]
fn dcp_duplicates_use_content() {
    let temp = tempfile::tempdir().unwrap();
    let files = ["a", "b", "c"].map(|n| temp.path().join(n));
    for (i, p) in files.iter().enumerate() {
        fs::write(p, [i.min(1) as u8; 10]).unwrap()
    }
    let rows = profiles(&files);
    assert!(rows[2].1.starts_with("重复 #2"));
    assert!(!rows[1].1.starts_with("重复"));
}
