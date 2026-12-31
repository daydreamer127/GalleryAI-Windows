// LibRaw front end and synchronous in-process AnyCam renderer.
use std::{io, process::Command};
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
pub fn decode_file(
    path: &Path,
    mode: &str,
    cache: bool,
) -> io::Result<std::sync::Arc<crate::reduce::Decoded>> {
    type Entry = (
        PathBuf,
        String,
        u64,
        std::time::SystemTime,
        std::sync::Arc<crate::reduce::Decoded>,
    );
    static LAST: std::sync::Mutex<Option<Entry>> = std::sync::Mutex::new(None);
    let meta = path.metadata()?;
    let stamp = meta.modified()?;
    if cache {
        let mut last = LAST.lock().unwrap();
        if let Some((p, m, len, t, data)) = last.as_ref()
            && p == path
            && m == mode
            && *len == meta.len()
            && *t == stamp
        {
            return Ok(data.clone());
        }
        // Release the previous sensor buffer before the decoder allocates the next.
        last.take();
    }
    let mut cmd = Command::new(
        std::env::current_exe()?
            .with_file_name("film")
            .join("raw.exe"),
    );
    hide(&mut cmd);
    let out = cmd.arg(mode).stdin(fs::File::open(path)?).output()?;
    let modern = matches!(mode, "anycam" | "anycam-adaptive");
    if out.status.code() == Some(8) {
        return Err(io::Error::other(format!(
            "RAW 校准失败 · {}",
            String::from_utf8_lossy(&out.stderr)
        )));
    }
    if out.status.code() == Some(5) && out.stderr.starts_with(b"Insufficient RAM") {
        return Err(io::Error::other(
            "超高像素 RAW 可用内存不足，请关闭其他应用后重试",
        ));
    }
    if !out.status.success() {
        return Err(io::Error::other("RAW 解码失败"));
    }
    let data = std::sync::Arc::new(crate::reduce::Decoded::parse(out.stdout, modern)?);
    if cache {
        let budget = raw_budget();
        *LAST.lock().unwrap() = (data.bytes.len() <= budget).then(|| {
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
// One draft belongs to exactly one source, engine and calibration.
pub struct Draft {
    pub edge: u32,
    pub id: u64,
    pub image: Option<image::DynamicImage>,
    pub prepared: Option<(serde_json::Value, Vec<u8>, Option<tempfile::TempDir>)>,
}
impl Draft {
    // Cards stay in memory. Never encode, write EXIF or run full post edits.
    fn paint(
        &mut self,
        look: &str,
        custom: Option<&PathBuf>,
        crop: crate::crop::Crop,
    ) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let (req, input, _) = self.prepared.as_mut().ok_or("缺少缩略图底片")?;
        req["look"] = look.into();
        req["custom"] = serde_json::json!(custom);
        let bytes = crate::optics::run(req, input, 0)?;
        let w = req["w"].as_u64().ok_or("无效宽度")? as u32;
        let h = req["h"].as_u64().ok_or("无效高度")? as u32;
        let data = bytes
            .chunks_exact(2)
            .map(|v| u16::from_le_bytes([v[0], v[1]]))
            .collect();
        let image = image::DynamicImage::ImageRgb16(
            image::ImageBuffer::from_raw(w, h, data).ok_or("缩略图尺寸异常")?,
        );
        self.image = Some(crop.apply(image));
        Ok(Vec::new())
    }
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
    draft: Option<&mut Draft>,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let arri_p3 = settings.arri_p3(e);
    if arri_p3
        && !std::env::current_exe()?
            .with_file_name("optics")
            .join("arri_p3.py")
            .is_file()
    {
        return Err("请更新整套 optics 运行库后启用 ARRI P3".into());
    }
    let wide = wide || arri_p3;
    let finish = |image: image::DynamicImage, native: bool| {
        let photo = if e != "jtl" || crop == Default::default() {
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
            crate::jtl::render(temp.path(), l, preview, settings)?
        } else if matches!(ext(p).as_str(), "avif" | "gif" | "heif" | "heic" | "bmp") {
            let temp = tempfile::Builder::new().suffix(".png").tempfile()?;
            crate::crop::oriented(p)?.save(temp.path())?;
            crate::jtl::render(temp.path(), l, preview, settings)?
        } else {
            crate::jtl::render(p, l, preview, settings)?
        };
        if let Some(d) = draft {
            d.image = Some(crop.apply(result));
            return Ok(Vec::new());
        }
        return finish(result, false);
    }
    let custom = if e == "leica_llog" {
        edit.logs.get(l)
    } else {
        None
    };
    if draft.as_ref().is_some_and(|d| d.prepared.is_some())
        && let Some(d) = draft
    {
        return d.paint(l, custom, crop);
    }
    let dst = dst.filter(|_| crate::targets::accepts_target(e));
    for p in src.iter().chain(dst.iter()) {
        if !crate::profile(p) {
            return Err("DCP 不可用，请重新导入".into());
        }
    }
    if src.is_none() {
        return Err("请先选择源 DCP".into());
    }
    if !crate::optics::available() {
        return Err("AnyCam 运行库不完整，请重新安装当前版本的 optics".into());
    }
    let (mut bias, mut headroom) = (if raw(p) { 0f32 } else { -0.935 }, 1f32);
    let mut ev100 = None;
    let mut wb = [1f32; 3];
    let raw_data = if raw(p) {
        let mode = match settings.0.get("adaptive").map(String::as_str) {
            Some("low" | "medium" | "high") => "anycam-adaptive",
            _ => "anycam",
        };
        Some(decode_file(p, mode, true)?)
    } else {
        None
    };
    let (w, h, rgb) = if let Some(frame) = raw_data.as_ref() {
        let b = &frame.bytes;
        {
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
                ev100 = Some(ev);
            }
        }
        for i in 0..3 {
            wb[i] = f32::from_le_bytes(b[12 + i * 4..16 + i * 4].try_into()?)
        }
        (
            frame.width,
            frame.height,
            std::borrow::Cow::Borrowed(frame.pixels()),
        )
    } else {
        let im = crate::crop::working(p, arri_p3)?.to_rgb16();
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
    if w == 0
        || h == 0
        || w as u64 * h as u64 > 110000000
        || rgb.len() != w as usize * h as usize * 6
    {
        return Err("图像尺寸异常".into());
    }
    let limit = draft
        .as_ref()
        .map_or(crate::editor::SIZES[edit.size], |d| d.edge);
    let (w, h, proxy) = if preview && w.max(h) > limit {
        let scaled = |v: u32| ((v as u64 * limit as u64 / w.max(h) as u64) as u32).max(1);
        let (dw, dh) = (scaled(w), scaled(h));
        crate::job::check()?;
        let buf = match raw_data.as_ref() {
            Some(frame) if draft.is_none() => frame.proxy(dw, dh, raw_budget()),
            // Draft owns its tiny buffer. Do not evict the main proxy.
            _ => std::sync::Arc::new(crate::reduce::linear(&rgb, w, h, dw, dh)),
        };
        (dw, dh, Some(buf))
    } else {
        (w, h, None)
    };
    let input = proxy.as_ref().map_or(rgb.as_ref(), |buf| buf.as_slice());
    let (dst, _target_dir) = crate::targets::resolve(e, dst)?;
    let mut req = serde_json::json!({
        "settings":settings.0, "path":std::path::absolute(p)?,
        "w":w, "h":h, "head":headroom, "wb":wb, "bias":bias, "ev100":ev100,
        "assets":std::env::current_exe()?.with_file_name("film").join("data"),
        "engine":e, "look":l, "src":std::path::absolute(src.as_ref().ok_or("缺少源 DCP")?)?,
        "dst":dst, "custom":custom, "srgb_input":!raw(p), "p3_input":arri_p3 && !raw(p), "wide":wide || hdr, "hdr":hdr
    });
    if let Some(d) = draft {
        req["draft_id"] = d.id.into();
        d.prepared = Some((req, input.to_vec(), _target_dir));
        return d.paint(l, custom, crop);
    }
    let map_len = if hdr {
        (w / 2) as usize * (h / 2) as usize * 3
    } else {
        0
    };
    crate::job::check()?;
    let bytes = crate::optics::run(&req, input, map_len)?;
    let (pixels, gain) = bytes.split_at(input.len());
    drop(proxy);
    drop(rgb);
    drop(raw_data);
    let (x, y, cw, ch) = crop.bounds(w, h);
    if hdr && (cw < 2 || ch < 2) {
        return Err("HDR 裁剪尺寸过小".into());
    }
    let mut data = Vec::new();
    data.try_reserve_exact(cw as usize * ch as usize * 3)
        .map_err(|_| "显影裁剪内存不足")?;
    for row in y..y + ch {
        crate::job::check()?;
        let start = (row as usize * w as usize + x as usize) * 6;
        data.extend(
            pixels[start..start + cw as usize * 6]
                .chunks_exact(2)
                .map(|v| u16::from_le_bytes([v[0], v[1]])),
        );
    }
    let base = image::ImageBuffer::<image::Rgb<u16>, Vec<u16>>::from_raw(cw, ch, data)
        .ok_or("显影尺寸异常")?;
    if hdr {
        let map = image::RgbImage::from_fn(cw / 2, ch / 2, |i, j| {
            let k = (((y / 2 + j) * (w / 2) + x / 2 + i) * 3) as usize;
            image::Rgb([gain[k], gain[k + 1], gain[k + 2]])
        });
        drop(bytes);
        let im = image::DynamicImage::ImageRgb16(base);
        let capacity = if arri_p3 { 10. } else { 5. };
        if edit.post {
            return crate::hdr::post_film(im.into_rgb32f(), map, true, wide, edit, capacity);
        }
        return Ok(crate::hdr::encode_range(
            im.into_rgb8(),
            map,
            true,
            wide,
            capacity,
        )?);
    }
    drop(bytes);
    finish(image::DynamicImage::ImageRgb16(base), wide)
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
            let (proof, wide) = crate::hdr::preview_proof(path, limit)?;
            if managed {
                display = monitor(&proof, crate::color::icc(wide));
            }
            return Ok(if wide {
                crate::crop::to_srgb(image::DynamicImage::ImageRgba8(proof)).into_rgba8()
            } else {
                proof
            });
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
            if w == 0 || h == 0 || w as u64 * h as u64 > 110000000 {
                return Err("预览超过 1.1 亿像素".into());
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
        let frame = decode_file(path, "camera", managed)?;
        let (w, h) = (frame.width, frame.height);
        let b = frame.pixels();
        let long = w.max(h);
        let dim = |v: u32| ((v as u64 * long.min(limit) as u64 / long as u64) as u32).max(1);
        let (dw, dh) = (dim(w), dim(h));
        static GAMMA: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
        let lut = GAMMA.get_or_init(|| {
            (0..65536)
                .map(|i| (255. * crate::color::encode(i as f32 / 65535.)) as u8)
                .collect()
        });
        Ok(image::RgbaImage::from_fn(dw, dh, |x, y| {
            let row = u64::from(y) * u64::from(h) / u64::from(dh);
            let col = u64::from(x) * u64::from(w) / u64::from(dw);
            let offset = (row * u64::from(w) + col) as usize * 6;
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

pub(crate) fn monitor(rgba: &image::RgbaImage, profile: &[u8]) -> Option<Pic> {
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
    (status.available as usize / 8).min(672 << 20)
}
