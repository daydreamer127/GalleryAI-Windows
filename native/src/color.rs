// Ordinary editor. Mirrors src/dcp.js, engine.js and precision.js, in float RGB.
use std::{fs, path::Path};
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Rgb = [f32; 3];
pub fn linear(x: f32) -> f32 {
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}
pub fn encode(x: f32) -> f32 {
    if x <= 0.0031308 {
        x * 12.92
    } else {
        1.055 * x.powf(1. / 2.4) - 0.055
    }
}
pub fn p3([r, g, b]: Rgb) -> Rgb {
    [
        0.8225929 * r + 0.177534 * g,
        0.0331995 * r + 0.9667835 * g,
        0.0170853 * r + 0.0723957 * g + 0.9103015 * b,
    ]
}
pub struct Grid {
    dims: [usize; 3],
    values: Vec<f32>,
}
impl Grid {
    fn sample(&self, p: Rgb) -> Rgb {
        let mut out = [0.; 3];
        let [x, y, z] = p.map(|v| v as usize);
        let [a, b, c] = p.map(f32::fract);
        let [w, h, d] = self.dims;
        for (i, u) in [(x, 1. - a), (x + 1, a)] {
            for (j, v) in [(y, 1. - b), (y + 1, b)] {
                for (k, t) in [(z, 1. - c), (z + 1, c)] {
                    let n = ((i % w * h + j.min(h - 1)) * d + k.min(d - 1)) * 3;
                    for l in 0..3 {
                        out[l] += self.values[n + l] * u * v * t
                    }
                }
            }
        }
        out
    }
    fn hsv(&self, [r, g, b]: Rgb) -> Rgb {
        let m = r.max(g).max(b);
        let delta = m - r.min(g).min(b);
        let h = if delta < 1e-6 {
            0.
        } else if r == m {
            ((g - b) / delta + 6.) % 6.
        } else if g == m {
            2. + (b - r) / delta
        } else {
            4. + (r - g) / delta
        };
        let s = if m > 1e-6 { delta / m } else { 0. };
        let [x, y, z] = self.dims;
        let [dh, ds, dv] = self.sample([
            h * x as f32 / 6.,
            s * (y - 1) as f32,
            m.clamp(0., 1.) * (z - 1) as f32,
        ]);
        [5., 3., 1.].map(|v| {
            let k = (h + dh / 60. + v).rem_euclid(6.);
            m * dv * (1. - (s * ds).clamp(0., 1.) * k.min(4. - k).clamp(0., 1.))
        })
    }
    pub fn cube(path: &Path) -> Result<Self> {
        use std::io::Read;
        let mut input = String::new();
        fs::File::open(path)?
            .take((16 << 20) + 1)
            .read_to_string(&mut input)?;
        if input.len() > 16 << 20 {
            return Err("Cube 超过 16 MB".into());
        }
        Self::parse_cube(&input)
    }

    fn parse_cube(text: &str) -> Result<Self> {
        let mut size = 0usize;
        let mut values = Vec::new();
        for row in text.trim_start_matches('\u{feff}').lines() {
            if row.trim_start().starts_with(',') {
                return Err("Cube 缺少红色通道".into());
            }
            let mut parts = row
                .split('#')
                .next()
                .unwrap()
                .split(|c: char| c == ',' || c.is_whitespace())
                .filter(|s| !s.is_empty());
            let Some(key) = parts.next() else { continue };
            if key.eq_ignore_ascii_case("TITLE") {
                continue;
            }
            if key.eq_ignore_ascii_case("LUT_3D_SIZE") {
                if size != 0 {
                    return Err("Cube 尺寸重复".into());
                }
                size = parts.next().ok_or("缺少尺寸")?.parse()?;
                if !(2..=129).contains(&size) || parts.next().is_some() {
                    return Err("仅支持 2–129 阶".into());
                }
                values.reserve((size.pow(3) * 3).min(text.len() / 2));
                continue;
            }
            if key.eq_ignore_ascii_case("DOMAIN_MIN") || key.eq_ignore_ascii_case("DOMAIN_MAX") {
                let bound = if key.eq_ignore_ascii_case("DOMAIN_MIN") {
                    0.
                } else {
                    1.
                };
                for _ in 0..3 {
                    if parts.next().and_then(|s| s.parse::<f32>().ok()) != Some(bound) {
                        return Err("只支持 0–1 域".into());
                    }
                }
                if parts.next().is_some() {
                    return Err("域无效".into());
                }
                continue;
            }
            if values.len() >= size.pow(3) * 3 {
                return Err("Cube 数据不符".into());
            }
            let mut channels = std::iter::once(key).chain(parts);
            for _ in 0..3 {
                let n = channels.next().ok_or("Cube 缺少通道")?.parse::<f32>()?;
                if !n.is_finite() {
                    return Err("非有限数".into());
                }
                values.push(n);
            }
            if let Some(alpha) = channels.next() {
                if !alpha.parse::<f32>()?.is_finite() || channels.next().is_some() {
                    return Err("Cube 通道错误".into());
                }
            }
        }
        if size == 0 || values.len() != size.pow(3) * 3 {
            return Err("Cube 不完整".into());
        }
        Ok(Self {
            dims: [size; 3],
            values,
        })
    }

    // Red varies fastest. Match Lut3D's R, G, B interpolation order.
    #[cfg(test)]
    pub fn recommendation_grid(&self) -> Vec<u8> {
        let n = self.dims[0];
        let mut bytes = Vec::with_capacity(33 * 33 * 33 * 12);
        let axis = |i: usize| {
            let p = i as f32 * (n - 1) as f32 / 32.;
            let j = p as usize;
            (j, (j + 1).min(n - 1), p.fract())
        };
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        for b in 0..33 {
            let (z0, z1, tz) = axis(b);
            for g in 0..33 {
                let (y0, y1, ty) = axis(g);
                for r in 0..33 {
                    let (x0, x1, tx) = axis(r);
                    for c in 0..3 {
                        let v = |z, y, x: usize| self.values[((z * n + y) * n + x) * 3 + c];
                        let row = |z, y| mix(v(z, y, x0), v(z, y, x1), tx);
                        let plane = |z| mix(row(z, y0), row(z, y1), ty);
                        let f = mix(plane(z0), plane(z1), tz);
                        if !f.is_finite() {
                            return Vec::new();
                        }
                        bytes.extend_from_slice(&f.to_le_bytes());
                    }
                }
            }
        }
        bytes
    }
    pub fn llog(&self) -> Vec<u8> {
        let mut bytes = b"ARRILUT\0".to_vec();
        for n in [2, self.dims[0] as u32, 1] {
            bytes.extend(n.to_le_bytes())
        }
        for v in &self.values {
            bytes.extend(v.to_le_bytes())
        }
        bytes
    }
    pub fn grade(&self, input: Rgb, mix: f32, protect: bool) -> Rgb {
        let [r, g, b] = input.map(|v| v.clamp(0., 1.));
        let q = self.sample([b, g, r].map(|v| v.clamp(0., 1.) * (self.dims[0] - 1) as f32));
        let p = [r, g, b];
        let mut m = mix;
        if protect && r > b && r > g {
            let original = lab(p);
            let [l, a, y] = original;
            let confidence = (1. - ((a - 17.) / 22.).powi(2) - ((y - 20.) / 26.).powi(2))
                .clamp(0., 1.)
                * ((l - 8.) / 14.).clamp(0., 1.);
            if confidence > 0. {
                let shifted = lab(std::array::from_fn(|i| {
                    (p[i] + (q[i] - p[i]) * mix).clamp(0., 1.)
                }));
                let error = de00(original, shifted);
                m *= 1. - confidence * (1. - 6. / error.max(6.));
            }
        }
        std::array::from_fn(|i| p[i] + (q[i] - p[i]) * m)
    }
}
pub struct Profile {
    tables: Vec<Grid>,
    curve: Vec<f32>,
    gain: f32,
}
impl Profile {
    pub fn read(path: &Path, weight: f32) -> Result<Self> {
        if fs::metadata(path)?.len() > 32_000_000 {
            return Err("DCP 过大".into());
        }
        let buf = fs::read(path)?;
        let le = match buf.get(..2) {
            Some(b"II") => true,
            Some(b"MM") => false,
            _ => return Err("无效 DCP".into()),
        };
        let num = |i: usize, n: usize| -> Result<u32> {
            let mut v = 0;
            for k in 0..n {
                v = v * 256
                    + *buf
                        .get(i + if le { n - 1 - k } else { k })
                        .ok_or("DCP 越界")? as u32
            }
            Ok(v)
        };
        if !matches!(num(2, 2)?, 42 | 0x4352) {
            return Err("无效 DCP 头".into());
        }
        let start = num(4, 4)? as usize;
        let mut tags = std::collections::HashMap::new();
        let mut total = 0;
        for i in 0..num(start, 2)? as usize {
            let e = start + 2 + i * 12;
            let tag = num(e, 2)?;
            if !matches!(tag, 50937..=50940 | 50981 | 50982 | 51109) {
                continue;
            }
            let ty = num(e + 2, 2)?;
            let count = num(e + 4, 4)? as usize;
            total += count;
            if count == 0 || total > 12_000_000 {
                return Err("DCP 表大小异常".into());
            }
            let step = match ty {
                3 => 2,
                4 | 11 => 4,
                5 | 10 => 8,
                _ => return Err("DCP 数据类型异常".into()),
            };
            let base = if count * step <= 4 {
                e + 8
            } else {
                num(e + 8, 4)? as usize
            };
            let mut data = Vec::new();
            for j in 0..count {
                let p = base + j * step;
                let a = num(p, step.min(4))?;
                let v = match ty {
                    11 => f32::from_bits(a),
                    5 => a as f32 / num(p + 4, 4)? as f32,
                    10 => a as i32 as f32 / num(p + 4, 4)? as i32 as f32,
                    _ => a as f32,
                };
                if !v.is_finite() {
                    return Err("DCP 数值无效".into());
                }
                data.push(v)
            }
            tags.insert(tag, data);
        }
        let mut tables = vec![];
        let mut hs = tags.remove(&50938);
        if let Some(day) = tags.remove(&50939) {
            if let Some(t) = &mut hs {
                if t.len() != day.len() {
                    return Err("双光源表不匹配".into());
                }
                for (a, b) in t.iter_mut().zip(day) {
                    *a += weight * (b - *a)
                }
            } else {
                hs = Some(day)
            }
        }
        for (id, t) in [(50937, hs), (50981, tags.remove(&50982))] {
            if let Some(values) = t {
                let dims: [f32; 3] = tags.get(&id).ok_or("缺少维度")?.as_slice().try_into()?;
                if dims.iter().any(|v| v.fract() != 0. || *v < 1. || *v > 4e6) {
                    return Err("非法维度".into());
                }
                let dims = dims.map(|v| v as usize);
                if dims.iter().try_fold(3usize, |a, b| a.checked_mul(*b)) != Some(values.len()) {
                    return Err("表长度异常".into());
                }
                tables.push(Grid { dims, values })
            }
        }
        let curve = tags.remove(&50940).unwrap_or_default();
        if curve.len() % 2 != 0 || curve.windows(3).step_by(2).any(|v| v[0] >= v[2]) {
            return Err("DCP 曲线异常".into());
        }
        if tables.is_empty() && curve.is_empty() && !tags.contains_key(&51109) {
            return Err("此 DCP 无外观表、曲线或曝光偏移".into());
        }
        Ok(Self {
            tables,
            curve,
            gain: tags.get(&51109).map_or(1., |v| v[0].exp2()),
        })
    }
    pub fn apply(&self, p: Rgb, m: f32) -> Rgb {
        let [r, g, b] = p.map(linear);
        let a = [
            0.52926168 * r + 0.33008034 * g + 0.14061497 * b,
            0.09835864 * r + 0.87348126 * g + 0.02817143 * b,
            0.01688048 * r + 0.11767523 * g + 0.865652 * b,
        ];
        let mut q = a;
        for t in &self.tables {
            q = t.hsv(q)
        }
        let c = &self.curve;
        if !c.is_empty() {
            let at = |x: f32| {
                let mut i = 0;
                let mut j = c.len() / 2 - 1;
                if x <= c[0] {
                    return c[1];
                }
                if x >= c[2 * j] {
                    return c[2 * j + 1];
                }
                while j - i > 1 {
                    let k = (i + j) / 2;
                    if c[2 * k] <= x { i = k } else { j = k }
                }
                c[2 * i + 1]
                    + (x - c[2 * i]) * (c[2 * j + 1] - c[2 * i + 1]) / (c[2 * j] - c[2 * i])
            };
            let lo = q[0].min(q[1]).min(q[2]);
            let hi = q[0].max(q[1]).max(q[2]);
            let y = at(lo);
            let slope = (at(hi) - y) / (hi - lo).max(1e-9);
            q = q.map(|v| y + (v - lo) * slope);
        }
        let [x, y, z] = std::array::from_fn(|i| a[i] + (q[i] * self.gain - a[i]) * m);
        [
            2.03439957 * x - 0.72744969 * y - 0.30679042 * z,
            -0.2288079 * x + 1.23170156 * y - 0.00291685 * z,
            -0.00856766 * x - 0.15324988 * y + 1.16157764 * z,
        ]
        .map(encode)
    }
}

// D65 Lab and CIEDE2000, adapted from GalleryAI LutProfiler.kt.
pub(crate) fn lab(rgb: Rgb) -> Rgb {
    let [r, g, b] = rgb.map(linear);
    let f = |v: f32| {
        if v > 0.00885645 {
            v.cbrt()
        } else {
            7.787 * v + 16. / 116.
        }
    };
    let x = f((0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047);
    let y = f(0.2126729 * r + 0.7151522 * g + 0.072175 * b);
    let z = f((0.0193339 * r + 0.119192 * g + 0.9503041 * b) / 1.08883);
    [116. * y - 16., 500. * (x - y), 200. * (y - z)]
}
pub(crate) fn de00([l, a, b]: Rgb, [m, u, v]: Rgb) -> f32 {
    let k = |c: f32| {
        let p = c.powi(7);
        (p / (p + 6103515625.)).sqrt()
    };
    let g = 1.5 - 0.5 * k((a.hypot(b) + u.hypot(v)) * 0.5);
    let polar = |x: f32, y: f32| {
        (
            (x * g).hypot(y),
            y.atan2(x * g).to_degrees().rem_euclid(360.),
        )
    };
    let (c, h) = polar(a, b);
    let (d, j) = polar(u, v);
    let delta = if c * d == 0. {
        0.
    } else if j - h > 180. {
        j - h - 360.
    } else if j - h < -180. {
        j - h + 360.
    } else {
        j - h
    };
    let hue = if c * d == 0. {
        h + j
    } else {
        (h + delta * 0.5).rem_euclid(360.)
    };
    let cos = |t: f32| t.to_radians().cos();
    let t = 1. - 0.17 * cos(hue - 30.) + 0.24 * cos(2. * hue) + 0.32 * cos(3. * hue + 6.)
        - 0.20 * cos(4. * hue - 63.);
    let q = ((l + m) * 0.5 - 50.).powi(2);
    let chroma = (c + d) * 0.5;
    let dl = (m - l) / (1. + 0.015 * q / (20. + q).sqrt());
    let dc = (d - c) / (1. + 0.045 * chroma);
    let dh = 2. * (c * d).sqrt() * (delta * 0.5).to_radians().sin() / (1. + 0.015 * chroma * t);
    let rt = -2.
        * k(chroma)
        * (60. * (-((hue - 275.) / 25.).powi(2)).exp())
            .to_radians()
            .sin();
    (dl * dl + dc * dc + dh * dh + rt * dc * dh).max(0.).sqrt()
}
#[test]
fn sharma_reference() {
    assert!((de00([50., 2.6772, -79.7751], [50., 0., -82.7485]) - 2.0425).abs() < 0.0002)
}

pub fn icc(wide: bool) -> &'static [u8] {
    if wide {
        include_bytes!("../../public/p3.icc")
    } else {
        include_bytes!("../../public/srgb.icc")
    }
}
pub fn convert(v: Rgb, from_p3: bool, to_p3: bool) -> Rgb {
    if from_p3 == to_p3 {
        return v;
    }
    if to_p3 {
        return p3(v);
    }
    let [r, g, b] = v;
    [
        1.22494 * r - 0.22494 * g,
        -0.04206 * r + 1.04206 * g,
        -0.01964 * r - 0.07865 * g + 1.09829 * b,
    ]
}

#[test]
fn recommendation_matches_editor() {
    let mut text = String::from("\u{feff}lut_3d_size 2 # mixed separators\n");
    for b in 0..2 {
        for g in 0..2 {
            for r in 0..2 {
                text.push_str(&format!("+{r}, {g}\t{b} 1\n"));
            }
        }
    }
    let grid = Grid::parse_cube(&text).unwrap();
    let data = grid.recommendation_grid();
    assert_eq!(data.len(), 33 * 33 * 33 * 12);
    for (i, p) in data.chunks_exact(12).enumerate() {
        let rgb = [i % 33, i / 33 % 33, i / 1089].map(|x| x as f32 / 32.);
        let out = grid.grade(rgb, 1., false);
        for c in 0..3 {
            assert_eq!(
                f32::from_le_bytes(p[c * 4..c * 4 + 4].try_into().unwrap()),
                out[c]
            );
        }
    }
    for bad in ["NaN", "inf", "1 1 2", ""] {
        assert!(Grid::parse_cube(&text.replacen("+0", bad, 1)).is_err());
    }
    assert!(Grid::parse_cube(&format!("DOMAIN_MAX 1 0 1\n{text}")).is_err());
}
