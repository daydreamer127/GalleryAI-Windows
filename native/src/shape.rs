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

// Tangent intersections at x = 0, .4, 2^(-1/2.5), mirrored about x=y.
// GPUI's path shader evaluates each quadratic's implicit distance per pixel.
pub const ARC: [(f32, f32, f32, f32); 4] = [
    (0.4, 0.958223, 0.245102, 1.),
    (0.7578583, 0.7578583, 0.615658, 0.900059),
    (0.958223, 0.4, 0.900059, 0.615658),
    (1., 0., 1., 0.245102),
];

#[test]
fn arc_has_tangent_joins_and_tracks_superellipse() {
    let (mut x, mut y) = (0., 1.);
    let mut tangent = (1., 0.);
    for (u, v, a, b) in ARC {
        let cross: f32 = (a - x) * tangent.1 - (b - y) * tangent.0;
        assert!(cross.abs() < 0.00001);
        for i in 0..=100 {
            let t = i as f32 / 100.;
            let q = |p, c, n| p * (1. - t) * (1. - t) + 2. * c * t * (1. - t) + n * t * t;
            let err = (q(x, a, u).powf(2.5) + q(y, b, v).powf(2.5)).powf(0.4) - 1.;
            assert!(err.abs() < 0.004, "{err}");
        }
        tangent = (u - a, v - b);
        (x, y) = (u, v);
    }
    assert_eq!((x, y), (1., 0.));
}
