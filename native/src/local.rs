use crate::color::{encode, linear};
pub const MODES: [&str; 7] = [
    "全图",
    "径向内",
    "径向外",
    "上渐变",
    "下渐变",
    "AI 主体",
    "AI 背景",
];
pub const LABELS: [&str; 6] = [
    "局部曝光 EV",
    "色温偏移",
    "自然饱和度",
    "中心 X",
    "中心 Y",
    "范围",
];
pub const DEFAULT: [i32; 6] = [0, 0, 0, 50, 50, 40];
pub fn bounds(i: usize, v: i32) -> i32 {
    v.clamp(
        [-200, -100, -100, 0, 0, 5][i],
        [200, 100, 100, 100, 100, 150][i],
    )
}
pub fn weight(mode: usize, p: [i32; 6], x: f32, y: f32, mask: &[u8]) -> f32 {
    let dx = x - p[3] as f32 * 0.01;
    let dy = y - p[4] as f32 * 0.01;
    let r = p[5] as f32 * 0.01;
    let t = match mode {
        1 | 2 => 2. - 2. * (dx * dx + dy * dy).sqrt() / r,
        3 | 4 => 0.5 - dy / r,
        5 | 6 => {
            let x = (x * 80. - 0.5).clamp(0., 79.);
            let y = (y * 80. - 0.5).clamp(0., 79.);
            let a = x as usize;
            let b = y as usize;
            let row = |j: usize| {
                mask[j * 80 + a] as f32 * (1. - x.fract())
                    + mask[j * 80 + (a + 1).min(79)] as f32 * x.fract()
            };
            let v = (row(b) * (1. - y.fract()) + row((b + 1).min(79)) * y.fract()) / 16.;
            return if mode == 6 { 1. - v } else { v };
        }
        _ => return 1.,
    }
    .clamp(0., 1.);
    let t = t * t * (3. - 2. * t);
    if mode == 2 || mode == 4 { 1. - t } else { t }
}
pub fn grade(input: [f32; 3], p: [i32; 6], w: f32, wide: bool) -> [f32; 3] {
    if w <= 0. {
        return input;
    }
    let [r, g, b] = input.map(linear);
    let l = if wide {
        0.229 * r + 0.692 * g + 0.079 * b
    } else {
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let chroma = input[0].max(input[1]).max(input[2]) - input[0].min(input[1]).min(input[2]);
    let vibrance = p[2] as f32 * 0.01 * w * (1. - chroma.clamp(0., 1.));
    let gain = (p[0] as f32 * 0.01 * w).exp2();
    let warm = (p[1] as f32 * 0.005 * w).exp2();
    let factors = [gain * warm, gain, gain / warm];
    std::array::from_fn(|i| {
        let v = [r, g, b][i];
        encode((v + (v - l) * vibrance) * factors[i])
    })
}
#[test]
fn inverse_masks() {
    let m = vec![8; 6400];
    for mode in [1, 3, 5] {
        for x in [0., 0.33, 0.5, 1.] {
            let v = |i| weight(i, DEFAULT, x, x, &m);
            assert!((v(mode) + v(mode + 1) - 1.).abs() < 1e-6);
        }
    }
    assert_eq!(weight(1, DEFAULT, 0.5, 0.5, &[]), 1.);
    assert_eq!(weight(1, DEFAULT, 0., 0., &[]), 0.);
}
#[test]
fn local_light() {
    let mut p = DEFAULT;
    p[0] = 100;
    let rgb = [0.4; 3];
    assert_eq!(grade(rgb, p, 0., true), rgb);
    assert!((linear(grade(rgb, p, 1., true)[0]) - 2. * linear(0.4)).abs() < 1e-5);
}

// Smooth uncertain predictions only within similar colours. Preserve strong boundaries.
pub fn refine(mask: &mut [u8], proxy: &image::RgbImage) {
    if mask.len() != 6400 || proxy.width() == 0 || proxy.height() == 0 {
        return;
    }
    let guide = image::imageops::thumbnail(proxy, 80, 80);
    let original = mask.to_vec();
    for y in 0u32..80 {
        for x in 0u32..80 {
            let i = (y * 80 + x) as usize;
            let mut sum = 0.;
            let mut norm = 0.;
            for v in y.saturating_sub(1)..=(y + 1).min(79) {
                for u in x.saturating_sub(1)..=(x + 1).min(79) {
                    let d = (0..3)
                        .map(|c| guide[(x, y)][c].abs_diff(guide[(u, v)][c]) as f32)
                        .sum::<f32>();
                    let spatial = if x == u && y == v {
                        4.
                    } else if x == u || y == v {
                        2.
                    } else {
                        1.
                    };
                    let w = spatial / (1. + (d / 40.).powi(2));
                    norm += w;
                    sum += w * original[(v * 80 + u) as usize] as f32;
                }
            }
            mask[i] = (sum / norm).round().clamp(0., 16.) as u8;
        }
    }
}
#[test]
fn mask_respects_strong_edges() {
    let im = image::RgbImage::from_fn(80, 80, |x, _| image::Rgb([if x < 40 { 0 } else { 255 }; 3]));
    let mut m: Vec<u8> = (0..6400)
        .map(|i| if i % 80 < 40 { 0 } else { 16 })
        .collect();
    m[20 * 80 + 5] = 16;
    refine(&mut m, &im);
    assert_eq!(&m[39..41], &[0, 16]);
    assert!(m[20 * 80 + 5] < 8);
}
