// Run the same fixtures as ai/test_labels.py and ai/test_spatial.py.
#[path = "../src/inference.rs"]
mod inference;
use std::io::Read;
fn main() {
    let mut args = std::env::args_os().skip(1);
    let model = std::path::PathBuf::from(args.next().unwrap());
    let mode = args.next().unwrap_or_else(|| "labels".into());
    let mode = mode.to_str().unwrap();
    let mut stream = std::io::stdin().lock();
    let word = |s: &mut std::io::StdinLock| {
        let mut b = [0; 4];
        s.read_exact(&mut b).unwrap();
        u32::from_be_bytes(b)
    };
    let spatial = matches!(mode, "pose" | "gaic");
    let side = if mode == "subject" { 320 } else { 224 };
    let (w, h) = if spatial {
        (word(&mut stream), word(&mut stream))
    } else {
        (side, side)
    };
    assert!((1..=512).contains(&w) && (1..=512).contains(&h));
    let mut im = image::RgbImage::new(w, h);
    while stream.read_exact(&mut im).is_ok() {
        let mut boxes = vec![];
        if mode == "gaic" {
            let n = word(&mut stream);
            assert!(n <= 512);
            for _ in 0..n {
                boxes.push(std::array::from_fn(|_| f32::from_bits(word(&mut stream))));
            }
        }
        println!("{}", inference::predict(&model, mode, &im, &boxes).unwrap());
        if spatial {
            break;
        }
    }
}
