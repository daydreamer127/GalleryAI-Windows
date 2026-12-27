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
        gradient(
            142.,
            if self.light { 0xe1e5fbff } else { 0x1d2036ff },
            (tint << 8) | 0xff,
        )
    }

    pub fn glass(self) -> Div {
        let (start, end, rim, shadow) = if self.light {
            (0xffffffed, 0xf5f6ffae, 0xffffffff, 0x23265214)
        } else {
            (0x373b53bc, 0x1c1e30cb, 0xe1e6ff31, 0x03051533)
        };
        div()
            .relative()
            .rounded_2xl()
            .border_1()
            .border_color(rgba(rim))
            .bg(gradient(164., start, end))
            .shadow(vec![BoxShadow {
                color: rgba(shadow).into(),
                offset: point(px(0.), px(3.)),
                blur_radius: px(10.),
                spread_radius: px(-2.),
            }])
            .child(
                div()
                    .absolute()
                    .left(px(16.))
                    .right(px(16.))
                    .top_0()
                    .h(px(1.))
                    .bg(gradient(
                        90.,
                        if self.light { 0xffffffff } else { 0xffffff52 },
                        0xffffff00,
                    )),
            )
    }

    pub fn selected_fill(self, accent: u32) -> Background {
        gradient(155., (self.highlight() << 8) | 0xff, (accent << 8) | 0xff)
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
                    .bg(gradient(135., 0xffffff55, 0x25247844))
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
