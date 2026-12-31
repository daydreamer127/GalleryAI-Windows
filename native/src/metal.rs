// Generated with tools/metal_noise.py. Stable coordinates prevent shimmer.
const TILE: &[u8; 128 * 128] = include_bytes!("../data/satin.gray");

pub fn sample(x: u32, y: u32) -> i32 {
    let rank = |u: u32, v: u32| 2 * TILE[((v & 127) * 128 + (u & 127)) as usize] as i32 - 255;
    // A rotated, weaker second octave varies the pits without coarse blotches.
    let fine = rank(x, y);
    let broad = rank(y / 2 + 31, x / 2 + 67);
    (fine * 7 + broad) / 112
}

#[test]
fn balanced_grain_and_seamless_repeat() {
    let (mut sum, mut energy, mut adjacent) = (0i64, 0i64, 0i64);
    for y in 0..256 {
        for x in 0..256 {
            let n = sample(x, y);
            assert_eq!(n, sample(x + 256, y + 256));
            assert!(n.abs() <= 18);
            sum += n as i64;
            energy += (n * n) as i64;
            adjacent += (n * sample(x + 1, y)) as i64;
        }
    }
    assert!(sum.abs() < 6554 && (65..95).contains(&(energy / 65536)) && adjacent < 0);
}
