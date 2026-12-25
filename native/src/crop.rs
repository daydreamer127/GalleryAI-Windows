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
        let width = (cw * 10 / (10 + self.zoom)).max(1);
        let height = (ch * 10 / (10 + self.zoom)).max(1);
        let x = (w - width) * (10 + self.x) as u32 / 20;
        let y = (h - height) * (10 + self.y) as u32 / 20;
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
            8 => self.zoom = self.zoom.saturating_sub(1),
            9 => self.zoom = (self.zoom + 1).min(20),
            10 => self.x = (self.x - 1).max(-10),
            11 => self.x = (self.x + 1).min(10),
            12 => self.y = (self.y - 1).max(-10),
            13 => self.y = (self.y + 1).min(10),
            _ => *self = Self::default(),
        }
    }
}
pub fn oriented(path: &std::path::Path) -> image::ImageResult<DynamicImage> {
    use image::ImageDecoder;
    let mut decoder = image::ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut photo = DynamicImage::from_decoder(decoder)?;
    photo.apply_orientation(orientation);
    Ok(photo)
}
pub fn tiff(photo: DynamicImage) -> image::ImageResult<Vec<u8>> {
    let mut out = std::io::Cursor::new(Vec::new());
    photo.write_to(&mut out, image::ImageFormat::Tiff)?;
    Ok(out.into_inner())
}
