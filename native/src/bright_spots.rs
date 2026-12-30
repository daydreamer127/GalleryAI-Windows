// GalleryAI CompositionRules.kt (cc55bc5), 12% band on the 72px scoring grid.
// Include the outer row/column even though the gradient loop skips them.
pub fn fraction(gray: &[f32; 72 * 72], threshold: f32) -> f32 {
    let mut bright = 0;
    for y in 0..72 {
        let row = y * 72;
        let interior = (8..64).contains(&y);
        for x in 0..if interior { 16 } else { 72 } {
            let x = if interior && x >= 8 { x + 56 } else { x };
            let k = row + x;
            let v = gray[k];
            if v < threshold {
                continue;
            }
            if x == 0
                || y == 0
                || x == 71
                || y == 71
                || (4. * v - gray[k - 1] - gray[k + 1] - gray[k - 72] - gray[k + 72]).abs() < 12.
            {
                bright += 1;
            }
        }
    }
    bright as f32 / (72 * 72 - 56 * 56) as f32
}

#[test]
fn edges_and_texture() {
    let mut g = [50.; 72 * 72];
    g[73] = 255.;
    g[36 * 72 + 36] = 255.;
    assert_eq!(fraction(&g, 190.), 0.);
    g[0] = 255.;
    assert_eq!(fraction(&g, 190.), 1. / 2048.);
    assert_eq!(fraction(&[210.; 72 * 72], 190.), 1.);
    assert_eq!(fraction(&[210.; 72 * 72], 260.), 0.);
}
