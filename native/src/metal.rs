// The two slopes are fixed in material space, independent of the pointer.
const TILE: &[u8; 128 * 128] = include_bytes!("../data/satin.gray");

fn reflection(x: u32, y: u32) -> i8 {
    let slope =
        |u: u32, v: u32| (TILE[((v & 127) * 128 + (u & 127)) as usize] as f32 - 127.5) / 127.5;
    let nx = 0.29 * slope(x, y) + 0.055 * slope(y / 2 + 31, x / 2 + 67);
    let ny = 0.29 * slope(y + 53, x + 17) + 0.055 * slope(x / 2 + 11, y / 2 + 73);
    let nz = (1.0 - nx * nx - ny * ny).sqrt();
    // Upper-left softbox. Blinn half-vector, broad lobe and a weaker glint.
    let diffuse = -0.36 * nx - 0.48 * ny + 0.8 * nz;
    let nh = (diffuse + nz) / 3.6_f32.sqrt();
    let lobe = nh.powi(16);
    let raw = 12. * (diffuse - 0.77) + 39. * (lobe - 0.413) + 8. * lobe.powi(4);
    raw.round().clamp(-23., 31.) as i8
}

// Cache the lighting model once. All atlas size buckets share this field.
pub fn sample(x: u32, y: u32) -> i32 {
    static FIELD: std::sync::OnceLock<Vec<i8>> = std::sync::OnceLock::new();
    FIELD.get_or_init(|| (0..65536).map(|i| reflection(i % 256, i / 256)).collect())
        [((y & 255) * 256 + (x & 255)) as usize] as i32
}
#[test]
fn satin_statistics() {
    let (mut sum, mut energy, mut adjacent) = (0i64, 0i64, 0i64);
    for y in 0..256 {
        for x in 0..256 {
            let n = sample(x, y);
            assert_eq!(n, sample(x + 256, y + 256));
            assert!((-23..=31).contains(&n));
            sum += n as i64;
            energy += (n * n) as i64;
            adjacent += (n * sample(x + 1, y)) as i64;
        }
    }
    println!(
        "mean {} energy {} adjacent {}",
        sum as f64 / 65536.,
        energy / 65536,
        adjacent / 65536
    );
    assert!(sum.abs() < 65536 && (80..240).contains(&(energy / 65536)) && adjacent < 0);
}
