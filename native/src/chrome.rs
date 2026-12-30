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

impl Theme {
    pub fn backdrop(self, tint: u32) -> Background {
        gradient(145., (self.background << 8) | 255, (tint << 8) | 255)
    }

    pub fn matte(self) -> Div {
        div()
            .rounded_2xl()
            .border_1()
            .border_color(rgb(self.line))
            .bg(gradient(
                140.,
                (self.panel << 8) | 255,
                if self.light { 0xf6f6faff } else { 0x222227ff },
            ))
    }

    pub fn selected_fill(self, accent: u32) -> Background {
        rgb(accent).into()
    }

    pub fn mark(self) -> Div {
        div()
            .size(px(30.))
            .flex_shrink_0()
            .rounded_lg()
            .bg(gradient(140., 0x989cffff, 0x454ab9ff))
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
