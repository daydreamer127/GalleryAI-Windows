// GalleryAI cc55bc5 LutProfiler / ScenePresets (MIT, see lut/LICENSE).
use crate::color::{Grid, de00, lab};
type Pixel = [f32; 3];
fn chroma([r, g, b]: Pixel) -> f32 {
    r.max(g).max(b) - r.min(g).min(b)
}
fn y([r, g, b]: Pixel) -> f32 {
    r * 0.299 + g * 0.587 + b * 0.114
}
fn sat(p: Pixel) -> f32 {
    chroma(p) / p[0].max(p[1]).max(p[2]).max(1e-6)
}

#[derive(Default, Debug)]
pub struct Profile {
    pub warmth: f32,
    pub tint: f32,
    pub saturation: f32,
    pub contrast: f32,
    pub shadow: f32,
    pub highlight: f32,
    pub skin: f32,
    pub mono: bool,
    pub neutral: bool,
    pub limit: f32,
    pub hues: [f32; 6],
}
impl Profile {
    pub fn probe(grid: &Grid) -> Option<Self> {
        let mut p = Self::default();
        let mut cast = 0.;
        let mut gray = [0.; 17];
        for (i, v) in gray.iter_mut().enumerate() {
            let q = grid.grade([i as f32 / 16.; 3], 1., false);
            *v = q.iter().sum::<f32>() / 3.;
            cast += chroma(q);
        }
        let at = |t: f32| {
            let x = t * 16.;
            let i = x as usize;
            gray[i] + (gray[i + 1] - gray[i]) * x.fract()
        };
        p.contrast = (at(0.85) - at(0.15)) / 0.7 - 1.;
        p.shadow = (at(0.05) + at(0.125) + at(0.2) - 0.375) / 3.;
        p.highlight = (at(0.85) + at(0.95) - 1.8) / 2.;
        if p.contrast > 1.2
            || p.contrast < -0.98
            || p.shadow < -0.28
            || (at(0.95) > 0.995 && at(0.85) > 0.985)
        {
            return None;
        }
        p.neutral = cast / 17. < 0.02;
        let hues = [
            [0.85, 0.2, 0.1],
            [0.1, 0.8, 0.2],
            [0.2, 0.25, 0.85],
            [0.85, 0.8, 0.15],
            [0.8, 0.15, 0.7],
            [0.15, 0.75, 0.8],
        ];
        let mut input = 0.;
        let mut output = 0.;
        let mut n = 0.;
        for (i, c) in hues
            .into_iter()
            .flat_map(|c| [c, c.map(|v| v * 0.55 + 0.22)])
            .chain([
                [0.3, 0.5, 0.22],
                [0.45, 0.62, 0.85],
                [0.92, 0.45, 0.2],
                [0.2, 0.45, 0.55],
                [0.76, 0.58, 0.48],
                [0.55, 0.55, 0.52],
            ])
            .enumerate()
        {
            let q = grid.grade(c, 1., false);
            if !q.iter().all(|v| v.is_finite() && v.abs() < 32.) {
                return None;
            }
            p.warmth += (q[0] - q[2] - c[0] + c[2]) / 18.;
            p.tint += (q[1] - c[1] - (q[0] + q[2] - c[0] - c[2]) * 0.5) / 18.;
            input += chroma(c);
            output += chroma(q);
            if chroma(c) > 0.08 {
                p.saturation += chroma(q) / chroma(c) - 1.;
                n += 1.;
            }
            if i < 12 {
                p.hues[i / 2] += (sat(q) - sat(c)) * 0.5;
            }
        }
        p.saturation /= n;
        p.mono = output / input < 0.15;
        for c in [
            [0.9, 0.55, 0.35],
            [0.86, 0.62, 0.48],
            [0.8, 0.52, 0.42],
            [0.94, 0.72, 0.6],
        ] {
            p.skin += de00(
                lab(c),
                lab(grid.grade(c, 1., false).map(|v| v.clamp(0., 1.))),
            ) / 4.;
        }
        let aggression = [
            p.contrast / 0.15,
            p.saturation / 0.35,
            p.warmth / 0.1,
            p.tint / 0.1,
            p.skin / 10.,
            p.shadow / 0.18,
            p.highlight / 0.25,
        ]
        .into_iter()
        .map(f32::abs)
        .fold(0., f32::max);
        p.limit = (0.9 / (0.5 + aggression)).clamp(0.5, 1.);
        if ![p.contrast, p.shadow, p.highlight, p.skin, cast]
            .iter()
            .all(|v| v.is_finite())
        {
            return None;
        }
        Some(p)
    }
    pub fn description(&self) -> &'static str {
        if self.mono {
            "转为黑白"
        } else if self.saturation.abs() > 0.15 {
            if self.saturation > 0. {
                "增强色彩"
            } else {
                "降低饱和度"
            }
        } else if self.warmth.abs() > 0.03 {
            if self.warmth > 0. {
                "偏暖色调"
            } else {
                "偏冷色调"
            }
        } else if self.shadow > 0.03 {
            "提亮暗部"
        } else if self.highlight < -0.03 {
            "收敛高光"
        } else if self.contrast > 0.04 {
            "增强反差"
        } else if self.contrast < -0.04 {
            "柔化反差"
        } else {
            "保留自然影调"
        }
    }
}

pub struct Scene {
    pub id: &'static str,
    pub name: &'static str,
    pub mono: bool,
    pub clipped: bool,
    pub saturated: bool,
    pub faded: bool,
    pub noisy: bool,
    pub hue: usize,
    pub contrast: f32,
    pub mean: f32,
}
impl Scene {
    pub fn analyze(pixels: &[Pixel], w: usize, faces: usize, area: f32) -> Self {
        let h = pixels.len() / w;
        let n = pixels.len() as f32;
        let (
            mut green,
            mut sky,
            mut flat,
            mut symmetry,
            mut mono,
            mut high,
            mut low,
            mut faded,
            mut sat90,
            mut noise,
            mut mean,
            mut square,
        ) = (0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0.);
        let mut hues = [0usize; 6];
        for (i, &p) in pixels.iter().enumerate() {
            let (x, row) = (i % w, i / w);
            let [r, g, b] = p;
            let v = y(p);
            mean += v;
            square += v * v;
            if g > r + 0.059 && g > b + 0.059 && g > 0.235 {
                green += 1.;
            }
            if row * 5 < h * 2 && (r + g + b) > 2. && b >= r - 0.039 {
                sky += 1.;
            }
            symmetry += (v - y(pixels[row * w + w - 1 - x])).abs();
            if chroma(p) < 0.025 {
                mono += 1.;
            } else {
                let bin = if r >= g && r >= b {
                    if g > r - 0.3 * chroma(p) {
                        3
                    } else if b > r - 0.3 * chroma(p) {
                        4
                    } else {
                        0
                    }
                } else if g > b {
                    if r > g - 0.3 * chroma(p) {
                        3
                    } else if b > g - 0.3 * chroma(p) {
                        5
                    } else {
                        1
                    }
                } else if g > b - 0.3 * chroma(p) {
                    5
                } else if r > b - 0.3 * chroma(p) {
                    4
                } else {
                    2
                };
                hues[bin] += 1;
            }
            if v > 0.98 {
                high += 1.;
            }
            if v < 0.02 {
                low += 1.;
            }
            if v < 0.12 {
                faded += 1.;
            }
            if sat(p) > 0.85 {
                sat90 += 1.;
            }
            if x > 0 && row > 0 && x + 1 < w && row + 1 < h {
                let d = (v
                    - (y(pixels[i - 1]) + y(pixels[i + 1]) + y(pixels[i - w]) + y(pixels[i + w]))
                        * 0.25)
                    .abs();
                noise += d;
                if d < 6. / 255. {
                    flat += 1.;
                }
            }
        }
        let (id, name) = if faces > 0 && area >= 0.015 {
            ("PORTRAIT", "人像")
        } else if faces >= 3 {
            ("STREET", "街拍")
        } else if green / n > 0.22 || sky / (w * h.saturating_mul(2).div_ceil(5)) as f32 > 0.28 {
            ("LANDSCAPE", "风光")
        } else if symmetry / n < 12. / 255. {
            ("ARCHITECTURE", "建筑")
        } else if flat / n > 0.6 {
            ("MINIMAL", "极简")
        } else {
            ("GENERAL", "通用")
        };
        mean /= n;
        Self {
            id,
            name,
            mono: mono / n > 0.9,
            clipped: high / n > 0.15 || low / n > 0.2,
            saturated: sat90 / n > 0.1,
            faded: faded / n < 0.05,
            noisy: mean < 0.28 && noise / n > 0.055,
            hue: (0..6).max_by_key(|&i| hues[i]).unwrap(),
            contrast: (square / n - mean * mean).max(0.).sqrt(),
            mean,
        }
    }
    pub fn accepts(&self, p: &Profile) -> bool {
        !(self.mono && !p.neutral
            || self.clipped && p.contrast > 0.02
            || self.saturated && p.saturation > 0.05
            || self.noisy && p.saturation > 0.15
            || self.faded && p.shadow > 0.06)
    }
}
