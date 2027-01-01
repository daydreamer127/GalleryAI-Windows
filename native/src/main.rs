#![windows_subsystem = "windows"]
use gpui::prelude::FluentBuilder;
mod assist;
mod catalog;
mod chrome;
mod shape;
mod metal;
mod looks;
mod look_queue;
mod color;
mod composition;
mod controls;
mod crop;
mod editor;
mod film;
mod grading;
mod hdr;
mod history;
mod inference;
mod inspect;
mod intelligence;
mod job;
mod jtl;
mod library;
mod local;
mod lut;
mod layout;
mod metadata;
mod motion;
use motion::Group as SwitchGroup;
mod optics;
mod reduce;
mod search_input;
mod selection;
mod studio;
mod targets;
mod theme;
mod timeline;
mod viewer;
use gpui::*;
use std::{fs, io::Write, path::PathBuf};
struct Gallery {
    theme: theme::Theme,
    face: Font,
    tracks: [motion::Track; 5],
    extra_tools: bool,
    timeline: timeline::Timeline,
    studio: studio::Studio,
    cards: looks::Cards,
    monitor_path: String,
    monitor_epoch: u64,
    inspect: inspect::Inspect,
    lib: library::Library,
    preview: Option<std::sync::Arc<RenderImage>>,
    cache: std::collections::VecDeque<(
        PathBuf,
        std::sync::Arc<RenderImage>,
        Option<std::sync::Arc<RenderImage>>,
    )>,
    decoding: bool,
    requested: Option<PathBuf>,
    photos: Vec<PathBuf>,
    index: usize,
    favorites: std::collections::BTreeSet<PathBuf>,
    favorites_only: bool,
    listed_scroll: UniformListScrollHandle,
    visible: Vec<usize>,
    search: Entity<search_input::TextInput>,
    query: String,
    tags: catalog::Index,
    indexing: bool,
    cropping: bool,
    crop: crop::Crop,
    cropped: Option<std::sync::Arc<RenderImage>>,
    assist: assist::Assist,
    cubes: Vec<PathBuf>,
    profiles: Vec<PathBuf>,
    source: usize,
    target: usize,
    modes: Vec<(String, String, Vec<(String, String)>)>,
    engine: usize,
    look: usize,
    settings: controls::Settings,
    tuning: bool,
    edit: editor::Edit,
    fine: bool,
    view: viewer::View,
    focus: FocusHandle,
    analysis: Option<composition::Analysis>,
    generation: u64,
    analyzing: bool,
    ordinary: bool,
    output: bool,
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
            metadata::video(&p)
                || film::raw(&p)
                || matches!(
                    film::ext(&p).as_str(),
                    "jpg"
                        | "jpeg"
                        | "png"
                        | "tiff"
                        | "tif"
                        | "webp"
                        | "bmp"
                        | "heic"
                        | "heif"
                        | "gif"
                        | "avif"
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
    fn new(cx: &mut Context<Self>) -> Self {
        let search = search_input::create(cx);
        cx.observe(&search, |s, field, cx| {
            let query = field.read(cx).content.trim().to_lowercase();
            if s.query != query {
                s.query = query;
                s.filter();
                cx.notify()
            }
        })
        .detach();
        let data: serde_json::Value =
            serde_json::from_str(include_str!("../data/film.json")).unwrap();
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
            theme: theme::Theme::load(),
            face: chrome::ui_font(cx),
            tracks: Default::default(),
            extra_tools: false,
            timeline: Default::default(),
            studio: Default::default(),
            cards: Default::default(),
            monitor_path: String::new(),
            monitor_epoch: 0,
            lib: library::Library::new(cx),
            inspect: Default::default(),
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
            listed_scroll: UniformListScrollHandle::new(),
            visible: vec![],
            search,
            query: String::new(),
            tags: catalog::load(),
            indexing: false,
            cropping: false,
            crop: Default::default(),
            cropped: None,
            assist: Default::default(),
            cubes: favorites_file()
                .and_then(|p| fs::read(p.with_file_name("cubes.json")).ok())
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default(),
            profiles,
            source: 0,
            target: 0,
            modes,
            engine: 0,
            look: 0,
            settings: Default::default(),
            tuning: false,
            edit: editor::Edit {
                logs: favorites_file()
                    .and_then(|p| fs::read(p.with_file_name("llog.json")).ok())
                    .and_then(|b| serde_json::from_slice(&b).ok())
                    .unwrap_or_default(),
                ..Default::default()
            },
            fine: false,
            view: Default::default(),
            focus: cx.focus_handle(),
            analysis: None,
            generation: 0,
            analyzing: false,
            ordinary: false,
            output: false,
            proof: None,
            histogram: None,
            result: None,
            before: false,
            msg: "选择本地照片或文件夹".into(),
            busy: false,
        }
    }
    fn refresh_monitor(&mut self, window: &mut Window, force: bool, cx: &mut Context<Self>) {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Ok(handle) = HasWindowHandle::window_handle(window) else {
            return;
        };
        let RawWindowHandle::Win32(win) = handle.as_raw() else {
            return;
        };
        unsafe extern "C" {
            fn ga_profile(hwnd: isize, path: *mut u16) -> bool;
        }
        let mut buf = [0u16; 1024];
        let path = if unsafe { ga_profile(win.hwnd.get(), buf.as_mut_ptr()) } {
            String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())])
        } else {
            String::new()
        };
        if !force && path == self.monitor_path {
            return;
        }
        self.monitor_path = path;
        self.monitor_epoch += 1;
        for (_, im, screen) in self.cache.drain(..) {
            cx.drop_image(im, None);
            if let Some(im) = screen {
                cx.drop_image(im, None)
            }
        }
        self.inspect.snapshot = None;
        self.inspect.original = None;
        self.inspect.split = false;
        if let Some(p) = self.requested.clone() {
            self.request(p, cx)
        }
        cx.notify()
    }
    fn filter(&mut self) {
        let today = chrono::Local::now().date_naive();
        self.visible = self
            .photos
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                if self.lib.minimum > 0
                    && self.lib.ratings.get(p).copied().unwrap_or(0) < self.lib.minimum
                {
                    return None;
                }
                if self.favorites_only && !self.favorites.contains(p) {
                    return None;
                }
                if self.query.is_empty() {
                    return Some(i);
                }
                let tags = self.tags.get(p).map(|v| v.2.as_str()).unwrap_or("");
                let ocr = self.lib.ocr.get(p).map(|v| v.2.as_str()).unwrap_or("");
                let info = self
                    .lib
                    .meta
                    .get(p)
                    .map(|(d, c)| format!("{} {}", metadata::dates(d.date(), today), c))
                    .unwrap_or_default();
                let text = format!("{} {} {} {}", name(p), tags, ocr, info).to_lowercase();
                selection::matches(
                    &self.query,
                    &text,
                    self.lib.ratings.get(p).copied().unwrap_or(0),
                    self.favorites.contains(p),
                )
                .then_some(i)
            })
            .collect();
        self.order()
    }
    fn classify(&mut self, cx: &mut Context<Self>) {
        if self.indexing || self.photos.is_empty() {
            return;
        }
        self.indexing = true;
        let paths = self.photos.clone();
        let index = self.tags.clone();
        self.lib.stop = Default::default();
        let stop = self.lib.stop.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { catalog::classify(paths, index, stop) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.indexing = false;
                match result {
                    Ok((tags, failed)) => {
                        s.tags = tags;
                        s.filter();
                        s.msg = format!("AI 索引完成 · 跳过 {failed} 张")
                    }
                    Err(e) => s.msg = format!("AI 索引失败 · {e}"),
                }
                cx.notify()
            });
        })
        .detach()
    }
    fn update_crop(&mut self, cx: &mut Context<Self>) {
        if let Some(screen) = self.inspect.screen.take() {
            cx.drop_image(screen, None)
        }
        if let Some(old) = self.cropped.take() {
            cx.drop_image(old, None)
        }
        self.inspect.bins = None;
        self.inspect.probe = None;
        if let Some(old) = self.histogram.take() {
            cx.drop_image(old, None)
        }
        if let Some(old) = self.inspect.marked.take() {
            cx.drop_image(old, None)
        }
        let processed = self.result.is_some() && !self.before;
        self.inspect.screen = self.inspect.managed.as_ref().map(|p| {
            if processed {
                p.clone()
            } else {
                inspect::crop_image(p, self.crop)
            }
        });
        if processed {
            return;
        }
        let Some(pic) = &self.preview else { return };
        if self.crop != Default::default() {
            self.cropped = Some(inspect::crop_image(pic, self.crop))
        }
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
        self.filter();
        Ok(())
    }
    fn match_camera(&mut self, manual: bool, cx: &mut Context<Self>) {
        let Some(path) = self.photos.get(self.index).cloned() else {
            return;
        };
        if !film::raw(&path) || (!manual && self.profiles.is_empty()) {
            if manual {
                self.msg = "请打开 RAW 并导入源 DCP".into()
            }
            return;
        }
        let profiles = self.profiles.clone();
        let generation = self.generation;
        let current = self.source;
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { metadata::match_dcp(&path, &profiles, manual) })
                .await;
            let _ = this.update(cx, |s, cx| {
                if s.generation != generation || s.source != current || s.busy {
                    return;
                }
                if let Some(file) = found {
                    let i = if let Some(idx) = s.profiles.iter().position(|p| *p == file) {
                        idx + 1
                    } else if manual {
                        s.profiles.push(file);
                        s.profiles.len()
                    } else {
                        return;
                    };
                    s.source = i;
                    s.msg = format!("匹配源 DCP · {}", name(&s.profiles[i - 1]));
                    if manual {
                        s.remember()
                    }
                } else if manual {
                    s.msg = "未找到唯一匹配的机身配置，请手动选择源 DCP".into()
                }
                cx.notify()
            });
        })
        .detach()
    }
    fn start_blend(&mut self) {
        self.studio.direction=0.;
        self.studio.fade_start=None;
        self.studio.outgoing = self.inspect.screen.as_ref().or(self.cropped.as_ref()).or(self.preview.as_ref())
            .filter(|pic|!self.view.active() && !self.inspect.split && !self.cropping && !self.inspect.mark
                && pic.as_bytes(0).is_some_and(|b|b.len()<=32*1024*1024)).cloned();
    }
    fn load(&mut self, cx: &mut Context<Self>) {
        self.lib.confirm = None;
        self.lib.review.clear();
        self.start_blend();
        self.cards.interrupt();
        self.generation += 1;
        self.studio.input=None;
        self.studio.curve_drag=false;
        self.studio.drag = None;
        self.inspect = Default::default();
        self.view.divider = 0.5;
        self.analysis = None;
        self.analyzing = false;
        self.view.reset();
        self.result = None;
        self.proof = None;
        self.before = false;
        self.preview = None;
        self.inspect.managed = None;
        self.source = 0;
        self.target = 0;
        self.restore();
        self.begin_history();
        self.studio.invalidate();
        if self.source == 0 {
            self.match_camera(false, cx)
        }
        if let Ok(row) = self.visible.binary_search(&self.index) {
            self.listed_scroll
                .scroll_to_item(row, ScrollStrategy::Center);
        }
        let path = self.photos[self.index].clone();
        self.msg = format!(
            "{} / {} · {}",
            self.index + 1,
            self.photos.len(),
            name(&path)
        );
        if metadata::video(&path) {
            self.requested = None;
            self.update_crop(cx);
            return;
        }
        self.request(path, cx)
    }
    fn request(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.lib.confirm = None;
        self.lib.review.clear();
        // Keep the current frame visible until its replacement has decoded.
        if self.proof.as_ref().is_none_or(|f| f.path() != path) {
            self.preview = None;
            self.inspect.managed = None;
            self.update_crop(cx);
        }
        self.requested = Some(path.clone());
        if let Some(i) = self.cache.iter().position(|(p, _, _)| p == &path) {
            let pair = self.cache.remove(i).unwrap();
            self.preview = Some(pair.1.clone());
            self.inspect.managed = pair.2.clone();
            self.update_crop(cx);
            self.cache.push_front(pair);
            self.analyze_crop(cx);
            return;
        }
        if self.decoding {
            return;
        }
        self.decoding = true;
        let size = self.edit.size;
        let epoch = self.monitor_epoch;
        cx.spawn(async move |this, cx| {
            let work = path.clone();
            let res = cx
                .background_executor()
                .spawn(async move { film::preview_pair(&work, editor::SIZES[size], true) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.decoding = false;
                if s.monitor_epoch != epoch
                    || s.edit.size != size
                    || s.requested.as_ref() != Some(&path)
                {
                    if let Some(next) = s.requested.clone() {
                        s.request(next, cx)
                    }
                } else {
                    match res {
                        Ok((im, screen)) => {
                            s.inspect.managed = screen.clone();
                            s.preview = Some(im.clone());
                            s.analyze_crop(cx);
                            s.update_crop(cx);
                            s.cache.push_front((path, im, screen));
                            if s.cache.len() > if size > 1 { 1 } else { 3 } {
                                if let Some((_, old, screen)) = s.cache.pop_back() {
                                    if let Some(im) = screen {
                                        cx.drop_image(im, None)
                                    }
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
    fn store_library(&mut self, logs: bool) {
        let Some(path) = favorites_file()
            .map(|p| p.with_file_name(if logs { "llog.json" } else { "cubes.json" }))
        else {
            return;
        };
        let result = (|| -> std::io::Result<()> {
            let dir = path.parent().unwrap();
            fs::create_dir_all(dir)?;
            let mut f = tempfile::NamedTempFile::new_in(dir)?;
            if logs {
                serde_json::to_writer(&mut f, &self.edit.logs)?
            } else {
                serde_json::to_writer(&mut f, &self.cubes)?
            }
            f.persist(path)?;
            Ok(())
        })();
        if let Err(e) = result {
            self.msg = format!("调色文件索引保存失败 · {e}")
        }
    }
    fn pick(&mut self, kind: usize, cx: &mut Context<Self>) {
        let r = cx.prompt_for_paths(PathPromptOptions {
            files: kind != 1,
            directories: kind == 1,
            multiple: kind != 1 && kind < 5,
            prompt: None,
        });
        self.busy = true;
        cx.spawn(async move |this, cx| {
            let paths = if let Ok(Ok(Some(p))) = r.await {
                Some(
                    cx.background_executor()
                        .spawn(async move {
                            let count = p.len();
                            let items = match kind {
                                3 => p
                                    .into_iter()
                                    .filter(|file| {
                                        film::ext(file) == "cube" && color::Grid::cube(file).is_ok()
                                    })
                                    .collect(),
                                4 => p
                                    .into_iter()
                                    .filter(|file| {
                                        matches!(film::ext(file).as_str(), "cube" | "bin")
                                            && editor::library(file).is_ok()
                                    })
                                    .collect(),
                                5 | 6 => p
                                    .into_iter()
                                    .filter(|file| {
                                        film::ext(file) == "onnx"
                                            && intelligence::model(
                                                file,
                                                if kind == 5 { "nima" } else { "subject" },
                                                &image::RgbImage::new(32, 32),
                                            )
                                            .is_ok()
                                    })
                                    .collect(),
                                2 => collect(p, true),
                                _ => p,
                            };
                            (count, items)
                        })
                        .await,
                )
            } else {
                None
            };
            let _ = this.update(cx, |s, cx| {
                s.busy = false;
                if let Some((total, list)) = paths {
                    if list.is_empty() {
                        s.msg = if kind >= 5 {
                            "ONNX 模型验证失败，请检查模型格式"
                        } else if kind >= 3 {
                            "无法读取调色文件，请检查类型、尺寸和数据"
                        } else {
                            "未找到支持的文件"
                        }
                        .into()
                    } else if kind >= 5 {
                        s.lib.models[kind - 5] = Some(list[0].clone());
                        s.msg = match library::save_models(&s.lib.models) {
                            Ok(()) => "模型验证成功，在裁剪面板中使用".into(),
                            Err(e) => e.to_string(),
                        };
                        s.analysis = None;
                        s.generation += 1;
                        s.analyzing = false;
                        s.analyze_crop(cx)
                    } else if kind >= 3 {
                        let path = list[0].clone();
                        if kind == 3 {
                            s.assist.invalidate();
                            s.edit.cube = Some(path);
                            s.msg = format!(
                                "已读取 {} 个 Cube，跳过 {} 个",
                                list.len(),
                                total - list.len()
                            );
                            for file in list {
                                if !s.cubes.contains(&file) {
                                    s.cubes.push(file)
                                }
                            }
                            s.store_library(false);
                            s.remember()
                        } else {
                            let looks = &s.modes[s.engine].2;
                            // Match Android tools/llog/convert_luts.py priority, independent of picker order.
                            let mut selected = std::collections::BTreeMap::new();
                            for path in list {
                                let stem = path
                                    .file_stem()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_lowercase();
                                let key = stem
                                    .trim_start_matches("leica_")
                                    .trim_start_matches("llog_")
                                    .trim_end_matches('_')
                                    .trim_end_matches("_65")
                                    .trim_end_matches("_33")
                                    .trim_end_matches("_rec2020_llog_to_rec709_gamma24")
                                    .trim_end_matches("_rec709");
                                let Some(slot) = looks
                                    .iter()
                                    .find(|v| v.0 == key)
                                    .or_else(|| if total == 1 { looks.get(s.look) } else { None })
                                else {
                                    continue;
                                };
                                let rank = if stem == format!("llog_{key}_65") {
                                    3
                                } else if stem == format!("llog_{key}_33") {
                                    2
                                } else if stem == key {
                                    1
                                } else {
                                    0
                                };
                                let choice = selected
                                    .entry(slot.0.clone())
                                    .or_insert((rank, path.clone()));
                                if rank > choice.0 {
                                    *choice = (rank, path);
                                }
                            }
                            let count = selected.len();
                            for (key, (_, path)) in selected {
                                s.edit.logs.insert(key, path);
                            }
                            s.msg = format!("L-Log 已关联 {count} 项，跳过 {} 项", total - count);
                            s.store_library(true)
                        }
                    } else if kind == 2 {
                        let mut selected = 0;
                        for p in list {
                            selected = match s.profiles.iter().position(|file| *file == p) {
                                Some(i) => i + 1,
                                None => {
                                    s.profiles.push(p);
                                    s.profiles.len()
                                }
                            };
                        }
                        if s.ordinary {
                            s.edit.profile = selected
                        } else {
                            s.source = selected
                        }
                        s.msg = format!("已读取 {} 份 DCP", s.profiles.len());
                        s.remember()
                    } else {
                        s.scan(list, kind == 1, cx)
                    }
                }
                cx.notify()
            });
        })
        .detach()
    }
    fn develop(&mut self, hdr: bool, preview: bool, copy_only: bool, cx: &mut Context<Self>) {
        self.export(hdr, preview, copy_only, 0, cx)
    }
    fn export(
        &mut self,
        hdr: bool,
        preview: bool,
        copy_only: bool,
        format: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(p) = self.photos.get(self.index).cloned() else {
            return;
        };
        let mut edit = self.edit.clone();
        edit.subject_model = self.lib.models[1].clone();
        let ordinary = self.ordinary;
        let (e, _, looks) = &self.modes[self.engine];
        let e = e.clone();
        let l = looks[self.look].0.clone();
        let get = |n: usize| self.profiles.get(n.wrapping_sub(1)).cloned();
        let src = get(self.source);
        let dst = get(self.target);
        let settings = self.settings.clone();
        let crop = self.crop;

        if hdr && !settings.hdr(&e) {
            return;
        }
        let profile = get(edit.profile);
        let extension = if format == 2 {
            film::ext(&p)
        } else if hdr || format != 0 {
            "jpg".into()
        } else {
            "tif".into()
        };
        let arri_p3 = !ordinary && settings.arri_p3(&e) && format != 2;
        if arri_p3 && format == 3 {
            self.msg = "ARRI P3 不复用原图增益图，请用 P3 HDR 导出".into();
            return;
        }
        let wide = (edit.p3 || arri_p3) && format != 2;
        if arri_p3 {
            edit.p3 = true;
        }
        self.cards.interrupt();
        let automatic = self.studio.automatic;
        if automatic {
            self.studio.running = true;
        } else {
            self.studio.invalidate();
            self.busy = true
        }
        let ticket = self.studio.version;
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.studio.cancel = Some(cancel.clone());
        self.msg = if automatic {
            "正在更新预览…"
        } else {
            "正在本地显影…"
        }
        .into();
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async move {
                    let _guard = job::Scope::new(cancel);
                    (|| -> Result<(PathBuf, Option<tempfile::NamedTempFile>), String> {
                        job::check().map_err(|e| e.to_string())?;
                        let b = (|| -> color::Result<Vec<u8>> {
                            if format == 2 {
                                return Ok(fs::read(&p)?);
                            }
                            if copy_only {
                                return editor::tiff(
                                    crop.apply(crop::working(&p, wide)?),
                                    wide,
                                    wide,
                                );
                            }
                            if !ordinary {
                                let bytes = film::render(
                                    &p,
                                    &e,
                                    &l,
                                    src,
                                    dst,
                                    crop,
                                    &settings,
                                    hdr,
                                    preview,
                                    &edit,
                                    wide,
                                    format != 0,
                                    None,
                                )?;
                                return if format == 3 {
                                    hdr::rebuild(&p, bytes, crop)
                                } else {
                                    Ok(bytes)
                                };
                            }
                            let im = edit.photo(&p, profile.as_deref(), crop, preview)?;
                            if format == 0 {
                                return editor::tiff(im, wide, wide);
                            }
                            let jpg = editor::jpeg_profile(im, &p, edit.exif, wide, wide)?;
                            if format == 3 {
                                return hdr::rebuild(&p, jpg, crop);
                            }
                            Ok(jpg)
                        })()
                        .map_err(|err| err.to_string())?;
                        job::check().map_err(|e| e.to_string())?;
                        let (e, l) = if format == 2 {
                            ("original".into(), "copy".into())
                        } else if ordinary {
                            ("edit".into(), editor::LOOKS[edit.look].to_string())
                        } else {
                            (e, l)
                        };
                        if preview {
                            let mut file = tempfile::Builder::new()
                                .suffix(if hdr { ".galleryproof.jpg" } else { ".tif" })
                                .tempfile()
                                .map_err(|e| e.to_string())?;
                            file.write_all(&b).map_err(|e| e.to_string())?;
                            return Ok((file.path().to_owned(), Some(file)));
                        }
                        let mut f = tempfile::NamedTempFile::new_in(p.parent().unwrap())
                            .map_err(|x| x.to_string())?;
                        f.write_all(&b).map_err(|x| x.to_string())?;
                        for i in 1..10000 {
                            let path = if copy_only {
                                p.with_file_name(format!(
                                    "{}-crop-{i}.tif",
                                    p.file_stem().unwrap().to_string_lossy()
                                ))
                            } else {
                                p.with_file_name(format!(
                                    "{}-{e}-{l}-{i}.{extension}",
                                    p.file_stem().unwrap().to_string_lossy()
                                ))
                            };
                            if path.exists() {
                                continue;
                            }
                            job::check().map_err(|e| e.to_string())?;
                            f.persist_noclobber(&path).map_err(|x| x.to_string())?;
                            return Ok((path, None));
                        }
                        Err("文件名冲突".into())
                    })()
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                if automatic {
                    s.studio.running = false;
                    if std::mem::take(&mut s.studio.queued) {
                        s.schedule_preview(cx)
                    }
                } else {
                    s.busy = false
                }
                if ticket != s.studio.version {
                    cx.notify();
                    return;
                }
                s.studio.cancel = None;
                match r {
                    Ok((p, temp)) => {
                        if format == 2 {
                            s.msg = format!("原件副本 · {}", name(&p));
                            cx.notify();
                            return;
                        }
                        if !automatic {
                            s.cropping = false;
                        }
                        s.proof = temp;
                        s.msg = if preview {
                            if hdr {
                                "HDR 增益图 · SDR 色调映射预览"
                            } else {
                                "显影预览"
                            }
                            .into()
                        } else {
                            format!("已保存到原目录 · {}", name(&p))
                        };
                        if s.result.is_none() || s.before {
                            s.inspect.original = s
                                .inspect
                                .screen
                                .clone()
                                .or_else(|| s.cropped.clone())
                                .or_else(|| s.preview.clone());
                        }
                        if preview && s.studio.drag.is_none(){s.start_blend();}
                        s.result = Some(p.clone());
                        s.before = false;
                        s.request(p, cx);
                    }
                    Err(e) => s.msg = e,
                }
                cx.notify()
            });
        })
        .detach()
    }
    fn segments(
        &self,
        group: SwitchGroup,
        active: usize,
        items: &[(usize, &str)],
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let t = self.theme;
        let columns = match group {
            SwitchGroup::Ratios => 4,
            SwitchGroup::Engines => 3,
            _ => items.len(),
        };
        let (pos, moving) =
            self.tracks[group as usize].slot(active, columns, std::time::Instant::now());
        if moving && window.is_window_active() {
            window.request_animation_frame();
        }
        let accent = self.inspect.tint(t.accent, if self.lib.grid { 8 } else { 4 });
        let mut stack = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(5.))
            .when(group == SwitchGroup::Workspace, |d| {
                d.w(px(columns as f32 * 68. + 6.))
            })
            .when(group != SwitchGroup::Workspace, |d| d.w_full());
        for (line, chunk) in items.chunks(columns).enumerate() {
            let selected = active / columns == line;
            let count = chunk.len() as f32;
            let mut row = div().relative().flex().w_full();
            if selected {
                let (offset, span) = motion::indicator(pos, count);
                row = row.child(
                    div()
                        .absolute()
                        .top_0()
                        .left(relative(offset))
                        .w(relative(span))
                        .h_full()
                        .rounded_full()
                        .shadow(t.depth(false))
                        .bg(t.enamel(accent, true))
                        .child(t.frost(f32::MAX, None, 1.)),
                );
            }
            // One hit area and one moving surface. Labels never draw a hover background.
            for (i, &(_, title)) in chunk.iter().enumerate() {
                let covered = selected && (pos - i as f32).abs() <= 0.5;
                row = row.child(div().flex_1().min_w_0().px_1().py(px(7.))
                    .text_center().text_sm().font_weight(FontWeight::NORMAL)
                    .text_color(rgb(if covered { t.on_accent } else { t.text }))
                    .when(matches!(group, SwitchGroup::Display | SwitchGroup::Engines), |d| d.text_xs())
                    .child(div().truncate().child(title.to_owned())));
            }
            let bounds = std::rc::Rc::new(std::cell::Cell::new(None));
            let measured = bounds.clone();
            let ids: Vec<_> = chunk.iter().map(|item| item.0).collect();
            stack = stack.child(
                div().on_children_prepainted(move |children, _, _| measured.set(children.first().copied()))
                    .id(("switch-track", ids[0]))
                    .flex_shrink_0().rounded_full().p(px(3.)).cursor_pointer()
                    .bg(rgb(if t.light { 0xe1e3e5 } else { 0x161719 }))
                    .child(row)
                    .on_click(cx.listener(move |s, event: &ClickEvent, window, cx| {
                        let Some(rect) = bounds.get() else { return };
                        let i = motion::hit_slot((event.position().x - rect.origin.x).into(), rect.size.width.into(), ids.len());
                        if line * columns + i != active || (group == SwitchGroup::Editor && s.output) {
                            Self::activate_control(s, ids[i], window, cx);
                        }
                    })),
            );
        }
        stack
    }

    fn btn(&self, id: usize, label: String, on: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.theme;
        let toolbar = matches!(id, 0..=4 | 9 | 940_000_000..=940_000_009 | 940_000_013..=940_000_015 | 940_000_017..=940_000_018 | 930_000_019 | 900_000_000..=900_000_002);
        let row = matches!(id, 100..=999_999);
        let (strength,pressure)=self.studio.feedback.amount(id);
        let pill=toolbar || matches!(id,980_000_001|980_000_002|980_000_021);
        let radius = shape::button(pill, matches!(id, 3 | 900_000_000), pressure);
        let icon=match id {
            0|1_000_000_001=>Some("\u{eb9f}"),
            1|1_000_000_000=>Some("\u{e838}"),
            960_000_000=>Some("\u{e7a7}"),
            960_000_001=>Some("\u{e7a6}"),
            3=>Some("\u{e74e}"),
            900_000_000=>Some("\u{e890}"),
            _=>None,
        };
        let accent = self.inspect.tint(t.accent, if self.lib.grid { 8 } else { 4 });
        let base = if on { accent } else if row && strength>0. { t.panel } else { t.button };
        let lit = chrome::mix(base, if on {0xffffff} else {t.hover}, if on {strength*0.09} else {strength});
        let finish = t.enamel(chrome::mix(lit,0,pressure*0.10), on);
        div()
            .id(id)
            .rounded(px(radius))
            .px(px(if toolbar { 9. } else { 10. }))
            .py(px(6.))
            .text_sm().line_height(px(21.))
            .cursor_pointer()
            .relative()
            .font_weight(FontWeight::NORMAL)
            .when(!row || on || strength>0. || pressure>0., |d| {
                d.shadow(t.depth(false))
                    .child(t.frost(radius, Some(finish), (1. + strength * 0.45) * (1. - pressure * 0.68)))
            })
            .when(pill, |d| {
                d.flex_shrink_0()
            })
            .when((930_000_001..930_000_040).contains(&id), |d| {
                d.flex_shrink_0()
            })
            .when(id == 940_000_015, |d| d.max_w(px(210.)))
            .text_color(rgb(if on { t.on_accent } else { t.text }))
            .on_hover(cx.listener(move |s, inside:&bool, _,cx|{
                s.studio.feedback.enter(id,*inside);
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Left,cx.listener(move|s,_,_,cx|{
                s.studio.feedback.press=Some((id,std::time::Instant::now()));
                cx.notify();
            }))
            .when(theme::METAL && (strength>0. || pressure>0.), |d|{
                let mut depth=t.depth(false);
                for blur in &mut depth {
                    blur.offset.y=(blur.offset.y+px(strength))*(1.-pressure);
                    blur.blur_radius+=px(1.5*strength);
                }
                d.top(px(pressure-strength*0.65)).shadow(depth)
            })
            .active(move |d| d.shadow_none())
            .when(!label.is_empty(), |d| if let Some(glyph)=icon {
                d.child(div().flex().items_center().justify_center().gap_1()
                    .child(div().font_family("Segoe MDL2 Assets").text_size(px(14.)).child(glyph))
                    .child(div().min_w_0().truncate().child(label)))
            } else {d.child(div().truncate().child(label))})
            .on_click(cx.listener(move |s, _, window, cx| Self::activate_control(s, id, window, cx)))
    }

    fn activate_control(s: &mut Self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        s.studio.input=None;
        window.focus(&s.focus);
        if id!=950000017{s.lib.confirm=None}
        if id!=950000009{s.lib.clear=false}
        if id==960_000_018{s.studio.invalidate();s.msg="已请求取消显影".into();cx.notify();return}
        if s.busy {return;}
        if id==4 || id==950000000 || id==920_000_001{s.studio.invalidate()}
        if matches!(id,5|6|8|10..=999|910_000_000..=910_000_999|930_000_002..=930_000_009|930_000_017..=930_000_018|930_000_074..=930_000_075|930_000_077..=930_000_096|930_000_060..=930_000_073|930_000_050..=930_000_055|930_000_020..=930_000_031|930_000_033) && s.result.is_some() {
            s.msg = "参数已修改，请重新预览".into();
        }
        match id {
            970_000_000..=972_999_999=>s.assist_action(id,cx),
            960_000_000..=960_000_013=>s.recall(id-960_000_000,cx),
            960_000_014=>{if s.timeline.copy(){s.persist_recipe();s.msg="已保存虚拟副本".into()}else{s.msg="每张照片最多保存 12 个副本".into()}},
            960_000_015=>{s.studio.paused=!s.studio.paused;if !s.studio.paused{s.schedule_preview(cx)}else{s.studio.invalidate()}},
            960_000_016=>s.studio.left=!s.studio.left,
            960_000_017=>s.studio.right=!s.studio.right,
            980_000_012 => {
                s.lib.ai=false;s.studio.right=false;s.studio.camera=true;
                s.output=false;
                if s.profiles.is_empty() {s.pick(2,cx)}
            }
            980_000_011 => s.studio.toolbar=!s.studio.toolbar,
            980_000_004 => s.studio.engines=!s.studio.engines,
            980_000_005 => s.studio.curves=!s.studio.curves,
            980_000_006 => s.studio.hsl=!s.studio.hsl,
            980_000_007 => s.studio.camera=!s.studio.camera,
            980_000_008..=980_000_010 if s.modes[s.engine].0=="arri_logc3" => {
                let mode=["classic","natural","hdr"][id-980_000_008];
                s.settings.0.insert("arri_display".into(),mode.into());
                s.remember();
                s.schedule_preview(cx);
            }
            980_000_000 => s.studio.filters = !s.studio.filters,
            980_000_001 => s.view.step_zoom(-1.),
            980_000_002 => s.view.step_zoom(1.),
            980_000_022 => s.studio.hide_zoom=!s.studio.hide_zoom,
            980_000_020 => s.studio.large_tiles=!s.studio.large_tiles,
            980_000_003 => {
                s.lib.grid=false;
                s.lib.ai=false;
                s.studio.right=false;
                if s.cropping { s.cropping=false; s.update_crop(cx); s.schedule_preview(cx); }
            }
            940_000_018 => s.extra_tools = !s.extra_tools,
            940_000_017 => {
                if let Err(err) = s.theme.toggle() {
                    s.msg = format!("主题已切换，保存失败 · {err}");
                }
            }
            930_000_000..=930_000_099 => {
                let n = id - 930_000_000;
                match n {
                    0 | 40 => {
                        if s.ordinary != (n == 0) {
                            s.result = None;
                            s.proof = None;
                            s.before = true;
                            if let Some(p) = s.photos.get(s.index).cloned() {s.request(p,cx)}
                        }
 s.ordinary=n==0;
                        s.output = false;
                        s.cropping = false;
                        s.update_crop(cx)
                    }
                    1 => {
                        s.output = !s.output;
                        s.cropping = false;
                        s.update_crop(cx)
                    }
                    2 => s.edit.auto = !s.edit.auto,
                    3 => s.edit.auto_wb = !s.edit.auto_wb,
                    4 => s.edit.look = (s.edit.look + 1) % 6,
                    5 => s.edit.profile = (s.edit.profile + 1) % (s.profiles.len() + 1),
                    6 => s.pick(3, cx),
                    7 => {
                        if let Some(file) = s.edit.cube.take() {
                            s.assist.invalidate();s.cubes.retain(|v| *v != file);
                            s.store_library(false)
                        }
                    }
                    33 => {
                        let next = s.edit.cube.as_ref()
                            .and_then(|p| s.cubes.iter().position(|v| v == p))
                            .map_or(0, |i| i + 1);
                        s.edit.cube = s.cubes.get(next).cloned()
                    }
                    8 => s.edit.skin = !s.edit.skin,
                    9 => {
                        s.edit.size = (s.edit.size + 1) % 4;
                        for (_, im,screen) in s.cache.drain(..) {if let Some(im)=screen{cx.drop_image(im,None)}
                            cx.drop_image(im, None)
                        }
                        if let Some(p) = s.photos.get(s.index).cloned() {
                            s.proof = None;
                            s.result = None;
                            s.before = true;
                            s.request(p, cx)
                        }
                    }
                    10 => s.edit.p3 = !s.edit.p3,
                    11 => s.edit.exif = !s.edit.exif,
                    12 => s.export(false, false, false, 1, cx),
                    13 => s.export(false, false, false, 2, cx),
                    14 => s.export(false, false, false, 3, cx),
                    15 => s.pick(4, cx),
                    16 => {
                        let (e, _, looks) = &s.modes[s.engine];
                        let l = &looks[s.look].0;
                        s.msg =
                            editor::check(e, l, s.edit.logs.contains_key(l), s.settings.arri_p3(e))
                                .unwrap_or_else(|e| e.to_string());
                        if e == "leica_llog" {
                            if let Some(p) = s.edit.logs.get(l) {
                                if let Err(err) = editor::library(p) {
                                    s.msg = err.to_string()
                                }
                            }
                        }
                    }
                    17 => {
                        s.edit.grade=Default::default();s.edit.region=0;s.edit.local=local::DEFAULT;s.edit.zones=[0;3];s.edit.values = editor::Edit::default().values;
                        s.edit.auto = false;
                        s.edit.look = 0;
                        s.edit.cube = None;
                        s.edit.profile = 0;
                        s.edit.skin = true;
                        s.edit.auto_wb = false
                    }
                    18 => {
                        s.edit.logs.remove(&s.modes[s.engine].2[s.look].0);
                        s.store_library(true);
                    }
                    32 => s.fine = !s.fine,
                    19 => s.view.actual(),
                    74=>{s.edit.post=!s.edit.post;s.msg=if s.edit.post{"胶片将叠加普通调色与蒙版，不叠加外观 DCP。HDR 保留原生增益图"}else{"保留原版胶片输出"}.into();}

                    77=>s.edit.grade.channel=(s.edit.grade.channel+1)%4,
                    78=>s.edit.grade.band=(s.edit.grade.band+1)%8,
                    79=>s.edit.grade.curves[s.edit.grade.channel]=grading::ID,
                    96=>s.edit.grade.hsl[s.edit.grade.band]=[0;3],
                    80..=95=>{
                        let g=&mut s.edit.grade;
                        let (v,min)=if n<90{(&mut g.curves[g.channel][(n-80)/2],0)}else{(&mut g.hsl[g.band][(n-90)/2],-100)};
                        let step=if s.fine{1}else{5};
                        *v=(*v+if n%2==0{-step}else{step}).clamp(min,100);
                    }
                    75=>s.edit.linear_ev=!s.edit.linear_ev,
                    60=>s.edit.region=(s.edit.region+1)%local::MODES.len(),
                    61=>{s.edit.local=local::DEFAULT;s.edit.region=0;}
                    62..=73=>{
                        let i=(n-62)/2;
                        let step=if s.fine{1}else{10};
                        s.edit.local[i]=local::bounds(i,s.edit.local[i]+if n%2==0{-step}else{step});
                    }
                    50..=55=>{
                        let v=&mut s.edit.zones[(n-50)/2];
                        let step=if s.fine{1}else{10};
                        *v=(*v+if n%2==0{-step}else{step}).clamp(-100,100);
                    }
                    20..=31 => {
                        let i = (n - 20) / 2;
                        let step = if i != 0 && s.fine { 1 } else { 10 };
                        let delta = if n % 2 == 0 { -step } else { step };
                        s.edit.values[i] = (s.edit.values[i] + delta).clamp(
                                if i == 0 { -400 } else { 0 },
                                [400, 200, 200, 100, 100, 100][i],
                            )
                    }
                    _ => (),
                }
            }
            0..=2 => s.pick(id, cx),
            3 => s.develop(false, false, false, cx),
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
            940_000_016=>s.match_camera(true,cx),
            5 => s.source = (s.source + 1) % (s.profiles.len() + 1),
            6 => s.target = (s.target + 1) % (s.profiles.len() + 1),
            7 => s.tuning = !s.tuning,
            8 => s.settings = Default::default(),
            900_000_000 => s.develop(false, true, false, cx),
            900_000_001 => s.develop(true, true, false, cx),
            900_000_002 => s.develop(true, false, false, cx),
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
            999_999_998 => s.library_action(27,cx),
            999_999_999 => {
                s.favorites_only = !s.favorites_only;
                s.filter()
            }
            950_000_000..=959_999_999=>s.library_action(id-950_000_000,cx),
            940_000_000=>s.navigate(false,cx),
            940_000_001=>s.navigate(true,cx),
            940_000_002=>s.view.grid=!s.view.grid,
            940_000_003=>s.view.reset(),
            940_000_015 => s.refresh_monitor(window,true,cx),
            940_000_004 | 980_000_021 => s.inspect.split=!s.inspect.split,
            940_000_005 => {
                s.inspect.snapshot=s.inspect.screen.clone().or_else(||s.cropped.clone()).or_else(||s.preview.clone());
                s.inspect.split=true
            }
            940_000_006 => s.inspect.snapshot=None,
            940_000_007 => {s.inspect.mark=!s.inspect.mark;s.update_crop(cx)},
            940_000_008 => s.view.divider=0.5,
            #[cfg(windows)]
            940_000_009 => s.show_hdr(cx),
            940_000_013 => s.view.divider=(s.view.divider-0.05).max(0.),
            940_000_014 => s.view.divider=(s.view.divider+0.05).min(1.),
            940_000_010..=940_000_012=>{
             if let Some(&(crop,_))=s.analysis.as_ref().and_then(|a|a.choices.get(id-940_000_010)){
               s.inspect.snapshot=None;s.inspect.original=None;s.crop=crop;s.view.reset();s.update_crop(cx)
             }
            }
            920_000_000 if s.indexing=>s.library_action(11,cx),
            920_000_000 => s.classify(cx),
            920_000_001 => {
                s.lib.grid=false;s.lib.ai=false;s.studio.right=false;
                s.cropping = true;s.view.reset();
                s.before = true;
                s.result = None;
                s.proof = None;
                if let Some(p) = s.photos.get(s.index).cloned() {
                    s.request(p, cx)
                }
            }
            920_000_002 => s.develop(false, false, true, cx),
            920_000_010..=920_000_024 => {
                s.inspect.snapshot=None;s.inspect.original=None;s.crop.edit(id - 920_000_010);
                s.update_crop(cx)
            }
            10..=99 if s.engine == id - 10 => s.studio.engines=false,
            10..=99 => {
                s.settings = Default::default();
                s.target = 0; // Camera-specific overrides must not leak into another engine.
                s.studio.engines=false;
                s.engine = id - 10;
                s.look = 0
            }
            100..=999 => {
                if id-100 >= s.modes[s.engine].2.len(){return;}
                s.look = id - 100;
                s.cards.retry(s.look);
                s.settings.validate(&s.modes[s.engine].0, s.look);
            }
            1_000_000_000 => s.pick(1, cx),
            1_000_000_001 => s.pick(0, cx),
            1000.. => {
                s.lib.grid=false;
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
        if matches!(id,5|6|8|10..=999|910_000_000..=910_000_999|920_000_010..=920_000_024|930_000_000|930_000_002..=930_000_005|930_000_007|930_000_008|930_000_017|930_000_074..=930_000_075|930_000_077..=930_000_096|930_000_060..=930_000_073|930_000_050..=930_000_055|930_000_020..=930_000_031|930_000_033|930_000_040|940_000_010..=940_000_012){s.remember();if !matches!(id,930_000_077|930_000_078|930_000_060){s.schedule_preview(cx)}}
        cx.notify()
    }
}
impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if (self.studio.feedback.moving() || self.studio.slider_feedback.moving()) && window.is_window_active(){window.request_animation_frame();}
        let now=std::time::Instant::now();
        let (left_fraction,ml)=self.studio.rails[0].slot(usize::from(!self.studio.left),2,now);
        let (right_fraction,mr)=self.studio.rails[1].slot(usize::from(!self.studio.right),2,now);
        let (filter_open,mf)=self.studio.rails[2].slot(usize::from(self.studio.filters || self.lib.grid),2,now);
        let (engine_open,me)=self.studio.rails[3].slot(usize::from(self.studio.engines),2,now);
        if (ml || mr || mf || me) && window.is_window_active() {window.request_animation_frame();}
        let mut fade=1.;
        if let Some(old)=self.studio.outgoing.as_ref() {
            let frame=self.inspect.screen.as_ref().or(self.cropped.as_ref()).or(self.preview.as_ref());
            if !self.lib.grid && !self.cropping && !self.inspect.split && !self.inspect.mark && window.is_window_active()
                && frame.is_some_and(|f|!std::sync::Arc::ptr_eq(f,old)) {
                let start=*self.studio.fade_start.get_or_insert(now);
                let t=(now.duration_since(start).as_secs_f32()/0.17).min(1.);
                fade=t*t*(3.-2.*t);
            }
            if fade<1. {window.request_animation_frame();}
            else if self.studio.fade_start.is_some() || !self.decoding || self.lib.grid || self.cropping || self.inspect.split || self.inspect.mark {
                if let Some(old)=self.studio.outgoing.take() && std::sync::Arc::strong_count(&old)==1 {cx.drop_image(old,None)}
                self.studio.fade_start=None;
            }
        }
        self.sync_cards(window.scale_factor(),cx);
        let width = f32::from(window.viewport_size().width);
        let density = layout::density(width);
        let compact = density < 1.;
        let (lw, rw) = layout::rails(width, self.studio.widths);
        let short = f32::from(window.viewport_size().height) < 740.;
        let t = self.theme;
        self.inspect_preview(cx);
        let (e, _, looks) = &self.modes[self.engine];
        let j = e == "jtl";
        let locked = !self.ordinary && !j && self.source == 0;
        let p = self.photos.get(self.index);
        let movie = p.is_some_and(|p| metadata::video(p));
        let section = |title: String| {
            div()
                .text_xs()
                .text_color(rgb(t.muted))
                .px_2()
                .py(px(if short { 5. } else { 9. }))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title)
        };
        let listed = self.visible.len();
        let favorite = p.is_some_and(|path| self.favorites.contains(path));
        let gallery = t
            .matte()
            .id("gallery-scroll")
            .overflow_y_scroll()
            .min_h_0()
            .flex_1()
            .flex()
            .flex_col()
            .w_full()
            .p_2()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_shrink_0()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("图库 · {listed}")),
                    )
                    .child(
                        self.btn(980_000_000, "筛选与 AI".into(), self.studio.filters, cx)
                            .px_2()
                            .text_xs(),
                    ),
            )
            .child(
                div()
                    .rounded_lg()
                    .overflow_hidden()
                    .child(self.search.clone()),
            )
            .when(filter_open>0., |d| {
                let choices=div().flex().flex_col().gap_2().flex_shrink_0().child(self.btn(950000008, "智能索引与评图".into(), self.lib.ai, cx))
                    .child(
                        self.btn(
                            920_000_000,
                            if self.indexing {
                                "识别中 · 点此停止"
                            } else {
                                "AI 分类与索引"
                            }
                            .into(),
                            false,
                            cx,
                        ),
                    )
                    .child(section(format!(
                        "{} / {listed}",
                        if self.favorites_only {
                            "我的收藏"
                        } else {
                            "本地图库"
                        }
                    )))
                    .child(self.btn(980_000_020,"大缩略图".into(),self.studio.large_tiles,cx))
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
                    .child(self.btn(
                        999_999_998,
                        if self.lib.minimum == 0 {
                            "全部星级".into()
                        } else {
                            format!("≥ {} 星", self.lib.minimum)
                        },
                        self.lib.minimum > 0,
                        cx,
                    ));
                d.child(div().flex_shrink_0().overflow_hidden().opacity(filter_open)
                    .when(filter_open<1.,|v|v.max_h(px(260.*filter_open))).child(choices))
            })
            .child(
                uniform_list(
                    "photos",
                    listed,
                    cx.processor(move |s, range: std::ops::Range<usize>, _, cx| {
                        range
                            .map(|row| {
                                let i = s.visible[row];
                                let label = name(&s.photos[i]);
                                let label = if s.favorites.contains(&s.photos[i]) {
                                    format!("★ {label}")
                                } else {
                                    label
                                };
                                let photo = s.rail_thumbnail(i, cx);
                                let h = if s.studio.large_tiles { 102. } else if short { 52. } else { 52. + 20. * density };
                                let tile = div().relative()
                                    .w(px(if s.studio.large_tiles {(lw*0.55).min(160.)}else{(lw * 0.37).min(106.)}))
                                    .h(px(h - 12.))
                                    .overflow_hidden()
                                    .flex_shrink_0()
                                    .rounded_lg()
                                    .bg(rgb(t.stage))
                                    .when_some(photo, |d, pic| {
                                        d.child(img(pic).size_full().rounded(px(shape::SMALL)).object_fit(ObjectFit::Cover)).child(s.photo_badges(i))
                                    });
                                div().h(px(h)).pb_1().child(
                                    s.btn(i + 1000, String::new(), i == s.index, cx)
                                        .border_1().border_color(if i==s.index {rgb(t.accent)}else{rgba(0)})
                                        .flex()
                                        .items_center()
                                        .p_1()
                                        .h_full()
                                        .w_full()
                                        .child(tile)
                                        .child(
                                            div().ml_2().min_w_0().flex_1().truncate().child(label),
                                        ),
                                )
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(self.listed_scroll.clone())
                .flex_1()
                .min_h(px(100.)),
            );
        let mut right = t
            .matte()
            .id("controls")
            .flex()
            .flex_col()
            .w(px(rw))
            .flex_shrink_0()
            .overflow_y_scroll()
            .gap(px(if short { 5. } else { 8. }))
            .p(px(10. + 6. * density));
        let label = |n: usize| {
            self.profiles
                .get(n.wrapping_sub(1))
                .map(name)
                .unwrap_or("未选".into())
        };
        // Keep the switch anchored when a preview temporarily clears the histogram.
        right = right.child(self.segments(SwitchGroup::Editor, usize::from(!self.ordinary), &[
                (930_000_000, "普通编辑"), (930_000_040, "胶片显影")
            ], window, cx).my_1());
        if let Some(chart) = &self.histogram {
            if !self.cropping && !self.output && (!short || !self.tuning) {
                right = right.child(self.scopes(chart, short, cx));
            }
        }
        let button = |i: usize, t: String, on: bool, cx: &mut Context<Self>| {
            self.btn(930_000_000 + i, t, on, cx)
        };
        right = right
            .child(button(
                74,
                if self.edit.post {
                    "胶片后调色 · 开"
                } else {
                    "胶片后调色 · 关"
                }
                .into(),
                self.edit.post,
                cx,
            ))
            .child(button(
                1,
                if self.output {
                    "返回编辑"
                } else {
                    "预览、输出与资源"
                }
                .into(),
                self.output,
                cx,
            ));
        if self.cropping {
            let mut panel = div()
                .id("crop-panel")
                .flex()
                .flex_col()
                .gap(px(if short { 6. } else { 10. }))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll();
            panel = panel.child(self.btn(980_000_003, "完成构图".into(), true, cx));
            if let Some(a) = &self.analysis {
                if !a.model_info.is_empty() {
                    panel = panel.child(a.model_info.clone())
                }
                panel = panel.child(section(format!(
                    "{} · 构图评分 {} / 100",
                    if a.portrait {
                        "人脸定位"
                    } else if a.subject {
                        "主体定位"
                    } else {
                        "边缘重心"
                    },
                    a.score(self.crop)
                )));
                panel = panel.child(div().text_sm().child(a.report(self.crop)));
                for (i, (crop, score)) in a.choices.iter().enumerate() {
                    panel = panel.child(self.btn(
                        940_000_010 + i,
                        format!(
                            "推荐 {}    {}   ·   {} 分",
                            i + 1,
                            crop::RATIOS[crop.ratio].0,
                            score
                        ),
                        *crop == self.crop,
                        cx,
                    ))
                }
            } else if self.analyzing {
                panel = panel.child(section("正在分析构图…".into()))
            }
            let ratios: Vec<_> = crop::RATIOS.iter().enumerate()
                .map(|(i, &(label, _, _))| (920_000_010 + i, label)).collect();
            panel = panel.child(section("比例".into()))
                .child(self.segments(SwitchGroup::Ratios, self.crop.ratio, &ratios, window, cx));
            for (i, title) in [
                format!("缩放 {:.2}×", 1. + self.crop.zoom as f32 / 100.),
                format!("水平 {}", self.crop.x),
                format!("垂直 {}", self.crop.y),
            ]
            .into_iter()
            .enumerate()
            {
                panel = panel.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .py_2()
                        .child(self.btn(920_000_018 + i * 2, "−".into(), false, cx))
                        .child(title)
                        .child(self.btn(920_000_019 + i * 2, "+".into(), false, cx)),
                )
            }
            panel = panel.child(self.btn(920_000_024, "重置裁剪".into(), false, cx));
            if p.is_some_and(|path| !film::raw(path)) {
                panel = panel.child(self.btn(920_000_002, "保存裁剪副本".into(), true, cx))
            }
            right = right.child(panel);
        } else if self.output || self.ordinary {
            let a = &self.edit;
            let mut panel = div()
                .id("edit-options")
                .flex()
                .flex_col()
                .gap(px(if short { 6. } else { 10. }))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll();
            if self.output {
                panel = panel
                    .child(section("预览长边 · 点击切换".into()))
                    .child(button(
                        9,
                        ["快速 1024", "精细 2048", "高清 4096", "原尺寸"][a.size].into(),
                        true,
                        cx,
                    ))
                    .child(button(
                        10,
                        format!(
                            "输出色域 · {} + ICC",
                            if a.p3 { "Display P3" } else { "sRGB" }
                        ),
                        a.p3,
                        cx,
                    ))
                    .child(button(11, "JPEG 继承 EXIF（含 GPS）".into(), a.exif, cx));
                if p.is_some() {
                    panel = panel.child(button(13, "保存原件副本".into(), false, cx));
                    if !locked {
                        panel = panel.child(button(12, "导出 JPEG · 98".into(), false, cx));
                        if self.ordinary
                            && p.is_some_and(|p| matches!(film::ext(p).as_str(), "jpg" | "jpeg"))
                        {
                            panel = panel.child(button(14, "重建原图 Ultra HDR".into(), false, cx))
                        }
                    }
                }
                panel = panel
                    .child(section(self.modes[self.engine].1.clone()))
                    .child(button(16, "检查当前风格资源".into(), false, cx));
                if e == "leica_llog" {
                    panel = panel.child(button(
                        15,
                        format!("{} · 导入 Cube / bin", looks[self.look].1),
                        false,
                        cx,
                    ));
                    if let Some(path) = a.logs.get(&looks[self.look].0) {
                        panel = panel.child(button(18, format!("移除 {}", name(path)), true, cx))
                    }
                }
            } else {
                panel = panel
                    .child(button(
                        32,
                        if self.fine {
                            "调整步长 · 1%"
                        } else {
                            "调整步长 · 10%"
                        }
                        .into(),
                        self.fine,
                        cx,
                    ))
                    .child(button(
                        75,
                        if a.linear_ev {
                            "曝光 · 线性 EV"
                        } else {
                            "曝光 · 旧版兼容"
                        }
                        .into(),
                        a.linear_ev,
                        cx,
                    ))
                    .child(button(2, "自动影调".into(), a.auto, cx))
                    .child(button(
                        3,
                        if a.auto_wb {
                            "RAW · 自动白平衡"
                        } else {
                            "RAW · 相机白平衡"
                        }
                        .into(),
                        false,
                        cx,
                    ))
                    .child(button(
                        4,
                        format!("影调 · {}", editor::LOOKS[a.look]),
                        false,
                        cx,
                    ));
                panel = panel.child(section("基础调整".into()));
                let titles = [
                    "曝光 EV",
                    "对比度",
                    "饱和度",
                    "日光权重",
                    "DCP 强度",
                    "LUT 强度",
                ];
                for i in self.studio.pin.into_iter().chain((0..6).filter(|i| Some(*i)!=self.studio.pin)) {
                    let title = titles[i];
                    if i == 3 {
                        panel = panel.child(button(
                            5,
                            format!("外观 DCP · {}", label(a.profile)),
                            a.profile > 0,
                            cx,
                        ))
                    }
                    if i == 5 {
                        panel = panel.child(button(6, "导入 .cube".into(), false, cx));
                        if self.cubes.is_empty() {
                            panel = panel.child(section("智能推荐 LUT · 请先导入 .cube".into()));
                        } else {
                            panel = panel.child(
                                self.btn(
                                    970_000_001,
                                    if self.assist.busy {
                                        "正在分析…"
                                    } else {
                                        "智能推荐 LUT"
                                    }
                                    .into(),
                                    false,
                                    cx,
                                ),
                            );
                            if self.assist.generation == self.generation {
                                if !self.assist.rank.message.is_empty() {
                                    panel = panel.child(section(self.assist.rank.message.clone()));
                                }
                                for (i, (file, amount, reason)) in
                                    self.assist.rank.rows.iter().enumerate()
                                {
                                    panel = panel.child(self.btn(
                                        970_000_010 + i,
                                        format!("{}% · {}", amount, name(file)),
                                        false,
                                        cx,
                                    ));
                                    if !reason.is_empty() {
                                        panel = panel.child(section(reason.clone()));
                                    }
                                }
                            }
                            panel = panel.child(self.btn(
                                970_000_002,
                                "清空推荐偏好".into(),
                                false,
                                cx,
                            ));
                            panel = panel.child(button(
                                33,
                                format!(
                                    "LUT · {}",
                                    a.cube.as_ref().map(name).unwrap_or("关闭".into())
                                ),
                                a.cube.is_some(),
                                cx,
                            ));
                        }
                        if a.cube.is_some() {
                            panel = panel.child(button(7, "从列表移除当前 LUT".into(), false, cx))
                        }
                    }
                    let val = if i == 0 {
                        format!("{:.2}", a.values[i] as f32 / 100.)
                    } else {
                        format!("{}%", a.values[i])
                    };
                    panel = panel.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .flex_shrink_0()
                            .child(div().id(("pin",i)).text_sm().w(px(64.)).cursor_pointer()
                                .when(self.studio.pin==Some(i),|d|d.text_color(rgb(t.emphasis())))
                                .on_mouse_down(MouseButton::Right,cx.listener(move |s,_,_,cx| {
                                    s.studio.pin=if s.studio.pin==Some(i){None}else{Some(i)};cx.notify();
                                })).child(title))
                            .child(
                                button(20 + i * 2, "−".into(), false, cx)
                                    .px_1()
                                    .py_1()
                                    .shadow_none(),
                            )
                            .child(div().flex_1().min_w_0().child(self.slider(i, cx)))
                            .child(
                                button(21 + i * 2, "+".into(), false, cx)
                                    .px_1()
                                    .py_1()
                                    .shadow_none(),
                            )
                            .child(
                                self.number_box(i,val,cx),
                            ),
                    )
                }
                let g = &a.grade;
                panel = panel.child(
                    self.btn(
                        980_000_005,
                        if self.studio.curves {
                            "RGB 曲线    ▴"
                        } else {
                            "RGB 曲线    ▾"
                        }
                        .into(),
                        self.studio.curves,
                        cx,
                    ),
                );
                if self.studio.curves {
                    panel = panel.child(button(
                        77,
                        format!(
                            "曲线 · {}",
                            ["RGB 总曲线", "R 红", "G 绿", "B 蓝"][g.channel]
                        ),
                        g.curves[g.channel] != grading::ID,
                        cx,
                    ));
                    let points = g.curves[g.channel];
                    let ink = (if t.light {
                        [t.text, 0xb31c37, 0x8b3baa, 0x2154c0]
                    } else {
                        [t.text, 0xff807b, 0xe2a2ff, 0x76b5ff]
                    })[g.channel];
                    let area = std::rc::Rc::new(std::cell::Cell::new(Bounds::<Pixels>::default()));
                    let a2 = area.clone();
                    panel = panel.child(
                        div()
                            .id("curve-drag")
                            .p_2()
                            .bg(rgb(t.panel))
                            .rounded_lg()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |s, ev: &MouseDownEvent, _, cx| {
                                    if s.busy {
                                        return;
                                    }
                                    let b = area.get();
                                    let i = (4. * f32::from(ev.position.x - b.origin.x)
                                        / f32::from(b.size.width).max(1.))
                                    .round()
                                    .clamp(0., 4.)
                                        as usize;
                                    s.studio.curve_drag=true; s.studio.drag = Some((18 + i, b));
                                    s.adjust_drag(ev.position, ev.click_count == 2, cx)
                                }),
                            )
                            .child(
                                canvas(
                                    |_, _, _| (),
                                    move |bounds, _, win, _| {
                                        a2.set(bounds);
                                        let w = f32::from(bounds.size.width).max(1.);
                                        let h = f32::from(bounds.size.height);
                                        let pos =
                                            |x: f32, y: f32| bounds.origin + point(px(x), px(y));
                                        for i in 1..4 {
                                            let f = i as f32 / 4.;
                                            win.paint_quad(fill(
                                                Bounds::new(pos(w * f, 0.), size(px(1.), px(h))),
                                                rgb(t.line),
                                            ));
                                            win.paint_quad(fill(
                                                Bounds::new(pos(0., h * f), size(px(w), px(1.))),
                                                rgb(t.line),
                                            ));
                                        }
                                        let mut previous = h * (1. - points[0] as f32 / 100.);
                                        for i in 0..=w as usize {
                                            let y = h * (1. - grading::curve(points, i as f32 / w));
                                            win.paint_quad(fill(
                                                Bounds::new(
                                                    pos(i as f32, y.min(previous)),
                                                    size(px(1.5), px((y - previous).abs() + 1.5)),
                                                ),
                                                rgb(ink),
                                            ));
                                            previous = y;
                                        }
                                        for (i, v) in points.iter().enumerate() {
                                            win.paint_quad(fill(
                                                Bounds::new(
                                                    pos(
                                                        w * i as f32 / 4. - 3.,
                                                        h * (1. - *v as f32 / 100.) - 3.,
                                                    ),
                                                    size(px(6.), px(6.)),
                                                ),
                                                rgb(ink),
                                            ));
                                        }
                                    },
                                )
                                .w_full()
                                .h(px(110.)),
                            ),
                    );
                }
                for i in 0..8 {
                    if i == 5 {
                        if self.studio.curves {
                            panel = panel.child(button(79, "重置当前曲线".into(), false, cx));
                        }
                        panel = panel.child(
                            self.btn(
                                980_000_006,
                                if self.studio.hsl {
                                    "HSL 八色    ▴"
                                } else {
                                    "HSL 八色    ▾"
                                }
                                .into(),
                                self.studio.hsl,
                                cx,
                            ),
                        );
                        if !self.studio.hsl {
                            break;
                        }
                        panel = panel.child(button(
                            78,
                            format!("HSL · {}", grading::BANDS[g.band]),
                            g.hsl[g.band] != [0; 3],
                            cx,
                        ));
                    }
                    if i < 5 && !self.studio.curves {
                        continue;
                    }
                    let title = if i < 5 {
                        format!("{}% → {}%", i * 25, g.curves[g.channel][i])
                    } else {
                        format!(
                            "{} {:+}{}",
                            ["色相", "饱和度", "明度"][i - 5],
                            g.hsl[g.band][i - 5],
                            if i == 5 { "°" } else { "%" }
                        )
                    };
                    panel = panel
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .py_1()
                                .child(button(80 + i * 2, "−".into(), false, cx))
                                .child(title)
                                .child(button(81 + i * 2, "+".into(), false, cx)),
                        )
                        .child(self.slider(if i < 5 { 18 + i } else { 15 + i - 5 }, cx));
                }
                if self.studio.hsl {
                    panel = panel.child(button(96, "重置当前色段".into(), false, cx));
                }
                panel = panel.child(button(
                    60,
                    format!("蒙版 · {}", local::MODES[a.region]),
                    a.region != 0,
                    cx,
                ));
                for (i, title) in local::LABELS.iter().enumerate() {
                    if i >= 3 && (!(1..=4).contains(&a.region) || (i == 3 && a.region >= 3)) {
                        continue;
                    }
                    let v = if i == 0 {
                        format!("{:+.2}", a.local[i] as f32 / 100.)
                    } else {
                        format!("{}%", a.local[i])
                    };
                    panel = panel
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .py_1()
                                .child(button(62 + i * 2, "−".into(), false, cx))
                                .child(format!("{title} {v}"))
                                .child(button(63 + i * 2, "+".into(), false, cx)),
                        )
                        .child(self.slider(9 + i, cx));
                }
                panel = panel.child(button(61, "重置局部调整".into(), false, cx));
                for (i, title) in ["阴影", "中间调", "高光"].iter().enumerate() {
                    panel = panel
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .py_1()
                                .child(button(50 + i * 2, "−".into(), false, cx))
                                .child(format!("{title} {:+}%", a.zones[i]))
                                .child(button(51 + i * 2, "+".into(), false, cx)),
                        )
                        .child(self.slider(6 + i, cx));
                }
                panel = panel
                    .child(button(8, "肤色保护".into(), a.skin, cx))
                    .child(button(17, "重置普通编辑".into(), false, cx))
            }
            right = right.child(panel);
        } else {
            if !j {
                right = right.child(self.btn(
                    980_000_007,
                    format!(
                        "{}  源 DCP · {}",
                        if self.studio.camera { "▴" } else { "▾" },
                        label(self.source)
                    ),
                    self.studio.camera,
                    cx,
                ));
            }
            if !j && self.studio.camera {
                right = right.child(self.btn(
                    970_000_000,
                    "DCP 管理 · 机型与重复检查".into(),
                    self.assist.open,
                    cx,
                ));
                if self.assist.open {
                    for (i, title) in &self.assist.profiles {
                        right = right
                            .child(section(format!("#{i} {title}")))
                            .child(self.btn(
                                971_000_000 + *i,
                                "设为源".into(),
                                self.source == *i,
                                cx,
                            ));
                        if targets::accepts_target(e) {
                            right = right.child(self.btn(
                                972_000_000 + *i,
                                "设为目标".into(),
                                self.target == *i,
                                cx,
                            ));
                        }
                    }
                }
                right = right
                    .child(section("AnyCam · AHD · DNG 自动校正".into()))
                    .child(self.btn(940_000_016, "匹配机身".into(), false, cx))
                    .child(self.btn(5, format!("源 DCP · {}", label(self.source)), false, cx));
                if e == "leica_llog" {
                    right = right.child(section("BT.2020 · L-Log → Rec.709".into()));
                } else if targets::accepts_target(e) {
                    let default_target = match e.as_str() {
                        "nikonz8" => Some("Z8 · 自动查找 Adobe Standard"),
                        "fuji_x100vi" => Some("富士 · 自动匹配"),
                        "hasselblad_x2d" => Some("X2D 100C · 自动匹配"),
                        "oppo_x9u_master" => Some("Find X9 Ultra 主摄"),
                        "leica_m9" | "leica_m240p" | "leica_m10r" => Some("徕卡 M · 自动匹配"),
                        _ => None,
                    };
                    let title = match (self.target, default_target) {
                        (0, Some(_)) if targets::profile(e).is_some() => format!(
                            "目标 · 内嵌 {}",
                            targets::profile(e)
                                .unwrap()
                                .0
                                .trim_end_matches(" Adobe Standard.dcp")
                        ),
                        (0, Some(name)) => format!("目标 · {name}"),
                        _ => format!("目标 DCP · {}", label(self.target)),
                    };
                    right = right.child(self.btn(6, title, false, cx));
                }
            }
            right = right.child(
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
            );
            if self.tuning {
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
                    let mut row = div().flex().gap(px(6.));
                    let wide = o["items"].as_array().is_some_and(|v| v.len() > 12)
                        || o["step"].is_number();
                    for (offset, caption) in ["−10", "−", "+", "+10"].iter().enumerate() {
                        if wide || offset == 1 || offset == 2 {
                            row = row.child(
                                self.btn(id + offset, caption.to_string(), false, cx)
                                    .flex_1()
                                    .min_w_0()
                                    .text_center(),
                            )
                        }
                    }
                    pane = pane.child(
                        div()
                            .py_2()
                            .text_sm()
                            .border_b_1()
                            .border_color(rgb(t.line))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .justify_between()
                                    .gap_1()
                                    .pb_2()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(o["t"].as_str().unwrap().to_owned()),
                                    )
                                    .child(
                                        div()
                                            .rounded_lg()
                                            .bg(rgb(t.selected))
                                            .px_2()
                                            .py_1()
                                            .child(value),
                                    ),
                            )
                            .child(row)
                            .when(
                                o["step"].is_number()
                                    && o["min"].is_number()
                                    && o["max"].is_number(),
                                |d| d.child(self.slider(100 + i, cx)),
                            ),
                    );
                }
                right = right
                    .child(self.btn(8, "重置参数".into(), false, cx))
                    .child(pane.with_animation("parameter-in", Animation::new(std::time::Duration::from_millis(160)), |v,p|v.opacity(p)));
            } else {
                right = right.child(self.btn(
                    980_000_004,
                    format!(
                        "{}  {}",
                        if self.studio.engines { "▴" } else { "▾" },
                        self.modes[self.engine].1
                    ),
                    self.studio.engines,
                    cx,
                ));
                if engine_open>0. {
                    let engines: Vec<_> = self.modes.iter().enumerate().map(|(i, m)| {
                        (i + 10, match m.0.as_str() {
                            "jtl" => "JTL",
                            "nikonz8" => "Nikon Z8",
                            "fuji_x100vi" => "X100VI",
                            "hasselblad_x2d" => "哈苏 X2D",
                            "fotufilm" => "FotuFilm",
                            "arri_logc3" => "ARRI",
                            "leica_llog" => "L-Log",
                            "oppo_x9u_master" => "OPPO",
                            "leica_m240p" => "M240",
                            "leica_m10r" => "M10-R",
                            "leica_m9" => "M9",
                            _ => m.1.as_str(),
                        })
                    }).collect();
                    right = right.child(div().overflow_hidden().flex_shrink_0().opacity(engine_open)
                        .when(engine_open<1.,|d|d.max_h(px(184.*engine_open)))
                        .child(self.segments(SwitchGroup::Engines, self.engine, &engines, window, cx)));
                }
                if e == "arri_logc3" {
                    let choice = match self.settings.value("arri_display") {
                        "natural" => 1,
                        "hdr" => 2,
                        _ => 0,
                    };
                    right = right.child(self.segments(SwitchGroup::Display, choice, &[
                        (980_000_008, "Classic"), (980_000_009, "P3 Natural"), (980_000_010, "P3 HDR")
                    ], window, cx));
                }
                right = right
                    .child(section(format!("胶片与风格    /    {}", looks.len())))
                    .child(
                        uniform_list(
                            ("looks", self.engine),
                            if locked || looks.len()==1 {looks.len()} else {looks.len().div_ceil(2)},
                            cx.processor(move |s, range: std::ops::Range<usize>, window, cx| {
                                if locked || s.modes[s.engine].2.len()==1 {
                                    range.map(|i|div().h(px(42.)).child(s.btn(100+i,s.modes[s.engine].2[i].1.clone(),i==s.look,cx))).collect::<Vec<_>>()
                                } else {s.card_rows(range,window,cx)}
                            }),
                        )
                        .flex_1()
                        .min_h(px(132.)),
                    );
            }
        }
        let mut stage = div()
            .flex_1()
            .min_h_0()
            .flex()
            .justify_center()
            .items_center()
            .bg(rgb(t.stage))
            .rounded(px(shape::LARGE))
            .overflow_hidden();
        if movie {
            stage = stage.child(self.btn(950000018, "▶ 使用系统播放器播放".into(), true, cx))
        } else if let Some(im) = self.cropped.as_ref().or(self.preview.as_ref()) {
            if fade<1. && let Some(old)=&self.studio.outgoing {
                stage=stage.relative().child(img(old.clone()).absolute().inset_0().size_full().object_fit(ObjectFit::Contain));
            }
            let surface=self.surface(self.inspect.marked.clone().or_else(|| self.inspect.screen.clone()).unwrap_or_else(||im.clone()),cx);
            let shift = self.studio.direction * 12. * (1.-fade);
            stage=stage.child(div().size_full().relative().left(px(shift)).bg(rgb(t.stage)).opacity(fade).child(surface))
        } else if let Some(old)=&self.studio.outgoing {
            stage=stage.child(img(old.clone()).size_full().object_fit(ObjectFit::Contain));
        } else if p.is_none() {
            stage = stage.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_3()
                    .child(t.mark())
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("打开本地照片"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(t.muted))
                            .child("拖入照片或文件夹，开始选片和显影"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .justify_center()
                            .gap_2()
                            .child(
                                self.btn(1_000_000_001, "打开照片".into(), true, cx)
                                    .rounded_full()
                                    .px_4(),
                            )
                            .child(
                                self.btn(1_000_000_000, "选择文件夹".into(), false, cx)
                                    .rounded_full()
                                    .px_4(),
                            ),
                    ),
            )
        } else if self.decoding {
            stage = stage.child("正在生成预览…")
        } else {
            stage = stage.child("预览不可用")
        }
        let mut tools = t
            .matte()
            .p_2()
            .flex()
            .flex_wrap()
            .gap(px(7.))
            .items_center();
        let navigation = div()
            .flex()
            .gap_1()
            .flex_shrink_0()
            .child(
                self.btn(940_000_000, "上一张".into(), false, cx)
                    .px_1()
                    .flex_1()
                    .text_center(),
            )
            .child(
                self.btn(940_000_001, "下一张".into(), false, cx)
                    .px_1()
                    .flex_1()
                    .text_center(),
            );
        let mut navigation = p.map(|_| navigation);
        if left_fraction==0. {
            tools = tools.children(navigation.take());
        }
        let rail_width = if left_fraction==0. { 210. } else { lw - 22. };
        if p.is_some() && !locked && !self.busy && !movie {
            if !self.ordinary && self.settings.arri_p3(e) {
                right = right.child(section(
                    if self.settings.hdr(e) {
                        "Display P3 · 普通导出为 SDR，HDR 请用专用导出按钮"
                    } else {
                        "Display P3 · SDR"
                    }
                    .into(),
                ));
            }
            if !self.ordinary && self.settings.hdr(e) {
                tools = tools
                    .child(self.btn(900_000_001, "HDR 预览".into(), false, cx))
                    .child(self.btn(900_000_002, "导出 Ultra HDR".into(), true, cx))
            }
        }
        if p.is_some() && !movie {
            tools = tools
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .w_full()
                        .child(
                            self.btn(960_000_000, "撤销".into(), false, cx)
                                .flex_1()
                                .text_center(),
                        )
                        .child(
                            self.btn(960_000_001, "重做".into(), false, cx)
                                .flex_1()
                                .text_center(),
                        ),
                )
                .child(self.btn(960_000_015, "自动预览".into(), !self.studio.paused, cx));
            tools = tools
                .child(self.btn(940_000_004, "A/B 分屏".into(), self.inspect.split, cx))
                .child(
                    self.btn(
                        940_000_018,
                        if self.extra_tools {
                            "收起工具"
                        } else {
                            "更多工具"
                        }
                        .into(),
                        self.extra_tools,
                        cx,
                    ),
                );
            if self.extra_tools {
                tools = tools.child(self.btn(960_000_014, "保存虚拟副本".into(), false, cx));
                for i in 0..self.timeline.count().min(12) {
                    tools = tools.child(self.btn(
                        960_000_002 + i,
                        format!("副本 {}", i + 1),
                        false,
                        cx,
                    ));
                }
                let profile = if self.inspect.managed.is_some() {
                    self.monitor_path
                        .rsplit(['/', '\\'])
                        .next()
                        .unwrap_or("ICC")
                } else {
                    "sRGB 回退"
                };
                tools = tools
                    .child(
                        self.btn(940_000_015, format!("刷新 ICC · {profile}"), false, cx)
                            .max_w(px(rail_width)),
                    )
                    .child(self.btn(940_000_002, "网格".into(), self.view.grid, cx))
                    .child(self.btn(940_000_007, "明暗警告".into(), self.inspect.mark, cx))
                    .child(self.btn(940_000_009, "Windows HDR".into(), false, cx));
            }
            if self.inspect.split || self.extra_tools {
                tools = tools
                    .child(self.btn(
                        940_000_005,
                        "当前存为 A".into(),
                        self.inspect.snapshot.is_some(),
                        cx,
                    ))
                    .child(self.btn(940_000_006, "A 恢复原片".into(), false, cx));
            }
            if self.inspect.split {
                tools = tools
                    .child(self.btn(940_000_013, "−".into(), false, cx))
                    .child(self.btn(
                        940_000_008,
                        format!("A {:.0}% · 居中", 100. * self.view.divider),
                        false,
                        cx,
                    ))
                    .child(self.btn(940_000_014, "+".into(), false, cx));
            }
        }
        let mut viewer_tools = p.map(|_| {
            div()
                .id("viewer-tools")
                .overflow_y_scroll()
                .flex_shrink_0()
                .max_h(px(if left_fraction==0. {
                    138.
                } else if short {
                    144.
                } else {
                    224.
                }))
                .child(tools)
        });
        let mut left = div()
            .flex()
            .flex_col()
            .gap_2()
            .w(px(lw))
            .min_h_0()
            .flex_shrink_0()
            .child(gallery);
        if left_fraction>0. && !self.lib.grid {
            left = left
                .children(navigation.take())
                .children(viewer_tools.take());
        }
        let mut actions = div().flex().gap_2().flex_shrink_0();
        if left_fraction>0. {
            actions = actions.flex_col();
        }
        if p.is_some() && !locked && !self.busy && !movie && !self.cropping {
            actions = actions
                .child(
                    self.btn(
                        900_000_000,
                        if self.ordinary {
                            "编辑预览"
                        } else {
                            "显影预览"
                        }
                        .into(),
                        true,
                        cx,
                    )
                    .text_center()
                    .py_2(),
                )
                .child(
                    self.btn(3, "导出 TIFF".into(), false, cx)
                        .text_center()
                        .py_2(),
                );
        }
        if locked && !movie && !self.lib.grid && !self.cropping {
            actions = actions.child(
                self.btn(980_000_012, "选择源 DCP".into(), true, cx)
                    .text_center()
                    .py_2(),
            );
        }
        let mut actions = Some(actions);
        if left_fraction>0. {
            left = left.children(actions.take());
        }
        if self.preview.is_some() && !movie && !self.cropping && !self.studio.hide_zoom {
            let room=width-46.0-if left_fraction==0.{0.}else{lw}-if self.studio.right{0.}else{rw};
            stage=stage.relative().child(div().absolute().bottom(px(12.)).left_0().right_0()
                .flex().justify_center().child(
                    div().flex().items_center().rounded_full().px_1().py_1().gap_1()
                    .bg(rgba((t.panel<<8)|0xf2)).shadow(t.depth(true))
                    .child(self.btn(980_000_001,"−".into(),false,cx))
                    .child(self.btn(930_000_019,"100%".into(),self.view.active(),cx).text_center().min_w(px(61.)))
                    .child(self.btn(980_000_002,"+".into(),false,cx))
                    .when(room>286.,|d|d.child(self.btn(940_000_003,"适应窗口".into(),false,cx)))
                    .when(room>410.,|d|d.child(self.btn(980_000_021,"分屏".into(),self.inspect.split,cx)))
                    .when(room>540.,|d|d.when_some(self.cropped.as_ref().or(self.preview.as_ref()),|d,im|{
                        let size=im.size(0);
                        d.child(div().px_2().text_xs().text_color(rgb(t.muted)).child(format!("{} × {}",size.width.0,size.height.0)))
                    }))));
        }
        let center = div().flex_1().min_w_0().flex().flex_col().gap_2().child(stage)
            .when(left_fraction==0., |d| d.children(actions.take()))
            .when_some(
                p.and_then(|p| self.tags.get(p))
                    .filter(|tag| !tag.2.is_empty()),
                |d, tag| {
                    d.child(
                        div()
                            .text_sm()
                            .text_color(rgb(t.muted))
                            .truncate()
                            .child(tag.2.clone()),
                    )
                },
            )
            .when(left_fraction==0., |d| d.children(viewer_tools.take()))
            .when(p.is_some(), |d| {
                d.child(
                    div()
                        .flex()
                        .justify_between()
                        .text_sm()
                        .text_color(rgb(t.muted))
                        .child(format!("{} / {}  ·  {}", self.index + 1, self.photos.len(), self.view.zoom_label()))
                        .child(if self.ordinary {
                            editor::LOOKS[self.edit.look].to_string()
                        } else {
                            looks[self.look].1.clone()
                        })
                        .child(
                            if self.proof.is_some() && self.result.is_some() && !self.before {
                                "预览"
                            } else if self.result.is_some() && !self.before {
                                "成片"
                            } else {
                                "原片"
                            },
                        ),
                )
            });
        let mut bar = t
            .matte()
            .flex()
            .flex_wrap()
            .items_center()
            .flex_shrink_0()
            .px_2()
            .py(px(if short { 4. } else { 7. }))
            .gap(px(4. + 3. * density))
            .child(t.mark())
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(t.text))
                    .mr_2()
                    .child("Guangyu photo"),
            )
            .child(self.btn(0, "打开照片".into(), p.is_none(), cx))
            .child(self.btn(1, "文件夹".into(), false, cx))
            // Reserve space from the viewport, independently of dynamic actions on the right.
            .child(div().flex_shrink_0().w(px(((width - 1062.) * 0.5).max(0.))))
            .child({
                let nav = [(950_000_000, "图库"), (980_000_003, "显影"),
                    (920_000_001, "构图")];
                let count = if p.is_some() && !movie { 3 } else { 2 };
                let selected = if self.lib.grid { 0 } else if self.cropping && count == 3 { 2 } else { 1 };
                self.segments(SwitchGroup::Workspace, selected, &nav[..count], window, cx)
            })
            .child(div().flex_1())
            .child(self.btn(2, format!("DCP · {}", self.profiles.len()), false, cx))
            .child(self.btn(980_000_011, "布局".into(), self.studio.toolbar, cx));
        if self.studio.toolbar {
            bar = bar.child(self.btn(980_000_022,"浮动工具".into(),!self.studio.hide_zoom,cx))
                .child(self.btn(960_000_016, "图库栏".into(), !self.studio.left, cx))
                .child(self.btn(960_000_017, "工具栏".into(), !self.studio.right, cx));
        }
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
        bar = bar.child(
            self.btn(
                940_000_017,
                if t.light {
                    "暗色模式"
                } else {
                    "亮色模式"
                }
                .into(),
                false,
                cx,
            ),
        );
        if self.studio.cancel.is_some() {
            bar = bar.child(self.btn(960_000_018, "取消任务".into(), false, cx))
        }
        if self.busy {
            bar = bar.child("处理中…")
        }
        div()
            .track_focus(&self.focus)
            .on_mouse_move(cx.listener(|s, ev: &MouseMoveEvent, _, cx| {
                if s.studio.drag.is_some() {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        s.adjust_drag(ev.position, false, cx)
                    } else {
                        s.end_drag(cx)
                    }
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, cx| s.end_drag(cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|s, _, _, cx| s.end_drag(cx)))
            .on_drop(cx.listener(|s, files: &ExternalPaths, window, cx| {
                window.focus(&s.focus);
                s.scan(files.paths().to_vec(), false, cx);
                cx.notify()
            }))
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, w, cx| {
                if !s.focus.is_focused(w) || s.busy {
                    return;
                }
                if event.keystroke.key=="f" && !event.keystroke.modifiers.control && s.studio.input.is_none() { s.studio.hide_zoom=!s.studio.hide_zoom;cx.notify();return;}
                if s.number_key(event.keystroke.key.as_str(),cx) {cx.stop_propagation();return;}
                match event.keystroke.key.as_str() {
                    "z" if event.keystroke.modifiers.control => s.recall(
                        if event.keystroke.modifiers.shift {
                            1
                        } else {
                            0
                        },
                        cx,
                    ),
                    "y" if event.keystroke.modifiers.control => s.recall(1, cx),
                    "escape" if s.lib.grid => s.lib.grid = false,
                    "left" => s.navigate(false, cx),
                    "right" => s.navigate(true, cx),
                    "g" => s.view.grid = !s.view.grid,
                    "escape" | "0" => s.view.reset(),
                    "1" => s.view.actual(),
                    _ => return,
                }
                cx.notify()
            }))
            .size_full()
            .flex()
            .flex_col()
            .gap(px(if short { 7. } else { 10. }))
            .p(px(if short { 8. } else { 8. + 6. * density }))
            .bg(t.backdrop(self.inspect.tint(t.background, if self.lib.grid { 3 } else { 0 })))
            .text_color(rgb(t.text))
            .font(self.face.clone())
            .child(bar)
            .child(
                div()
                    .flex()
                    .min_h_0()
                    .flex_1()
                    .when(left_fraction>0., |d| {
                        d.child(div().flex().overflow_hidden().flex_shrink_0().w(px((lw+8.)*left_fraction))
                            .opacity(left_fraction).child(left).child(self.splitter(0,lw,cx)))
                    })
                    .when(self.lib.grid, |d| d.child(self.grid_ui(cx)))
                    .when(!self.lib.grid, |d| d.child(center))
                    .when(!self.studio.right && !self.lib.grid && self.lib.ai, |d| {
                        d.child(self.ai_ui(cx))
                    })
                    .when(
                        right_fraction>0. && !self.lib.grid && !self.lib.ai && !movie,
                        |d| d.child(div().flex().overflow_hidden().flex_shrink_0().w(px((rw+8.)*right_fraction))
                            .opacity(right_fraction).child(self.splitter(1,rw,cx)).child(right)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_1()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(rgb(t.muted))
                            .child(self.studio.input.as_ref().map(|(_,v)|format!("输入数值  {v}│    Enter 确认    Esc 取消")).unwrap_or_else(|| self.msg.clone())),
                    )
                    .child(
                        div()
                            .id("credit")
                            .flex_shrink_0()
                            .cursor_pointer()
                            .text_sm()
                            .text_color(rgb(t.emphasis()))
                            .child(if compact {
                                "Jiangtherapee-to-Leica ↗ · 非商业"
                            } else {
                                "Jiangtherapee-to-Leica 1.3.4 ↗ · 姜尧耕 · 仅限非商业使用"
                            })
                            .on_click(|_, _, cx| {
                                cx.open_url("https://github.com/y-g-jiang/Jiangtherapee-To-Leica")
                            }),
                    ),
            )
    }
}
fn main() {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|x| x == "--verify-ai")
    {
        let root = std::env::current_exe().unwrap().with_file_name("film");
        for (file, mode, side) in [
            ("mobilenet.onnx", "labels", 224),
            ("nima.onnx", "nima", 224),
            ("u2netp.onnx", "subject", 320),
        ] {
            if inference::predict(
                &root.join(file),
                mode,
                &image::RgbImage::new(side, side),
                &[],
            )
            .is_err()
            {
                std::process::exit(1)
            }
        }
        if inference::predict(
            &root.join("gaic_mobilenetv2.onnx"),
            "gaic",
            &image::RgbImage::new(256, 256),
            &[[0., 0., 255., 255.], [8., 16., 230., 210.]],
        )
        .is_err()
        {
            std::process::exit(1)
        }
        return;
    }
    Application::new().run(|cx| {
        optics::prepare_resources();
        search_input::bind(cx);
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
            |window, cx| {
                cx.new(|cx| {
                    let mut gallery = Gallery::new(cx);
                    gallery.refresh_monitor(window, false, cx);
                    cx.observe_window_bounds(window, |s, w, cx| s.refresh_monitor(w, false, cx))
                        .detach();
                    gallery
                })
            },
        )
        .unwrap();
        cx.activate(true);
    })
}
