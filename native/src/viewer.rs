use super::*;
use std::{cell::Cell, rc::Rc};
#[derive(Clone, Copy, Default)]
struct Frame {
    center: Point<Pixels>,
    width: f32,
    height: f32,
    fit: f32,
}
#[derive(Default)]
pub struct View {
    frame: Rc<Cell<Frame>>,
    pan: Point<Pixels>,
    drag: Option<Point<Pixels>>,
    zoom: Option<f32>,
    pub grid: bool,
}
impl View {
    pub fn reset(&mut self) {
        self.pan = Default::default();
        self.zoom = None;
        self.drag = None
    }
    pub fn actual(&mut self) {
        self.reset();
        self.zoom = Some(1.)
    }
    pub fn active(&self) -> bool {
        self.zoom == Some(1.)
    }
    fn wheel(&mut self, event: &ScrollWheelEvent) {
        let f = self.frame.get();
        if f.fit <= 0. {
            return;
        }
        let by = f32::from(event.delta.pixel_delta(px(28.)).y);
        if by == 0. {
            return;
        }
        let old = self.zoom.unwrap_or(f.fit);
        let new = (old * 1.2f32.powf((by / 28.).clamp(-3., 3.)))
            .clamp(f.fit.min(1.) * 0.25, f.fit.max(1.) * 16.);
        let d = event.position - f.center;
        self.pan = d - (d - self.pan) * (new / old);
        self.zoom = Some(new);
        self.limit();
    }
    fn limit(&mut self) {
        let f = self.frame.get();
        let x = px(f.width * 0.5);
        let y = px(f.height * 0.5);
        self.pan.x = self.pan.x.clamp(-x, x);
        self.pan.y = self.pan.y.clamp(-y, y);
    }
}
impl Gallery {
    pub fn surface(
        &self,
        im: std::sync::Arc<RenderImage>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let view = &self.view;
        let grid = view.grid;
        let frame = view.frame.clone();
        let zoom = view.zoom;
        let pan = view.pan;
        div()
            .size_full()
            .overflow_hidden()
            .cursor(CursorStyle::OpenHand)
            .on_scroll_wheel(cx.listener(|s, event: &ScrollWheelEvent, _, cx| {
                s.view.wheel(event);
                cx.notify()
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, event: &MouseDownEvent, w, cx| {
                    w.focus(&s.focus);
                    if event.click_count == 2 {
                        s.view.reset()
                    } else {
                        s.view.drag = Some(event.position)
                    }
                    cx.notify()
                }),
            )
            .on_mouse_move(cx.listener(|s, event: &MouseMoveEvent, _, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    s.view.drag = None;
                    return;
                }
                if let Some(prev) = s.view.drag {
                    s.view.pan += event.position - prev;
                    s.view.drag = Some(event.position);
                    s.view.limit();
                    cx.notify()
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, _, _, _| s.view.drag = None),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, _, _, _| s.view.drag = None),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let dim = im.size(0);
                        let w = dim.width.0 as f32 / window.scale_factor();
                        let h = dim.height.0 as f32 / window.scale_factor();
                        let fit = (f32::from(bounds.size.width) / w)
                            .min(f32::from(bounds.size.height) / h);
                        let scale = zoom.unwrap_or(fit);
                        let (width, height) = (w * scale, h * scale);
                        let center = bounds.center();
                        frame.set(Frame {
                            center,
                            width,
                            height,
                            fit,
                        });
                        let offset = point(
                            pan.x.clamp(px(-width / 2.), px(width / 2.)),
                            pan.y.clamp(px(-height / 2.), px(height / 2.)),
                        );
                        let origin = center + offset - point(px(width / 2.), px(height / 2.));
                        let area = Bounds::new(origin, size(px(width), px(height)));
                        let _ = window.paint_image(area, Default::default(), im, 0, false);
                        if grid {
                            for t in [1. / 3., 2. / 3.] {
                                for (thick, color) in [(2., 0x00000066), (1., 0xffffffbb)] {
                                    let line = px(thick / window.scale_factor());
                                    let x = origin.x + px(width * t) - line * 0.5;
                                    let y = origin.y + px(height * t) - line * 0.5;
                                    window.paint_quad(fill(
                                        Bounds::new(point(x, origin.y), size(line, px(height))),
                                        rgba(color),
                                    ));
                                    window.paint_quad(fill(
                                        Bounds::new(point(origin.x, y), size(px(width), line)),
                                        rgba(color),
                                    ));
                                }
                            }
                        }
                    },
                )
                .size_full(),
            )
    }
    pub fn navigate(&mut self, forward: bool, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let next = match self.visible.iter().position(|i| *i == self.index) {
            Some(i) if forward => self.visible.get(i + 1),
            Some(i) => i.checked_sub(1).and_then(|k| self.visible.get(k)),
            None if forward => self.visible.first(),
            None => self.visible.last(),
        };
        if let Some(&i) = next {
            self.index = i;
            self.load(cx)
        }
    }
    pub fn analyze_crop(&mut self, cx: &mut Context<Self>) {
        if self.analysis.is_some() || self.analyzing || !self.cropping || self.result.is_some() {
            return;
        }
        let Some(pic) = self.preview.clone() else {
            return;
        };
        self.analyzing = true;
        let generation = self.generation;
        let models = self.lib.models.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let (w, h) = (pic.size(0).width.0 as u32, pic.size(0).height.0 as u32);
                    let long = w.max(h);
                    let dim =
                        |a: u32| ((a as u64 * long.min(400) as u64 / long as u64) as u32).max(1);
                    let (sw, sh) = (dim(w), dim(h));
                    let bytes = pic.as_bytes(0)?;
                    let proxy = image::RgbImage::from_fn(sw, sh, |x, y| {
                        let k = 4
                            * ((y as usize * h as usize / sh as usize) * w as usize
                                + x as usize * w as usize / sw as usize);
                        image::Rgb([bytes[k + 2], bytes[k + 1], bytes[k]])
                    });
                    let mut messages = vec![];
                    let mut subject = None;
                    for (i, path) in models.iter().enumerate() {
                        if let Some(path) = path {
                            match intelligence::model(
                                path,
                                if i == 0 { "nima" } else { "subject" },
                                &proxy,
                            ) {
                                Ok(v) if i == 0 => messages.push(format!(
                                    "NIMA {:.2} / 10",
                                    v.parse::<f32>().unwrap_or_default()
                                )),
                                Ok(v) => {
                                    let nums = v
                                        .split_whitespace()
                                        .filter_map(|x| x.parse::<f32>().ok())
                                        .collect::<Vec<_>>();
                                    if nums.len() == 2 {
                                        subject = Some((nums[0], nums[1]));
                                        messages.push("U²-Net 主体已定位".into())
                                    } else {
                                        messages.push("无明显主体".into())
                                    }
                                }
                                Err(e) => messages.push(e),
                            }
                        }
                    }
                    Some(composition::Analysis::with_subject(
                        proxy,
                        subject,
                        messages.join(" · "),
                    ))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                if s.generation == generation {
                    s.analysis = result;
                    s.analyzing = false;
                    cx.notify()
                }
            });
        })
        .detach()
    }
}
