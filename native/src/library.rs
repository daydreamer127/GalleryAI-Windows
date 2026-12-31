use super::*;
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, HashMap},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
pub fn store(name: &str, value: &Value) -> std::io::Result<()> {
    let file = favorites_file()
        .ok_or_else(|| std::io::Error::other("本地目录不可用"))?
        .with_file_name(name);
    let dir = file.parent().unwrap();
    fs::create_dir_all(dir)?;
    let mut f = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut f, value)?;
    f.persist(file)?;
    Ok(())
}
pub fn read(name: &str) -> Value {
    favorites_file()
        .and_then(|p| fs::read(p.with_file_name(name)).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
fn builtin(i: usize) -> Option<PathBuf> {
    let file = std::env::current_exe()
        .ok()?
        .with_file_name("film")
        .join(["nima.onnx", "u2netp.onnx"][i]);
    file.is_file().then_some(file)
}
fn resolve_models(mut overrides: [Option<PathBuf>; 2]) -> [Option<PathBuf>; 2] {
    std::array::from_fn(|i| {
        overrides[i]
            .take()
            .filter(|p| p.is_file())
            .or_else(|| builtin(i))
    })
}
pub fn save_models(models: &[Option<PathBuf>; 2]) -> std::io::Result<()> {
    let overrides: [Option<PathBuf>; 2] = std::array::from_fn(|i| {
        if models[i] == builtin(i) {
            None
        } else {
            models[i].clone()
        }
    });
    store("models.json", &json!(overrides))
}
pub struct Library {
    pub ratings: HashMap<PathBuf, u8>,
    pub minimum: u8,
    pub grid: bool,
    pub ai: bool,
    cols: usize,
    scores: HashMap<PathBuf, u8>,
    signatures: HashMap<PathBuf, selection::Signature>,
    sort: usize,
    select: bool,
    selected: BTreeSet<usize>,
    pub meta: metadata::Records,
    pub ocr: catalog::Index,
    pub edited: BTreeSet<usize>,
    thumbs: HashMap<usize, Option<Arc<RenderImage>>>,
    pending: BTreeSet<usize>,
    epoch: u64,
    pub stop: Arc<AtomicBool>,
    pub clear: bool,
    pub models: [Option<PathBuf>; 2],
    pub endpoint: Entity<search_input::TextInput>,
    pub model: Entity<search_input::TextInput>,
    key: String,
    pub confirm: Option<(String, String)>,
    pub review: String,
}
impl Library {
    pub fn new(cx: &mut App) -> Self {
        Self {
            ratings: serde_json::from_value(read("ratings.json")).unwrap_or_default(),
            minimum: 0,
            grid: false,
            ai: false,
            cols: 4,
            scores: Default::default(),
            signatures: Default::default(),
            sort: 0,
            select: false,
            selected: Default::default(),
            meta: Default::default(),
            ocr: serde_json::from_value(read("ocr.json")).unwrap_or_default(),
            edited: Default::default(),
            thumbs: Default::default(),
            pending: Default::default(),
            epoch: 0,
            stop: Default::default(),
            clear: false,
            models: resolve_models(serde_json::from_value(read("models.json")).unwrap_or_default()),
            endpoint: search_input::field(cx, "完整 API 地址"),
            model: search_input::field(cx, "视觉模型名称"),
            key: String::new(),
            confirm: None,
            review: String::new(),
        }
    }
}
impl Gallery {
    pub fn scan(&mut self, paths: Vec<PathBuf>, replace: bool, cx: &mut Context<Self>) {
        if self.busy || self.indexing {
            self.msg = "请先等待或停止当前任务".into();
            return;
        }
        self.busy = true;
        self.msg = "正在读取媒体和拍摄信息…".into();
        let prior = if replace { vec![] } else { self.photos.clone() };
        let root = if replace {
            paths.first().cloned()
        } else {
            None
        };
        cx.spawn(async move |this, cx| {
            let (list, meta, stamps) = cx
                .background_executor()
                .spawn(async move {
                    let mut list = collect(paths, false);
                    list.extend(prior);
                    list.sort();
                    list.dedup();
                    let meta: metadata::Records = list
                        .iter()
                        .map(|p| (p.clone(), metadata::read(p)))
                        .collect();
                    let stamps = list
                        .iter()
                        .map(|p| intelligence::stamp(p))
                        .collect::<Vec<_>>();
                    (list, meta, stamps)
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.busy = false;
                if let Some(root) = root {
                    let _ = store("folder.json", &json!(root));
                }
                let keep = if replace {
                    None
                } else {
                    s.photos.get(s.index).cloned()
                };
                for (_, im, screen) in s.cache.drain(..) {
                    if let Some(im) = screen {
                        cx.drop_image(im, None)
                    }
                    cx.drop_image(im, None)
                }
                s.lib.edited.clear();
                for im in s.lib.thumbs.drain().filter_map(|(_, im)| im) {
                    cx.drop_image(im, None)
                }
                s.lib.epoch += 1;
                s.lib.pending.clear();
                s.lib.scores.clear();
                s.lib.signatures.clear();
                s.lib.selected.clear();
                s.lib.select = false;
                for (p, stamp) in list.iter().zip(stamps) {
                    for index in [&mut s.tags, &mut s.lib.ocr] {
                        if index
                            .get(p)
                            .is_some_and(|v| Some((v.0, v.1 & !catalog::LEGACY)) != stamp)
                        {
                            index.remove(p);
                        }
                    }
                }
                s.lib.meta = meta;
                s.photos = list;
                s.filter();
                s.index = keep
                    .and_then(|p| s.photos.binary_search(&p).ok())
                    .or_else(|| s.visible.first().copied())
                    .unwrap_or(0);
                s.lib.grid = replace || s.photos.len() != 1;
                if s.photos.is_empty() {
                    s.studio.invalidate();
                    s.generation += 1;
                    s.analysis = None;
                    s.analyzing = false;
                    s.lib.confirm = None;
                    s.lib.review.clear();
                    s.preview = None;
                    s.inspect = Default::default();
                    s.result = None;
                    s.requested = None;
                    s.update_crop(cx);
                    s.msg = "未找到照片或视频".into()
                } else {
                    s.load(cx)
                }
                cx.notify()
            });
        })
        .detach()
    }
    pub fn order(&mut self) {
        let paths = &self.photos;
        let meta = &self.lib.meta;
        let mode = self.lib.sort;
        let scores = &self.lib.scores;
        self.visible.sort_by_cached_key(|i| {
            let p = &paths[*i];
            let date = meta.get(p).map(|m| m.0);
            (
                if mode == 3 {
                    std::cmp::Reverse(scores.get(p).copied())
                } else {
                    std::cmp::Reverse(None)
                },
                if mode == 0 {
                    Some(std::cmp::Reverse(date))
                } else {
                    None
                },
                if mode == 1 { date } else { None },
                name(p).to_lowercase(),
            )
        });
        if !self.lib.selected.is_empty() {
            let visible: BTreeSet<_> = self.visible.iter().copied().collect();
            self.lib.selected.retain(|i| visible.contains(i));
        }
    }
    pub fn rail_thumbnail(&mut self, i: usize, cx: &mut Context<Self>) -> Option<Arc<RenderImage>> {
        if !metadata::video(&self.photos[i]) {
            self.thumbnail(i, cx);
        }
        self.lib.thumbs.get(&i).cloned().flatten()
    }

    fn thumbnail(&mut self, i: usize, cx: &mut Context<Self>) {
        if self.lib.thumbs.contains_key(&i)
            || self.lib.pending.len() >= 3
            || !self.lib.pending.insert(i)
        {
            return;
        }
        let epoch = self.lib.epoch;
        let path = self.photos[i].clone();
        cx.spawn(async move |this, cx| {
            let (thumb, edited) = cx
                .background_executor()
                .spawn(async move {
                    (
                        film::preview_at(&path, 360).ok(),
                        history::record(&path).is_some_and(|p| p.is_file()),
                    )
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                if epoch != s.lib.epoch {
                    return;
                }
                s.lib.pending.remove(&i);
                if s.lib.thumbs.len() >= 200 {
                    if let Some(k) = s.lib.thumbs.keys().max_by_key(|k| i.abs_diff(**k)).copied() {
                        if let Some(Some(im)) = s.lib.thumbs.remove(&k) {
                            cx.drop_image(im, None)
                        }
                    }
                }
                if edited {
                    s.lib.edited.insert(i);
                }
                s.lib.thumbs.insert(i, thumb);
                cx.notify()
            });
        })
        .detach()
    }
    fn clear(&mut self) -> std::io::Result<()> {
        let Some(base) = favorites_file() else {
            return Ok(());
        };
        for n in [
            "ratings.json",
            "favorites.json",
            "folder.json",
            "mobilenet-v2.json",
            "mobilenet-v2-face.json",
            "mobilenet-v2-scenes.json",
            "ocr.json",
        ] {
            let f = base.with_file_name(n);
            if f.is_file() {
                fs::remove_file(f)?
            }
        }
        let dir = base.with_file_name("edits");
        if dir.is_dir() && !dir.is_symlink() {
            for f in fs::read_dir(dir)? {
                let p = f?.path();
                if p.extension().is_some_and(|v| v == "json")
                    && p.file_stem()
                        .and_then(|v| v.to_str())
                        .is_some_and(|s| s.len() == 16 && s.bytes().all(|c| c.is_ascii_hexdigit()))
                {
                    fs::remove_file(p)?
                }
            }
        }
        self.lib.scores.clear();
        self.lib.signatures.clear();
        self.lib.ratings.clear();
        self.lib.minimum = 0;
        self.favorites.clear();
        self.tags.clear();
        self.lib.ocr.clear();
        self.favorites_only = false;
        self.filter();
        Ok(())
    }
    fn run_ocr(&mut self, cx: &mut Context<Self>) {
        if self.indexing || self.photos.is_empty() {
            return;
        }
        self.indexing = true;
        self.msg = "本机 OCR 识别中…".into();
        self.lib.stop = Default::default();
        let stop = self.lib.stop.clone();
        let paths = self.photos.clone();
        let old = self.lib.ocr.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { intelligence::ocr(paths, old, stop) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.indexing = false;
                match result {
                    Ok((idx, msg)) => {
                        s.lib.ocr = idx;
                        s.filter();
                        s.msg = msg
                    }
                    Err(e) => s.msg = e,
                }
                cx.notify()
            });
        })
        .detach()
    }
    fn send_review(&mut self, cx: &mut Context<Self>) {
        let Some(im) = self.cropped.clone().or_else(|| self.preview.clone()) else {
            return;
        };
        let url = match intelligence::endpoint(&self.lib.endpoint.read(cx).content) {
            Ok(u) => u,
            Err(e) => {
                self.msg = e;
                return;
            }
        };
        let model = self.lib.model.read(cx).content.trim().to_string();
        if model.is_empty() {
            self.msg = "请填写模型名称".into();
            return;
        }
        if self.lib.confirm.as_ref() != Some(&(url.clone(), model.clone())) {
            self.lib.confirm = Some((url, model));
            return;
        }
        self.lib.confirm = None;
        self.busy = true;
        self.lib.review = "正在发送当前预览图…".into();
        let key = self.lib.key.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    intelligence::review(im.clone(), url, model, key).or_else(|err| {
                        let photo = intelligence::thumbnail(&im, 400)?;
                        let avg = photo
                            .pixels()
                            .map(|p| {
                                0.213 * p[0] as f32 + 0.715 * p[1] as f32 + 0.072 * p[2] as f32
                            })
                            .sum::<f32>()
                            / photo.pixels().len() as f32;
                        let a =
                            composition::Analysis::with_subject(photo, None, String::new(), vec![]);
                        let advice = if avg < 85. {
                            "提升阴影并检查暗部"
                        } else if avg > 175. {
                            "降低曝光并检查高光"
                        } else {
                            "保持曝光，微调对比度"
                        };
                        Ok::<_, String>(format!(
                            "{err} · 离线评议：{}，构图 {} 分，建议 {}，{}",
                            if a.portrait {
                                "人像"
                            } else {
                                "按边缘定位"
                            },
                            a.score(Default::default()),
                            crop::RATIOS[a.choices[0].0.ratio].0,
                            advice
                        ))
                    })
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.busy = false;
                s.lib.review = result.unwrap_or_else(|e| e);
                cx.notify()
            });
        })
        .detach()
    }
    pub fn library_action(&mut self, n: usize, cx: &mut Context<Self>) {
        if n != 17 {
            self.lib.confirm = None
        }
        if n != 9 {
            self.lib.clear = false
        }
        match n {
            0 => self.lib.grid = !self.lib.grid,
            1 => {
                if let Ok(p) = serde_json::from_value::<PathBuf>(read("folder.json")) {
                    if p.is_dir() {
                        self.scan(vec![p], true, cx)
                    } else {
                        self.msg = "上次目录已移动".into()
                    }
                } else {
                    self.msg = "请先打开文件夹".into()
                }
            }
            2 => {
                self.lib.cols = if self.lib.cols == 6 {
                    2
                } else {
                    self.lib.cols + 1
                }
            }
            3 => {
                self.lib.sort = (self.lib.sort + 1) % 4;
                self.order()
            }
            4 => {
                self.lib.select = !self.lib.select;
                self.lib.selected.clear()
            }
            90 => {
                let rows = self
                    .visible
                    .iter()
                    .filter_map(|&i| {
                        let p = &self.photos[i];
                        Some((i, *self.lib.scores.get(p)?, *self.lib.signatures.get(p)?))
                    })
                    .collect();
                self.lib.selected = selection::shortlist(rows).into_iter().collect();
                self.lib.select = true;
                self.msg = format!(
                    "已在评分照片中按相似度优选 {} 张，未修改原图或星级",
                    self.lib.selected.len()
                );
            }
            5 => self.lib.selected = self.visible.iter().copied().collect(),
            6 | 7 => {
                let mut next = self.favorites.clone();
                for i in &self.lib.selected {
                    let p = &self.photos[*i];
                    if n == 6 {
                        next.insert(p.clone());
                    } else {
                        next.remove(p);
                    }
                }
                match store("favorites.json", &json!(next)) {
                    Ok(()) => {
                        self.favorites = next;
                        self.lib.selected.clear();
                        self.filter()
                    }
                    Err(e) => self.msg = e.to_string(),
                }
            }
            8 | 20 => {
                self.lib.ai = !self.lib.ai;
                self.lib.grid = false
            }
            9 if !self.indexing => {
                if !self.lib.clear {
                    self.lib.clear = true
                } else {
                    self.lib.clear = false;
                    self.msg = match self.clear() {
                        Ok(()) => "已清除图库记录，原文件保留".into(),
                        Err(e) => e.to_string(),
                    };
                    if !self.photos.is_empty() {
                        self.load(cx)
                    }
                }
            }
            10 => self.run_ocr(cx),
            11 => {
                self.lib.stop.store(true, Ordering::Relaxed);
                self.msg = "处理完当前照片后停止".into()
            }
            12 | 13 => self.pick(n - 7, cx),
            14 => {
                self.lib.key = cx
                    .read_from_clipboard()
                    .and_then(|v| v.text())
                    .unwrap_or_default()
                    .trim()
                    .to_string()
            }
            15 => self.lib.key.clear(),
            16 => self.lib.confirm = None,
            17 => self.send_review(cx),
            18 => {
                if let Some(p) = self.photos.get(self.index).filter(|p| metadata::video(p)) {
                    if let Some(path) = p.to_str().filter(|_| p.is_absolute()) {
                        cx.open_url(path)
                    }
                }
            }
            19 => {
                if let Err(e) = store("models.json", &json!([null, null])) {
                    self.msg = e.to_string();
                    return;
                }
                self.lib.models = resolve_models(Default::default());
                self.analysis = None;
                self.generation += 1;
                self.analyzing = false;
                self.analyze_crop(cx)
            }
            28..=30 => self.batch_photos(n, cx),
            27 => {
                self.lib.minimum = (self.lib.minimum + 1) % 6;
                self.filter();
            }
            21..=26 => {
                if self.lib.selected.is_empty() {
                    self.msg = "请先选择照片".into();
                    return;
                }
                let mut ratings = self.lib.ratings.clone();
                for i in &self.lib.selected {
                    if let Some(p) = self.photos.get(*i) {
                        if n == 21 {
                            ratings.remove(p);
                        } else {
                            ratings.insert(p.clone(), (n - 21) as u8);
                        }
                    }
                }
                match store("ratings.json", &json!(ratings)) {
                    Ok(()) => {
                        self.msg = format!("已更新 {} 项星级", self.lib.selected.len());
                        self.lib.ratings = ratings;
                        self.filter()
                    }
                    Err(e) => self.msg = format!("星级保存失败 · {e}"),
                }
            }
            100.. => {
                let i = n - 100;
                if i >= self.photos.len() {
                    return;
                }
                if self.lib.select {
                    if !self.lib.selected.remove(&i) {
                        self.lib.selected.insert(i);
                    }
                } else {
                    self.index = i;
                    self.lib.grid = false;
                    self.load(cx)
                }
            }
            _ => (),
        }
    }
    pub fn grid_ui(&self, cx: &mut Context<Self>) -> Div {
        let cols = self.lib.cols;
        let rows = self.visible.len().div_ceil(cols);
        let mut tools = self
            .theme
            .matte()
            .p_2()
            .flex()
            .flex_wrap()
            .gap_1()
            .child(self.btn(
                950000027,
                if self.lib.minimum == 0 {
                    "全部星级".into()
                } else {
                    format!("≥ {} 星", self.lib.minimum)
                },
                self.lib.minimum > 0,
                cx,
            ))
            .child(self.btn(950000001, "重新扫描".into(), false, cx))
            .child(self.btn(950000002, format!("每行 {cols} 张"), false, cx))
            .child(self.btn(
                950000003,
                ["最近优先", "最早优先", "文件名", "评分优先"][self.lib.sort].into(),
                false,
                cx,
            ))
            .child(self.btn(
                950000004,
                if self.lib.select {
                    format!("取消 · 已选 {}", self.lib.selected.len())
                } else {
                    "选择".into()
                },
                self.lib.select,
                cx,
            ));
        if self.indexing {
            tools = tools.child(self.btn(950000011, "停止处理".into(), true, cx));
        } else {
            tools = tools.child(self.btn(
                950000028,
                if self.lib.models[0].is_some() {
                    "智能评分".into()
                } else {
                    "细节评分".into()
                },
                false,
                cx,
            ));
            if !self.lib.signatures.is_empty() && self.lib.selected.is_empty() {
                tools = tools.child(self.btn(950000090, "相似照片优选".into(), false, cx));
            }
            if self.lib.select && !self.lib.selected.is_empty() {
                for (i, format) in ["JPEG", "TIFF"].iter().enumerate() {
                    tools = tools.child(self.btn(
                        950000029 + i,
                        format!("套用当前普通调色 · {format}"),
                        false,
                        cx,
                    ));
                }
            }
        }
        if self.lib.select {
            for star in 0..=5 {
                tools = tools.child(self.btn(
                    950000021 + star,
                    if star == 0 {
                        "清星".into()
                    } else {
                        format!("{star} 星")
                    },
                    false,
                    cx,
                ));
            }
            for (i, label) in ["全选", "加入收藏", "取消收藏"].iter().enumerate() {
                tools = tools.child(self.btn(950000005 + i, label.to_string(), false, cx))
            }
        }
        let mut grid = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(tools);
        if rows == 0 {
            return grid.child("拖入照片、视频或文件夹，或调整搜索条件");
        }
        grid = grid.child(
            uniform_list(
                ("media-grid", cols),
                rows,
                cx.processor(move |s, range: std::ops::Range<usize>, window, cx| {
                    let height = ((f32::from(window.viewport_size().width) - 260.) / cols as f32
                        * 0.72)
                        .clamp(88., 320.);
                    range
                        .map(|row| {
                            let mut line = div().flex().gap_2().h(px(height + 48.));
                            for col in 0..cols {
                                let Some(&i) = s.visible.get(row * cols + col) else {
                                    line = line.child(div().flex_1());
                                    continue;
                                };
                                let movie = metadata::video(&s.photos[i]);
                                if !movie {
                                    s.thumbnail(i, cx)
                                }
                                let selected = s.lib.selected.contains(&i);
                                let t = s.theme;
                                let mut cell = div()
                                    .id(("media", i))
                                    .border_2()
                                    .border_color(if selected || i == s.index {
                                        rgb(t.accent)
                                    } else {
                                        rgba(0)
                                    })
                                    .when(selected || i == s.index, |d| d.shadow(t.depth(false)))
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .p_1()
                                    .rounded(px(crate::shape::MEDIUM))
                                    .cursor_pointer()
                                    .overflow_hidden()
                                    .bg(rgb(if selected { t.selected } else { t.panel }))
                                    .hover(move |d| d.bg(rgb(t.hover)))
                                    .on_click(cx.listener(move |s, _, window, cx| {
                                        if !s.busy {
                                            window.focus(&s.focus);
                                            s.library_action(i + 100, cx);
                                            cx.notify()
                                        }
                                    }));
                                let preview = div()
                                    .relative()
                                    .w_full()
                                    .h(px(height))
                                    .flex()
                                    .justify_center()
                                    .items_center();
                                cell = cell.child(match s.lib.thumbs.get(&i) {
                                    Some(Some(im)) => preview
                                        .child(
                                            img(im.clone())
                                                .size_full()
                                                .rounded(px(crate::shape::SMALL))
                                                .object_fit(ObjectFit::Contain),
                                        )
                                        .child(s.photo_badges(i)),
                                    _ => preview.child(if movie {
                                        "▶ 视频"
                                    } else if s.lib.thumbs.contains_key(&i) {
                                        "无预览"
                                    } else {
                                        "…"
                                    }),
                                });
                                line = line.child(cell.child(div().text_sm().truncate().child(
                                    format!(
                                            "{}{}{}{}{}",
                                            s.lib
                                                .scores
                                                .get(&s.photos[i])
                                                .map(|v| format!("{v}分 "))
                                                .unwrap_or_default(),
                                            s.lib
                                                .ratings
                                                .get(&s.photos[i])
                                                .map(|n| format!("{n}星 "))
                                                .unwrap_or_default(),
                                            if selected { "✓ " } else { "" },
                                            if s.favorites.contains(&s.photos[i]) {
                                                "★ "
                                            } else {
                                                ""
                                            },
                                            name(&s.photos[i])
                                        ),
                                )))
                            }
                            line
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .flex_1()
            .min_h_0(),
        );
        grid
    }
    pub fn ai_ui(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut d = div()
            .id("ai-panel")
            .w(px(304.))
            .flex_shrink_0()
            .overflow_y_scroll()
            .bg(rgb(self.theme.panel))
            .border_1()
            .border_color(rgba((self.theme.line << 8) | 0x88))
            .rounded(px(crate::shape::LARGE))
            .p_3()
            .text_sm();
        d = d
            .child("本地识别")
            .child(self.btn(950000020, "返回编辑".into(), false, cx));
        if self.indexing {
            d = d.child(self.btn(950000011, "停止索引".into(), true, cx))
        } else {
            d = d
                .child(self.btn(920000000, "分类与人像检测".into(), false, cx))
                .child(self.btn(
                    950000010,
                    format!("中文 / 英文 OCR · {}", self.lib.ocr.len()),
                    false,
                    cx,
                ))
        }
        if let Some(p) = self.photos.get(self.index) {
            if let Some((date, camera)) = self.lib.meta.get(p) {
                d = d.child(format!("{date} · {camera}"))
            }
            if let Some((_, _, text)) = self.lib.ocr.get(p) {
                d = d.child(text.chars().take(450).collect::<String>())
            }
        }
        d = d.child(div().py_3().child("构图模型 · 本地 ONNX"));
        for (i, label) in ["NIMA", "U²-Net"].iter().enumerate() {
            d = d.child(self.btn(
                950000012 + i,
                format!(
                    "{label} · {}",
                    if self.lib.models[i].is_some() && self.lib.models[i] == builtin(i) {
                        "内置".to_string()
                    } else {
                        self.lib.models[i]
                            .as_ref()
                            .map(name)
                            .unwrap_or("导入".into())
                    }
                ),
                false,
                cx,
            ))
        }
        d = d
            .child(self.btn(950000019, "恢复内置模型".into(), false, cx))
            .child(div().py_3().child("云端评图 · OpenAI 兼容接口"))
            .child(self.lib.endpoint.clone())
            .child(self.lib.model.clone())
            .child(
                self.btn(
                    950000014,
                    if self.lib.key.is_empty() {
                        "从剪贴板读取密钥"
                    } else {
                        "更新会话密钥"
                    }
                    .into(),
                    false,
                    cx,
                ),
            )
            .child(self.btn(950000015, "清空密钥".into(), false, cx));
        if let Some((url, model)) = &self.lib.confirm {
            d = d
                .child(format!(
                    "发送当前预览 JPEG 至 {url}，模型 {model}。图中内容可被服务方读取。"
                ))
                .child(self.btn(950000016, "取消".into(), false, cx))
        }
        d = d
            .child(
                self.btn(
                    950000017,
                    if self.lib.confirm.is_some() {
                        "确认发送"
                    } else {
                        "评议当前预览"
                    }
                    .into(),
                    true,
                    cx,
                ),
            )
            .child(self.lib.review.clone())
            .child(div().py_3().child("图库记录"));
        if !self.indexing {
            if self.lib.clear {
                d = d.child("清除星级、收藏、AI 和 OCR 索引、编辑记录及目录历史。原片不受影响。")
            }
            d = d.child(
                self.btn(
                    950000009,
                    if self.lib.clear {
                        "再次点击确认清除"
                    } else {
                        "清除图库记录"
                    }
                    .into(),
                    self.lib.clear,
                    cx,
                ),
            )
        }
        d
    }
}

impl Gallery {
    fn batch_photos(&mut self, mode: usize, cx: &mut Context<Self>) {
        if self.indexing {
            return;
        }
        let paths: Vec<_> = self
            .visible
            .iter()
            .filter(|i| {
                (mode == 28 && self.lib.selected.is_empty()) || self.lib.selected.contains(*i)
            })
            .map(|i| self.photos[*i].clone())
            .filter(|p| !metadata::video(p))
            .collect();
        if paths.is_empty() {
            self.msg = "请先选择照片".into();
            return;
        }
        let mut edit = self.edit.clone();
        edit.subject_model = self.lib.models[1].clone();
        let profile = self.profiles.get(edit.profile.wrapping_sub(1)).cloned();
        let nima = self.lib.models[0].clone();
        self.indexing = true;
        self.lib.stop = Default::default();
        let stop = self.lib.stop.clone();
        let total = paths.len();
        self.msg = format!("正在处理 {total} 张照片");
        cx.spawn(async move |this, cx| {
            let mut done = 0;
            let mut failed = 0;
            let mut error = String::new();
            let mut fallback = 0;
            let mut scores = HashMap::new();
            let mut signatures = HashMap::new();
            for chunk in paths.chunks(if mode == 28 { 12 } else { 1 }) {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let batch = chunk.to_vec();
                let edit = edit.clone();
                let profile = profile.clone();
                let model = nima.clone();
                let (rows, missed, hashes) = cx
                    .background_executor()
                    .spawn(async move {
                        let mut rows: Vec<(PathBuf, Result<u8, String>)> = vec![];
                        let mut hashes = Vec::new();
                        let mut samples = vec![];
                        let mut indices = vec![];
                        for p in batch {
                            let result = if mode == 28 {
                                film::preview_at(&p, 360).map(|pic| {
                                    let rgb = intelligence::photo(&pic).into_rgb8();
                                    let score = selection::quality(&rgb);
                                    hashes.push((p.clone(), selection::signature(&rgb)));
                                    if model.is_some() {
                                        samples.push(rgb);
                                        indices.push(rows.len());
                                    }
                                    score
                                })
                            } else {
                                editor::export_copy(&p, &edit, profile.as_deref(), mode == 30)
                                    .map(|_| 0)
                                    .map_err(|e| e.to_string())
                            };
                            rows.push((p, result));
                        }
                        let mut missed = 0;
                        if let Some(path) = model
                            && !samples.is_empty()
                        {
                            let values =
                                intelligence::batch(&path, "nima", &samples).unwrap_or_default();
                            let mut scores = values.lines();
                            for i in indices {
                                if let Ok(score) = &mut rows[i].1 {
                                    if let Some(v) = scores
                                        .next()
                                        .and_then(|v| v.parse::<f32>().ok())
                                        .filter(|v| (1.0..=10.).contains(v))
                                    {
                                        *score = selection::combine(*score, v)
                                    } else {
                                        missed += 1
                                    }
                                }
                            }
                        }
                        (rows, missed, hashes)
                    })
                    .await;
                signatures.extend(hashes);
                fallback += missed;
                for (path, r) in rows {
                    match r {
                        Ok(score) => {
                            done += 1;
                            if mode == 28 {
                                scores.insert(path, score);
                            }
                        }
                        Err(e) => {
                            failed += 1;
                            error = format!(" · {} {e}", name(&path));
                        }
                    }
                }
                if this
                    .update(cx, |s, cx| {
                        s.msg = format!("进度 {} / {total} · 失败 {failed}", done + failed);
                        cx.notify()
                    })
                    .is_err()
                {
                    return;
                }
            }
            let _ = this.update(cx, |s, cx| {
                s.indexing = false;
                if mode == 28 && !scores.is_empty() {
                    s.lib.signatures = signatures;
                    s.lib.scores = scores;
                    s.lib.sort = 3;
                    s.order();
                }
                let label = if mode != 28 {
                    "批量导出"
                } else if nima.is_some() {
                    "智能评分"
                } else {
                    "细节评分"
                };
                let extra = if fallback > 0 {
                    format!(" · {fallback} 张回退细节评分")
                } else {
                    String::new()
                };
                s.msg = format!(
                    "{label} · 成功 {done} · 失败 {failed} · 未处理 {}{extra}{error}",
                    total - done - failed
                );
                cx.notify()
            });
        })
        .detach()
    }
}

impl Gallery {
    pub fn photo_badges(&self, i: usize) -> Div {
        let path = &self.photos[i];
        let mut labels = Vec::new();
        if film::raw(path) {
            labels.push("RAW".to_string())
        }
        if let Some(n) = self.lib.ratings.get(path).filter(|n| **n > 0) {
            labels.push(format!("★{n}"))
        }
        if self.lib.edited.contains(&i) {
            labels.push("已编辑".into())
        }
        div()
            .absolute()
            .left(px(3.))
            .bottom(px(3.))
            .right(px(3.))
            .flex()
            .gap_1()
            .overflow_hidden()
            .children(labels.into_iter().map(|v| {
                div()
                    .rounded_md()
                    .px_1()
                    .text_size(px(10.))
                    .text_color(rgb(0xffffff))
                    .bg(rgba(0x10111ddd))
                    .child(v)
            }))
    }
}
