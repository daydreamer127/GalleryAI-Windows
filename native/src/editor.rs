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
    pub local: [i32; 6],
    pub region: usize,
    pub subject_model: Option<PathBuf>,
    pub grade: crate::grading::Grade,
    pub post: bool,
    pub linear_ev: bool,
    pub zones: [i32; 3],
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
            local: crate::local::DEFAULT,
            region: 0,
            subject_model: None,
            grade: Default::default(),
            post: false,
            linear_ev: true,
            zones: [0; 3],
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
        // Cache only a bounded display proxy. Export and auto metering keep full input.
        if preview && !self.auto && SIZES[self.size] <= 4096 {
            type Key = (PathBuf, u64, std::time::SystemTime, bool, bool, usize);
            static CACHE: std::sync::Mutex<Option<(Key, DynamicImage)>> =
                std::sync::Mutex::new(None);
            let m = path.metadata()?;
            let key = (
                path.to_owned(),
                m.len(),
                m.modified()?,
                self.auto_wb,
                self.p3,
                self.size,
            );
            let cached = CACHE
                .lock()
                .unwrap()
                .as_ref()
                .filter(|(k, _)| k == &key)
                .map(|(_, im)| im.clone());
            let im = if let Some(im) = cached {
                im
            } else {
                let mut im = self.decode_input(path)?;
                crate::job::check()?;
                let n = SIZES[self.size];
                if im.width().max(im.height()) > n {
                    im = im.thumbnail(n, n);
                }
                if im.as_bytes().len() <= 100_663_296 {
                    *CACHE.lock().unwrap() = Some((key, im.clone()));
                }
                im
            };
            crate::job::check()?;
            return self.grade(im, dcp, crop, true);
        }
        self.grade(self.decode_input(path)?, dcp, crop, preview)
    }

    pub fn decode_input(&self, path: &Path) -> Result<DynamicImage> {
        let im = if film::raw(path) {
            let b = film::decode_file(path, if self.auto_wb { "auto" } else { "camera" }, true)?;
            if b.len() < 24 || &b[..4] != b"RAW1" {
                return Err("RAW 解码失败".into());
            }
            let w = u32::from_le_bytes(b[4..8].try_into()?);
            let h = u32::from_le_bytes(b[8..12].try_into()?);
            let count = w as u64 * h as u64;
            if count == 0 || count > 110_000_000 || b.len() as u64 != 24 + 6 * count {
                return Err("RAW 尺寸异常".into());
            }
            let data = b[24..]
                .chunks_exact(2)
                .map(|a| {
                    (encode(u16::from_le_bytes([a[0], a[1]]) as f32 / 65535.) * 65535.).round()
                        as u16
                })
                .collect();
            crate::crop::manage(
                DynamicImage::ImageRgb16(
                    image::ImageBuffer::from_raw(w, h, data).ok_or("RAW 长度异常")?,
                ),
                None,
                self.p3,
            )?
        } else {
            crate::crop::working(path, self.p3)?
        };
        Ok(im)
    }
    pub fn grade(
        &self,
        mut im: DynamicImage,
        dcp: Option<&Path>,
        crop: Crop,
        preview: bool,
    ) -> Result<DynamicImage> {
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
        let mut frame = if crop == Crop::default() {
            im
        } else {
            crop.apply(im)
        };
        let floating = matches!(frame, DynamicImage::ImageRgb32F(_));
        if !floating {
            frame = DynamicImage::ImageRgb16(frame.into_rgb16());
        }
        crate::job::check()?;
        let profile = dcp.map(|p| Profile::read(p, weight)).transpose()?;
        let lut = self.cube.as_deref().map(Grid::cube).transpose()?;
        let gain = ev.exp2();
        let active = self.local[..3] != [0; 3];
        let mut mask = Vec::<u8>::new();
        if active && self.region >= 5 {
            #[cfg(windows)]
            {
                use base64::Engine;
                let path = self
                    .subject_model
                    .as_deref()
                    .ok_or("请先在智能索引中导入 U²-Net 主体模型")?;
                let proxy = frame.thumbnail_exact(320, 320).into_rgb8();
                type MaskKey = (PathBuf, std::time::SystemTime, Vec<u8>);
                static LAST: std::sync::Mutex<Option<(MaskKey, Vec<u8>)>> =
                    std::sync::Mutex::new(None);
                let key = (
                    path.to_owned(),
                    path.metadata()?.modified()?,
                    proxy.as_raw().clone(),
                );
                let cached = LAST
                    .lock()
                    .unwrap()
                    .as_ref()
                    .filter(|(k, _)| k == &key)
                    .map(|(_, m)| m.clone());
                mask = if let Some(m) = cached {
                    m
                } else {
                    let result = crate::intelligence::model(path, "subject", &proxy)?;
                    let mut m = base64::engine::general_purpose::STANDARD
                        .decode(result.split_whitespace().nth(2).ok_or("未检测到主体")?)?;
                    if m.len() == 6400 {
                        crate::local::refine(&mut m, &proxy);
                        *LAST.lock().unwrap() = Some((key, m.clone()));
                    }
                    m
                };
            }
            if mask.len() != 6400 {
                return Err("主体蒙版无效".into());
            }
        }
        let graded = self.grade.active();
        if !graded
            && !floating
            && !active
            && self.zones == [0; 3]
            && profile.is_none()
            && lut.is_none()
            && blend == 1.
            && accelerate(
                frame.as_mut_rgb16().unwrap(),
                [
                    gain,
                    contrast,
                    saturation,
                    look as f32
                        + if self.linear_ev && gain != 1. {
                            10.
                        } else {
                            0.
                        },
                ],
            )
        {
            return Ok(frame);
        }
        let (w, h) = (frame.width(), frame.height());
        let apply = |x: u32, y: u32, mut input: [f32; 3]| {
            if active {
                let weight = crate::local::weight(
                    self.region,
                    self.local,
                    (x as f32 + 0.5) / w as f32,
                    (y as f32 + 0.5) / h as f32,
                    &mask,
                );
                input = crate::local::grade(input, self.local, weight, self.p3);
            }
            if self.zones != [0; 3] {
                input = zone_grade(input, self.zones, self.p3);
            }
            let base = sat(
                input.map(|x| {
                    let v = if self.linear_ev && gain != 1. {
                        encode(linear(x) * gain)
                    } else {
                        x * gain
                    };
                    (v - 0.5) * contrast + 0.5
                }),
                saturation,
            );
            let mut q = tone(base, look);
            if blend < 1. {
                q = std::array::from_fn(|i| base[i] + (q[i] - base[i]) * blend)
            }
            // Legacy looks expect bounded sRGB. Carry out-of-gamut residuals around them.
            let bridge = self.p3 && (profile.is_some() || lut.is_some());
            let mut residual = [0.; 3];
            if bridge {
                let rgb = convert(q.map(linear), true, false);
                let bounded = rgb.map(|x| x.clamp(0., 1.));
                residual = std::array::from_fn(|i| rgb[i] - bounded[i]);
                q = bounded.map(encode);
            }
            if let Some(t) = &profile {
                q = t.apply(q, strength)
            }
            if let Some(t) = &lut {
                q = t.grade(q, amount, self.skin)
            }
            if bridge {
                q = p3(std::array::from_fn(|i| linear(q[i]) + residual[i])).map(encode);
            }
            if graded {
                q = self.grade.apply(q)
            }
            q
        };
        if let Some(buf) = frame.as_mut_rgb32f() {
            tiles(buf.as_mut(), w, |x, y, p| apply(x, y, p))?;
        } else {
            tiles(frame.as_mut_rgb16().unwrap().as_mut(), w, |x, y, p| {
                apply(x, y, p.map(|v| v as f32 / 65535.)).map(|v| (v * 65535.).round() as u16)
            })?;
        }
        Ok(frame)
    }
}
// Workers own disjoint RGB rows. Bound concurrency and check cancellation per tile.
fn tiles<T: Copy + Send>(
    buf: &mut [T],
    width: u32,
    apply: impl Fn(u32, u32, [T; 3]) -> [T; 3] + Sync,
) -> Result<()> {
    if buf.is_empty() {
        return Ok(());
    }
    let stride = width as usize * 3;
    let rows = buf.len() / stride;
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(8)
        .min(buf.len().div_ceil(786432));
    let span = rows.div_ceil(workers) * stride;
    let cancel = crate::job::token();
    let process = |start: usize, part: &mut [T]| {
        for (r, row) in part.chunks_mut(stride).enumerate() {
            if cancel
                .as_ref()
                .is_some_and(|v| v.load(std::sync::atomic::Ordering::Relaxed))
            {
                return;
            }
            for (x, p) in row.chunks_exact_mut(3).enumerate() {
                let q = apply(x as u32, (start + r) as u32, [p[0], p[1], p[2]]);
                p.copy_from_slice(&q);
            }
        }
    };
    if workers == 1 {
        process(0, buf)
    } else {
        std::thread::scope(|scope| {
            for (i, part) in buf.chunks_mut(span).enumerate() {
                let process = &process;
                scope.spawn(move || process(i * (span / stride), part));
            }
        });
    }
    crate::job::check()?;
    Ok(())
}
fn output_pixels(
    photo: DynamicImage,
    wide: bool,
    native: bool,
) -> image::ImageBuffer<image::Rgb<u16>, Vec<u16>> {
    let mut im = photo.into_rgb16();
    if wide && !native && !accelerate(&mut im, [1., 1., 1., 6.]) {
        for p in im.pixels_mut() {
            p.0 = p3(p.0.map(|x| linear(x as f32 / 65535.)))
                .map(|v| (encode(v) * 65535.).round() as u16)
        }
    }
    im
}
pub fn tiff(photo: DynamicImage, wide: bool, native: bool) -> Result<Vec<u8>> {
    let im = output_pixels(photo, wide, native);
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
#[cfg(test)]
fn jpeg(im: &DynamicImage, source: &Path, exif: bool) -> Result<Vec<u8>> {
    jpeg_profile(im.clone(), source, exif, false, false)
}
pub fn jpeg_profile(
    im: DynamicImage,
    source: &Path,
    exif: bool,
    wide: bool,
    native: bool,
) -> Result<Vec<u8>> {
    let im = if wide && !native {
        DynamicImage::ImageRgb16(output_pixels(im, true, false))
    } else {
        im
    };
    let mut buf = vec![];
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 98);
    enc.set_icc_profile(crate::color::icc(wide).to_vec())?;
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
pub fn check(e: &str, l: &str, custom: bool, arri_p3: bool) -> Result<String> {
    let root = std::env::current_exe()?.with_file_name("film").join("data");
    if e == "jtl" {
        crate::jtl::check(l)?;
        return Ok("JTL 运行库与当前风格已找到".into());
    }
    if !crate::optics::available() {
        return Ok("缺少 AnyCam 运行库，请检查 optics".into());
    }
    let mut files: Vec<String> = vec!["../raw.exe".into()];
    match e {
        "hasselblad_x2d" => {
            files.push("../../optics/upstream/assets/x2d/hasselblad_x2d.bin".into());
        }
        "arri_logc3" => {
            if arri_p3 {
                files.push("../../optics/arri_p3.py".into());
            }
            let external = std::env::var_os("ANYCAM_ARRI_DIR").map(std::path::PathBuf::from);
            let lut = if arri_p3 {
                "LUTs/ARRI_LogC3-to-St2084_2K_P3-D65_DW203_v2_65.cube"
            } else {
                "LUTs/ARRI_LogC3-to-Gamma24_Rec709_D65-Classic_33.cube"
            };
            if !external.as_ref().is_some_and(|dir| dir.join(lut).is_file()) {
                files.push(if arri_p3 {
                    format!("film/arri/{lut}")
                } else {
                    "film/arri/display_sdr.bin".into()
                });
            }
            if l != "standard"
                && !external.is_some_and(|dir| {
                    dir.join("LookLibrary").read_dir().is_ok_and(|mut it| {
                        it.any(|r| {
                            r.is_ok_and(|f| {
                                let n = f.file_name();
                                let name = n.to_string_lossy();
                                name.starts_with(&format!("{l} ")) && name.ends_with(".cube")
                            })
                        })
                    })
                })
            {
                files.push(format!("film/arri/look_{l}.bin"))
            }
        }
        "leica_llog" if !custom && std::env::var_os("ANYCAM_LLOG_DIR").is_none() => {
            files.push(format!("film/llog/{l}.bin"))
        }
        _ => {}
    }
    files.retain(|f| {
        !root
            .join(f)
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() > 0)
    });
    Ok(if files.is_empty() {
        "AnyCam 已安装，显影时核验机身校准与风格".into()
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

#[test]
fn p3_jpeg_matches_tiff() -> Result<()> {
    let photo = DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        32,
        32,
        image::Rgb([211, 45, 80]),
    ));
    let data = jpeg_profile(photo.clone(), Path::new("test.png"), false, true, false)?;
    let expected = image::load_from_memory(&tiff(photo, true, false)?)?.into_rgb8();
    let mut dec = image::codecs::jpeg::JpegDecoder::new(Cursor::new(data))?;
    assert_eq!(dec.icc_profile()?.as_deref(), Some(icc(true)));
    let actual = DynamicImage::from_decoder(dec)?.into_rgb8();
    for i in 0..3 {
        assert!(actual.get_pixel(0, 0)[i].abs_diff(expected.get_pixel(0, 0)[i]) < 4)
    }
    Ok(())
}

fn zone_grade(input: [f32; 3], zones: [i32; 3], wide: bool) -> [f32; 3] {
    let rgb = input.map(linear);
    let weights = if wide {
        [0.229, 0.692, 0.079]
    } else {
        [0.2126, 0.7152, 0.0722]
    };
    let y = encode(rgb.iter().zip(weights).map(|(x, k)| x * k).sum()).clamp(0., 1.);
    let [lo, mid, hi] = zones.map(|v| v as f32 * 0.01);
    let ev = lo * (1. - y).powi(2) + mid * 4. * y * (1. - y) + hi * y * y;
    let scale = ev.exp2();
    rgb.map(|x| encode(x * scale))
}
#[test]
fn zones_select_luminance() {
    assert!(zone_grade([0.15; 3], [100, 0, 0], true)[0] > 0.18);
    assert!(zone_grade([0.9; 3], [0, 0, -100], false)[0] < 0.8);
}
#[test]
fn native_p3_edit_roundtrip() -> Result<()> {
    let d = tempfile::tempdir()?;
    let p = d.path().join("wide.tif");
    let im = DynamicImage::ImageRgb16(image::ImageBuffer::from_pixel(
        4,
        4,
        image::Rgb([62000, 8000, 2000]),
    ));
    fs::write(&p, tiff(im, true, true)?)?;
    let e = Edit {
        p3: true,
        ..Default::default()
    };
    for preview in [false, true] {
        assert_eq!(
            e.photo(&p, None, Default::default(), preview)?
                .to_rgb16()
                .get_pixel(0, 0)
                .0,
            [62000, 8000, 2000]
        );
    }
    Ok(())
}

pub fn export_copy(
    p: &std::path::Path,
    edit: &Edit,
    profile: Option<&std::path::Path>,
    as_tiff: bool,
) -> Result<()> {
    use std::io::Write;
    let im = edit.photo(p, profile, Default::default(), false)?;
    let data = if as_tiff {
        tiff(im, edit.p3, edit.p3)?
    } else {
        jpeg_profile(im, p, edit.exif, edit.p3, edit.p3)?
    };
    let mut f = tempfile::NamedTempFile::new_in(p.parent().ok_or("无源目录")?)?;
    f.write_all(&data)?;
    let stem = p.file_stem().ok_or("无文件名")?.to_string_lossy();
    let ext = if as_tiff { "tif" } else { "jpg" };
    for n in 1..10000 {
        let out = p.with_file_name(format!("{stem}-batch-{n}.{ext}"));
        match f.persist_noclobber(out) {
            Ok(_) => return Ok(()),
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => f = e.file,
            Err(e) => return Err(e.error.into()),
        }
    }
    Err("没有可用文件名".into())
}

#[test]
fn batch_never_overwrites_and_grades_center() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let p = dir.path().join("photo.png");
    image::RgbImage::from_pixel(33, 33, image::Rgb([100; 3])).save(&p)?;
    let mut edit = Edit::default();
    edit.region = 1;
    edit.local[0] = 100;
    let existing = dir.path().join("photo-batch-1.tif");
    fs::write(&existing, b"keep")?;
    export_copy(&p, &edit, None, true)?;
    export_copy(&p, &edit, None, false)?;
    assert_eq!(fs::read(existing)?, b"keep");
    for name in ["photo-batch-2.tif", "photo-batch-1.jpg"] {
        let im = image::open(dir.path().join(name))?.into_rgb8();
        assert!(im.get_pixel(16, 16)[0] > 130);
        assert!(im.get_pixel(0, 0)[0].abs_diff(100) < 3);
    }
    assert_eq!(image::open(p)?.into_rgb8().get_pixel(16, 16)[0], 100);
    Ok(())
}

#[test]
fn exposure_pipeline_versions() -> Result<()> {
    let mut edit = Edit::default();
    edit.values[0] = 100;
    for legacy in [false, true] {
        edit.linear_ev = !legacy;
        let im =
            DynamicImage::ImageRgb16(image::ImageBuffer::from_pixel(2, 2, image::Rgb([20000; 3])));
        let value = edit
            .grade(im, None, Default::default(), false)?
            .into_rgb16()
            .get_pixel(0, 0)[0];
        if legacy {
            assert_eq!(value, 40000)
        } else {
            assert!((linear(value as f32 / 65535.) - 2. * linear(20000. / 65535.)).abs() < 0.0001)
        }
    }
    Ok(())
}

impl Edit {
    pub fn after_film(
        &self,
        photo: DynamicImage,
        native: bool,
        wide: bool,
    ) -> Result<(DynamicImage, bool)> {
        if !self.post {
            return Ok((photo, native));
        }
        let input = crate::crop::manage(photo, Some(icc(native)), wide)?;
        Ok((self.grade(input, None, Default::default(), false)?, wide))
    }
}
#[test]
fn film_post_is_optional_and_converts_once() -> Result<()> {
    let mut e = Edit::default();
    e.values[0] = 100;
    let photo = DynamicImage::ImageRgb16(image::ImageBuffer::from_pixel(
        4,
        4,
        image::Rgb([20000, 9000, 4000]),
    ));
    let (original, native) = e.after_film(photo.clone(), false, true)?;
    assert!(!native);
    assert_eq!(original.to_rgb16(), photo.to_rgb16());
    e.post = true;
    e.p3 = true;
    let (adjusted, native) = e.after_film(photo.clone(), false, true)?;
    assert!(native);
    let expected = p3([20000., 9000., 4000.].map(|v| linear(v / 65535.) * 2.));
    for (v, x) in adjusted
        .into_rgb16()
        .get_pixel(0, 0)
        .0
        .into_iter()
        .zip(expected)
    {
        assert!((v as f32 - encode(x) * 65535.).abs() < 3.);
    }
    Ok(())
}

#[test]
fn grade_preview_film_and_export() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let p = dir.path().join("red.png");
    image::RgbImage::from_pixel(16, 16, image::Rgb([255, 0, 0])).save(&p)?;
    let mut edit = Edit::default();
    edit.grade.hsl[0][1] = -100;
    edit.post = true;
    for preview in [true, false] {
        let im = edit.photo(&p, None, Default::default(), preview)?;
        assert_eq!(im.to_rgb16().get_pixel(0, 0).0, [32768; 3]);
    }
    let (im, _) = edit.after_film(image::open(&p)?, false, false)?;
    assert_eq!(im.to_rgb16().get_pixel(0, 0).0, [32768; 3]);
    export_copy(&p, &edit, None, true)?;
    assert_eq!(
        image::open(dir.path().join("red-batch-1.tif"))?
            .to_rgb16()
            .get_pixel(0, 0)
            .0,
        [32768; 3]
    );
    Ok(())
}

#[test]
fn parallel_tiles_preserve_coordinates() -> Result<()> {
    let mut a = vec![0u16; 3 * 1031 * 529];
    tiles(&mut a, 1031, |x, y, _| [x as u16, y as u16, 42])?;
    for (i, q) in a.chunks_exact(3).enumerate() {
        assert_eq!(q, [(i % 1031) as u16, (i / 1031) as u16, 42]);
    }
    Ok(())
}
#[test]
fn float_grading_retains_sub_u16_differences() -> Result<()> {
    let mut e = Edit::default();
    e.values[0] = 100;
    let src = image::Rgb32FImage::from_pixel(4, 4, image::Rgb([0.211111, 0.211112, 0.211113]));
    let dst = e.grade(
        DynamicImage::ImageRgb32F(src),
        None,
        Default::default(),
        false,
    )?;
    let q = dst.as_rgb32f().unwrap()[(0, 0)];
    assert!(q[0] < q[1] && q[1] < q[2]);
    Ok(())
}
