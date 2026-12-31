use super::*;
use std::sync::Arc;
type Pic = Arc<RenderImage>;
#[derive(Default)]
pub struct Inspect {
    pub pending: bool,
    pub bins: Option<Box<controls::Bins>>,
    pub channel: usize,
    pub probe: Option<usize>,
    pub managed: Option<Pic>,
    pub screen: Option<Pic>,
    pub split: bool,
    pub mark: bool,
    pub original: Option<Pic>,
    pub snapshot: Option<Pic>,
    pub marked: Option<Pic>,
    pub stats: String,
    pub accent: u32,
}
pub fn frame(buf: image::RgbaImage) -> Pic {
    Arc::new(RenderImage::new([image::Frame::new(buf)]))
}
pub fn crop_image(pic: &Pic, c: crop::Crop) -> Pic {
    if c == Default::default() {
        return pic.clone();
    }
    let size = pic.size(0);
    let stride = size.width.0 as u32;
    let (x, y, w, h) = c.bounds(stride, size.height.0 as u32);
    let bytes = pic.as_bytes(0).unwrap();
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for row in y..y + h {
        let start = ((row * stride + x) * 4) as usize;
        pixels.extend_from_slice(&bytes[start..start + w as usize * 4])
    }
    frame(image::RgbaImage::from_raw(w, h, pixels).unwrap())
}
impl Inspect {
    pub fn measure(&mut self, pic: &Pic, screen: &Pic) {
        let mut bins = [[0u64; 4]; 64];
        let (mut hi, mut lo, mut n) = (0u64, 0u64, 0u64);
        let bytes = pic.as_bytes(0).unwrap();
        let mut copy = self.mark.then(|| screen.as_bytes(0).unwrap().to_vec());
        for (i, p) in bytes.chunks_exact(4).enumerate() {
            if p[3] == 0 {
                continue;
            }
            n += 1;
            let (r, g, b) = (p[2] as usize, p[1] as usize, p[0] as usize);
            let k = (r >> 6) * 16 + (g >> 6) * 4 + (b >> 6);
            let weight = (r.max(g).max(b) - r.min(g).min(b) + 4) as u64;
            for (j, x) in [r, g, b, 1].iter().enumerate() {
                bins[k][j] += weight * (*x as u64)
            }
            let flag = if p[..3].contains(&255) {
                hi += 1;
                Some([32, 40, 255])
            } else if r + g + b == 0 {
                lo += 1;
                Some([255, 90, 20])
            } else {
                None
            };
            if let (Some(v), Some(buf)) = (flag, &mut copy) {
                buf[i * 4..i * 4 + 3].copy_from_slice(&v)
            }
        }
        let pct = 100. / n.max(1) as f64;
        self.stats = format!(
            "暗部 {lo} · {:.2}%   高光 {hi} · {:.2}%",
            pct * lo as f64,
            pct * hi as f64
        );
        let [r, g, b, w] = *bins.iter().max_by_key(|v| v[3]).unwrap();
        let tint = |v| 145 + v / w.max(1) * 107 / 255;
        self.accent = (tint(r) << 16 | tint(g) << 8 | tint(b)) as u32;
        let d = pic.size(0);
        self.marked = copy.map(|v| {
            frame(image::RgbaImage::from_raw(d.width.0 as u32, d.height.0 as u32, v).unwrap())
        })
    }
}

impl Inspect {
    pub fn tint(&self, neutral: u32, percent: u32) -> u32 {
        if self.accent == 0 {
            return neutral;
        }
        let mut result = 0;
        for shift in [0, 8, 16] {
            let c = (neutral >> shift) & 255;
            // Keep photo-derived tints on the blue/violet side even for foliage.
            let accent = match shift {
                0 => 255,
                8 => ((self.accent >> 8) & 255).min(170),
                _ => (self.accent >> 16) & 255,
            };
            result |= ((c * (100 - percent) + accent * percent) / 100) << shift
        }
        result
    }
}
impl Gallery {
    pub fn inspect_preview(&mut self, cx: &mut Context<Self>) {
        if self.histogram.is_some() || self.inspect.pending {
            return;
        }
        let Some(pic) = self.cropped.clone().or_else(|| self.preview.clone()) else {
            return;
        };
        let screen = self.inspect.screen.clone().unwrap_or_else(|| pic.clone());
        self.inspect.pending = true;
        let mark = self.inspect.mark;
        cx.spawn(async move |this, cx| {
            let (pic, stats, accent, marked, chart) = cx
                .background_executor()
                .spawn(async move {
                    let mut inspect = Inspect {
                        mark,
                        ..Default::default()
                    };
                    inspect.measure(&pic, &screen);
                    let chart = controls::histogram(&pic);
                    (pic, inspect.stats, inspect.accent, inspect.marked, chart)
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.inspect.pending = false;
                if s.inspect.mark == mark
                    && s.cropped
                        .as_ref()
                        .or(s.preview.as_ref())
                        .is_some_and(|current| Arc::ptr_eq(current, &pic))
                {
                    s.inspect.accent = accent;
                    s.inspect.stats = stats;
                    s.inspect.marked = marked;
                    s.histogram = Some(controls::chart(&chart, s.inspect.channel));
                    s.inspect.bins = Some(chart);
                }
                cx.notify()
            });
        })
        .detach()
    }
    #[cfg(windows)]
    pub fn show_hdr(&mut self, cx: &mut Context<Self>) {
        let processed = self.result.is_some() && !self.before;
        let path = if processed {
            self.result.clone()
        } else {
            self.photos.get(self.index).cloned()
        };
        if let Some(path) = path {
            let crop = if processed {
                Default::default()
            } else {
                self.crop
            };
            self.busy = true;
            self.msg = "正在打开 Windows HDR，按任意键或单击退出".into();
            cx.spawn(async move |this, cx| {
                let status = cx
                    .background_executor()
                    .spawn(async move { hdr::present(&path, crop).map_err(|e| e.to_string()) })
                    .await;
                let _ = this.update(cx, |s, cx| {
                    s.busy = false;
                    s.msg = status.err().unwrap_or_else(|| "已结束 HDR 预览".into());
                    cx.notify()
                });
            })
            .detach();
        }
    }
}

impl Gallery {
    pub fn scopes(&self, chart: &Pic, short: bool, cx: &mut Context<Self>) -> Div {
        let mut tabs = div().flex().gap_1().pb_1();
        for (i, label) in ["RGB", "R", "G", "B", "Y"].into_iter().enumerate() {
            let active = self.inspect.channel == i;
            tabs = tabs.child(
                div()
                    .id(("scope", i))
                    .flex_1()
                    .text_center()
                    .rounded_full()
                    .cursor_pointer()
                    .text_xs()
                    .py(px(2.))
                    .text_color(rgb([0xe8e8ff, 0xffaaa8, 0x9be6c6, 0xa8caff, 0xffffff][i]))
                    .when(active, |d| d.bg(rgb(0x47425c)))
                    .hover(|d| d.bg(rgb(0x373449)))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if let Some(bins) = &s.inspect.bins {
                            s.inspect.channel = i;
                            if let Some(old) = s.histogram.replace(controls::chart(bins, i)) {
                                cx.drop_image(old, None)
                            }
                            cx.notify()
                        }
                    }))
                    .child(label),
            );
        }
        let area = std::rc::Rc::new(std::cell::Cell::new(Bounds::<Pixels>::default()));
        let measure = area.clone();
        let caption = if let (Some(x), Some(b)) = (self.inspect.probe, &self.inspect.bins) {
            let count = |v: u32| {
                if v >= 1000 {
                    format!("{:.1}k", v as f32 / 1000.)
                } else {
                    v.to_string()
                }
            };
            if self.inspect.channel == 0 {
                format!(
                    "{x}  R {}  G {}  B {}",
                    count(b[2][x]),
                    count(b[1][x]),
                    count(b[0][x])
                )
            } else {
                format!(
                    "色阶 {x}    {} 像素",
                    b[[2, 1, 0, 3][self.inspect.channel - 1]][x]
                )
            }
        } else {
            self.inspect.stats.clone()
        };
        div()
            .rounded_xl()
            .overflow_hidden()
            .flex_shrink_0()
            .bg(rgb(0x181923))
            .p_1()
            .child(tabs)
            .child(
                div()
                    .relative()
                    .on_children_prepainted(move |v, _, _| {
                        if let Some(b) = v.first() {
                            measure.set(*b)
                        }
                    })
                    .id("scope-probe")
                    .cursor_pointer()
                    .child(
                        img(chart.clone())
                            .w_full()
                            .h(px(if short { 50. } else { 82. }))
                            .object_fit(ObjectFit::Fill),
                    )
                    .when_some(self.inspect.probe, |d, x| {
                        d.child(
                            div()
                                .absolute()
                                .top_0()
                                .h_full()
                                .w(px(1.))
                                .left(relative(x as f32 / 256.))
                                .bg(rgba(0xffffffad)),
                        )
                    })
                    .on_hover(cx.listener(|s, hover: &bool, _, cx| {
                        if !*hover && s.inspect.probe.take().is_some() {
                            cx.notify()
                        }
                    }))
                    .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                        let b = area.get();
                        let x = motion::hit_slot(
                            (e.position.x - b.origin.x).into(),
                            b.size.width.into(),
                            256,
                        );
                        if s.inspect.probe.replace(x) != Some(x) {
                            cx.notify()
                        }
                    })),
            )
            .child(
                div()
                    .px_1()
                    .text_xs()
                    .text_color(rgb(0xc2c3d0))
                    .truncate()
                    .child(caption),
            )
    }
}
