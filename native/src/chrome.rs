// Small GPUI surfaces only. No framebuffer capture or image filtering.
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
            let mut seed = 0x735ca27bu32;
            let mut noise = || {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                (seed >> 24) as i32
            };
            // Centered triangular noise: sparse glints and pits, no large blotches.
            let image = image::RgbaImage::from_fn(WIDTHS[i], HEIGHTS[j], |_, _| {
                let n = noise() - noise();
                let c = if n > 0 { 255 } else { 0 };
                image::Rgba([c, c, c, ((n.abs() * 19 + 127) / 255) as u8])
            });
            Arc::new(RenderImage::new([image::Frame::new(image)]))
        })
        .clone()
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
                shadow(3., 6., -2., 0x291e4936, 0x00000088),
            ]
        }
    }

    pub fn backdrop(self, tint: u32) -> Background {
        gradient(145., (self.background << 8) | 255, (tint << 8) | 255)
    }

    pub fn matte(self) -> Div {
        div()
            .relative()
            .rounded(px(19.))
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
                    .left(px(17.))
                    .right(px(17.))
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

    pub fn frost(self, pill: bool) -> Div {
        // Let the native analytic quad own the silhouette. The grain stops one
        // physical pixel inside it, so the rounded edge is anti-aliased once.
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
                    let pad = px(1.0 / scale);
                    let inner = Bounds::new(
                        bounds.origin + point(pad, pad),
                        bounds.size - size(pad * 2., pad * 2.),
                    );
                    let r = if pill {
                        w.min(h) * 0.5
                    } else {
                        (12. * scale).min(w.min(h) * 0.5)
                    };
                    let _ = window.paint_image(
                        inner,
                        Corners::all(px((r - 1.) / scale)),
                        grain(w, h),
                        0,
                        false,
                    );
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
                    .size(px(19.))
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
