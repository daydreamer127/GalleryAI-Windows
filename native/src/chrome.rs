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

// One shared monochrome texture, confined to the chrome. No per-frame noise.
fn grain() -> std::sync::Arc<RenderImage> {
    static TEXTURE: std::sync::OnceLock<std::sync::Arc<RenderImage>> = std::sync::OnceLock::new();
    TEXTURE
        .get_or_init(|| {
            let mut seed = 0x735ca27bu32;
            let image = image::RgbaImage::from_fn(768, 768, |_, _| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let c = if seed & 1 == 0 { 255 } else { 0 };
                image::Rgba([c, c, c, 2 + ((seed >> 16) % 9) as u8])
            });
            std::sync::Arc::new(RenderImage::new([image::Frame::new(image)]))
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
            vec![shadow(2., 4., -1., 0x251c4724, 0x00000060)]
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
                img(grain())
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded(px(18.))
                    .object_fit(ObjectFit::Cover),
            )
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

    pub fn selected_fill(self, accent: u32) -> Background {
        rgb(accent).into()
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
