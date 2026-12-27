pub const BANDS: [&str; 8] = ["红", "橙", "黄", "绿", "青", "蓝", "紫", "洋红"];
pub const ID: [i32; 5] = [0, 25, 50, 75, 100];
#[derive(Clone)]
pub struct Grade {
    pub curves: [[i32; 5]; 4],
    pub hsl: [[i32; 3]; 8],
    pub channel: usize,
    pub band: usize,
}
impl Default for Grade {
    fn default() -> Self {
        Self {
            curves: [ID; 4],
            hsl: [[0; 3]; 8],
            channel: 0,
            band: 0,
        }
    }
}
pub fn curve(points: [i32; 5], v: f32) -> f32 {
    if points == ID {
        return v;
    }
    let t = v.clamp(0., 1.) * 4.;
    let i = (t as usize).min(3);
    (points[i] as f32 + (points[i + 1] - points[i]) as f32 * (t - i as f32)) * 0.01
}
impl Grade {
    pub fn active(&self) -> bool {
        self.curves != [ID; 4] || self.hsl != [[0; 3]; 8]
    }
    pub fn apply(&self, rgb: [f32; 3]) -> [f32; 3] {
        let base =
            std::array::from_fn(|i| curve(self.curves[i + 1], curve(self.curves[0], rgb[i])));
        if self.hsl == [[0; 3]; 8] {
            return base;
        }
        if !base.iter().all(|v| v.is_finite()) {
            return base;
        }
        let [r, g, b] = base.map(|v| v.clamp(0., 1.));
        let top = r.max(g).max(b);
        let bot = r.min(g).min(b);
        let d = top - bot;
        if d < 1e-6 {
            return base;
        }
        let h = (if top == r {
            (g - b) / d
        } else if top == g {
            2. + (b - r) / d
        } else {
            4. + (r - g) / d
        } * 60.)
            .rem_euclid(360.);
        let centers = [0., 30., 60., 120., 180., 240., 270., 315., 360.];
        let i = (centers.partition_point(|x| *x <= h) - 1).min(7);
        let u = (h - centers[i]) / (centers[i + 1] - centers[i]);
        let w = u * u * (3. - 2. * u);
        let param =
            |k: usize| self.hsl[i][k] as f32 * (1. - w) + self.hsl[(i + 1) % 8][k] as f32 * w;
        let l = (top + bot) * 0.5;
        let s = d / (1. - (2. * l - 1.).abs()).max(1e-6);
        let l = (l + param(2) * 0.005 * d).clamp(0., 1.);
        let s = (s * (1. + param(1) * 0.01)).clamp(0., 1.);
        let h = (h + param(0)).rem_euclid(360.) / 60.;
        let c = (1. - (2. * l - 1.).abs()) * s;
        let x = c * (1. - (h.rem_euclid(2.) - 1.).abs());
        match h as u32 {
            0 => [c, x, 0.],
            1 => [x, c, 0.],
            2 => [0., c, x],
            3 => [0., x, c],
            4 => [x, 0., c],
            _ => [c, 0., x],
        }
        .map(|v| v + l - c * 0.5)
    }
}
#[test]
fn independent_channels() {
    let mut g = Grade::default();
    assert_eq!(g.apply([0.5; 3]), [0.5; 3]);
    g.curves[1][2] = 75;
    assert_eq!(g.apply([0.5; 3]), [0.75, 0.5, 0.5]);
}
#[test]
fn red_wrap_and_neutrals() {
    let mut g = Grade::default();
    g.hsl[0] = [60, 0, 0];
    assert_eq!(g.apply([1., 0., 0.]), [1., 1., 0.]);
    assert_eq!(g.apply([0.4; 3]), [0.4; 3]);
    assert!(g.apply([1., 0., 0.001])[1] > 0.99);
    g.hsl[5][1] = -100;
    assert_eq!(g.apply([0., 0., 1.]), [0.5; 3]);
}
#[test]
fn all_hue_centers() {
    let colors = [
        [1., 0., 0.],
        [1., 0.5, 0.],
        [1., 1., 0.],
        [0., 1., 0.],
        [0., 1., 1.],
        [0., 0., 1.],
        [0.5, 0., 1.],
        [1., 0., 0.75],
    ];
    for (i, &color) in colors.iter().enumerate() {
        let mut g = Grade::default();
        g.hsl[i][1] = -100;
        assert_eq!(g.apply(color), [0.5; 3]);
        assert_eq!(g.apply(colors[(i + 1) % 8]), colors[(i + 1) % 8]);
        g.hsl[i] = [0, 0, 100];
        assert_eq!(g.apply(color), [1.; 3]);
    }
}
