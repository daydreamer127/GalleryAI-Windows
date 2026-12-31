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

// Normalized cubic (0,1), (.28,1), (.52,1), (.76,.76).
// Its first three controls are collinear (zero initial curvature).
// Reflection and reversal across the diagonal preserve signed curvature.
fn half(t: f32) -> (f32, f32) {
    (t * (0.84 + t * (-0.12 + 0.04 * t)), 1. - 0.24 * t * t * t)
}
fn corner(t: f32) -> (f32, f32) {
    if t <= 1. {
        half(t)
    } else {
        let (x, y) = half(2. - t);
        (y, x)
    }
}

type Segment = (f32, f32, f32, f32);
pub fn arc() -> &'static [Segment; 8] {
    // GPUI's native analytic AA primitive is quadratic. Interpolate at
    // endpoints and midpoint instead of flattening the cubic to straight lines.
    static ARC: std::sync::OnceLock<[Segment; 8]> = std::sync::OnceLock::new();
    ARC.get_or_init(|| {
        std::array::from_fn(|i| {
            let t = i as f32 / 4.;
            let (x, y) = corner(t);
            let (u, v) = corner(t + 0.25);
            let (a, b) = corner(t + 0.125);
            (
                u,
                v,
                (2. * a - 0.5 * (x + u)).min(1.),
                (2. * b - 0.5 * (y + v)).min(1.),
            )
        })
    })
}

#[test]
fn curvature_matches_line_and_mirror() {
    let derivative = |t: f32| {
        let (x, y) = half(t);
        let (a, b) = half(t - 0.01);
        let (c, d) = half(t + 0.01);
        (
            (c - a) / 0.02,
            (d - b) / 0.02,
            (c - 2. * x + a) / 0.0001,
            (d - 2. * y + b) / 0.0001,
        )
    };
    let k = |(x, y, xx, yy): (f32, f32, f32, f32)| (x * yy - y * xx) / (x * x + y * y).powf(1.5);
    assert!(k(derivative(0.)).abs() < 0.002);
    let (x, y, xx, yy) = derivative(1.);
    assert!((x + y).abs() < 0.0001);
    assert!((k((x, y, xx, yy)) - k((-y, -x, yy, xx))).abs() < 0.0001);
}

#[test]
fn analytic_path_tracks_design_at_300_percent() {
    let (mut x, mut y) = (0., 1.);
    let mut max_error = 0_f32;
    for (i, &(u, v, a, b)) in arc().iter().enumerate() {
        assert!(a <= 1. && b <= 1. && a >= x && b >= v);
        for j in 0..=100 {
            let t = j as f32 / 100.;
            let q = |p, c, n| p * (1. - t) * (1. - t) + 2. * c * t * (1. - t) + n * t * t;
            let (px, py) = corner((i as f32 + t) / 4.);
            max_error = max_error
                .max((q(x, a, u) - px).hypot(q(y, b, v) - py) * LARGE_INCREASED * 1.13 * 3.);
        }
        (x, y) = (u, v);
    }
    println!("max physical pixel error: {max_error}");
    assert!(max_error < 0.04);
    assert_eq!((x, y), (1., 0.));
}
