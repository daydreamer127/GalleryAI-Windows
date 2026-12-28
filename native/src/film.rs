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
// Share one bounded linear frame between the viewer and editor; never pin thumbnails.
pub fn decode_file(path: &Path, mode: &str, cache: bool) -> io::Result<std::sync::Arc<Vec<u8>>> {
    type Entry = (
        PathBuf,
        String,
        u64,
        std::time::SystemTime,
        std::sync::Arc<Vec<u8>>,
    );
    static LAST: std::sync::Mutex<Option<Entry>> = std::sync::Mutex::new(None);
    let meta = path.metadata()?;
    let stamp = meta.modified()?;
    if cache
        && let Some((p, m, len, t, data)) = LAST.lock().unwrap().as_ref()
        && p == path
        && m == mode
        && *len == meta.len()
        && *t == stamp
    {
        return Ok(data.clone());
    }
    let mut cmd = Command::new(
        std::env::current_exe()?
            .with_file_name("film")
            .join("raw.exe"),
    );
    hide(&mut cmd);
    let out = cmd.arg(mode).stdin(fs::File::open(path)?).output()?;
    let modern = mode == "android";
    let magic = if modern { b"RAW2" } else { b"RAW1" };
    if !out.status.success()
        || out.stdout.len() < if modern { 44 } else { 24 }
        || &out.stdout[..4] != magic
    {
        return Err(io::Error::other("RAW 解码失败"));
    }
    let data = std::sync::Arc::new(out.stdout);
    if cache {
        let budget = raw_budget();
        *LAST.lock().unwrap() = (data.len() <= budget).then(|| {
            (
                path.to_owned(),
                mode.to_owned(),
                meta.len(),
                stamp,
                data.clone(),
            )
        })
    }
    Ok(data)
}
fn dispatch(
    child: &mut std::process::Child,
    req: &[u8],
    pixels: &[u8],
) -> io::Result<Result<Vec<u8>, String>> {
    use std::io::Write;
    let size = req.len() + pixels.len();
    if size > 550_000_000 {
        return Ok(Err("显影请求超过引擎容量".into()));
    }
    let size = size as u32;
    let pipe = child.stdin.as_mut().unwrap();
    pipe.write_all(&size.to_be_bytes())?;
    pipe.write_all(req)?;
    pipe.write_all(pixels)?;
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
fn run(req: &[u8], pixels: &[u8]) -> io::Result<Vec<u8>> {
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
    match dispatch(child, req, pixels) {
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
    jpeg: bool,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let finish = |image: image::DynamicImage, native: bool| {
        let photo = if crop == Default::default() {
            image
        } else {
            crop.apply(image)
        };
        let (photo, native) = edit.after_film(photo, native, wide)?;
        if jpeg {
            crate::editor::jpeg_profile(photo, p, edit.exif, wide, native)
        } else {
            crate::editor::tiff(photo, wide, native)
        }
    };
    if e == "jtl" {
        // JTL 1.3.4 does not recognize the generic .raw suffix. Keep native
        // camera extensions intact for its own spectral pipeline.
        let result = if ext(p) == "raw" {
            let temp = tempfile::Builder::new().suffix(".tif").tempfile()?;
            crate::editor::Edit::default()
                .decode_input(p)?
                .save(temp.path())?;
            crate::jtl::render(temp.path(), &format!("{l}/tif/tif"))?
        } else if matches!(ext(p).as_str(), "avif" | "gif" | "heif" | "heic" | "bmp") {
            let temp = tempfile::Builder::new().suffix(".png").tempfile()?;
            crate::crop::oriented(p)?.save(temp.path())?;
            crate::jtl::render(temp.path(), &format!("{l}/png/tif"))?
        } else {
            crate::jtl::render(p, &format!("{l}/{}/tif", ext(p)))?
        };
        if (preview || !jpeg) && !edit.post && !wide && crop == Default::default() {
            return Ok(result);
        }
        return finish(image::load_from_memory(&result)?, false);
    }
    for p in src.iter().chain(dst.iter()) {
        if !crate::profile(p) {
            return Err("DCP 不可用，请重新导入".into());
        }
    }
    if src.is_none() {
        return Err("请先选择源 DCP".into());
    }
    let (mut bias, mut headroom, mut bv) = (if raw(p) { 0f32 } else { -0.935 }, 1f32, 1500i32);
    let mut wb = [1f32; 3];
    let raw_data;
    let (w, h, rgb) = if raw(p) {
        raw_data = decode_file(p, "android", true)?;
        let b = &raw_data;
        let offset = {
            let read = |i: usize| f32::from_le_bytes(b[i..i + 4].try_into().unwrap());
            bias = read(24);
            headroom = read(28);
            if bias == 0. && ext(p) == "dng" {
                bias = crate::metadata::baseline(p).unwrap_or(0.)
            }
            if !headroom.is_finite() || headroom <= 0. {
                return Err("RAW 高光余量异常".into());
            }
            let ev = read(32);
            if ev.is_finite() {
                bv = ((ev as f64 + bias as f64 - 5.) * 256.).round_ties_even() as i32;
            }
            44
        };
        for i in 0..3 {
            wb[i] = f32::from_le_bytes(b[12 + i * 4..16 + i * 4].try_into()?)
        }
        let w = u32::from_le_bytes(b[4..8].try_into()?);
        let h = u32::from_le_bytes(b[8..12].try_into()?);
        (w, h, std::borrow::Cow::Borrowed(&b[offset..]))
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
        (im.width(), im.height(), std::borrow::Cow::Owned(v))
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
        (dw, dh, std::borrow::Cow::Owned(reduced))
    } else {
        (w, h, rgb)
    };
    let mut packet = Vec::with_capacity(8192);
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
    let request_p3 = u8::from(wide || hdr);
    let options = settings.wire();
    let noise = settings.value("noise");
    let kernel = settings.value("kernel");
    let edge = u8::from(settings.value("edge") == "true");
    let want_gain = u8::from(hdr);

    field(
        format!(
            "{e}\n{l}\n{options}\n{w},{h},{},{},{},{bias},{headroom},0,{noise},{kernel},{want_gain},{imported},1,{edge},{request_p3},{bv}",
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
    // The packet includes exact DCP/LUT payloads, WB, dimensions and engine parameters.
    // Keep only one preview result. Never substitute a proxy for an export.
    type FilmKey = (PathBuf, u64, std::time::SystemTime, Vec<u8>);
    static LAST_FILM: std::sync::Mutex<Option<(FilmKey, std::sync::Arc<Vec<u8>>)>> =
        std::sync::Mutex::new(None);
    let meta = p.metadata()?;
    let cacheable = preview && packet.len() < 8 * 1024 * 1024 && (w as u64 * h as u64) <= 6_000_000;
    let stamp = meta.modified()?;
    let hit = if cacheable {
        LAST_FILM
            .lock()
            .unwrap()
            .as_ref()
            .filter(|((path, len, time, data), _)| {
                path == p && *len == meta.len() && *time == stamp && *data == packet
            })
            .map(|(_, b)| b.clone())
    } else {
        None
    };
    crate::job::check()?;
    let b = if let Some(b) = hit {
        b
    } else {
        let b = std::sync::Arc::new(run(&packet, &rgb)?);
        if cacheable {
            *LAST_FILM.lock().unwrap() =
                Some(((p.to_owned(), meta.len(), stamp, packet.clone()), b.clone()));
        }
        b
    };
    crate::job::check()?;
    drop(rgb);
    drop(packet);
    let n = w as usize * h as usize * 12;
    if hdr {
        let map_size = (w / 2 * h / 2 * 3) as usize;
        if w < 2 || h < 2 || b.len() != n + 1 + map_size {
            return Err("HDR 增益图尺寸异常".into());
        }
        let map =
            image::RgbImage::from_raw(w / 2, h / 2, b[n + 1..].to_vec()).ok_or("增益图无效")?;
        let native = b[n] == 1;
        let (x, y, cw, ch) = crop.bounds(w, h);
        if cw < 2 || ch < 2 {
            return Err("HDR 裁剪尺寸过小".into());
        }
        // Read only the selected rectangle. Keep unedited HDR at three bytes
        // per pixel; avoid allocating another full-sized floating-point frame.
        let mut rgb = Vec::new();
        let mut bytes = Vec::new();
        let count = cw as usize * ch as usize * 3;
        if edit.post {
            rgb.try_reserve_exact(count)?
        } else {
            bytes.try_reserve_exact(count)?
        }
        for row in y..y + ch {
            crate::job::check()?;
            let pos = (row as usize * w as usize + x as usize) * 12;
            let values = b[pos..pos + cw as usize * 12]
                .chunks_exact(4)
                .map(|c| f32::from_le_bytes(c.try_into().unwrap()));
            if edit.post {
                rgb.extend(values)
            } else {
                bytes.extend(values.map(|v| (v * 255.).round() as u8))
            }
        }
        drop(b);
        let map = if cw == w && ch == h {
            map
        } else {
            image::RgbImage::from_fn(cw / 2, ch / 2, |i, j| {
                *map.get_pixel((x / 2 + i).min(w / 2 - 1), (y / 2 + j).min(h / 2 - 1))
            })
        };
        if !edit.post {
            let base = image::RgbImage::from_raw(cw, ch, bytes).ok_or("HDR 底图无效")?;
            return Ok(crate::hdr::encode_space(base, map, native, wide)?);
        }
        let base = image::Rgb32FImage::from_raw(cw, ch, rgb).ok_or("HDR 底图无效")?;
        return crate::hdr::post_film(base, map, native, wide, edit);
    }
    if b.len() != n + usize::from(wide) {
        return Err("显影数据长度异常".into());
    }
    let native = wide && b[n] == 1;
    if edit.post && native == wide {
        let pixels = b[..n]
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes(c.try_into().unwrap()))
            .collect();
        drop(b);
        return finish(
            image::DynamicImage::ImageRgb32F(
                image::Rgb32FImage::from_raw(w, h, pixels).ok_or("浮点成片无效")?,
            ),
            native,
        );
    }
    let pix = b[..n]
        .chunks_exact(4)
        .map(|a| (f32::from_le_bytes(a.try_into().unwrap()).clamp(0., 1.) * 65535.).round() as u16)
        .collect();
    let im = image::ImageBuffer::<image::Rgb<u16>, Vec<u16>>::from_raw(w, h, pix)
        .ok_or("显影数据异常")?;
    finish(image::DynamicImage::ImageRgb16(im), native)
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
            let mut decoder = crate::crop::decoder(path)?;
            use image::ImageDecoder;
            let profile = decoder.icc_profile()?;
            let orientation = decoder.orientation()?;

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
            if managed && let Some(icc) = profile.as_deref() {
                display = monitor(&small.to_rgba8(), icc);
            }
            small = crate::crop::manage(small, profile.as_deref(), false)?;
            return Ok(small.into_rgba8());
        }
        let b = decode_file(path, "camera", managed)?;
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

// MEMORYSTATUSEX contains two DWORDs followed by seven DWORDLONG fields.
fn raw_budget() -> usize {
    #[repr(C)]
    struct Status {
        length: u32,
        load: u32,
        total: u64,
        available: u64,
        rest: [u64; 5],
    }
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(status: *mut Status) -> i32;
    }
    let mut status = Status {
        length: std::mem::size_of::<Status>() as u32,
        load: 0,
        total: 0,
        available: 0,
        rest: [0; 5],
    };
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return 256 << 20;
    }
    (status.available as usize / 8).min(512 << 20)
}
