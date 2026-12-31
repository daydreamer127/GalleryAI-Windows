// Logical pixels. Keep the old narrow layout up to 960 and full sizing from 1120.
pub fn density(width: f32) -> f32 {
    ((width - 960.) / 160.).clamp(0., 1.)
}

pub fn rails(width: f32, [left, right]: [f32; 2]) -> (f32, f32) {
    let t = density(width);
    let lw = if left > 0. {
        left.min(width * 0.27)
    } else {
        180. + ((width * 0.194).clamp(222., 310.) - 180.) * t
    };
    let rw = if right > 0. {
        right.clamp(260., (width * 0.34).max(260.))
    } else {
        266. + ((width * 0.255).clamp(310., 390.) - 266.) * t
    };
    (lw, rw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_endpoints_and_overrides() {
        assert_eq!(rails(920., [0.; 2]), (180., 266.));
        assert_eq!(rails(1040., [0.; 2]), (201., 288.));
        assert_eq!(rails(1120., [0.; 2]), (222., 310.));
        assert_eq!(rails(2048., [0.; 2]), (310., 390.));
        assert_eq!(rails(1120., [240., 300.]), (240., 300.));
    }

    #[test]
    fn no_sidebar_or_canvas_jump_at_fractional_widths() {
        for saved in [[0., 0.], [240., 0.], [0., 330.], [430., 430.]] {
            let mut prev = rails(920., saved);
            for step in 1..=12000 {
                let w = 920. + step as f32 * 0.25;
                let next = rails(w, saved);
                let dl = next.0 - prev.0;
                let dr = next.1 - prev.1;
                assert!(dl >= 0. && dr >= 0. && dl + dr < 0.25, "{w} {saved:?}");
                prev = next;
            }
        }
    }
}
