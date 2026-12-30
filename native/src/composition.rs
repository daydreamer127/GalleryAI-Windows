#[path = "anchors.rs"]
mod anchors;
#[path = "bright_spots.rs"]
mod bright_spots;
#[path = "gaze.rs"]
mod gaze;
use crate::crop::{Crop, RATIOS};
use image::RgbImage;
// Suppress small score differences and limit uplift for unsafe compositions.
pub fn model_gain(delta: f32, scale: f32, max: f32, rating: u32) -> f32 {
    let signal = (delta.abs() - 0.04).max(0.) * delta.signum();
    let gain = (signal * scale).clamp(-max, max);
    if gain > 0. {
        gain * (rating as f32 / 50.).min(1.)
    } else {
        gain
    }
}
#[test]
fn model_cannot_rescue_a_cut_subject() {
    assert_eq!(model_gain(4., 5., 10., 0), 0.);
    assert_eq!(model_gain(0.03, 5., 10., 80), 0.);
    assert_eq!(model_gain(3., 5., 10., 90), 10.);
    assert_eq!(model_gain(-3., 5., 10., 90), -10.);
}
pub fn face(small: &RgbImage) -> Option<(f32, f32)> {
    faces(small).first().map(|&(x, y, _)| (x, y))
}
pub fn faces(small: &RgbImage) -> Vec<(f32, f32, f32)> {
    const MODEL: &[u8] = include_bytes!("../../public/facefinder");
    let w = small.width() as i32;
    let h = small.height() as i32;
    let gray: Vec<_> = small
        .pixels()
        .map(|p| {
            let [r, g, b] = p.0.map(|v| v as f32);
            (0.299 * r + 0.587 * g + 0.114 * b) as u8
        })
        .collect();
    let mut hits = vec![];
    let mut size = 26;
    while size < w.min(h) {
        let margin = (size + 1) / 2;
        let step = ((size as f32 * 0.08).round() as usize).max(2);
        for y in (margin..h - margin).step_by(step) {
            'scan: for x in (margin..w - margin).step_by(step) {
                let mut sum = 0.;
                let mut threshold = 0.;
                for tree in MODEL[16..].chunks_exact(512) {
                    let mut node = 1;
                    let intensity = |i: usize| {
                        let offset = |v: u8| (v as i8 as i32 * size) >> 8;
                        gray[((y + offset(tree[i])) * w + x + offset(tree[i + 1])) as usize]
                    };
                    for _ in 0..6 {
                        let k = 4 * (node - 1);
                        node = 2 * node + usize::from(intensity(k) <= intensity(k + 2))
                    }
                    let f = |k: usize| f32::from_le_bytes(tree[k..k + 4].try_into().unwrap());
                    sum += f(4 * (node - 1));
                    threshold = f(508);
                    if sum <= threshold {
                        continue 'scan;
                    }
                }
                hits.push((x, y, size, sum - threshold))
            }
        }
        size = (size as f32 * 1.14).ceil() as i32;
    }
    let mut ranked = vec![];
    for &(x, y, size, _) in hits.iter().take(500) {
        let q = hits
            .iter()
            .filter(|&&(i, j, _, _)| ((x - i) as f32).hypot((y - j) as f32) < size as f32 * 0.28)
            .map(|p| p.3)
            .sum::<f32>();
        if q > 5. {
            ranked.push((q * size as f32, x as f32, y as f32, size as f32))
        }
    }
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut result: Vec<(f32, f32, f32)> = vec![];
    for (_, x, y, size) in ranked {
        if result
            .iter()
            .all(|&(u, v, s)| (x - u * w as f32).hypot(y - v * h as f32) > 0.45 * size.max(s))
        {
            result.push((x / w as f32, y / h as f32, size));
            if result.len() == 12 {
                break;
            }
        }
    }
    result
}
#[derive(Clone, Copy)]
struct Metrics {
    score: u32,
    lines: f32,
    depth: f32,
    harmony: f32,
    spots: f32,
    retain: f32,
}
pub struct Analysis {
    image: image::GrayImage,
    hue: image::GrayImage,
    faces: Vec<(f32, f32, f32)>,
    last: std::cell::Cell<Option<(Crop, Metrics)>>,
    focus: (f32, f32),
    pub model_info: String,
    pub subject: bool,
    mask: Vec<u8>,
    pub portrait: bool,
    pub choices: Vec<(Crop, u32)>,
}
impl Analysis {
    #[cfg(test)]
    pub fn new(proxy: RgbImage) -> Self {
        Self::with_subject(proxy, None, String::new(), vec![])
    }
    pub fn with_subject(
        proxy: RgbImage,
        subject: Option<(f32, f32)>,
        model_info: String,
        mask: Vec<u8>,
    ) -> Self {
        let mut a = Self::candidates(proxy, subject, model_info, mask, &[]);
        a.shortlist(3);
        a
    }
    pub fn candidates(
        proxy: RgbImage,
        subject: Option<(f32, f32)>,
        model_info: String,
        mask: Vec<u8>,
        points: &[(usize, f32, f32)],
    ) -> Self {
        let faces = faces(&proxy);
        let face = group_focus(&faces, proxy.dimensions());
        let (w, h) = proxy.dimensions();
        let image = image::GrayImage::from_fn(w, h, |x, y| {
            let [r, g, b] = proxy.get_pixel(x, y).0.map(f32::from);
            image::Luma([(0.299 * r + 0.587 * g + 0.114 * b) as u8])
        });
        let focus = face.or(subject).unwrap_or_else(|| {
            let (mut sx, mut sy, mut total) = (0., 0., 0.);
            let g = |x, y| image.get_pixel(x, y)[0] as f32;
            for y in 1..h - 1 {
                for x in 1..w - 1 {
                    let a = g(x + 1, y + 1) - g(x - 1, y - 1);
                    let b = g(x + 1, y - 1) - g(x - 1, y + 1);
                    let weight = (a + b + 2. * (g(x + 1, y) - g(x - 1, y)))
                        .hypot(a - b + 2. * (g(x, y + 1) - g(x, y - 1)));
                    sx += weight * x as f32;
                    sy += weight * y as f32;
                    total += weight;
                }
            }
            if total > 0. {
                (sx / total / w as f32, sy / total / h as f32)
            } else {
                (0.5, 0.5)
            }
        });
        let hue = image::GrayImage::from_fn(w, h, |x, y| {
            let [r, g, b] = proxy.get_pixel(x, y).0.map(f32::from);
            let max = r.max(g).max(b);
            let delta = max - r.min(g).min(b);
            if delta < 18. || max < 32. {
                return image::Luma([255]);
            }
            let sector = if r == max {
                (g - b) / delta
            } else if g == max {
                (b - r) / delta + 2.
            } else {
                (r - g) / delta + 4.
            };
            image::Luma([((sector.rem_euclid(6.) * 6.) as u8).min(35)])
        });
        let mut analysis = Self {
            hue,
            faces,
            last: Default::default(),
            image,
            focus,
            model_info,
            mask,
            subject: subject.is_some(),
            portrait: face.is_some(),
            choices: vec![],
        };
        // Reject new cuts before the expensive 72x72 image analysis.
        let protection = Protection::new(&analysis.mask, &analysis.faces, w, h);
        let head = gaze::direction(&analysis.faces, points, w, h);
        let eligible =
            |bounds| bounds == (0, 0, w, h) || (safe(bounds, points) && protection.accepts(bounds));
        let mut ranked = vec![];
        for ratio in 0..RATIOS.len() {
            let mut best = (-100., Crop::default(), 0);
            let mut seen = std::collections::HashSet::new();
            for zoom in [0, 8, 15, 25, 35, 45] {
                let mut c = Crop {
                    ratio,
                    zoom,
                    ..Default::default()
                };
                let (_, _, cw, ch) = c.bounds(w, h);
                let offset = |p: f32, span: u32| {
                    if span == 0 {
                        0
                    } else {
                        (p * 200. / span as f32 - 100.).round().clamp(-100., 100.) as i32
                    }
                };
                for dy in [0., -0.12, 0.12] {
                    c.y = offset(
                        focus.1 * h as f32 + dy * ch as f32
                            - ch as f32 * if analysis.portrait { 0.4 } else { 0.5 },
                        h - ch,
                    );
                    for dx in [0., -1. / 6., 1. / 6.] {
                        c.x = offset(focus.0 * w as f32 + cw as f32 * (dx - 0.5), w - cw);
                        let bounds = c.bounds(w, h);
                        if !seen.insert(bounds) || !eligible(bounds) {
                            continue;
                        }
                        let rating = analysis.score(c);
                        let rank = rating as f32 + gaze::bonus(head, bounds.0, bounds.2)
                            - 8. * (1. - (cw * ch) as f32 / (w * h) as f32);
                        if rank > best.0 {
                            best = (rank, c, rating)
                        }
                    }
                }
            }
            // Refine the best framing at two scales without scoring duplicate pixel bounds.
            for step in [12, 5] {
                let center = best.1;
                for (dx, dy, dz) in [
                    (1, 0, 0),
                    (-1, 0, 0),
                    (0, 1, 0),
                    (0, -1, 0),
                    (0, 0, 1),
                    (0, 0, -1),
                ] {
                    let c = Crop {
                        ratio,
                        x: (center.x + dx * step).clamp(-100, 100),
                        y: (center.y + dy * step).clamp(-100, 100),
                        zoom: (center.zoom as i32 + dz * step).clamp(0, 55) as u32,
                    };
                    let bounds = c.bounds(w, h);
                    if !seen.insert(bounds) || !eligible(bounds) {
                        continue;
                    }
                    let rating = analysis.score(c);
                    let rank = rating as f32 + gaze::bonus(head, bounds.0, bounds.2)
                        - 8. * (1. - (bounds.2 * bounds.3) as f32 / (w * h) as f32);
                    if rank > best.0 {
                        best = (rank, c, rating)
                    }
                }
            }
            if best.0 > -100. {
                ranked.push(best);
            }
        }
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        analysis.choices = ranked.into_iter().map(|(_, c, r)| (c, r)).collect();
        analysis
    }
    pub fn add_anchors(&mut self, points: &[(usize, f32, f32)]) {
        let (w, h) = self.image.dimensions();
        let protection = Protection::new(&self.mask, &self.faces, w, h);
        let mut seen: std::collections::HashSet<_> =
            self.choices.iter().map(|(c, _)| c.bounds(w, h)).collect();
        for c in anchors::grid(w, h) {
            let rect = c.bounds(w, h);
            if seen.insert(rect) && safe(rect, points) && protection.accepts(rect) {
                self.choices.push((c, self.score(c)));
            }
        }
    }

    pub fn shortlist(&mut self, limit: usize) {
        let (w, h) = self.image.dimensions();
        let rank = |&(c, score): &(Crop, u32)| {
            let (_, _, cw, ch) = c.bounds(w, h);
            score as f32 - 8. * (1. - (cw * ch) as f32 / (w * h) as f32)
        };
        self.choices.sort_by(|a, b| rank(b).total_cmp(&rank(a)));
        let mut kept = Vec::new();
        self.choices.retain(|(c, _)| {
            let bounds = c.bounds(w, h);
            if kept.len() >= limit || kept.iter().any(|&old| similar(old, bounds)) {
                return false;
            }
            kept.push(bounds);
            true
        });
    }

    pub fn rerank_nima(&mut self, scores: &[f32]) {
        if scores.len() != self.choices.len() + 1
            || !scores.iter().all(|v| (1.0..=10.0).contains(v))
        {
            self.model_info.push_str(" · NIMA 评分无效");
            return;
        }
        // Relative aesthetic gain avoids penalizing every crop of a dark scene.
        for ((_, rating), value) in self.choices.iter_mut().zip(&scores[1..]) {
            let delta = model_gain(value - scores[0], 5., 10., *rating);
            *rating = (*rating as f32 + delta).round().clamp(0., 100.) as u32;
        }
        self.model_info
            .push_str(&format!(" · NIMA {:.2} / 10 · 候选重排", scores[0]));
    }
    pub fn score(&self, c: Crop) -> u32 {
        self.metrics(c).score
    }
    pub fn report(&self, c: Crop) -> String {
        let m = self.metrics(c);
        format!(
            "引导线 {:.0} · 纵深 {:.0} · 配色 {:.0}\n边缘亮斑 {:.1}% · 人脸 {} · 保护 {:.0}%",
            m.lines * 100.,
            m.depth * 100.,
            m.harmony * 100.,
            m.spots * 100.,
            self.faces.len(),
            m.retain * 100.
        )
    }
    fn metrics(&self, c: Crop) -> Metrics {
        if let Some((old, m)) = self.last.get() {
            if old == c {
                return m;
            }
        }
        let (w, h) = self.image.dimensions();
        let (x, y, cw, ch) = c.bounds(w, h);
        let fx = (self.focus.0 * w as f32 - x as f32) / cw as f32;
        let fy = (self.focus.1 * h as f32 - y as f32) / ch as f32;
        let safe = (fx.min(fy).min(1. - fx).min(1. - fy) / if self.portrait { 0.23 } else { 0.14 })
            .clamp(0., 1.);
        let thirds = |v: f32| (v - 1. / 3.).abs().min((v - 2. / 3.).abs());
        let placement = (1. - thirds(fx).hypot(thirds(fy)) * 3.).max(0.);
        let mut gray = [0f32; 72 * 72];
        let mut clip = 0.;
        let mut hist = [0u32; 16];
        let mut hue = [0u32; 36];
        let mut bands = [[0f32; 2]; 3];
        let mut lum = [0u32; 256];
        for (i, v) in gray.iter_mut().enumerate() {
            let k = i as u32;
            *v = self.image.get_pixel(
                x + (2 * (k % 72) + 1) * cw / 144,
                y + (2 * (k / 72) + 1) * ch / 144,
            )[0] as f32;
            hist[*v as usize / 16] += 1;
            lum[*v as usize] += 1;
            let band = &mut bands[i / 1728];
            band[0] += *v;
            band[1] += *v * *v;
            let bin = self.hue.get_pixel(
                x + (2 * (k % 72) + 1) * cw / 144,
                y + (2 * (k / 72) + 1) * ch / 144,
            )[0];
            if bin < 36 {
                hue[bin as usize] += 1
            }
            if *v < 8. || *v > 247. {
                clip += 1.
            }
        }
        let (mut mx, mut my, mut border, mut energy) = (0., 0., 0., 0.);
        let mut inside = 0.;
        let mut outside = 0.;
        let mut count = 0;
        let mut mass = [0f32; 18];
        let mut pointed = [0f32; 18];
        let mut cum = 0;
        let median = lum
            .iter()
            .position(|n| {
                cum += n;
                cum >= 2592
            })
            .unwrap();
        let threshold = (median + 50).max(190) as f32;
        let spots = bright_spots::fraction(&gray, threshold);
        let mut horizon = [0f32; 72];
        for j in 1..71 {
            for i in 1..71 {
                let k = j * 72 + i;
                let g = (gray[k + 1] - gray[k - 1]).abs() + (gray[k + 72] - gray[k - 72]).abs();
                let dx = gray[k + 1] - gray[k - 1];
                let dy = gray[k + 72] - gray[k - 72];
                let sx = 2. * dx + gray[k + 73] + gray[k - 71] - gray[k + 71] - gray[k - 73];
                let sy = 2. * dy + gray[k + 73] + gray[k + 71] - gray[k - 71] - gray[k - 73];
                let e = (sx * sx + sy * sy).sqrt();
                if e >= 120. && dx * dx + dy * dy > 0. {
                    let bin = (((dy.atan2(dx).to_degrees() + 90.).rem_euclid(180.) / 10.) as usize)
                        .min(17);
                    mass[bin] += e;
                    if ((fx * 72. - i as f32) * dx + (fy * 72. - j as f32) * dy).abs()
                        < 15.274 * dx.hypot(dy)
                    {
                        pointed[bin] += e
                    }
                }
                horizon[j] += (gray[k + 72] - gray[k - 72]).abs().min(40.);
                if self.mask.len() == 6400 {
                    let col = (x * 144 + (2 * i as u32 + 1) * cw) * 80 / (144 * w);
                    let row = (y * 144 + (2 * j as u32 + 1) * ch) * 80 / (144 * h);
                    if self.mask[(row * 80 + col) as usize] >= 8 {
                        inside += g;
                        count += 1;
                    } else {
                        outside += g
                    }
                }
                energy += g;
                mx += g * i as f32;
                my += g * j as f32;
                if i.min(j).min(71 - i).min(71 - j) < 6 {
                    border += g
                }
            }
        }
        let balance = if energy > 0. {
            (1. - 2. * (mx / energy / 72. - 0.5).hypot(my / energy / 72. - 0.5)).max(0.)
        } else {
            0.
        };
        let boundary = (1. - border / energy.max(1.)) * (1. - (2. * spots).min(0.5));
        let exposure = 1. - clip / 5184.;
        let detail = (energy / (5184. * 35.)).min(1.);
        // Android CompositionRules: tonal structure, horizon, golden ratio and subject retention.
        let mut sum = 0;
        let p01 = hist
            .iter()
            .position(|v| {
                sum += v;
                sum >= 51
            })
            .unwrap();
        sum = 0;
        let p99 = hist
            .iter()
            .rposition(|v| {
                sum += v;
                sum >= 51
            })
            .unwrap();
        let tonal = 0.6 * ((((p99 - p01) as f32 / 15.) - 0.25) / 0.55).clamp(0., 1.)
            + 0.4 * ((0.55 - *hist.iter().max().unwrap() as f32 / 5184.) / 0.4).clamp(0., 1.);
        let (row, &peak) = horizon
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap();
        let pos = row as f32 / 72.;
        let center = (pos - 0.5).abs();
        let level = if peak < 700. || peak < horizon.iter().sum::<f32>() / 24. {
            0.5
        } else if center <= 0.08 {
            0.1 + center / 0.08 * 0.35
        } else {
            0.55 + 0.45 * (1. - thirds(pos) / 0.17).clamp(0., 1.)
        };
        let phi = |a: f32| (a - 0.382).abs().min((a - 0.618).abs());
        let golden = (1. - phi(fx).hypot(phi(fy)) / 0.33375).clamp(0., 1.);
        let mut lost = 0.;
        let mut total = 0.;
        for (i, &m) in self.mask.iter().enumerate() {
            if m == 0 {
                continue;
            }
            let u = ((i % 80) as f32 + 0.5) * w as f32 / 80. - x as f32;
            let v = ((i / 80) as f32 + 0.5) * h as f32 / 80. - y as f32;
            let d = u.min(v).min(cw as f32 - u).min(ch as f32 - v);
            total += m as f32;
            if d < 0. {
                lost += m as f32
            } else if cw < w || ch < h {
                // Penalize new cuts smoothly without penalizing an existing image edge.
                let margin = 0.055 * cw.min(ch) as f32;
                let mut free = margin;
                if x > 0 {
                    free = free.min(u)
                }
                if y > 0 {
                    free = free.min(v)
                }
                if x + cw < w {
                    free = free.min(cw as f32 - u)
                }
                if y + ch < h {
                    free = free.min(ch as f32 - v)
                }
                lost += 0.4 * m as f32 * (1. - free / margin.max(0.01)).powi(2)
            }
        }
        let inside = inside / count.max(1) as f32;
        let outside = outside / (4900 - count).max(1) as f32;
        let isolation = if inside > 0. {
            ((inside - outside) / inside).clamp(0., 1.)
        } else if outside > 0. {
            0.15
        } else {
            0.5
        };
        let face_safe = self
            .faces
            .iter()
            .map(|&(u, v, size)| {
                let a = u * w as f32 - x as f32;
                let b = v * h as f32 - y as f32;
                (a.min(cw as f32 - a).min(b).min(ch as f32 - b) / (0.55 * size)).clamp(0., 1.)
            })
            .fold(1f32, f32::min);
        let retain = (1. - lost / total.max(1.)).powi(3) * face_safe;
        let peak = (0..18)
            .max_by(|&i, &j| mass[i].total_cmp(&mass[j]))
            .unwrap();
        let family = |a: [f32; 18]| a[peak] + a[(peak + 17) % 18] + a[(peak + 1) % 18];
        let lines = if family(mass) > 0. && family(mass) >= 0.1 * mass.iter().sum::<f32>() {
            family(pointed) / family(mass)
        } else {
            0.5
        };
        let depth = depth(bands);
        let harmony = harmony(hue);
        // A portrait rewards breathing room and subject separation. A landscape
        // gives more weight to the horizon, depth, and leading lines.
        let framing = placement * 0.36 + golden * 0.22 + balance * 0.42;
        let clarity = exposure * 0.30 + detail * 0.34 + tonal * 0.36;
        let subject = boundary * 0.55 + isolation * 0.45;
        let structure = lines * 0.4 + depth * 0.28 + level * 0.32;
        let weights = if self.portrait {
            [0.33, 0.23, 0.31, 0.08, 0.05]
        } else if self.subject {
            [0.30, 0.24, 0.22, 0.17, 0.07]
        } else {
            [0.26, 0.28, 0.09, 0.29, 0.08]
        };
        let quality = weights
            .into_iter()
            .zip([framing, clarity, subject, structure, harmony])
            .map(|(a, b)| a * b)
            .sum::<f32>();
        let score = (100. * safe * retain * quality).round().clamp(0., 100.) as u32;
        let m = Metrics {
            score,
            lines,
            harmony,
            depth,
            spots,
            retain,
        };
        self.last.set(Some((c, m)));
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edge_focus_and_candidates() {
        let image = RgbImage::from_fn(320, 180, |x, y| {
            let v = if (215..285).contains(&x) && (45..115).contains(&y) {
                (40 + (x + y) % 3 * 71) as u8
            } else {
                20
            };
            image::Rgb([v; 3])
        });
        let a = Analysis::new(image);
        assert!(a.focus.0 > 0.65);
        assert_eq!(a.choices.len(), 3);
        let mut last_rank = f32::INFINITY;
        for (crop, score) in &a.choices {
            let (x, y, w, h) = crop.bounds(320, 180);
            assert!((x..x + w).contains(&250) && (y..y + h).contains(&80));
            assert!(*score <= 100 && *score == a.score(*crop));
            let rank = *score as f32 - 8. * (1. - (w * h) as f32 / (320. * 180.));
            assert!(rank <= last_rank);
            last_rank = rank;
        }
    }
    #[test]
    fn blank_and_narrow() {
        for (w, h) in [(1, 1), (1, 90), (64, 1), (64, 64)] {
            let a = Analysis::new(RgbImage::new(w, h));
            assert_eq!(a.focus, (0.5, 0.5));
            for (c, _) in a.choices {
                let (x, y, cw, ch) = c.bounds(w, h);
                assert!(cw > 0 && ch > 0 && x + cw <= w && y + ch <= h)
            }
        }
    }
    #[test]
    fn manual_crop_limits() {
        for ratio in 0..RATIOS.len() {
            let mut c = Crop {
                ratio,
                ..Default::default()
            };
            for button in [9, 10, 12, 11, 13, 8] {
                for _ in 0..50 {
                    c.edit(button);
                    let (x, y, w, h) = c.bounds(6131, 4093);
                    assert!(x + w <= 6131 && y + h <= 4093 && w > 0 && h > 0)
                }
            }
            c.edit(14);
            assert!(c == Crop::default())
        }
    }
}
#[test]
fn subject_edges_are_protected() {
    let proxy = RgbImage::from_pixel(320, 160, image::Rgb([90; 3]));
    let mut mask = vec![0; 6400];
    for row in 30..50 {
        for col in 4..76 {
            mask[row * 80 + col] = 16
        }
    }
    let a = Analysis::with_subject(proxy, Some((0.5, 0.5)), String::new(), mask);
    assert!(
        a.score(Crop::default())
            > a.score(Crop {
                ratio: 1,
                ..Default::default()
            })
    );
}

// GalleryAI CompositionRules.kt: 36 hue bins and near/middle/far contrast.
fn harmony(bins: [u32; 36]) -> f32 {
    let mut order = std::array::from_fn::<_, 36, _>(|i| i);
    order.sort_by_key(|&i| std::cmp::Reverse(bins[i]));
    let [a, b, ..] = order;
    if bins[a] == 0 {
        return 0.5;
    }
    if bins[b] * 2 <= bins[a] {
        return 0.6;
    }
    let diff = a.abs_diff(b);
    match diff.min(36 - diff) {
        0..=3 => 0.85,
        16..=18 => 0.9,
        10..=14 => 0.8,
        _ => 0.5,
    }
}
fn depth(bands: [[f32; 2]; 3]) -> f32 {
    let [far, mid, near] = bands.map(|[sum, sq]| {
        let mean = sum / 1728.;
        (mean, (sq / 1728. - mean * mean).max(0.).sqrt())
    });
    let max = near.1.max(mid.1).max(far.1);
    if max < 12. {
        return 0.5;
    }
    let pairs = |a: f32, b: f32, c: f32| ((a > b) as u8 + (b > c) as u8 + (a > c) as u8) as f32;
    let mono = (pairs(near.1, mid.1, far.1) + pairs(far.0, mid.0, near.0)) / 6.;
    let gap = (2. * (near.1 - far.1) / (near.1 + far.1 + 0.001)).clamp(0., 1.);
    0.5 + 0.5 * (0.6 * mono + 0.4 * gap) * (0.5 + 0.5 * ((max - 12.) / 12.).clamp(0., 1.))
}

#[test]
fn axes_match_android_thresholds() {
    let mut bins = [0; 36];
    bins[0] = 8;
    bins[18] = 7;
    assert_eq!(harmony(bins), 0.9);
    assert_eq!(depth([[0.; 2]; 3]), 0.5);
    let mut a = Analysis::new(RgbImage::from_pixel(144, 144, image::Rgb([100; 3])));
    a.faces = vec![(0.08, 0.5, 16.), (0.91, 0.5, 16.)];
    a.last.set(None);
    let full = a.metrics(Crop::default());
    assert_eq!(full.retain, 1.);
    assert_eq!(full.lines, 0.5);
    assert_eq!(
        a.metrics(Crop {
            zoom: 50,
            ..Default::default()
        })
        .retain,
        0.
    );
}

fn group_focus(faces: &[(f32, f32, f32)], (w, h): (u32, u32)) -> Option<(f32, f32)> {
    faces.first()?;
    let center = |axis: usize, span: u32| {
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        for &(u, v, size) in faces {
            let x = [u, v][axis];
            let pad = 0.55 * size / span.max(1) as f32;
            lo = lo.min(x - pad);
            hi = hi.max(x + pad);
        }
        ((lo + hi) * 0.5).clamp(0., 1.)
    };
    Some((center(0, w), center(1, h)))
}
#[test]
fn group_framing_ignores_detection_order() {
    let mut f = [(0.15, 0.3, 20.), (0.85, 0.4, 20.)];
    let a = group_focus(&f, (200, 100)).unwrap();
    f.reverse();
    assert_eq!(Some(a), group_focus(&f, (200, 100)));
    assert!((a.0 - 0.5).abs() < 0.001);
}

fn safe((x, y, w, h): (u32, u32, u32, u32), points: &[(usize, f32, f32)]) -> bool {
    points.iter().all(|&(k, u, v)| {
        let dx = (u - x as f32).min((x + w) as f32 - u);
        let dy = (v - y as f32).min((y + h) as f32 - v);
        let margin = (w.min(h) as f32 * 0.025).max(1.);
        if k < 5 {
            dx >= 0. && dy >= 0.
        } else {
            dx.min(dy).abs() > margin
        }
    })
}
#[test]
fn pose_edges() {
    assert!(!safe((10, 0, 50, 50), &[(0, 5., 23.)]));
    assert!(!safe((10, 0, 50, 50), &[(7, 11., 23.)]));
    assert!(safe((10, 0, 50, 50), &[(7, 30., 23.)]));
}

type Bounds = (u32, u32, u32, u32);
fn similar((x, y, w, h): Bounds, (u, v, a, b): Bounds) -> bool {
    let overlap = ((x + w).min(u + a).saturating_sub(x.max(u)) as u64)
        * ((y + h).min(v + b).saturating_sub(y.max(v)) as u64);
    let union = w as u64 * h as u64 + a as u64 * b as u64 - overlap;
    overlap * 100 >= union * 90
}

// Summed area table of confident foreground on the refined U²-Net grid.
struct Protection {
    sum: Vec<u32>,
    frame: Bounds,
    size: (u32, u32),
}
impl Protection {
    fn new(mask: &[u8], faces: &[(f32, f32, f32)], w: u32, h: u32) -> Self {
        let mut sum = vec![0; 81 * 81];
        if mask.len() == 6400 {
            for (i, &m) in mask.iter().enumerate() {
                let p = (i / 80 + 1) * 81 + i % 80 + 1;
                sum[p] = sum[p - 1] + sum[p - 81] - sum[p - 82] + u32::from(m.saturating_sub(7));
            }
        }
        let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
        for &(u, v, size) in faces {
            let pad = size * 0.55;
            left = left.min((u * w as f32 - pad) as u32);
            top = top.min((v * h as f32 - pad) as u32);
            right = right.max((u * w as f32 + pad).ceil() as u32);
            bottom = bottom.max((v * h as f32 + pad).ceil() as u32);
        }
        Self {
            sum,
            frame: (left, top, right.min(w), bottom.min(h)),
            size: (w, h),
        }
    }
    fn accepts(&self, (x, y, w, h): Bounds) -> bool {
        let (l, t, r, b) = self.frame;
        if x > l || y > t || x + w < r || y + h < b {
            return false;
        }
        let (iw, ih) = self.size;
        let at = |u, v| self.sum[(((v * 80 + ih / 2) / ih) * 81 + (u * 80 + iw / 2) / iw) as usize];
        let kept = at(x + w, y + h) + at(x, y) - at(x + w, y) - at(x, y + h);
        kept * 100 >= self.sum[81 * 81 - 1] * 85
    }
}

#[test]
fn protects_groups_and_existing_edges() {
    let guard = Protection::new(&[], &[(0.03, 0.5, 20.), (0.8, 0.5, 20.)], 200, 100);
    assert!(guard.accepts((0, 20, 180, 60)));
    assert!(!guard.accepts((1, 20, 180, 60)));
    assert!(!guard.accepts((0, 20, 165, 60)));
    let mut mask = vec![0; 6400];
    for row in mask.chunks_mut(80) {
        row[..20].fill(16);
    }
    let guard = Protection::new(&mask, &[], 160, 80);
    assert!(guard.accepts((0, 0, 50, 80)));
    assert!(!guard.accepts((10, 0, 150, 80)));
}
#[test]
fn distinct_framings_and_invalid_model_output() {
    assert!(similar((0, 0, 100, 100), (1, 1, 99, 99)));
    assert!(!similar((0, 0, 100, 100), (100, 0, 100, 100)));
    let mut a = Analysis::new(RgbImage::new(1, 1));
    assert_eq!(a.choices.len(), 1);
    let original = a.choices[0].1;
    a.rerank_nima(&[4., f32::NAN]);
    assert_eq!(a.choices[0].1, original);
    a.rerank_nima(&[4., 4.]);
    assert_eq!(a.choices[0].1, original);
}

// Downsample the whole pixel footprint before converting the GPUI BGRA preview.
// A single nearest-neighbour sample can turn texture into false edges.
pub fn preview_proxy(bytes: &[u8], w: u32, h: u32) -> Option<RgbImage> {
    proxy_at(bytes, w, h, 400)
}

pub fn proxy_at(bytes: &[u8], w: u32, h: u32, limit: u32) -> Option<RgbImage> {
    if w == 0 || h == 0 || limit == 0 {
        return None;
    }
    let long = w.max(h);
    let dim = |n: u32| ((n as u64 * long.min(limit) as u64 / long as u64) as u32).max(1);
    let frame = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(w, h, bytes)?;
    let small = image::imageops::thumbnail(&frame, dim(w), dim(h));
    Some(RgbImage::from_fn(small.width(), small.height(), |x, y| {
        let [b, g, r, _] = small.get_pixel(x, y).0;
        image::Rgb([r, g, b])
    }))
}

#[test]
fn proxy_preserves_color_and_averages_detail() {
    let pixels = [0, 0, 255, 255, 0, 0, 1, 255].repeat(800);
    let im = preview_proxy(&pixels, 800, 2).unwrap();
    assert_eq!(im.dimensions(), (400, 1));
    assert_eq!(im.get_pixel(0, 0).0, [128, 0, 0]);
    assert!(preview_proxy(&[], 400, 200).is_none());
}
