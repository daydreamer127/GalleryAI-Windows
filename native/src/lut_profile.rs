// Measure the editor's actual transform on a neutral ramp and six hue spokes.
use crate::color::{Grid, de00, lab};
type Pixel = [f32; 3];
fn light([r, g, b]: Pixel) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
fn chroma([r, g, b]: Pixel) -> f32 {
    r.max(g).max(b) - r.min(g).min(b)
}
const SPOKES: [Pixel; 6] = [
    [1., 0., 0.],
    [1., 1., 0.],
    [0., 1., 0.],
    [0., 1., 1.],
    [0., 0., 1.],
    [1., 0., 1.],
];
#[derive(Default)]
pub struct Profile {
    pub warmth: f32,
    pub tint: f32,
    pub saturation: f32,
    pub contrast: f32,
    pub shadow: f32,
    pub skin: f32,
    pub mono: bool,
    pub neutral: bool,
    pub limit: f32,
    pub hues: [f32; 6],
}
impl Profile {
    pub fn probe(grid: &Grid) -> Option<Self> {
        let apply = |v| grid.grade(v, 1., false);
        let mut p = Self::default();
        let mut risk = 0f32;
        let mut previous = 0.;
        for i in 0..=32 {
            let t = i as f32 / 32.;
            let q = apply([t; 3]);
            let l = light(q);
            if !l.is_finite() || i > 0 && l + 0.02 < previous {
                return None;
            }
            previous = l;
            p.warmth += (q[0] - q[2]) / 33.;
            p.tint += (q[1] - 0.5 * (q[0] + q[2])) / 33.;
            risk = risk.max(chroma(q)).max((l - t).abs());
        }
        p.shadow = light(apply([0.125; 3])) - 0.125;
        p.contrast = light(apply([0.875; 3])) - p.shadow - 0.875;
        if p.contrast < -0.65 {
            return None;
        }
        let mut max_c = 0f32;
        for (i, h) in SPOKES.iter().enumerate() {
            for base in [0.05, 0.25, 0.45] {
                let input = h.map(|x| base + 0.5 * x);
                let q = apply(input);
                let c = chroma(q);
                max_c = max_c.max(c);
                p.saturation += (c - 0.5) / 18.;
                p.hues[i] += de00(lab(input), lab(q)) / 300.;
                risk = risk.max(p.hues[i]);
            }
        }
        for v in [[0.39, 0.24, 0.18], [0.68, 0.44, 0.33], [0.90, 0.73, 0.62]] {
            p.skin += de00(lab(v), lab(apply(v))) / 3.;
        }
        p.mono = max_c < 0.025;
        p.neutral = risk < 0.015;
        p.limit = (1. / (1. + 3. * risk)).clamp(0.15, 1.);
        Some(p)
    }
    pub fn description(&self) -> &'static str {
        if self.mono {
            "黑白"
        } else if self.neutral {
            "自然"
        } else if self.warmth.abs() > 0.035 {
            if self.warmth > 0. { "暖调" } else { "冷调" }
        } else if self.contrast > 0.04 {
            "高反差"
        } else if self.saturation > 0.03 {
            "鲜明"
        } else {
            "柔和"
        }
    }
}
pub struct Scene {
    pub id: &'static str,
    pub name: &'static str,
    pub clipped: bool,
    pub saturated: bool,
    pub hue: usize,
    pub contrast: f32,
    pub mean: f32,
    mono: bool,
}
impl Scene {
    pub fn analyze(pixels: &[Pixel], w: usize, faces: usize, area: f32) -> Self {
        let mut hist = [0f32; 6];
        let n = pixels.len().max(1) as f32;
        let (mut mean, mut sq, mut ends, mut color, mut vivid, mut edges) =
            (0., 0., 0., 0., 0., 0.);
        for (i, &v) in pixels.iter().enumerate() {
            let l = light(v);
            mean += l;
            sq += l * l;
            if !(0.02..0.98).contains(&l) {
                ends += 1.;
            }
            let c = chroma(v);
            color += c;
            if c > 0.8 {
                vivid += 1.;
            }
            if i >= w && w > 0 {
                edges += (l - light(pixels[i - w])).abs();
            }
            let [r, g, b] = v;
            let angle = (1.73205 * (g - b)).atan2(2. * r - g - b);
            hist[((angle * 3. / std::f32::consts::PI).round() as i32).rem_euclid(6) as usize] += c;
        }
        mean /= n;
        let contrast = (sq / n - mean * mean).max(0.).sqrt();
        let hue = (0..6).max_by(|&a, &b| hist[a].total_cmp(&hist[b])).unwrap();
        let (id, name) = if faces > 0 && area > 0.008 {
            ("PORTRAIT", "人像")
        } else if faces > 0 {
            ("STREET", "街拍")
        } else if contrast < 0.09 && edges / n < 0.03 {
            ("MINIMAL", "极简")
        } else if color / n > 0.1 && (2..=4).contains(&hue) {
            ("LANDSCAPE", "风光")
        } else if edges / n > 0.11 {
            ("ARCHITECTURE", "建筑")
        } else {
            ("GENERAL", "通用")
        };
        Self {
            id,
            name,
            clipped: ends / n > 0.04,
            saturated: vivid / n > 0.12,
            mono: color / n < 0.012,
            hue,
            contrast,
            mean,
        }
    }
    pub fn accepts(&self, p: &Profile) -> bool {
        (!self.mono || p.mono || p.warmth.abs() + p.tint.abs() < 0.025)
            && (!self.clipped || p.contrast < 0.12)
            && (!self.saturated || p.saturation < 0.18)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scene_features_distinguish_faces_and_clipped_neutrals() {
        let portrait = Scene::analyze(&[[0.7, 0.45, 0.25]; 16], 4, 1, 0.2);
        assert_eq!(portrait.id, "PORTRAIT");
        let snow = Scene::analyze(&[[1.; 3]; 16], 4, 0, 0.);
        assert!(snow.mono && snow.clipped);
        assert!(!snow.accepts(&Profile {
            warmth: 0.2,
            ..Default::default()
        }));
        assert!(snow.accepts(&Profile::default()));
    }
}
