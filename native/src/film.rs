// Local LibRaw and JVM pipes.
use std::{
    io::{self, Read},
    process::{Command, Stdio},
};
static JVM: std::sync::Mutex<Option<std::process::Child>> = std::sync::Mutex::new(None);
fn hide(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}
pub fn decoder(req: &mut &[u8], dir: &std::path::Path, mode: &str) -> io::Result<Vec<u8>> {
    if !matches!(mode, "sensor" | "camera" | "auto") {
        return Err(io::Error::other("RAW 模式无效"));
    }
    let mut cmd = Command::new(dir.join(if cfg!(windows) { "raw.exe" } else { "raw" }));
    hide(&mut cmd);
    let mut child = cmd
        .arg(mode)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let sent = io::copy(req, &mut child.stdin.take().unwrap());
    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "LibRaw {:?} · {}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr)
                .chars()
                .take(180)
                .collect::<String>()
        )));
    }
    sent?;
    Ok(output.stdout)
}

fn dispatch(
    child: &mut std::process::Child,
    req: &mut &[u8],
) -> io::Result<Result<Vec<u8>, String>> {
    use std::io::Write;
    let size = req.len() as u32;
    let pipe = child.stdin.as_mut().unwrap();
    pipe.write_all(&size.to_be_bytes())?;
    if io::copy(req, pipe)? != size as u64 {
        return Err(io::Error::other("显影数据不完整"));
    }
    pipe.flush()?;
    let stream = child.stdout.as_mut().unwrap();
    let mut header = [0; 4];
    stream.read_exact(&mut header)?;
    let n = i32::from_be_bytes(header);
    if !(-4096..=1_020_000_000).contains(&n) || n == 0 {
        return Err(io::Error::other("显影响应异常"));
    }
    let mut data = vec![0u8; n.unsigned_abs() as usize];
    stream.read_exact(&mut data)?;
    if n < 0 {
        return Ok(Err(String::from_utf8_lossy(&data).into_owned()));
    }
    Ok(Ok(data))
}
fn run(req: &mut &[u8]) -> io::Result<Vec<u8>> {
    let dir = std::env::current_exe()?.parent().unwrap().join("film");
    let mut slot = JVM.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(child) = slot.as_mut() {
        if child.try_wait()?.is_some() {
            *slot = None
        }
    }
    if slot.is_none() {
        #[cfg(windows)]
        let mut cmd = Command::new(dir.join("runtime/bin/java.exe"));
        #[cfg(not(windows))]
        let mut cmd = Command::new("java");
        hide(&mut cmd);
        *slot = Some(
            cmd.current_dir(dir)
                .args([
                    "-Xmx4g",
                    "-Djava.awt.headless=true",
                    "-Dfile.encoding=UTF-8",
                    "-jar",
                    "film.jar",
                    "worker",
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .spawn()?,
        );
    }
    let child = slot.as_mut().unwrap();
    match dispatch(child, req) {
        Ok(result) => result.map_err(io::Error::other),
        Err(err) => {
            let _ = child.kill();
            let _ = child.wait();
            *slot = None;
            Err(err)
        }
    }
}
use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn ext(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}
pub fn raw(p: &Path) -> bool {
    matches!(
        ext(p).as_str(),
        "dng"
            | "cr2"
            | "cr3"
            | "nef"
            | "arw"
            | "raf"
            | "rw2"
            | "orf"
            | "3fr"
            | "raw"
            | "pef"
            | "srw"
            | "nrw"
            | "iiq"
    )
}
pub fn render(
    p: &Path,
    e: &str,
    l: &str,
    src: Option<PathBuf>,
    dst: Option<PathBuf>,
    crop: crate::crop::Crop,
    settings: &crate::controls::Settings,
    hdr: bool,
    preview: bool,
    edit: &crate::editor::Edit,
    wide: bool,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    if e == "jtl" {
        let result = if matches!(ext(p).as_str(), "avif" | "gif" | "heif" | "heic") {
            let temp = tempfile::Builder::new().suffix(".png").tempfile()?;
            crate::crop::oriented(p)?.save(temp.path())?;
            crate::jtl::render(temp.path(), &format!("{l}/png/tif"))?
        } else {
            crate::jtl::render(p, &format!("{l}/{}/tif", ext(p)))?
        };
        if preview && crop == Default::default() {
            return Ok(result);
        }
        return crate::editor::tiff(crop.apply(image::load_from_memory(&result)?), wide, false);
    }
    for p in src.iter().chain(dst.iter()) {
        if !crate::profile(p) {
            return Err("DCP 不可用，请重新导入".into());
        }
    }
    if src.is_none() && (dst.is_none() || e.starts_with("fuji")) {
        return Err("请先选择 DCP".into());
    }
    let mut wb = [1f32; 3];
    let (w, h, rgb) = if raw(p) {
        let bytes = fs::read(p)?;
        let mut b = decoder(
            &mut &bytes[..],
            &std::env::current_exe()?.parent().unwrap().join("film"),
            if src.is_some() { "sensor" } else { "camera" },
        )?;
        if b.len() < 24 || &b[..4] != b"RAW1" {
            return Err("RAW 解码失败".into());
        }
        for i in 0..3 {
            wb[i] = f32::from_le_bytes(b[12 + i * 4..16 + i * 4].try_into()?)
        }
        let w = u32::from_le_bytes(b[4..8].try_into()?);
        let h = u32::from_le_bytes(b[8..12].try_into()?);
        b.drain(..24);
        (w, h, b)
    } else {
        let im = crate::crop::oriented(p)?.to_rgb16();
        let v = im
            .iter()
            .flat_map(|v| {
                let x = *v as f32 / 65535.;
                let y = if x <= 0.04045 {
                    x / 12.92
                } else {
                    ((x + 0.055) / 1.055).powf(2.4)
                };
                ((y * 65535.).round() as u16).to_le_bytes()
            })
            .collect::<Vec<_>>();
        (im.width(), im.height(), v)
    };
    if w as u64 * h as u64 > 80000000 || rgb.len() != w as usize * h as usize * 6 {
        return Err("图像尺寸异常".into());
    }
    let limit = crate::editor::SIZES[edit.size];
    let (w, h, rgb) = if preview && w.max(h) > limit {
        // Average the linear sensor samples before running the full film pipeline.
        let scaled = |v: u32| ((v as u64 * limit as u64 / w.max(h) as u64) as u32).max(1);
        let (dw, dh) = (scaled(w), scaled(h));
        let span = |i: u32, a: u32, b: u32| {
            let at = |x: u32| (x as u64 * a as u64 / b as u64) as u32;
            at(i)..at(i + 1)
        };
        let mut reduced = Vec::with_capacity((dw * dh * 6) as usize);
        for row in 0..dh {
            for col in 0..dw {
                let mut sum = [0u64; 3];
                let mut count = 0;
                for y in span(row, h, dh) {
                    for x in span(col, w, dw) {
                        let offset = ((y * w + x) * 6) as usize;
                        for (c, total) in sum.iter_mut().enumerate() {
                            let i = offset + 2 * c;
                            *total += u16::from_le_bytes([rgb[i], rgb[i + 1]]) as u64;
                        }
                        count += 1;
                    }
                }
                for value in sum {
                    reduced.extend(((value / count) as u16).to_le_bytes())
                }
            }
        }
        (dw, dh, reduced)
    } else {
        (w, h, rgb)
    };
    let mut packet = Vec::with_capacity(rgb.len() + 8192);
    let mut field = |b: &[u8]| {
        packet.extend((b.len() as u32).to_be_bytes());
        packet.extend_from_slice(b)
    };
    let log = if e == "leica_llog" {
        edit.logs
            .get(l)
            .map(|p| crate::editor::library(p))
            .transpose()?
    } else {
        None
    };
    let imported = u8::from(log.is_some());
    let request_p3 = u8::from(wide);
    let options = settings.wire();
    let noise = settings.value("noise");
    let kernel = settings.value("kernel");
    let edge = u8::from(settings.value("edge") == "true");
    let want_gain = u8::from(hdr);
    let bias = -if raw(p) && src.is_some() { 0. } else { 0.935 };
    field(
        format!(
            "{e}\n{l}\n{options}\n{w},{h},{},{},{},{bias},1,0,{noise},{kernel},{want_gain},{imported},1,{edge},{request_p3}",
            wb[0], wb[1], wb[2]
        )
        .as_bytes(),
    );
    for path in [src.filter(|_| raw(p)), dst] {
        if let Some(path) = path {
            if fs::metadata(&path)?.len() > 32000000 {
                return Err("DCP 超过 32 MB".into());
            }
            field(&fs::read(path)?)
        } else {
            field(&[])
        }
    }
    if let Some(bytes) = log {
        field(&bytes)
    }
    packet.extend(rgb);
    let b = run(&mut &packet[..])?;
    drop(packet);
    let n = w as usize * h as usize * 12;
    if hdr {
        let map_size = (w / 2 * h / 2 * 3) as usize;
        if w < 2 || h < 2 || b.len() != n + map_size {
            return Err("HDR 增益图尺寸异常".into());
        }
        let map = image::RgbImage::from_raw(w / 2, h / 2, b[n..].to_vec()).ok_or("增益图无效")?;
        let rgb = b[..n]
            .chunks_exact(4)
            .map(|c| (f32::from_le_bytes(c.try_into().unwrap()) * 255.).round() as u8)
            .collect();
        let base = image::RgbImage::from_raw(w, h, rgb).ok_or("底图无效")?;
        let (x, y, cw, ch) = crop.bounds(w, h);
        if cw < 2 || ch < 2 {
            return Err("HDR 裁剪尺寸过小".into());
        }
        let (base, map) = if cw == w && ch == h {
            (base, map)
        } else {
            (
                image::imageops::crop_imm(&base, x, y, cw, ch).to_image(),
                image::RgbImage::from_fn(cw / 2, ch / 2, |i, j| {
                    *map.get_pixel((x / 2 + i).min(w / 2 - 1), (y / 2 + j).min(h / 2 - 1))
                }),
            )
        };
        return Ok(crate::hdr::encode(&base, &map)?);
    }
    if b.len() != n + usize::from(wide) {
        return Err("显影数据长度异常".into());
    }
    let native = wide && b[n] == 1;
    let pix = b[..n]
        .chunks_exact(4)
        .map(|a| (f32::from_le_bytes(a.try_into().unwrap()).clamp(0., 1.) * 65535.).round() as u16)
        .collect();
    let im = image::ImageBuffer::<image::Rgb<u16>, Vec<u16>>::from_raw(w, h, pix)
        .ok_or("显影数据异常")?;
    crate::editor::tiff(
        crop.apply(image::DynamicImage::ImageRgb16(im)),
        wide,
        native,
    )
}
pub fn preview(path: &Path) -> Result<std::sync::Arc<gpui::RenderImage>, String> {
    preview_at(path, 1920)
}
pub fn preview_at(path: &Path, limit: u32) -> Result<std::sync::Arc<gpui::RenderImage>, String> {
    Ok(preview_pair(path, limit, false)?.0)
}
type Pic = std::sync::Arc<gpui::RenderImage>;
pub fn preview_pair(path: &Path, limit: u32, managed: bool) -> Result<(Pic, Option<Pic>), String> {
    let mut display = None;
    let mut make = || -> Result<_, Box<dyn std::error::Error>> {
        if path.to_string_lossy().ends_with(".galleryproof.jpg") {
            return crate::hdr::preview_proof(path);
        }
        if matches!(ext(path).as_str(), "heic" | "heif" | "avif") {
            let photo = crate::crop::oriented(path)?;
            return Ok(if photo.width().max(photo.height()) > limit {
                photo.thumbnail(limit, limit)
            } else {
                photo
            }
            .into_rgba8());
        }
        if !raw(path) {
            let mut decoder = image::ImageReader::open(path)?
                .with_guessed_format()?
                .into_decoder()?;
            use image::ImageDecoder;
            let orientation = decoder.orientation()?;
            let profile = decoder.icc_profile()?;
            let p3 = profile.as_deref() == Some(include_bytes!("../../public/p3.icc").as_slice());
            let (w, h) = decoder.dimensions();
            if w as u64 * h as u64 > 80000000 {
                return Err("预览超过 8000 万像素".into());
            }
            let photo = image::DynamicImage::from_decoder(decoder)?;
            let mut small = if w.max(h) > limit {
                photo.thumbnail(limit, limit)
            } else {
                photo
            };
            small.apply_orientation(orientation);
            if managed && let Some(icc) = profile {
                display = monitor(&small.to_rgba8(), &icc);
            }
            if p3 {
                small = crate::crop::to_srgb(small)
            }
            return Ok(small.into_rgba8());
        }
        let mut cmd = Command::new(
            std::env::current_exe()?
                .with_file_name("film")
                .join("raw.exe"),
        );
        hide(&mut cmd);
        let out = cmd.arg("camera").stdin(fs::File::open(path)?).output()?;
        let b = &out.stdout;
        if !out.status.success() || b.len() < 24 || &b[..4] != b"RAW1" {
            return Err("无法读取 RAW".into());
        }
        let w = u32::from_le_bytes(b[4..8].try_into()?);
        let h = u32::from_le_bytes(b[8..12].try_into()?);
        if w == 0
            || h == 0
            || w as u64 * h as u64 > 80000000
            || b.len() != 24 + w as usize * h as usize * 6
        {
            return Err("RAW 尺寸异常".into());
        }
        let long = w.max(h);
        let dim = |v: u32| ((v as u64 * long.min(limit) as u64 / long as u64) as u32).max(1);
        let (dw, dh) = (dim(w), dim(h));
        static GAMMA: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
        let lut = GAMMA.get_or_init(|| {
            (0..65536)
                .map(|i| (255. * (i as f32 / 65535.).powf(1. / 2.2)) as u8)
                .collect()
        });
        Ok(image::RgbaImage::from_fn(dw, dh, |x, y| {
            let offset = 24 + ((y * h / dh * w + x * w / dw) * 6) as usize;
            let channel =
                |i: usize| lut[u16::from_le_bytes([b[offset + i], b[offset + i + 1]]) as usize];
            image::Rgba([channel(0), channel(2), channel(4), 255])
        }))
    };
    let mut rgba = make().map_err(|e| e.to_string())?;
    if managed && display.is_none() {
        display = monitor(&rgba, include_bytes!("../../public/srgb.icc"))
    }
    for px in rgba.chunks_exact_mut(4) {
        px.swap(0, 2)
    }
    Ok((crate::inspect::frame(rgba), display))
}

fn monitor(rgba: &image::RgbaImage, profile: &[u8]) -> Option<Pic> {
    #[cfg(windows)]
    {
        unsafe extern "C" {
            fn ga_icc(
                profile: *const u8,
                length: u32,
                src: *mut u8,
                dst: *mut u8,
                w: u32,
                h: u32,
            ) -> bool;
        }
        let mut source = rgba.clone();
        for p in source.pixels_mut() {
            p.0.swap(0, 2)
        }
        let (w, h) = rgba.dimensions();
        let mut dst = image::RgbaImage::new(w, h);
        if unsafe {
            ga_icc(
                profile.as_ptr(),
                profile.len() as u32,
                source.as_mut_ptr(),
                dst.as_mut_ptr(),
                w,
                h,
            )
        } {
            for (p, a) in dst.pixels_mut().zip(rgba.pixels()) {
                p[3] = a[3]
            }
            return Some(crate::inspect::frame(dst));
        }
    }
    None
}
