use super::*;
use std::{cell::Cell, rc::Rc, time::Duration};
#[derive(Default)]
pub struct Studio {
    pub feedback: motion::Feedback,
    pub slider_feedback: motion::Feedback,
    pub direction: f32,
    timer: Option<Task<()>>,
    pub rails: [motion::Track; 4],
    pub outgoing: Option<std::sync::Arc<RenderImage>>,
    pub fade_start: Option<std::time::Instant>,
    pub hide_zoom: bool,
    pub large_tiles: bool,
    pub left: bool,
    pub filters: bool,
    pub toolbar: bool,
    pub engines: bool,
    pub curves: bool,
    pub hsl: bool,
    pub camera: bool,
    pub right: bool,
    pub paused: bool,
    pub running: bool,
    pub(crate) pending: bool,
    pub queued: bool,
    pub automatic: bool,
    pub version: u64,
    pub drag: Option<(usize, Bounds<Pixels>)>,
    pub curve_drag: bool,
    pub input: Option<(usize, String)>,
    pub pin: Option<usize>,
    pub widths: [f32; 2],
    pub cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}
impl Studio {
    pub fn invalidate(&mut self) {
        self.version += 1;
        self.queued = false;
        self.pending = false;
        self.timer = None;
        if let Some(c) = self.cancel.take() {
            c.store(true, std::sync::atomic::Ordering::Release);
        }
    }
}
impl Gallery {
    pub fn schedule_preview(&mut self, cx: &mut Context<Self>) {
        // Throttle ordinary drags rather than postponing every frame until mouse-up.
        let dragging = self.ordinary && self.studio.drag.is_some();
        if dragging && (self.studio.pending || self.studio.running) {
            return;
        }
        self.studio.invalidate();
        if self.studio.paused
            || self.busy
            || self.cropping
            || self.lib.grid
            || self
                .photos
                .get(self.index)
                .is_none_or(|p| metadata::video(p))
        {
            return;
        }
        let e = &self.modes[self.engine].0;
        if !self.ordinary && e != "jtl" && self.source == 0 {
            return;
        }
        let ticket = self.studio.version;
        self.studio.pending = true;
        let delay = if dragging {
            32
        } else if self.ordinary {
            85
        } else {
            420
        };
        self.studio.timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(delay))
                .await;
            let _ = this.update(cx, |s, cx| {
                if ticket == s.studio.version {
                    s.studio.pending = false;
                }
                if ticket != s.studio.version || s.busy || s.lib.grid {
                    return;
                }
                if s.studio.running {
                    s.studio.queued = true;
                    return;
                }
                s.studio.automatic = true;
                s.develop(false, true, false, cx);
                s.studio.automatic = false;
                cx.notify();
            });
        }));
    }
    fn range(&self, id: usize) -> (i32, i32, i32, i32) {
        match id {
            100.. => {
                let o = &controls::options(&self.modes[self.engine].0, self.look)[id - 100];
                let units = |v: f64| (v * 1000.).round() as i32;
                let number = |k: &str| {
                    o[k].as_f64()
                        .or_else(|| o[k].as_str()?.parse().ok())
                        .unwrap_or(0.)
                };
                let v = self
                    .settings
                    .0
                    .get(o["k"].as_str().unwrap())
                    .and_then(|v| v.parse::<f64>().ok())
                    .unwrap_or_else(|| number("d"));
                (
                    units(number("min")),
                    units(number("max")),
                    units(number("d")),
                    units(v),
                )
            }
            0..=5 => (
                if id == 0 { -400 } else { 0 },
                [400, 200, 200, 100, 100, 100][id],
                [0, 100, 100, 100, 100, 100][id],
                self.edit.values[id],
            ),
            6..=8 => (-100, 100, 0, self.edit.zones[id - 6]),
            9..=14 => {
                let i = id - 9;
                (
                    local::bounds(i, -999),
                    local::bounds(i, 999),
                    local::DEFAULT[i],
                    self.edit.local[i],
                )
            }
            15..=17 => (
                -100,
                100,
                0,
                self.edit.grade.hsl[self.edit.grade.band][id - 15],
            ),
            _ => (
                0,
                100,
                grading::ID[id - 18],
                self.edit.grade.curves[self.edit.grade.channel][id - 18],
            ),
        }
    }
    fn set_value(&mut self, id: usize, value: i32) {
        if id >= 100 {
            let o = &controls::options(&self.modes[self.engine].0, self.look)[id - 100];
            let step = (o["step"].as_f64().unwrap() * 1000.).round().max(1.) as i32;
            let (lo, hi, default, _) = self.range(id);
            let v = (default + ((value - default) as f64 / step as f64).round() as i32 * step)
                .clamp(lo, hi);
            self.settings.0.insert(
                o["k"].as_str().unwrap().into(),
                (v as f64 / 1000.).to_string(),
            );
            return;
        }
        let a = &mut self.edit;
        match id {
            0..=5 => a.values[id] = value,
            6..=8 => a.zones[id - 6] = value,
            9..=14 => a.local[id - 9] = value,
            15..=17 => a.grade.hsl[a.grade.band][id - 15] = value,
            _ => a.grade.curves[a.grade.channel][id - 18] = value,
        }
    }
    pub fn adjust_drag(&mut self, pos: Point<Pixels>, reset: bool, cx: &mut Context<Self>) {
        let Some((id, b)) = self.studio.drag else {
            return;
        };
        if (30..=31).contains(&id) {
            let i = id - 30;
            let delta = f32::from(pos.x - b.origin.x) * if i == 0 { 1. } else { -1. };
            self.studio.widths[i] = if reset {
                0.
            } else {
                (f32::from(b.size.width) + delta).clamp(160., 430.)
            };
        } else {
            let (lo, hi, default, old) = self.range(id);
            let frac = if self.studio.curve_drag && (18..23).contains(&id) {
                1. - f32::from(pos.y - b.origin.y) / f32::from(b.size.height).max(1.)
            } else {
                f32::from(pos.x - b.origin.x) / f32::from(b.size.width).max(1.)
            };
            let v = if reset {
                default
            } else {
                lo + (frac.clamp(0., 1.) * (hi - lo) as f32).round() as i32
            };
            if old != v {
                self.set_value(id, v);
                self.schedule_preview(cx)
            } else if !reset {
                return;
            }
        }
        if reset {
            self.end_drag(cx)
        }
        cx.notify();
    }
    pub fn end_drag(&mut self, cx: &mut Context<Self>) {
        self.studio.curve_drag = false;
        if let Some((id, _)) = self.studio.drag.take() {
            if !(30..=31).contains(&id) {
                if id == 5 && self.ordinary && self.generation == self.assist.generation {
                    if let (Some(file), Some(photo)) =
                        (self.edit.cube.as_deref(), self.photos.get(self.index))
                    {
                        if super::lut::record(
                            photo,
                            &self.assist.rank,
                            Some((file, self.edit.values[5])),
                        )
                        .is_err()
                        {
                            self.msg = "无法保存 LUT 反馈".into()
                        }
                    }
                }
                self.remember();
                self.schedule_preview(cx)
            }
            cx.notify()
        }
    }
    pub fn splitter(&self, i: usize, width: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id(("resize", i))
            .w(px(8.))
            .flex_shrink_0()
            .cursor(CursorStyle::ResizeLeftRight)
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .rounded_full()
                    .w(px(3.))
                    .h(px(38.))
                    .bg(rgb(self.theme.line)),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, ev: &MouseDownEvent, _, cx| {
                    s.studio.drag =
                        Some((30 + i, Bounds::new(ev.position, size(px(width), px(1.)))));
                    if ev.click_count == 2 {
                        s.adjust_drag(ev.position, true, cx)
                    }
                }),
            )
    }
    pub fn slider(&self, id: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let (lo, hi, default, value) = self.range(id);
        let neutral = ((default - lo) as f32 / (hi - lo).max(1) as f32).clamp(0., 1.);
        let fraction = ((value - lo) as f32 / (hi - lo).max(1) as f32).clamp(0., 1.);
        let t = self.theme;
        let area = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let a = area.clone();
        let dragging = self.studio.drag.is_some_and(|(n, _)| n == id) && !self.studio.curve_drag;
        let lift = if dragging {
            1.
        } else {
            self.studio.slider_feedback.amount(id).0
        };
        div()
            .id(("slider", id))
            .relative()
            .on_hover(cx.listener(move |s, inside: &bool, _, cx| {
                s.studio.slider_feedback.enter(id, *inside);
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |s, _, w, cx| {
                    if !s.busy {
                        w.focus(&s.focus);
                        s.studio.input = Some((id, String::new()));
                        cx.notify();
                    }
                }),
            )
            .w_full()
            .h(px(24.))
            .flex_shrink_0()
            .cursor_pointer()
            .child(
                canvas(
                    |_, _, _| (),
                    move |b, _, win, _| {
                        a.set(b);
                        let w = f32::from(b.size.width);
                        let at = |x: f32, y: f32| b.origin + point(px(x), px(y));
                        let track = |x, y, width: f32, height: f32, color| {
                            fill(
                                Bounds::new(at(x, y), size(px(width), px(height))),
                                rgb(color),
                            )
                            .corner_radii(px(3_f32.min(width * 0.5).min(height * 0.5)))
                        };
                        if w < 10. {
                            return;
                        }
                        let half = (if theme::METAL { 8. } else { 5. }) + lift;
                        if w < half * 2. { return; }
                        let scale = win.scale_factor();
                        let snap = |x: f32| {
                            ((f32::from(b.origin.x) + x) * scale).round() / scale
                                - f32::from(b.origin.x)
                        };
                        let center = snap(fraction * w).clamp(half, w - half);
                        let zero = snap(neutral * w).clamp(1., w - 1.);
                        win.paint_quad(track(0., 9., w, 6., t.line));
                        if (center - zero).abs() > 1. {
                            win.paint_quad(track(
                                center.min(zero),
                                9.,
                                (center - zero).abs(),
                                6.,
                                t.accent,
                            ));
                        }
                        win.paint_quad(track(zero - 1., 5., 2., 14., t.muted));
                        if theme::METAL {
                            let disk = |r: f32, y: f32, c| fill(
                                Bounds::new(at(center-r, y-r), size(px(2.*r), px(2.*r))),
                                rgb(c),
                            ).corner_radii(px(r));
                            win.paint_quad(disk(half, 13., 0x64666a));
                            win.paint_quad(disk(half-0.5, 12., 0xfafbfc));
                            win.paint_quad(disk(half-1.5, 12.5, 0xbfc2c6));
                            win.paint_quad(disk(half-3., 11., 0xe0e2e5));
                            return;
                        }
                        win.paint_quad(track(
                            center - half,
                            1. - lift,
                            2. * half,
                            22. + 2. * lift,
                            t.panel,
                        ));
                        win.paint_quad(track(
                            center - half + 1.5,
                            2. - lift,
                            2. * half - 3.,
                            20. + 2. * lift,
                            t.accent,
                        ));
                    },
                )
                .size_full(),
            )
            .when(dragging, |d| {
                let label = match id {
                    0 => format!("{:.2} EV", value as f32 / 100.),
                    1..=5 => format!("{value}%"),
                    100.. => format!("{}", value as f64 / 1000.),
                    _ => value.to_string(),
                };
                d.child(
                    div()
                        .absolute()
                        .left(relative(fraction))
                        .top(px(-25.))
                        .child(deferred(
                            div()
                                .relative()
                                .left(px(-33.))
                                .w(px(66.))
                                .py_1()
                                .rounded(px(shape::SMALL))
                                .shadow(t.depth(false))
                                .bg(rgb(t.accent))
                                .text_color(rgb(t.on_accent))
                                .text_xs()
                                .text_center()
                                .child(label),
                        )),
                )
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, ev: &MouseDownEvent, _, cx| {
                    if s.busy {
                        return;
                    }
                    s.studio.input = None;
                    s.studio.curve_drag = false;
                    s.studio.drag = Some((id, area.get()));
                    cx.notify();
                    s.adjust_drag(ev.position, ev.click_count == 2, cx)
                }),
            )
    }
}

fn parse_number(id: usize, text: &str, lo: i32, hi: i32) -> Option<i32> {
    let v = text.trim_end_matches('%').parse::<f64>().ok()?;
    if !v.is_finite() {
        return None;
    }
    Some(
        ((v * if id == 0 {
            100.
        } else if id >= 100 {
            1000.
        } else {
            1.
        })
        .round() as i32)
            .clamp(lo, hi),
    )
}

impl Gallery {
    pub fn number_box(&self, i: usize, label: String, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.theme;
        let input = self.studio.input.as_ref().filter(|v| v.0 == i);
        div()
            .id(("number", i))
            .w(px(51.))
            .rounded_lg()
            .text_center()
            .text_xs()
            .cursor_text()
            .bg(t.enamel(t.button, false))
            .p(px(1.))
            .border_1()
            .border_color(rgb(if input.is_some() { t.accent } else { t.line }))
             .child(div().rounded(px(6.)).py(px(3.)).bg(t.numeric())
                .child(input.map(|v| format!("{}│", v.1)).unwrap_or(label)))
            .on_click(cx.listener(move |s, _, window, cx| {
                if !s.busy {
                    window.focus(&s.focus);
                    s.studio.input = Some((i, String::new()));
                    cx.notify()
                }
            }))
    }
    pub fn number_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some((id, mut text)) = self.studio.input.take() else {
            return false;
        };
        match key {
            "escape" => {}
            "enter" | "return" => {
                let (lo, hi, _, old) = self.range(id);
                if let Some(v) = parse_number(id, &text, lo, hi) {
                    if v != old {
                        self.set_value(id, v);
                        self.studio.drag = Some((id, Bounds::default()));
                        self.end_drag(cx);
                    }
                } else if !text.is_empty() {
                    self.msg = "请输入有效数字".into()
                }
            }
            _ => {
                match key {
                    "backspace" => {
                        text.pop();
                    }
                    "-" if text.is_empty() && self.range(id).0 < 0 => text.push('-'),
                    "." if !text.contains('.') && (id == 0 || id >= 100) => text.push('.'),
                    _ if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() && text.len() < 9 => {
                        text.push_str(key)
                    }
                    _ => {}
                }
                self.studio.input = Some((id, text))
            }
        }
        cx.notify();
        true
    }
}
#[core::prelude::v1::test]
fn numeric_limits() {
    assert_eq!(parse_number(0, "-1.25", -400, 400), Some(-125));
    assert_eq!(parse_number(2, "205", 0, 200), Some(200));
    assert_eq!(parse_number(100, "-0.125", -1000, 1000), Some(-125));
    assert_eq!(parse_number(0, "NaN", -400, 400), None);
}
