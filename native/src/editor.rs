use crate::{color::*, crop::Crop, film};
use image::{DynamicImage, ImageDecoder, ImageEncoder};
use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};
pub const LOOKS: [&str; 6] = ["原色", "暖阳", "青蓝", "银盐", "柔雾", "浓郁"];
pub const SIZES: [u32; 4] = [1024, 2048, 4096, 80000000];
#[derive(Clone)]
pub struct Edit {
    pub values: [i32; 6],
    pub look: usize,
    pub auto: bool,
    pub auto_wb: bool,
    pub skin: bool,
    pub cube: Option<PathBuf>,
    pub profile: usize,
    pub size: usize,
    pub p3: bool,
    pub exif: bool,
    pub logs: std::collections::HashMap<String, PathBuf>,
}
impl Default for Edit {
    fn default() -> Self {
        Self {
            values: [0, 100, 100, 100, 100, 100],
            look: 0,
            auto: false,
            auto_wb: false,
            skin: true,
            cube: None,
            profile: 0,
            size: 1,
            p3: false,
            exif: false,
            logs: Default::default(),
        }
    }
}
pub fn library(path: &Path) -> Result<Vec<u8>> {
    if film::ext(path) == "cube" {
        return Ok(Grid::cube(path)?.llog());
    }
    if fs::metadata(path)?.len() > 3300000 {
        return Err("L-Log 过大".into());
    }
    let b = fs::read(path)?;
    if b.len() < 20 || &b[..8] != b"ARRILUT\0" || b[16..20] != 1u32.to_le_bytes() {
        return Err("无效 L-Log".into());
    }
    let n = u32::from_le_bytes(b[12..16].try_into()?) as usize;
    let width = match u32::from_le_bytes(b[8..12].try_into()?) {
        1 => 2,
        2 => 4,
        _ => return Err("未知 L-Log 版本".into()),
    };
    if !(2..=65).contains(&n) || b.len() != 20 + width * 3 * n.pow(3) {
        return Err("L-Log 尺寸异常".into());
    }
    Ok(b)
}
fn sat([r, g, b]: [f32; 3], n: f32) -> [f32; 3] {
    let y = 0.213 * r + 0.715 * g + 0.072 * b;
    [r, g, b].map(|x| y + n * (x - y))
}
fn tone([r, g, b]: [f32; 3], look: usize) -> [f32; 3] {
    match look {
        1 => sat(
            [
                0.76 * r + 0.24 * (0.393 * r + 0.769 * g + 0.189 * b),
                0.76 * g + 0.24 * (0.349 * r + 0.686 * g + 0.168 * b),
                0.76 * b + 0.24 * (0.272 * r + 0.534 * g + 0.131 * b),
            ],
            1.16,
        )
        .map(|v| v * 1.04),
        2 => {
            let y = 0.213 * r + 0.715 * g + 0.072 * b;
            let (s, c) = (std::f32::consts::PI / 15.).sin_cos();
            sat(
                [
                    y + c * (r - y) + s * (b - y),
                    y + c * (g - y) + s * (0.143 * r + 0.14 * g - 0.283 * b),
                    y + c * (b - y) + s * (y - r),
                ],
                0.8,
            )
            .map(|x| (x - 0.5) * 1.1 + 0.5)
        }
        3 => [(0.2126 * r + 0.7152 * g + 0.0722 * b - 0.5) * 1.17 + 0.5; 3],
        4 => sat([r, g, b].map(|x| ((x - 0.5) * 0.85 + 0.5) * 1.09), 0.82),
        5 => sat([r, g, b].map(|x| (x - 0.5) * 1.13 + 0.5), 1.27),
        _ => [r, g, b],
    }
}
impl Edit {
    pub fn photo(
        &self,
        path: &Path,
        dcp: Option<&Path>,
        crop: Crop,
        preview: bool,
    ) -> Result<DynamicImage> {
        let mut im = if film::raw(path) {
            let b = film::decoder(
                &mut &fs::read(path)?[..],
                &std::env::current_exe()?.with_file_name("film"),
                if self.auto_wb { "auto" } else { "camera" },
            )?;
            if b.len() < 24 || &b[..4] != b"RAW1" {
                return Err("RAW 解码失败".into());
            }
            let w = u32::from_le_bytes(b[4..8].try_into()?);
            let h = u32::from_le_bytes(b[8..12].try_into()?);
            let count = w as u64 * h as u64;
            if count == 0 || count > 80_000_000 || b.len() as u64 != 24 + 6 * count {
                return Err("RAW 尺寸异常".into());
            }
            let data = b[24..]
                .chunks_exact(2)
                .map(|a| {
                    (encode(u16::from_le_bytes([a[0], a[1]]) as f32 / 65535.) * 65535.).round()
                        as u16
                })
                .collect();
            DynamicImage::ImageRgb16(
                image::ImageBuffer::from_raw(w, h, data).ok_or("RAW 长度异常")?,
            )
        } else {
            crate::crop::oriented(path)?
        };
        let [mut ev, contrast, saturation, weight, strength, amount] =
            self.values.map(|v| v as f32 / 100.);
        let mut look = self.look;
        let mut blend = 1.;
        if self.auto {
            let small = im.thumbnail(180, 180).to_rgb8();
            let (mut light, mut warm) = (0., 0.);
            for p in small.pixels() {
                let [r, g, b] = p.0.map(|x| x as f32);
                light += 0.299 * r + 0.587 * g + 0.114 * b;
                warm += r - b
            }
            ev += (10.
                * (118. / (light / small.pixels().len() as f32).max(1.))
                    .log2()
                    .clamp(-1., 1.))
            .round()
                / 10.;
            if look == 0 {
                let face = portrait(&im);
                #[cfg(windows)]
                let scene = std::env::current_exe().ok().and_then(|exe| {
                    let model = exe.with_file_name("film").join("mobilenet.onnx");
                    crate::intelligence::model(&model, "labels", &small)
                        .ok()?
                        .split_whitespace()
                        .next()?
                        .parse::<usize>()
                        .ok()
                });
                #[cfg(not(windows))]
                let scene: Option<usize> = None;
                let face = face || matches!(scene, Some(981..=983));
                let bias = warm / small.pixels().len() as f32;
                let clipped = small
                    .pixels()
                    .filter(|p| p.0.iter().any(|&v| v > 247))
                    .count() as f32
                    / small.pixels().len() as f32;
                blend = if face {
                    0.42
                } else {
                    (0.25 + bias.abs() / 80.).min(0.85)
                } * (1. - clipped);
                look = if face {
                    4
                } else if matches!(scene, Some(970 | 972..=980 | 984..=990)) {
                    blend = 0.38 * (1. - clipped);
                    5
                } else if matches!(scene, Some(924..=969)) {
                    blend = 0.32 * (1. - clipped);
                    1
                } else if warm > 0. {
                    2
                } else {
                    1
                }
            }
        }
        let n = SIZES[self.size];
        if preview && im.width().max(im.height()) > n {
            im = im.thumbnail(n, n)
        }
        let mut pixels = crop.apply(im).into_rgb16();
        let profile = dcp.map(|p| Profile::read(p, weight)).transpose()?;
        let lut = self.cube.as_deref().map(Grid::cube).transpose()?;
        let gain = ev.exp2();
        if profile.is_none()
            && lut.is_none()
            && blend == 1.
            && accelerate(&mut pixels, [gain, contrast, saturation, look as f32])
        {
            return Ok(DynamicImage::ImageRgb16(pixels));
        }
        for px in pixels.pixels_mut() {
            let base = sat(
                px.0.map(|x| (x as f32 / 65535. * gain - 0.5) * contrast + 0.5),
                saturation,
            );
            let mut q = tone(base, look);
            if blend < 1. {
                q = std::array::from_fn(|i| base[i] + (q[i] - base[i]) * blend)
            }
            if let Some(t) = &profile {
                q = t.apply(q, strength)
            }
            if let Some(t) = &lut {
                q = t.grade(q, amount, self.skin)
            }
            px.0 = q.map(|x| (x * 65535.).round() as u16)
        }
        Ok(DynamicImage::ImageRgb16(pixels))
    }
}
pub fn tiff(photo: DynamicImage, wide: bool, native: bool) -> Result<Vec<u8>> {
    let mut im = photo.into_rgb16();
    if wide && !native && !accelerate(&mut im, [1., 1., 1., 6.]) {
        for p in im.pixels_mut() {
            p.0 = p3(p.0.map(|x| linear(x as f32 / 65535.)))
                .map(|v| (encode(v) * 65535.).round() as u16)
        }
    }
    let mut out = Cursor::new(Vec::new());
    let icc: &[u8] = if wide {
        include_bytes!("../../public/p3.icc")
    } else {
        include_bytes!("../../public/srgb.icc")
    };
    let (width, height) = im.dimensions();
    let mut enc = image::codecs::tiff::TiffEncoder::new(&mut out);
    enc.set_icc_profile(icc.to_vec())?;
    enc.write_image(
        DynamicImage::ImageRgb16(im).as_bytes(),
        width,
        height,
        image::ExtendedColorType::Rgb16,
    )?;
    // ICC.1 requires TIFF type UNDEFINED. image 0.25 writes BYTE.
    let mut data = out.into_inner();
    let start = u32::from_ne_bytes(data[4..8].try_into()?) as usize;
    let count = u16::from_ne_bytes(data[start..start + 2].try_into()?) as usize;
    for tag in data[start + 2..].chunks_exact_mut(12).take(count) {
        if tag[..2] == 34675u16.to_ne_bytes() {
            tag[2..4].copy_from_slice(&7u16.to_ne_bytes());
            return Ok(data);
        }
    }
    Err("写入 ICC 失败".into())
}
fn fix_exif(b: &mut [u8], w: u32, h: u32) -> Result<()> {
    let le = match b.get(..2) {
        Some(b"II") => true,
        Some(b"MM") => false,
        _ => return Err("EXIF 字节序无效".into()),
    };
    let read = |buf: &[u8], pos: usize, n: usize| -> Result<usize> {
        let mut v = 0;
        for i in 0..n {
            v = v * 256
                + *buf
                    .get(pos + if le { n - i - 1 } else { i })
                    .ok_or("EXIF 越界")? as usize
        }
        Ok(v)
    };
    let mut dir = read(b, 4, 4)?;
    for depth in 0..2 {
        let count = read(b, dir, 2)?;
        let mut next = 0;
        for i in 0..count {
            let p = dir + 2 + i * 12;
            let tag = read(b, p, 2)?;
            if tag == 34665 {
                next = read(b, p + 8, 4)?;
                continue;
            }
            let val = match tag {
                274 => 1,
                256 | 40962 => w,
                257 | 40963 => h,
                40961 => 1,
                _ => continue,
            };
            let n = match read(b, p + 2, 2)? {
                3 => 2,
                4 => 4,
                _ => continue,
            };
            for j in 0..n {
                *b.get_mut(p + 8 + j).ok_or("EXIF 截断")? =
                    (val >> (8 * if le { j } else { n - j - 1 })) as u8
            }
        }
        let end = dir + 2 + count * 12;
        if depth == 0 {
            b.get_mut(end..end + 4).ok_or("EXIF 截断")?.fill(0)
        }
        if next == 0 {
            break;
        }
        dir = next
    }
    Ok(())
}
pub fn jpeg(im: &DynamicImage, source: &Path, exif: bool) -> Result<Vec<u8>> {
    let mut buf = vec![];
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 98);
    enc.set_icc_profile(include_bytes!("../../public/srgb.icc").to_vec())?;
    if exif && matches!(film::ext(source).as_str(), "jpg" | "jpeg") {
        let mut decoder = image::ImageReader::open(source)?.into_decoder()?;
        if let Some(mut b) = decoder.exif_metadata()? {
            fix_exif(&mut b, im.width(), im.height())?;
            enc.set_exif_metadata(b)?
        }
    }
    enc.encode_image(&im.to_rgb8())?;
    Ok(buf)
}
pub fn check(e: &str, l: &str, custom: bool, target: bool) -> Result<String> {
    let root = std::env::current_exe()?.with_file_name("film").join("data");
    let mut files: Vec<String> = match e {
        "jtl" => vec!["../../JTL-1.3.4/Jiangtherapee-to-Leica-1.3.4-Windows-x64.exe".into()],
        "fuji_x100vi" => vec![format!("film/x100vi_{l}.bin")],
        "fotufilm" => vec!["film/fotufilm/fotufilm.bin".into()],
        "hasselblad_x2d" => vec!["film/anycam/hasselblad_x2d.bin".into()],
        "oppo_x9u_master" => vec!["film/oppo/oppo_master.bin".into()],
        "arri_logc3" => vec!["film/arri/display_sdr.bin".into()],
        "leica_llog" if !custom => vec![format!("film/llog/{l}.bin")],
        "leica_m9" | "leica_m240p" | "leica_m10r" => vec![
            format!("film/anycam/{e}.bin"),
            format!(
                "film/anycam/{}.bin",
                match e {
                    "leica_m9" => "awb_p3",
                    "leica_m240p" => "m240_awb",
                    _ => "m10r_awb",
                }
            ),
        ],
        _ => vec![],
    };
    if e == "arri_logc3" && l != "standard" {
        files.push(format!("film/arri/look_{l}.bin"))
    }
    if !target && e == "hasselblad_x2d" {
        files.push("film/anycam/hasselblad_x2d_adobe.dcp".into())
    }
    if !target && e == "oppo_x9u_master" {
        files.push("dcp/oppo_x9u_wide.dcp".into())
    }
    if e != "jtl" {
        files.extend([
            "../film.jar".into(),
            "../runtime/bin/java.exe".into(),
            "../raw.exe".into(),
        ])
    }
    files.retain(|f| {
        !root
            .join(f)
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() > 0)
    });
    Ok(if files.is_empty() {
        "当前风格资源已找到".into()
    } else {
        format!("缺少 {}", files.join(" · "))
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};
    #[test]
    fn output_profiles_and_precision() -> Result<()> {
        for wide in [false, true] {
            let mut im = DynamicImage::new_rgb16(64, 64);
            im.as_mut_rgb16()
                .unwrap()
                .put_pixel(0, 0, Rgb([53421, 222, 10003]));
            let bytes = tiff(im, wide, false)?;
            let mut dec = image::ImageReader::new(Cursor::new(bytes))
                .with_guessed_format()?
                .into_decoder()?;
            let icc: &[u8] = if wide {
                include_bytes!("../../public/p3.icc")
            } else {
                include_bytes!("../../public/srgb.icc")
            };
            assert_eq!(dec.icc_profile()?.unwrap(), icc);
            let image = DynamicImage::from_decoder(dec)?;
            assert_eq!(image.color(), image::ColorType::Rgb16);
            assert_eq!(
                image.to_rgb16().get_pixel(0, 0).0 == [53421, 222, 10003],
                !wide
            );
        }
        Ok(())
    }
    #[test]
    fn tiny_tiff_profile() -> Result<()> {
        let bytes = tiff(DynamicImage::new_rgb16(1, 1), true, false)?;
        let mut dec = image::codecs::tiff::TiffDecoder::new(Cursor::new(bytes))?;
        assert_eq!(
            dec.icc_profile()?.as_deref(),
            Some(include_bytes!("../../public/p3.icc").as_slice())
        );
        Ok(())
    }
    #[test]
    fn jpeg_metadata_opt_in() -> Result<()> {
        let d = tempfile::tempdir()?;
        let path = d.path().join("test.jpg");
        let mut data = Vec::new();
        let mut encoder = image::codecs::jpeg::JpegEncoder::new(&mut data);
        encoder.set_exif_metadata(
            b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".to_vec(),
        )?;
        encoder.encode_image(&RgbImage::new(40, 80))?;
        fs::write(&path, data)?;
        let photo = Edit {
            auto: true,
            ..Default::default()
        }
        .photo(&path, None, Default::default(), false)?;
        assert_eq!(photo.width(), 80);
        for keep in [true, false] {
            let mut decoder =
                image::codecs::jpeg::JpegDecoder::new(Cursor::new(jpeg(&photo, &path, keep)?))?;
            assert_eq!(decoder.exif_metadata()?.is_some(), keep);
            assert_eq!(
                decoder.orientation()?,
                image::metadata::Orientation::NoTransforms
            );
        }
        Ok(())
    }
    #[test]
    fn hdr_crop() -> Result<()> {
        let d = tempfile::tempdir()?;
        let path = d.path().join("a.jpg");
        let base = RgbImage::new(64, 32);
        let gain = RgbImage::from_pixel(32, 16, Rgb([124, 42, 12]));
        fs::write(&path, crate::hdr::encode(&base, &gain)?)?;
        let crop = Crop {
            ratio: 1,
            ..Default::default()
        };
        let im = Edit::default().photo(&path, None, crop, false)?;
        let out = crate::hdr::rebuild(&path, jpeg(&im, &path, false)?, crop)?;
        let offset = out.windows(2).rposition(|v| v == [255, 216]).unwrap();
        assert_eq!(
            image::load_from_memory(&out[offset..])?
                .to_rgb8()
                .dimensions(),
            (16, 16)
        );
        assert_eq!(
            image::load_from_memory(&out)?.to_rgb8().dimensions(),
            (32, 32)
        );
        Ok(())
    }
    #[test]
    fn exif_rotation() -> Result<()> {
        let mut data = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".to_vec();
        fix_exif(&mut data, 1, 2)?;
        assert_eq!(data[18], 1);
        Ok(())
    }
    #[test]
    fn cube_channels_and_log() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("identity.cube");
        let mut text = String::from("LUT_3D_SIZE 2\n");
        for n in 0..8 {
            text += &format!("{} {} {}\n", n & 1, n >> 1 & 1, n >> 2)
        }
        fs::write(&file, text)?;
        let grid = Grid::cube(&file)?;
        let p = [0.12, 0.7, 0.45];
        let q = grid.grade(p, 1., false);
        for i in 0..3 {
            assert!((p[i] - q[i]).abs() < 1e-6)
        }
        let bin = file.with_extension("bin");
        fs::write(&bin, library(&file)?)?;
        assert_eq!(library(&bin)?.len(), 116);
        Ok(())
    }
    #[test]
    fn profile_strength() -> Result<()> {
        let d = tempfile::tempdir()?;
        let path = d.path().join("a.dcp");
        let mut bytes = b"IIRC\x08\0\0\0\x01\0".to_vec();
        bytes.extend(51109u16.to_le_bytes());
        bytes.extend(11u16.to_le_bytes());
        bytes.extend(1u32.to_le_bytes());
        bytes.extend(1f32.to_le_bytes());
        fs::write(&path, bytes)?;
        let pr = Profile::read(&path, 1.)?;
        assert!((pr.apply([0.5; 3], 0.)[0] - 0.5).abs() < 0.001);
        assert!(pr.apply([0.5; 3], 1.)[0] > 0.68);
        Ok(())
    }
}

fn portrait(im: &DynamicImage) -> bool {
    let small = if im.width().max(im.height()) > 400 {
        im.thumbnail(400, 400).to_rgb8()
    } else {
        im.to_rgb8()
    };
    crate::composition::face(&small).is_some()
}

fn accelerate(
    pixels: &mut image::ImageBuffer<image::Rgb<u16>, Vec<u16>>,
    params: [f32; 4],
) -> bool {
    #[cfg(windows)]
    {
        unsafe extern "C" {
            fn ga_compute(input: *const u16, out: *mut u16, count: u32, params: *const f32)
            -> bool;
        }
        if pixels.len() >= 3 * 262144 && pixels.len() / 3 <= u32::MAX as usize {
            let mut result = vec![0u16; pixels.len()];
            // ga_compute reads/writes three u16 components per pixel, and never retains buffers.
            if unsafe {
                ga_compute(
                    pixels.as_ptr(),
                    result.as_mut_ptr(),
                    (pixels.len() / 3) as u32,
                    params.as_ptr(),
                )
            } {
                pixels.copy_from_slice(&result);
                return true;
            }
        }
    }
    false
}
