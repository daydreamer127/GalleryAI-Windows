// Deterministic, high-pass filtered grain. The fine and broad bands are
// generated once per atlas size, never from the current frame or photo.
pub fn sample(x: u32, y: u32) -> i32 {
    let hash = |x: u32, y: u32| {
        let mut n = x.wrapping_mul(0x9e3779b9) ^ y.wrapping_mul(0x85ebca6b) ^ 0x735ca27b;
        n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
        n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
        (n >> 24) as i32 - 128
    };
    let high = |x: u32, y: u32| {
        4 * hash(x, y) - hash(x - 1, y) - hash(x + 1, y) - hash(x, y - 1) - hash(x, y + 1)
    };
    (high(x + 1, y + 1) * 4 + high(x / 2 + 937, y / 2 + 31)) / 128
}
#[test]
fn grain_is_centered_fine_and_bounded() {
    let (mut sum, mut energy, mut adjacent) = (0, 0, 0);
    for y in 0..128 {
        for x in 0..128 {
            let n = sample(x, y);
            assert!(n.abs() <= 40);
            sum += n;
            energy += n * n;
            adjacent += n * sample(x + 1, y);
        }
    }
    assert!(sum.abs() < 16384 && energy > 60 * 16384 && adjacent < 0);
}
