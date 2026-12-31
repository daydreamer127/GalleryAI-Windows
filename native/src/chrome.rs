// Small GPUI surfaces only. No framebuffer capture or image filtering.
use crate::shape;
use crate::theme::Theme;

use gpui::*;

fn gradient(angle: f32, start: u32, end: u32) -> Background {
    linear_gradient(
        angle,
        linear_color_stop(rgba(start), 0.0),
        linear_color_stop(rgba(end), 1.0),
    )
}

// Cache a small set of physical-pixel sizes instead of resampling a full-panel bitmap.
fn grain(w: f32, h: f32) -> std::sync::Arc<RenderImage> {
    use std::sync::{Arc, OnceLock};
    const WIDTHS: [u32; 10] = [32, 48, 64, 88, 120, 160, 224, 320, 480, 800];
    const HEIGHTS: [u32; 6] = [24, 36, 48, 64, 96, 160];
    static TILES: [OnceLock<Arc<RenderImage>>; 60] = [const { OnceLock::new() }; 60];
    let bucket = |list: &[u32], size: f32| {
        list.partition_point(|&x| (x as f32) < size)
            .min(list.len() - 1)
    };
    let (i, j) = (bucket(&WIDTHS, w), bucket(&HEIGHTS, h));
    TILES[i * HEIGHTS.len() + j]
        .get_or_init(|| {
            let image = image::RgbaImage::from_fn(WIDTHS[i], HEIGHTS[j], |x, y| {
                let n = crate::metal::sample(x, y);
                let c = if n > 0 { 255 } else { 0 };
                image::Rgba([c, c, c, n.unsigned_abs() as u8])
            });
            Arc::new(RenderImage::new([image::Frame::new(image)]))
        })
        .clone()
}

// A convex fan with analytic quadratic edges avoids a mesh tessellation per frame.
fn satin_path(b: Bounds<Pixels>, radius: f32) -> gpui::Path<Pixels> {
    // A bounded per-UI-thread cache. No image data or per-frame color in keys.
    type Key = [u32; 5];
    type Paths = std::collections::VecDeque<(Key, gpui::Path<Pixels>)>;
    thread_local! {static PATHS: std::cell::RefCell<Paths> = const { std::cell::RefCell::new(Paths::new()) };}
    if radius.fract() != 0. {
        return build_path(b, radius);
    }
    let key = [
        f32::from(b.origin.x),
        f32::from(b.origin.y),
        f32::from(b.size.width),
        f32::from(b.size.height),
        radius,
    ]
    .map(f32::to_bits);
    PATHS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((_, path)) = cache.iter().find(|(k, _)| *k == key) {
            return path.clone();
        }
        let path = build_path(b, radius);
        if cache.len() == 96 {
            cache.pop_front();
        }
        cache.push_back((key, path.clone()));
        path
    })
}

fn build_path(b: Bounds<Pixels>, radius: f32) -> gpui::Path<Pixels> {
    let w = f32::from(b.size.width);
    let h = f32::from(b.size.height);
    let r = (radius * 1.13).min(w.min(h) * 0.5);
    let pt = |x, y| b.origin + point(px(x), px(y));
    let mut path = gpui::Path::new(pt(r, 0.));
    for (x, y, dx, dy) in [
        (w - r, r, 1., 0.),
        (w - r, h - r, 0., 1.),
        (r, h - r, -1., 0.),
        (r, r, 0., -1.),
    ] {
        let pos = |u: f32, v: f32| pt(x + r * (dx * u + dy * v), y + r * (dy * u - dx * v));
        path.line_to(pos(0., 1.));
        for &(u, v, a, b) in shape::arc() {
            path.curve_to(pos(u, v), pos(a, b));
        }
    }
    path
}

impl Theme {
    pub fn depth(self, panel: bool) -> Vec<BoxShadow> {
        let shadow = |y, blur, spread, light, dark| BoxShadow {
            color: rgba(if self.light { light } else { dark }).into(),
            offset: point(px(0.), px(y)),
            blur_radius: px(blur),
            spread_radius: px(spread),
        };
        if panel {
            vec![
                shadow(2., 4., -1., 0x28203f14, 0x00000040),
                shadow(5., 12., -3., 0x28203f19, 0x00000045),
            ]
        } else {
            vec![
                shadow(1., 2., -0.5, 0x291e491f, 0x00000048),
                shadow(3., 6., -2., 0x291e4929, 0x00000069),
            ]
        }
    }

    pub fn backdrop(self, tint: u32) -> Background {
        gradient(145., (self.background << 8) | 255, (tint << 8) | 255)
    }

    pub fn matte(self) -> Div {
        div()
            .relative()
            .rounded(px(shape::LARGE_INCREASED))
            .border_1()
            .border_color(rgb(self.line))
            .shadow(self.depth(true))
            .bg(gradient(
                155.,
                if self.light { 0xffffffff } else { 0x30303aff },
                if self.light { 0xf1f1f8ff } else { 0x20212aff },
            ))
            .child(
                div()
                    .absolute()
                    .left(px(shape::LARGE_INCREASED))
                    .right(px(shape::LARGE_INCREASED))
                    .top_0()
                    .h(px(1.))
                    .bg(rgba(if self.light { 0xffffffdd } else { 0xffffff16 })),
            )
    }

    pub fn enamel(self, base: u32, selected: bool) -> Background {
        let light = if self.light && !selected { 0.45 } else { 0.135 };
        gradient(
            180.,
            (mix(base, 0xffffff, light) << 8) | 255,
            (mix(base, 0, 0.085) << 8) | 255,
        )
    }

    pub fn frost(self, radius: f32, face: Option<Background>) -> Div {
        // Switches keep the native capsule. Buttons draw an analytic path.
        // Leave the antialiased silhouette clear of the noise texture.
        div().absolute().inset_0().child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let scale = window.scale_factor();
                    let w = f32::from(bounds.size.width) * scale;
                    let h = f32::from(bounds.size.height) * scale;
                    if w < 4. || h < 4. {
                        return;
                    }
                    if let Some(color) = face {
                        window.paint_path(satin_path(bounds, radius), color);
                    }
                    let pad = px(1.0 / scale);
                    let inner = Bounds::new(
                        bounds.origin + point(pad, pad),
                        bounds.size - size(pad * 2., pad * 2.),
                    );
                    let r = shape::grain_radius(radius, scale, w, h);
                    // Keep the specular edge inside the silhouette, aligned to the pixel grid.
                    let inset = px((r * 1.14).min(f32::from(inner.size.width) * 0.5));
                    if inner.size.width > inset * 2. {
                        let y = px((f32::from(inner.origin.y) * scale).round() / scale);
                        window.paint_quad(fill(
                            Bounds::new(
                                point(inner.origin.x + inset, y),
                                size(inner.size.width - inset * 2., pad),
                            ),
                            rgba(if self.light { 0xffffff38 } else { 0xffffff1c }),
                        ));
                    }
                    let _ = window.paint_image(inner, Corners::all(px(r)), grain(w, h), 0, false);
                },
            )
            .size_full(),
        )
    }

    pub fn mark(self) -> Div {
        div()
            .size(px(30.))
            .flex_shrink_0()
            .rounded_lg()
            .bg(gradient(140., 0xd5bcffff, 0x7551caff))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .size(px(shape::LARGE_INCREASED))
                    .rounded_full()
                    .border_2()
                    .border_color(rgba(0xffffffed))
                    .child(
                        div()
                            .mt(px(3.))
                            .ml(px(3.))
                            .size(px(5.))
                            .rounded_full()
                            .bg(rgb(0xffffff)),
                    ),
            )
    }
}

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let channel = |n: u32| {
        let x = ((a >> n) & 255) as f32;
        let y = ((b >> n) & 255) as f32;
        ((x + (y - x) * t).round() as u32) << n
    };
    channel(16) | channel(8) | channel(0)
}

pub fn ui_font(cx: &App) -> Font {
    let installed = cx.text_system().all_font_names();
    let has = |name: &str| installed.iter().any(|s| s.eq_ignore_ascii_case(name));
    let mut face = font(if has("Segoe UI Variable Text") {
        "Segoe UI Variable Text"
    } else {
        "Segoe UI"
    });
    // Windows GPUI shapes the original OpenType outlines through DirectWrite.
    face.features = FontFeatures(std::sync::Arc::new(vec![
        ("kern".into(), 1),
        ("tnum".into(), 1),
        ("liga".into(), 1),
    ]));
    face.fallbacks = Some(FontFallbacks::from_fonts(
        [
            "MiSans",
            "HarmonyOS Sans SC",
            "Source Han Sans SC",
            "Noto Sans CJK SC",
            "Microsoft YaHei UI",
            "DengXian",
            "Microsoft YaHei",
            "Segoe UI Symbol",
            "Segoe UI Emoji",
        ]
        .into_iter()
        .filter(|s| has(s))
        .map(String::from)
        .collect(),
    ));
    face
}
