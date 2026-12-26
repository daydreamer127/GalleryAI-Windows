use image::{DynamicImage, GenericImageView};
pub const RATIOS: [(&str, u32, u32); 8] = [
    ("原图", 0, 0),
    ("方形", 1, 1),
    ("3:2", 3, 2),
    ("4:3", 4, 3),
    ("16:9", 16, 9),
    ("4:5", 4, 5),
    ("2:3", 2, 3),
    ("9:16", 9, 16),
];
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Crop {
    pub ratio: usize,
    pub zoom: u32,
    pub x: i32,
    pub y: i32,
}
impl Crop {
    pub fn bounds(self, w: u32, h: u32) -> (u32, u32, u32, u32) {
        let (_, a, b) = RATIOS[self.ratio];
        let (cw, ch) = if a == 0 {
            (w, h)
        } else if w * b > h * a {
            (h * a / b, h)
        } else {
            (w, w * b / a)
        };
        let width = ((cw as u64 * 100 / (100 + self.zoom as u64)) as u32).max(1);
        let height = ((ch as u64 * 100 / (100 + self.zoom as u64)) as u32).max(1);
        let x = ((w - width) as u64 * (100 + self.x) as u64 / 200) as u32;
        let y = ((h - height) as u64 * (100 + self.y) as u64 / 200) as u32;
        (x, y, width, height)
    }
    pub fn apply(self, photo: DynamicImage) -> DynamicImage {
        if self == Self::default() {
            return photo;
        }
        let (w, h) = photo.dimensions();
        let (x, y, cw, ch) = self.bounds(w, h);
        photo.crop_imm(x, y, cw, ch)
    }
    pub fn edit(&mut self, button: usize) {
        match button {
            0..=7 => self.ratio = button,
            8 => self.zoom = self.zoom.saturating_sub(10),
            9 => self.zoom = (self.zoom + 10).min(200),
            10 => self.x = (self.x - 5).max(-100),
            11 => self.x = (self.x + 5).min(100),
            12 => self.y = (self.y - 5).max(-100),
            13 => self.y = (self.y + 5).min(100),
            _ => *self = Self::default(),
        }
    }
}
pub fn oriented(path: &std::path::Path) -> image::ImageResult<DynamicImage> {
    if matches!(crate::film::ext(path).as_str(), "heic" | "heif" | "avif") {
        let dir = std::env::current_exe()?.with_file_name("media");
        let mut cmd = std::process::Command::new(dir.join("python.exe"));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let out = cmd
            .current_dir(dir)
            .args(["-I", "media.py", "decode"])
            .arg(path.canonicalize()?)
            .output()?;
        if !out.status.success() {
            return Err(std::io::Error::other("HEIF / AVIF 解码失败").into());
        }
        return image::load_from_memory(&out.stdout);
    }
    use image::ImageDecoder;
    let mut decoder = image::ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()?;
    let orientation = decoder.orientation()?;
    let p3 =
        decoder.icc_profile()?.as_deref() == Some(include_bytes!("../../public/p3.icc").as_slice());
    let mut photo = DynamicImage::from_decoder(decoder)?;
    photo.apply_orientation(orientation);
    Ok(if p3 { to_srgb(photo) } else { photo })
}
pub fn to_srgb(small: DynamicImage) -> DynamicImage {
    let mut pixels = small.into_rgb16();
    for p in pixels.pixels_mut() {
        let [r, g, b] = p.0.map(|v| crate::color::linear(v as f32 / 65535.));
        p.0 = [
            1.22494 * r - 0.22494 * g,
            -0.04206 * r + 1.04206 * g,
            -0.01964 * r - 0.07865 * g + 1.09829 * b,
        ]
        .map(|v| (crate::color::encode(v) * 65535.).round() as u16)
    }
    DynamicImage::ImageRgb16(pixels)
}
