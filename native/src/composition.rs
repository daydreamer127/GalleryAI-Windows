use crate::crop::{Crop, RATIOS};
use image::RgbImage;
pub fn face(small: &RgbImage) -> Option<(f32, f32)> {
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
    let mut best = None;
    let mut max = 0.;
    for &(x, y, size, _) in hits.iter().take(500) {
        let q = hits
            .iter()
            .filter(|&&(i, j, _, _)| ((x - i) as f32).hypot((y - j) as f32) < size as f32 * 0.28)
            .map(|p| p.3)
            .sum::<f32>();
        if q > 5. && q * size as f32 > max {
            max = q * size as f32;
            best = Some((x as f32 / w as f32, y as f32 / h as f32));
        }
    }
    best
}
pub struct Analysis {
    image: image::GrayImage,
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
        let face = face(&proxy);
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
        let mut analysis = Self {
            image,
            focus,
            model_info,
            mask,
            subject: subject.is_some(),
            portrait: face.is_some(),
            choices: vec![],
        };
        let mut ranked = vec![];
        for ratio in 0..RATIOS.len() {
            let mut best = (-100., Crop::default(), 0);
            for zoom in [0, 15, 35] {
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
                c.y = offset(
                    focus.1 * h as f32 - ch as f32 * if analysis.portrait { 0.4 } else { 0.5 },
                    h - ch,
                );
                for dx in [0., -1. / 6., 1. / 6.] {
                    c.x = offset(focus.0 * w as f32 + cw as f32 * (dx - 0.5), w - cw);
                    let rating = analysis.score(c);
                    let rank = rating as f32 - 8. * (1. - (cw * ch) as f32 / (w * h) as f32);
                    if rank > best.0 {
                        best = (rank, c, rating)
                    }
                }
            }
            ranked.push(best);
        }
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        analysis.choices = ranked.into_iter().take(3).map(|(_, c, r)| (c, r)).collect();
        analysis
    }
    pub fn score(&self, c: Crop) -> u32 {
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
        for (i, v) in gray.iter_mut().enumerate() {
            let k = i as u32;
            *v = self.image.get_pixel(
                x + (2 * (k % 72) + 1) * cw / 144,
                y + (2 * (k / 72) + 1) * ch / 144,
            )[0] as f32;
            hist[*v as usize / 16] += 1;
            if *v < 8. || *v > 247. {
                clip += 1.
            }
        }
        let (mut mx, mut my, mut border, mut energy) = (0., 0., 0., 0.);
        let mut inside = 0.;
        let mut outside = 0.;
        let mut count = 0;
        let mut horizon = [0f32; 72];
        for j in 1..71 {
            for i in 1..71 {
                let k = j * 72 + i;
                let g = (gray[k + 1] - gray[k - 1]).abs() + (gray[k + 72] - gray[k - 72]).abs();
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
        let boundary = 1. - border / energy.max(1.);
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
            } else if d < 0.025 * cw.min(ch) as f32 && (cw < w || ch < h) {
                lost += 0.25 * m as f32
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
        let retain = (1. - lost / total.max(1.)).powi(3);
        (100.
            * safe
            * retain
            * (placement * 0.15
                + golden * 0.09
                + balance * 0.14
                + isolation * 0.08
                + boundary * 0.11
                + exposure * 0.11
                + detail * 0.12
                + tonal * 0.12
                + level * 0.08))
            .round() as u32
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
