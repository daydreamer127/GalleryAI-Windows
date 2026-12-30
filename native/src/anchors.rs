// GAIC journal grid (Hui Zeng et al.). Convert anchor centers to our existing,
// resolution-independent crop representation before safety checks and scoring.
use crate::crop::{Crop, RATIOS};

pub fn grid(w: u32, h: u32) -> Vec<Crop> {
    if w < 12 || h < 12 {
        return vec![];
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    let aspect = w as f32 / h as f32;
    for left in 0..4 {
        for top in 0..4 {
            for right in 8..12 {
                for bottom in 8..12 {
                    let (dx, dy) = (right - left, bottom - top);
                    let target = aspect * dx as f32 / dy as f32;
                    if dx * dy < 72 || target <= 0.5 || target >= 2.0 {
                        continue;
                    }
                    let diff = |i: usize| {
                        let (_, a, b) = RATIOS[i];
                        let r = if i == 0 { aspect } else { a as f32 / b as f32 };
                        (r / target).ln().abs()
                    };
                    let ratio = (0..RATIOS.len())
                        .min_by(|&i, &j| diff(i).total_cmp(&diff(j)))
                        .unwrap();
                    let mut crop = Crop {
                        ratio,
                        ..Default::default()
                    };
                    let (_, _, cw, ch) = crop.bounds(w, h);
                    let scale =
                        (cw as f32 * 12. / (w * dx) as f32).min(ch as f32 * 12. / (h * dy) as f32);
                    crop.zoom = ((scale - 1.) * 100.).round().clamp(0., 55.) as u32;
                    let (_, _, cw, ch) = crop.bounds(w, h);
                    let offset = |a: u32, b: u32, n: u32, len: u32| {
                        if n == len {
                            return 0;
                        }
                        let center = (a + b + 1) as f32 * n as f32 / 24.;
                        ((center - len as f32 * 0.5) * 200. / (n - len) as f32 - 100.)
                            .round()
                            .clamp(-100., 100.) as i32
                    };
                    crop.x = offset(left, right, w, cw);
                    crop.y = offset(top, bottom, h, ch);
                    if seen.insert(crop.bounds(w, h)) {
                        out.push(crop);
                    }
                }
            }
        }
    }
    out
}

#[test]
fn valid_grid() {
    for (w, h) in [(384, 256), (256, 384), (256, 256)] {
        let crops = grid(w, h);
        assert!(!crops.is_empty() && crops.len() <= 256);
        for c in crops {
            let (x, y, a, b) = c.bounds(w, h);
            assert!(x + a <= w && y + b <= h && a > 0 && b > 0);
        }
    }
    assert!(grid(1, 15).is_empty());
}
