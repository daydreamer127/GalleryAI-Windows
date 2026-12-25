#![windows_subsystem = "windows"]
mod film;
mod jtl;
use gpui::*;
use std::{fs, io::Write, path::PathBuf};
struct Gallery {
    preview: Option<tempfile::NamedTempFile>,
    photos: Vec<PathBuf>,
    index: usize,
    profiles: Vec<PathBuf>,
    source: usize,
    target: usize,
    modes: Vec<(String, String, Vec<(String, String)>)>,
    engine: usize,
    look: usize,
    ev: i32,
    result: Option<PathBuf>,
    before: bool,
    msg: String,
    busy: bool,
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
            photos: vec![],
            index: 0,
            profiles,
            source: 0,
            target: 0,
            modes,
            engine: 0,
            look: 0,
            ev: 0,
            result: None,
            before: false,
            msg: "选择本地照片或文件夹".into(),
            busy: false,
        }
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
        if !film::raw(&path) {
            return;
        }
        self.busy = true;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { film::preview(&path) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.busy = false;
                match res {
                    Ok(f) => s.preview = Some(f),
                    Err(e) => s.msg = e,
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
                        s.photos = list;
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
    fn export(&mut self, cx: &mut Context<Self>) {
        let Some(p) = self.photos.get(self.index).cloned() else {
            return;
        };
        let (e, _, looks) = &self.modes[self.engine];
        let e = e.clone();
        let l = looks[self.look].0.clone();
        let get = |n: usize| self.profiles.get(n.wrapping_sub(1)).cloned();
        let (src, dst, ev) = (get(self.source), get(self.target), self.ev);
        self.busy = true;
        self.msg = "正在本地显影…".into();
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async move {
                    (|| -> Result<PathBuf, String> {
                        let b =
                            film::render(&p, &e, &l, src, dst, ev).map_err(|x| x.to_string())?;
                        let mut f = tempfile::NamedTempFile::new_in(p.parent().unwrap())
                            .map_err(|x| x.to_string())?;
                        f.write_all(&b).map_err(|x| x.to_string())?;
                        for i in 1..10000 {
                            let path = p.with_file_name(format!(
                                "{}-{e}-{l}-{i}.tif",
                                p.file_stem().unwrap().to_string_lossy()
                            ));
                            if path.exists() {
                                continue;
                            }
                            f.persist_noclobber(&path).map_err(|x| x.to_string())?;
                            return Ok(path);
                        }
                        Err("文件名冲突".into())
                    })()
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.busy = false;
                match r {
                    Ok(p) => {
                        s.msg = format!("已保存到原目录 · {}", name(&p));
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
            .child(label)
            .on_click(cx.listener(move |s, _, _, cx| {
                if s.busy {
                    return;
                }
                match id {
                    0..=2 => s.pick(id, cx),
                    3 => s.export(cx),
                    4 => s.before = !s.before,
                    5 => s.source = (s.source + 1) % (s.profiles.len() + 1),
                    6 => s.target = (s.target + 1) % (s.profiles.len() + 1),
                    7 => s.ev = (s.ev - 1).max(-12),
                    8 => s.ev = (s.ev + 1).min(12),
                    10..=99 => {
                        s.engine = id - 10;
                        s.look = 0
                    }
                    100..=999 => s.look = id - 100,
                    1000.. => {
                        s.index = id - 1000;
                        s.result = None;
                        s.before = false;
                        s.load(cx)
                    }
                    _ => (),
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
        let original = self
            .preview
            .as_ref()
            .map(|f| f.path().to_owned())
            .or_else(|| p.filter(|p| !film::raw(p)).cloned());
        let shown = self
            .result
            .as_ref()
            .filter(|_| !self.before)
            .or(original.as_ref());
        let mut left = div()
            .id("files")
            .w(px(222.))
            .flex_shrink_0()
            .overflow_y_scroll()
            .bg(rgb(0x182128))
            .rounded_2xl()
            .p_2();
        let start = (self.index / 60) * 60;
        if start > 0 {
            left = left.child(self.btn(1000 + start - 1, "上一页".into(), false, cx))
        }
        for (i, path) in self.photos.iter().enumerate().skip(start).take(60) {
            left = left.child(self.btn(1000 + i, name(path), i == self.index, cx))
        }
        if start + 60 < self.photos.len() {
            left = left.child(self.btn(1000 + start + 60, "下一页".into(), false, cx))
        }
        let mut right = div()
            .id("controls")
            .w(px(286.))
            .flex_shrink_0()
            .overflow_y_scroll()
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
                    div()
                        .flex()
                        .gap_2()
                        .items_center()
                        .child(self.btn(7, "−".into(), false, cx))
                        .child(format!("{:+.2} EV", self.ev as f32 / 3.))
                        .child(self.btn(8, "+".into(), false, cx)),
                )
        }
        right = right.child(div().py_2().child("显影引擎"));
        for (i, m) in self.modes.iter().enumerate() {
            right = right.child(self.btn(i + 10, m.1.clone(), i == self.engine, cx))
        }
        right = right.child(div().py_2().child("胶片与风格"));
        for (i, l) in looks.iter().enumerate() {
            right = right.child(self.btn(100 + i, l.1.clone(), i == self.look, cx))
        }
        let mut center = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .justify_center()
            .items_center();
        if let Some(p) = shown {
            center = center.child(img(p.clone()).size_full().object_fit(ObjectFit::Contain))
        } else {
            center = center.child("打开本地照片开始显影")
        }
        let mut bar = div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().text_xl().mr_4().child("GalleryAI"))
            .child(self.btn(0, "打开照片".into(), false, cx))
            .child(self.btn(1, "文件夹".into(), false, cx))
            .child(self.btn(2, format!("DCP · {}", self.profiles.len()), false, cx));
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
        if locked {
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
            .child(div().text_sm().child(self.msg.clone()))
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
