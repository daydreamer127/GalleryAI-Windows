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
fn read(name: &str) -> Value {
    favorites_file()
        .and_then(|p| fs::read(p.with_file_name(name)).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
pub struct Library {
    pub grid: bool,
    pub ai: bool,
    cols: usize,
    sort: usize,
    select: bool,
    selected: BTreeSet<usize>,
    pub meta: metadata::Records,
    pub ocr: catalog::Index,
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
            grid: false,
            ai: false,
            cols: 4,
            sort: 0,
            select: false,
            selected: Default::default(),
            meta: Default::default(),
            ocr: serde_json::from_value(read("ocr.json")).unwrap_or_default(),
            thumbs: Default::default(),
            pending: Default::default(),
            epoch: 0,
            stop: Default::default(),
            clear: false,
            models: serde_json::from_value(read("models.json")).unwrap_or_default(),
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
                for im in s.lib.thumbs.drain().filter_map(|(_, im)| im) {
                    cx.drop_image(im, None)
                }
                s.lib.epoch += 1;
                s.lib.pending.clear();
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
        self.visible.sort_by_cached_key(|i| {
            let p = &paths[*i];
            let date = meta.get(p).map(|m| m.0);
            (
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
            let thumb = cx
                .background_executor()
                .spawn(async move { film::preview_at(&path, 360).ok() })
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
                        let photo = intelligence::photo(&im).thumbnail(400, 400).into_rgb8();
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
                self.lib.sort = (self.lib.sort + 1) % 3;
                self.order()
            }
            4 => {
                self.lib.select = !self.lib.select;
                self.lib.selected.clear()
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
                self.lib.models = Default::default();
                let _ = store("models.json", &json!(self.lib.models));
                self.analysis = None;
                self.generation += 1;
                self.analyzing = false;
                self.analyze_crop(cx)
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
        let mut tools = div()
            .flex()
            .flex_wrap()
            .gap_1()
            .child(self.btn(950000001, "重新扫描".into(), false, cx))
            .child(self.btn(950000002, format!("每行 {cols} 张"), false, cx))
            .child(self.btn(
                950000003,
                ["最近优先", "最早优先", "文件名"][self.lib.sort].into(),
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
        if self.lib.select {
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
                                let mut cell = div()
                                    .id(("media", i))
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .p_1()
                                    .rounded_lg()
                                    .cursor_pointer()
                                    .overflow_hidden()
                                    .bg(rgb(if selected { 0x376951 } else { 0x19232b }))
                                    .hover(|d| d.bg(rgb(0x34505a)))
                                    .on_click(cx.listener(move |s, _, window, cx| {
                                        if !s.busy {
                                            window.focus(&s.focus);
                                            s.library_action(i + 100, cx);
                                            cx.notify()
                                        }
                                    }));
                                let preview = div()
                                    .w_full()
                                    .h(px(height))
                                    .flex()
                                    .justify_center()
                                    .items_center();
                                cell = cell.child(match s.lib.thumbs.get(&i) {
                                    Some(Some(im)) => preview.child(
                                        img(im.clone()).size_full().object_fit(ObjectFit::Contain),
                                    ),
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
                                        "{}{}{}",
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
            .bg(rgb(0x182128))
            .rounded_2xl()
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
                        self.lib.models[i]
                            .as_ref()
                            .map(name)
                            .unwrap_or("导入".into())
                    ),
                false,
                cx,
            ))
        }
        d = d
            .child(self.btn(950000019, "解除模型关联".into(), false, cx))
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
                d = d.child("清除收藏、AI 和 OCR 索引、编辑记录及目录历史。原片不受影响。")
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
