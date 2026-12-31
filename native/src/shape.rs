// Material 3 Expressive shape scale in GPUI logical pixels.
pub const SMALL: f32 = 8.;
pub const MEDIUM: f32 = 12.;
pub const LARGE: f32 = 16.;
pub const LARGE_INCREASED: f32 = 20.;

// The compact and primary actions have different line padding. GPUI clamps
// the nominal round radius to half the shorter side at layout time.
pub fn button(round: bool, primary: bool, pressure: f32) -> f32 {
    let rest = if primary {
        LARGE_INCREASED
    } else if round {
        18.
    } else {
        MEDIUM
    };
    let t = pressure.clamp(0., 1.);
    rest + (SMALL - rest) * t * t * (3. - 2. * t)
}

// Offset the entire contour by one device pixel, including its radius.
pub fn grain_radius(radius: f32, scale: f32, w: f32, h: f32) -> f32 {
    ((radius * scale).min(w.min(h) * 0.5) - 1.).max(0.) / scale
}

#[test]
fn concentric_at_fractional_dpi() {
    for scale in [1., 1.25, 1.5, 1.75, 2.] {
        for (w, h) in [(27., 33.), (117.5, 37.), (62., 32.)] {
            for r in [SMALL, MEDIUM, LARGE, LARGE_INCREASED, 100.] {
                let inner = grain_radius(r, scale, w * scale, h * scale);
                assert!(((r.min(w.min(h) / 2.) - inner) * scale - 1.).abs() < 0.0001);
            }
        }
    }
}

#[test]
fn press_shape_is_continuous_and_bounded() {
    for (round, primary) in [(true, true), (true, false), (false, false)] {
        let mut last = button(round, primary, 0.);
        for i in 1..=100 {
            let next = button(round, primary, i as f32 / 100.);
            assert!((0.0..0.19).contains(&(last - next)));
            last = next;
        }
        assert_eq!(last, SMALL);
    }
}
