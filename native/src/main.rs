#![windows_subsystem = "windows"]
mod controls;
mod film;
mod hdr;
mod jtl;
use gpui::*;
use std::{fs, io::Write, path::PathBuf};
struct Gallery {
    preview: Option<std::sync::Arc<RenderImage>>,
    cache: std::collections::VecDeque<(PathBuf, std::sync::Arc<RenderImage>)>,
    decoding: bool,
    requested: Option<PathBuf>,
    photos: Vec<PathBuf>,
    index: usize,
    favorites: std::collections::BTreeSet<PathBuf>,
    favorites_only: bool,
    favorite_indices: Vec<usize>,
    profiles: Vec<PathBuf>,
    source: usize,
    target: usize,
    modes: Vec<(String, String, Vec<(String, String)>)>,
    engine: usize,
    look: usize,
    settings: controls::Settings,
    tuning: bool,
    proof: Option<tempfile::NamedTempFile>,
    histogram: Option<std::sync::Arc<RenderImage>>,
    result: Option<PathBuf>,
    before: bool,
    msg: String,
    busy: bool,
}
fn favorites_file() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|root| PathBuf::from(root).join("GalleryAI").join("favorites.json"))
}
fn name(p: &PathBuf) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
fn profile(p: &PathBuf) -> bool {
    if film::ext(p) != "dcp" || !fs::metadata(p).is_ok_and(|m| (8..=32000000).contains(&m.len())) {
        return false;
    }
    fs::read(p).is_ok_and(|b| {
        matches!(
            &b[..4],
            b"II*\0" | b"MM\0*" | b"IIRC" | b"MMCR" | b"IICR" | b"MMRC"
        )
    })
}
fn collect(paths: Vec<PathBuf>, dcps: bool) -> Vec<PathBuf> {
    let mut items = vec![];
    let mut todo = paths;
    while let Some(p) = todo.pop() {
        if p.is_symlink() {
            continue;
        }
        if p.is_dir() {
            if let Ok(dir) = fs::read_dir(p) {
                todo.extend(dir.flatten().map(|x| x.path()))
            }
        } else if if dcps {
            profile(&p)
        } else {
            film::raw(&p)
                || matches!(
                    film::ext(&p).as_str(),
                    "jpg" | "jpeg" | "png" | "tiff" | "tif" | "webp" | "bmp"
                )
        } {
            items.push(p)
        }
    }
    items.sort();
    items.dedup();
    items
}
impl Gallery {
    fn new() -> Self {
        let data: serde_json::Value =
            serde_json::from_str(include_str!("../../src/film.json")).unwrap();
        let mut modes = vec![];
        for (id, v) in data["engines"].as_object().unwrap() {
            modes.push((
                id.clone(),
                v["name"].as_str().unwrap().into(),
                v["looks"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|l| {
                        (
                            l["id"].as_str().unwrap().into(),
                            l["label"].as_str().unwrap().into(),
                        )
                    })
                    .collect(),
            ))
        }
        modes.sort_by_key(|m| m.0 != "jtl");
        let profiles = collect(
            vec![std::env::current_exe().unwrap().with_file_name("dcp")],
            true,
        );
        Self {
            preview: None,
            cache: Default::default(),
            decoding: false,
            requested: None,
            photos: vec![],
            index: 0,
            favorites: favorites_file()
                .and_then(|p| fs::read(p).ok())
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default(),
            favorites_only: false,
            favorite_indices: Vec::new(),
            profiles,
            source: 0,
            target: 0,
            modes,
            engine: 0,
            look: 0,
            settings: Default::default(),
            tuning: false,
            proof: None,
            histogram: None,
            result: None,
            before: false,
            msg: "选择本地照片或文件夹".into(),
            busy: false,
        }
    }
    fn refresh_favorites(&mut self) {
        self.favorite_indices = self
            .photos
            .iter()
            .enumerate()
            .filter_map(|(index, path)| self.favorites.contains(path).then_some(index))
            .collect();
    }
    fn toggle_favorite(&mut self) -> std::io::Result<()> {
        let Some(photo) = self.photos.get(self.index) else {
            return Ok(());
        };
        let mut next = self.favorites.clone();
        if !next.remove(photo) {
            next.insert(photo.clone());
        }
        let path = favorites_file().ok_or_else(|| std::io::Error::other("无法定位本地收藏目录"))?;
        let parent = path.parent().unwrap();
        fs::create_dir_all(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer(&mut file, &next)?;
        file.as_file_mut().sync_all()?;
        file.persist(path).map_err(|e| e.error)?;
        self.favorites = next;
        self.refresh_favorites();
        Ok(())
    }
    fn load(&mut self, cx: &mut Context<Self>) {
        self.preview = None;
        let path = self.photos[self.index].clone();
        self.msg = format!(
            "{} / {} · {}",
            self.index + 1,
            self.photos.len(),
            name(&path)
        );
        self.request(path, cx)
    }
    fn request(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if let Some(old) = self.histogram.take() {
            cx.drop_image(old, None)
        }
        self.requested = Some(path.clone());
        self.preview = None;
        if let Some(i) = self.cache.iter().position(|(p, _)| p == &path) {
            let pair = self.cache.remove(i).unwrap();
            self.preview = Some(pair.1.clone());
            self.cache.push_front(pair);
            return;
        }
        if self.decoding {
            return;
        }
        self.decoding = true;
        cx.spawn(async move |this, cx| {
            let work = path.clone();
            let res = cx
                .background_executor()
                .spawn(async move { film::preview(&work) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.decoding = false;
                if s.requested.as_ref() != Some(&path) {
                    if let Some(next) = s.requested.clone() {
                        s.request(next, cx)
                    }
                } else {
                    match res {
                        Ok(im) => {
                            s.preview = Some(im.clone());
                            s.cache.push_front((path, im));
                            if s.cache.len() > 3 {
                                if let Some((_, old)) = s.cache.pop_back() {
                                    cx.drop_image(old, None)
                                }
                            }
                        }
                        Err(e) => s.msg = e,
                    }
                }
                cx.notify()
            });
        })
        .detach()
    }
    fn pick(&mut self, kind: usize, cx: &mut Context<Self>) {
        let r = cx.prompt_for_paths(PathPromptOptions {
            files: kind != 1,
            directories: kind == 1,
            multiple: kind != 1,
            prompt: None,
        });
        self.busy = true;
        cx.spawn(async move |this, cx| {
            let paths = if let Ok(Ok(Some(p))) = r.await {
                Some(
                    cx.background_executor()
                        .spawn(async move { collect(p, kind == 2) })
                        .await,
                )
            } else {
                None
            };
            let _ = this.update(cx, |s, cx| {
                s.busy = false;
                if let Some(list) = paths {
                    if list.is_empty() {
                        s.msg = "未找到支持的文件".into()
                    } else if kind == 2 {
                        for p in list {
                            if !s.profiles.contains(&p) {
                                s.profiles.push(p)
                            }
                        }
                        s.source = s.profiles.len();
                        s.msg = format!("已读取 {} 份 DCP", s.source)
                    } else {
                        for (_, im) in s.cache.drain(..) {
                            cx.drop_image(im, None)
                        }
                        s.proof = None;
                        s.photos = list;
                        s.refresh_favorites();
                        s.index = 0;
                        s.result = None;
                        s.load(cx)
                    }
                }
                cx.notify()
            });
        })
        .detach()
    }
    fn develop(&mut self, hdr: bool, preview: bool, cx: &mut Context<Self>) {
        let Some(p) = self.photos.get(self.index).cloned() else {
            return;
        };
        let (e, _, looks) = &self.modes[self.engine];
        let e = e.clone();
        let l = looks[self.look].0.clone();
        let get = |n: usize| self.profiles.get(n.wrapping_sub(1)).cloned();
        let (src, dst) = (get(self.source), get(self.target));
        let settings = self.settings.clone();
        if hdr && !settings.hdr(&e) {
            return;
        }
        let extension = if hdr { "jpg" } else { "tif" };
        self.busy = true;
        self.msg = "正在本地显影…".into();
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async move {
                    (|| -> Result<(PathBuf, Option<tempfile::NamedTempFile>), String> {
                        let b = film::render(&p, &e, &l, src, dst, &settings, hdr, preview)
                            .map_err(|x| x.to_string())?;
                        if preview {
                            let mut file = tempfile::Builder::new()
                                .suffix(if hdr { ".png" } else { ".tif" })
                                .tempfile()
                                .map_err(|e| e.to_string())?;
                            file.write_all(&b).map_err(|e| e.to_string())?;
                            return Ok((file.path().to_owned(), Some(file)));
                        }
                        let mut f = tempfile::NamedTempFile::new_in(p.parent().unwrap())
                            .map_err(|x| x.to_string())?;
                        f.write_all(&b).map_err(|x| x.to_string())?;
                        for i in 1..10000 {
                            let path = p.with_file_name(format!(
                                "{}-{e}-{l}-{i}.{extension}",
                                p.file_stem().unwrap().to_string_lossy()
                            ));
                            if path.exists() {
                                continue;
                            }
                            f.persist_noclobber(&path).map_err(|x| x.to_string())?;
                            return Ok((path, None));
                        }
                        Err("文件名冲突".into())
                    })()
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.busy = false;
                match r {
                    Ok((p, temp)) => {
                        s.proof = temp;
                        s.msg = if preview {
                            if hdr {
                                "HDR 色调映射预览 · 5× 亮度范围"
                            } else {
                                "显影预览"
                            }
                            .into()
                        } else {
                            format!("已保存到原目录 · {}", name(&p))
                        };
                        s.request(p.clone(), cx);
                        s.result = Some(p);
                        s.before = false
                    }
                    Err(e) => s.msg = e,
                }
                cx.notify()
            });
        })
        .detach()
    }
    fn btn(&self, id: usize, label: String, on: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id(id)
            .rounded_xl()
            .px_3()
            .py_2()
            .text_sm()
            .cursor_pointer()
            .bg(rgb(if on { 0xc5f4d8 } else { 0x263139 }))
            .text_color(rgb(if on { 0x103528 } else { 0xe4ebf0 }))
            .hover(|d| d.bg(rgb(0x547769)).text_color(rgb(0xffffff)))
            .child(div().truncate().child(label))
            .on_click(cx.listener(move |s, _, _, cx| {
                if s.busy {
                    return;
                }
                if matches!(id,5|6|8|10..=999|910_000_000..=910_000_999) && s.result.is_some() {
                    s.msg = "参数已修改，请重新预览".into();
                }
                match id {
                    0..=2 => s.pick(id, cx),
                    3 => s.develop(false, false, cx),
                    4 => {
                        s.before = !s.before;
                        let p = if s.before {
                            s.photos.get(s.index)
                        } else {
                            s.result.as_ref()
                        };
                        if let Some(p) = p.cloned() {
                            s.request(p, cx)
                        }
                    }
                    5 => s.source = (s.source + 1) % (s.profiles.len() + 1),
                    6 => s.target = (s.target + 1) % (s.profiles.len() + 1),
                    7 => s.tuning = !s.tuning,
                    8 => s.settings = Default::default(),
                    900_000_000 => s.develop(false, true, cx),
                    900_000_001 => s.develop(true, true, cx),
                    900_000_002 => s.develop(true, false, cx),
                    910_000_000..=910_000_999 => {
                        let n = id - 910_000_000;
                        let row = &controls::options(&s.modes[s.engine].0, s.look)[n / 4];
                        s.settings.adjust(row, [-10, -1, 1, 10][n % 4]);
                    }
                    9 => {
                        if let Err(e) = s.toggle_favorite() {
                            s.msg = format!("保存收藏失败 · {e}");
                        }
                    }
                    999_999_999 => s.favorites_only = !s.favorites_only,
                    10..=99 if s.engine == id - 10 => return,
                    10..=99 => {
                        s.settings = Default::default();
                        s.engine = id - 10;
                        s.look = 0
                    }
                    100..=999 => {
                        s.look = id - 100;
                        let options = controls::options(&s.modes[s.engine].0, s.look);
                        s.settings.0.retain(|key, v| {
                            options.iter().any(|o| {
                                o["k"] == key.as_str()
                                    && o["items"].as_array().is_none_or(|items| {
                                        items.iter().any(|i| i[0] == v.as_str())
                                    })
                            })
                        });
                    }
                    1_000_000_000 => s.pick(1, cx),
                    1000.. => {
                        if s.index == id - 1000 && s.preview.is_some() {
                            return;
                        }
                        s.proof = None;
                        s.index = id - 1000;
                        s.result = None;
                        s.before = false;
                        s.load(cx)
                    }
                }
                cx.notify()
            }))
    }
}
impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (e, _, looks) = &self.modes[self.engine];
        let j = e == "jtl";
        let locked = !j
            && (self.source == 0 && self.target == 0
                || (e.starts_with("fuji") && self.source == 0)
                || (e.starts_with("leica_m") && self.target == 0));
        let p = self.photos.get(self.index);
        let section = |title: String| {
            div()
                .text_xs()
                .text_color(rgb(0x9db5b4))
                .px_2()
                .py_3()
                .child(title)
        };
        let listed = if self.favorites_only {
            self.favorite_indices.len()
        } else {
            self.photos.len()
        };
        let favorite = p.is_some_and(|path| self.favorites.contains(path));
        let left = div()
            .flex()
            .flex_col()
            .w(px(214.))
            .flex_shrink_0()
            .bg(rgb(0x182128))
            .rounded_2xl()
            .p_2()
            .child(section(format!(
                "{} / {listed}",
                if self.favorites_only {
                    "我的收藏"
                } else {
                    "本地图库"
                }
            )))
            .child(
                self.btn(
                    999_999_999,
                    if self.favorites_only {
                        "显示全部"
                    } else {
                        "仅看收藏"
                    }
                    .into(),
                    self.favorites_only,
                    cx,
                ),
            )
            .child(
                uniform_list(
                    "photos",
                    listed,
                    cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                        range
                            .map(|row| {
                                let i = if s.favorites_only {
                                    s.favorite_indices[row]
                                } else {
                                    row
                                };
                                let label = name(&s.photos[i]);
                                let label = if s.favorites.contains(&s.photos[i]) {
                                    format!("★ {label}")
                                } else {
                                    label
                                };
                                div()
                                    .h(px(42.))
                                    .child(s.btn(i + 1000, label, i == s.index, cx))
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .flex_1()
                .min_h_0(),
            );
        let mut right = div()
            .id("controls")
            .flex()
            .flex_col()
            .w(px(286.))
            .flex_shrink_0()
            .overflow_hidden()
            .bg(rgb(0x182128))
            .rounded_2xl()
            .p_3();
        let label = |n: usize| {
            self.profiles
                .get(n.wrapping_sub(1))
                .map(name)
                .unwrap_or("未选".into())
        };
        if !j {
            right = right
                .child(self.btn(5, format!("源 DCP · {}", label(self.source)), false, cx))
                .child(self.btn(
                    6,
                    if e.starts_with("fuji") && self.target == 0 {
                        "目标 · 富士原版内嵌校准".into()
                    } else {
                        format!("目标 DCP · {}", label(self.target))
                    },
                    false,
                    cx,
                ))
                .child(
                    self.btn(
                        7,
                        if self.tuning {
                            "返回风格"
                        } else {
                            "显影参数"
                        }
                        .into(),
                        self.tuning,
                        cx,
                    ),
                )
        }
        if self.tuning && !j {
            let rows = controls::options(e, self.look);
            let mut pane = div()
                .id(("params", self.engine))
                .overflow_y_scroll()
                .flex_1()
                .min_h_0();
            let mut display = self.settings.clone();
            for (i, o) in rows.iter().enumerate() {
                let value = display.adjust(o, 0);
                let id = 910_000_000 + i * 4;
                let mut row = div().flex().gap_1();
                let wide =
                    o["items"].as_array().is_some_and(|v| v.len() > 12) || o["step"].is_number();
                for (offset, caption) in ["−10", "−", "+", "+10"].iter().enumerate() {
                    if wide || offset == 1 || offset == 2 {
                        row = row.child(self.btn(id + offset, caption.to_string(), false, cx))
                    }
                }
                pane = pane.child(
                    div()
                        .py_2()
                        .text_sm()
                        .child(format!("{}   {}", o["t"].as_str().unwrap(), value))
                        .child(row),
                );
            }
            right = right
                .child(self.btn(8, "重置参数".into(), false, cx))
                .child(pane);
        } else {
            right = right.child(section(format!("引擎  /  {}", self.modes[self.engine].1)));
            let mut engines = div().flex().flex_wrap().gap_1();
            for (i, m) in self.modes.iter().enumerate() {
                engines = engines.child(
                    self.btn(
                        i + 10,
                        match m.0.as_str() {
                            "jtl" => "JTL",
                            "fuji_x100vi" => "X100VI",
                            "hasselblad_x2d" => "哈苏 X2D",
                            "fotufilm" => "FotuFilm",
                            "arri_logc3" => "ARRI",
                            "leica_llog" => "L-Log",
                            "oppo_x9u_master" => "OPPO",
                            "leica_m240p" => "M240",
                            "leica_m10r" => "M10-R",
                            "leica_m9" => "M9",
                            _ => &m.1,
                        }
                        .to_string(),
                        i == self.engine,
                        cx,
                    ),
                )
            }
            right = right
                .child(engines)
                .child(section(format!("胶片与风格    /    {}", looks.len())))
                .child(
                    uniform_list(
                        ("looks", self.engine),
                        looks.len(),
                        cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                            range
                                .map(|i| {
                                    div().h(px(42.)).child(s.btn(
                                        100 + i,
                                        s.modes[s.engine].2[i].1.clone(),
                                        i == s.look,
                                        cx,
                                    ))
                                })
                                .collect::<Vec<_>>()
                        }),
                    )
                    .flex_1()
                    .min_h(px(48.)),
                );
        }
        let mut stage = div()
            .flex_1()
            .min_h_0()
            .flex()
            .justify_center()
            .items_center()
            .bg(rgb(0x0a1014))
            .rounded_xl()
            .overflow_hidden();
        if let Some(im) = &self.preview {
            stage = stage.child(img(im.clone()).size_full().object_fit(ObjectFit::Contain))
        } else if p.is_none() {
            stage = stage.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_4()
                    .child(div().text_2xl().child("从本地图库开始"))
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(0x9db5b4))
                            .child("选择照片，或一次载入整个文件夹"),
                    )
                    .child(self.btn(1_000_000_000, "选择文件夹".into(), true, cx)),
            )
        } else if self.decoding {
            stage = stage.child("正在生成预览…")
        } else {
            stage = stage.child("预览不可用")
        }
        if self.histogram.is_none() {
            if let Some(pic) = &self.preview {
                self.histogram = Some(controls::histogram(pic))
            }
        }
        let mut tools = div().flex().flex_wrap().gap_1().items_center();
        if let Some(chart) = &self.histogram {
            tools = tools.child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_xs().child("RGB · 亮度"))
                    .child(img(chart.clone()).w(px(180.)).h(px(64.))),
            )
        }
        if p.is_some() && !locked && !self.busy {
            tools = tools.child(self.btn(900_000_000, "显影预览".into(), false, cx));
            if self.settings.hdr(e) {
                tools = tools
                    .child(self.btn(900_000_001, "HDR 预览".into(), false, cx))
                    .child(self.btn(900_000_002, "导出 Ultra HDR".into(), true, cx))
            }
        }
        let center = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(stage)
            .child(tools)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_sm()
                    .text_color(rgb(0xb9cccc))
                    .child(if p.is_some() {
                        format!("{} / {}", self.index + 1, self.photos.len())
                    } else {
                        "".into()
                    })
                    .child(looks[self.look].1.clone())
                    .child(
                        if self.proof.is_some() && self.result.is_some() && !self.before {
                            "预览"
                        } else if self.result.is_some() && !self.before {
                            "成片"
                        } else {
                            "原片"
                        },
                    ),
            );
        let mut bar = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_xl()
                    .text_color(rgb(0xb7f1d2))
                    .mr_4()
                    .child("GalleryAI"),
            )
            .child(self.btn(0, "打开照片".into(), false, cx))
            .child(self.btn(1, "文件夹".into(), false, cx))
            .child(self.btn(2, format!("DCP · {}", self.profiles.len()), false, cx));
        if p.is_some() {
            bar = bar.child(
                self.btn(
                    9,
                    if favorite {
                        "★ 已收藏"
                    } else {
                        "☆ 收藏"
                    }
                    .into(),
                    favorite,
                    cx,
                ),
            );
        }
        if self.result.is_some() {
            bar = bar.child(
                self.btn(
                    4,
                    if self.before {
                        "查看成片"
                    } else {
                        "查看原片"
                    }
                    .into(),
                    false,
                    cx,
                ),
            )
        }
        bar = bar.child(div().flex_1());
        if self.busy {
            bar = bar.child("处理中…")
        } else if locked {
            bar = bar.child("请选择所需 DCP")
        } else if p.is_some() && !self.busy {
            bar = bar.child(self.btn(3, "显影并保存 TIFF".into(), true, cx))
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(rgb(0x0e151a))
            .text_color(rgb(0xeaf1ee))
            .font_family("Microsoft YaHei UI")
            .child(bar)
            .child(
                div()
                    .flex()
                    .gap_3()
                    .min_h_0()
                    .flex_1()
                    .child(left)
                    .child(center)
                    .child(right),
            )
            .child(
                div()
                    .truncate()
                    .text_sm()
                    .text_color(rgb(0x9db5b4))
                    .child(self.msg.clone()),
            )
            .child(
                div()
                    .id("credit")
                    .cursor_pointer()
                    .text_sm()
                    .text_color(rgb(0xc5f4d8))
                    .child("Jiangtherapee-to-Leica 1.3.4 ↗ · 姜尧耕 · 仅限非商业使用")
                    .on_click(|_, _, cx| {
                        cx.open_url("https://github.com/y-g-jiang/Jiangtherapee-To-Leica")
                    }),
            )
    }
}
fn main() {
    Application::new().run(|cx| {
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        cx.open_window(
            WindowOptions {
                window_min_size: Some(size(px(920.), px(640.))),
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1220.), px(820.)),
                    cx,
                ))),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Gallery::new()),
        )
        .unwrap();
        cx.activate(true);
    })
}
