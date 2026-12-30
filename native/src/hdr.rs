// Adobe gain-map XMP + Google Container directory and a two-image MPF index.
use image::{RgbImage, codecs::jpeg::JpegEncoder};
fn xmp(body: &str) -> Vec<u8> {
    let xml = format!(
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:hdrgm="http://ns.adobe.com/hdr-gain-map/1.0/" hdrgm:Version="1.0" {body}</rdf:Description></rdf:RDF></x:xmpmeta>"#
    );
    let mut bytes = b"http://ns.adobe.com/xap/1.0/\0".to_vec();
    bytes.extend(xml.bytes());
    let mut segment = vec![255, 225];
    segment.extend(((bytes.len() + 2) as u16).to_be_bytes());
    segment.extend(bytes);
    segment
}
fn jpeg(rgb: &RgbImage) -> image::ImageResult<Vec<u8>> {
    let mut data = Vec::new();
    JpegEncoder::new_with_quality(&mut data, 95).encode_image(rgb)?;
    Ok(data)
}
#[cfg(test)]
pub fn encode(base: &RgbImage, gain: &RgbImage) -> image::ImageResult<Vec<u8>> {
    encode_space(base.clone(), gain.clone(), false, false)
}
#[cfg(test)]
pub fn encode_space(
    base: RgbImage,
    gain: RgbImage,
    native: bool,
    wide: bool,
) -> image::ImageResult<Vec<u8>> {
    encode_range(base, gain, native, wide, 5.)
}
pub fn encode_range(
    mut base: RgbImage,
    mut gain: RgbImage,
    native: bool,
    wide: bool,
    capacity: f32,
) -> image::ImageResult<Vec<u8>> {
    use image::ImageEncoder;
    let (gw, gh) = gain.dimensions();
    let ok = |n: u32, m: u32| m > 0 && (m == n / 2 || m == n.div_ceil(2));
    if !ok(base.width(), gw) || !ok(base.height(), gh) {
        return Err(image::ImageError::IoError(std::io::Error::other(
            "增益图尺寸不匹配",
        )));
    }
    if native != wide {
        let linear: [f32; 256] = std::array::from_fn(|i| crate::color::linear(i as f32 / 255.));
        let factors: [f32; 256] = std::array::from_fn(|i| capacity.powf(i as f32 / 255.));
        // Convert both radiances before deriving the new per-channel gain.
        for (x, y, g) in gain.enumerate_pixels_mut() {
            let mut sum = [0f32; 3];
            let mut high = [0f32; 3];
            let ratio = g.0.map(|v| factors[v as usize]);
            for j in y * 2..if y + 1 == gh {
                base.height()
            } else {
                y * 2 + 2
            } {
                for i in x * 2..if x + 1 == gw { base.width() } else { x * 2 + 2 } {
                    let p = base.get_pixel_mut(i, j);
                    let v = p.0.map(|b| linear[b as usize]);
                    let low = crate::color::convert(v, native, wide);
                    let bright = crate::color::convert(
                        std::array::from_fn(|c| v[c] * ratio[c]),
                        native,
                        wide,
                    );
                    for c in 0..3 {
                        sum[c] += low[c].clamp(0., 1.);
                        high[c] += bright[c].max(0.)
                    }
                    p.0 = low.map(|v| (crate::color::encode(v) * 255.).round() as u8);
                }
            }
            g.0 = std::array::from_fn(|c| {
                ((high[c] / sum[c].max(1e-8)).log(capacity) * 255.).round() as u8
            })
        }
    }
    let mut main = vec![];
    let mut encoder = JpegEncoder::new_with_quality(&mut main, 98);
    encoder
        .set_icc_profile(crate::color::icc(wide).to_vec())
        .map_err(image::ImageError::Unsupported)?;
    encoder.encode_image(&base)?;
    let stops = capacity.log2();
    let mut second = xmp(&format!(
        r#"hdrgm:GainMapMin="0" hdrgm:GainMapMax="{stops}" hdrgm:Gamma="1" hdrgm:OffsetSDR="0" hdrgm:OffsetHDR="0" hdrgm:HDRCapacityMin="0" hdrgm:HDRCapacityMax="{stops}" hdrgm:BaseRenditionIsHDR="False">"#
    ));
    second.extend(iso_segment(true, stops));
    second.splice(0..0, [255, 216]);
    second.extend_from_slice(&jpeg(&gain)?[2..]);
    combine(main, second)
}
fn combine(main: Vec<u8>, second: Vec<u8>) -> image::ImageResult<Vec<u8>> {
    let size = second.len() as u32;
    let mut out = vec![255, 216];
    out.extend(xmp(&format!(r#"xmlns:Container="http://ns.google.com/photos/1.0/container/" xmlns:Item="http://ns.google.com/photos/1.0/container/item/"><Container:Directory><rdf:Seq><rdf:li rdf:parseType="Resource"><Container:Item Item:Semantic="Primary" Item:Mime="image/jpeg"/></rdf:li><rdf:li rdf:parseType="Resource"><Container:Item Item:Semantic="GainMap" Item:Mime="image/jpeg" Item:Length="{size}"/></rdf:li></rdf:Seq></Container:Directory>"#)));

    out.extend(iso_segment(false, 0.));
    let first = (out.len() + 90 + main.len() - 2) as u32;
    let offset = first - out.len() as u32 - 8;
    out.extend_from_slice(b"\xff\xe2\x00\x58MPF\0MM\0*\0\0\0\x08\0\x03");
    for (id, kind, count, value) in [
        (0xb000u16, 7u16, 4u32, 0x30313030u32),
        (0xb001, 4, 1, 2),
        (0xb002, 7, 32, 50),
    ] {
        out.extend(id.to_be_bytes());
        out.extend(kind.to_be_bytes());
        out.extend(count.to_be_bytes());
        out.extend(value.to_be_bytes());
    }
    for n in [0, 0x030000, first, 0, 0, 0, size, offset, 0] {
        out.extend(n.to_be_bytes())
    }
    out.extend_from_slice(&main[2..]);
    debug_assert_eq!(out.len(), first as usize);
    out.extend(second);
    Ok(out)
}
const ISO: &[u8] = b"urn:iso:std:iso:ts:21496:-1\0";
fn iso_segment(map: bool, max: f32) -> Vec<u8> {
    let mut payload = ISO.to_vec();
    payload.extend([0; 4]);
    if map {
        payload.push(0x40);
        for value in [0., max, 0., max, 1., 0., 0.] {
            payload.extend(((value * 1_000_000.).round() as i32).to_be_bytes());
            payload.extend(1_000_000u32.to_be_bytes());
        }
    }
    let mut seg = vec![255, 226];
    seg.extend(((payload.len() + 2) as u16).to_be_bytes());
    seg.extend(payload);
    seg
}
#[derive(Clone, Copy)]
struct Curve {
    capacity_min: f32,
    capacity_max: f32,
    min: f32,
    max: f32,
    gamma: f32,
    sdr: f32,
    hdr: f32,
}
#[cfg(test)]
impl Curve {
    fn apply(self, base: f32, gain: u8) -> f32 {
        let t = (gain as f32 / 255.).powf(1. / self.gamma);
        ((base + self.sdr) * (self.min + (self.max - self.min) * t).exp2() - self.hdr).max(0.)
    }
}
fn iso(bytes: &[u8]) -> Option<[Curve; 3]> {
    let flags = *bytes.get(4)?;
    if bytes[..2] != [0, 0] || flags & 4 != 0 {
        return None;
    }
    let mut words = bytes[5..]
        .chunks_exact(4)
        .map(|v| u32::from_be_bytes(v.try_into().unwrap()));
    let common = if flags & 8 != 0 {
        Some(words.next()?)
    } else {
        None
    };
    let mut read = |signed: bool| {
        let n = words.next()?;
        let d = match common {
            Some(v) => v,
            None => words.next()?,
        };
        (d != 0).then_some((if signed { n as i32 as f32 } else { n as f32 }) / d as f32)
    };
    let capacity_min = read(false)?;
    let capacity_max = read(false)?;
    if capacity_min > capacity_max {
        return None;
    }
    let mut channel = || {
        Some(Curve {
            capacity_min,
            capacity_max,
            min: read(true)?,
            max: read(true)?,
            gamma: read(false)?,
            sdr: read(true)?,
            hdr: read(true)?,
        })
    };
    let c = channel()?;
    Some(if flags & 128 == 0 {
        [c; 3]
    } else {
        [c, channel()?, channel()?]
    })
}
fn adobe(xml: &str) -> Option<[Curve; 3]> {
    if xml.contains("BaseRenditionIsHDR=\"True\"") {
        return None;
    }
    let field = |name: &str, default: f32| -> Option<[f32; 3]> {
        if let Some((_, tail)) = xml.split_once(&format!("hdrgm:{name}=\"")) {
            return Some([tail.split('"').next()?.parse().ok()?; 3]);
        }
        if let Some((_, tail)) = xml.split_once(&format!("<hdrgm:{name}>")) {
            let mut nums = tail
                .split("</hdrgm:")
                .next()?
                .split("<rdf:li>")
                .skip(1)
                .filter_map(|v| v.split('<').next()?.trim().parse().ok());
            return Some([nums.next()?, nums.next()?, nums.next()?]);
        }
        Some([default; 3])
    };
    let capacity_min = field("HDRCapacityMin", 0.)?[0];
    let capacity_max = field("HDRCapacityMax", 1.)?[0];
    let min = field("GainMapMin", 0.)?;
    let max = field("GainMapMax", 1.)?;
    let gamma = field("Gamma", 1.)?;
    let sdr = field("OffsetSDR", 1. / 64.)?;
    let hdr = field("OffsetHDR", 1. / 64.)?;
    Some(std::array::from_fn(|i| Curve {
        capacity_min,
        capacity_max,
        min: min[i],
        max: max[i],
        gamma: gamma[i],
        sdr: sdr[i],
        hdr: hdr[i],
    }))
}
fn map_for(
    path: &std::path::Path,
    crop: crate::crop::Crop,
) -> crate::color::Result<(RgbImage, [Curve; 3])> {
    use image::ImageDecoder;
    let mut dec = crate::crop::decoder(path)?;
    let orientation = dec.orientation()?;
    let data = std::fs::read(path)?;
    for (i, _) in data
        .windows(2)
        .enumerate()
        .skip(1)
        .filter(|(_, m)| *m == [255, 216])
    {
        let mut pos = i + 2;
        let mut curves = None;
        while let Some([255, marker, a, b]) = data.get(pos..pos + 4) {
            if !(224..=239).contains(marker) {
                break;
            }
            let n = u16::from_be_bytes([*a, *b]) as usize;
            if n < 2 {
                break;
            }
            let Some(seg) = data.get(pos + 4..pos + 2 + n) else {
                break;
            };
            if *marker == 226 && seg.starts_with(ISO) {
                curves = iso(&seg[ISO.len()..]).or(curves)
            }
            if *marker == 225 && curves.is_none() && seg.windows(6).any(|s| s == b"hdrgm:") {
                curves = adobe(&String::from_utf8_lossy(seg))
            }
            pos += n + 2
        }
        if let Some(curves) = curves {
            if curves.iter().any(|c| {
                !(0. ..=32.).contains(&c.capacity_min)
                    || !(c.capacity_min..=32.).contains(&c.capacity_max)
                    || !(0.0001..=100.).contains(&c.gamma)
                    || !(-32. ..=32.).contains(&c.min)
                    || !(c.min..=32.).contains(&c.max)
                    || !(0. ..=1.).contains(&c.sdr)
                    || !(0. ..=1.).contains(&c.hdr)
            }) {
                return Err("增益图参数异常".into());
            }
            let mut map = image::load_from_memory(&data[i..])?;
            map.apply_orientation(orientation);
            // Resolve the crop in base-image coordinates before scaling to gain-map space.
            let (mut w, mut h) = dec.dimensions();
            if matches!(
                orientation,
                image::metadata::Orientation::Rotate90
                    | image::metadata::Orientation::Rotate270
                    | image::metadata::Orientation::Rotate90FlipH
                    | image::metadata::Orientation::Rotate270FlipH
            ) {
                std::mem::swap(&mut w, &mut h)
            }
            let (x, y, cw, ch) = crop.bounds(w, h);
            let scale = |v: u32, m: u32, b: u32| (v as u64 * m as u64 / b as u64) as u32;
            let left = scale(x, map.width(), w);
            let top = scale(y, map.height(), h);
            return Ok((
                map.crop_imm(
                    left,
                    top,
                    (scale(x + cw, map.width(), w) - left).max(1),
                    (scale(y + ch, map.height(), h) - top).max(1),
                )
                .into_rgb8(),
                curves,
            ));
        }
    }
    Err("未找到支持的 SDR 底图和 ISO / Adobe 增益图".into())
}
pub fn rebuild(
    path: &std::path::Path,
    main: Vec<u8>,
    crop: crate::crop::Crop,
) -> crate::color::Result<Vec<u8>> {
    let (map, curves) = map_for(path, crop)?;
    use image::ImageDecoder;
    let wide = display_p3(
        image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(&main))?
            .icc_profile()?
            .as_deref(),
    );
    let native = display_p3(crate::crop::decoder(path)?.icc_profile()?.as_deref());
    let base = image::load_from_memory(&main)?.into_rgb8();
    let (w, h) = (base.width().div_ceil(2), base.height().div_ceil(2));
    let map = image::imageops::resize(&map, w, h, image::imageops::FilterType::Triangle);
    let max = curves.iter().map(|v| v.max).fold(1f32, f32::max).min(16.);
    let table = Reconstruction::new(curves, None);
    let gain = RgbImage::from_fn(w, h, |x, y| {
        let mut s = [0f32; 3];
        let mut t = [0f32; 3];
        for j in 2 * y..(2 * y + 2).min(base.height()) {
            for i in 2 * x..(2 * x + 2).min(base.width()) {
                let low = base.get_pixel(i, j).0.map(|v| table.linear[v as usize]);
                let src = crate::color::convert(low, wide, native);
                let target = crate::color::convert(
                    std::array::from_fn(|c| {
                        ((src[c].max(0.) + curves[c].sdr)
                            * table.gain[c][map.get_pixel(x, y)[c] as usize]
                            - curves[c].hdr)
                            .max(0.)
                    }),
                    native,
                    wide,
                );
                for c in 0..3 {
                    s[c] += low[c];
                    t[c] += target[c].max(0.)
                }
            }
        }
        image::Rgb(std::array::from_fn(|c| {
            ((t[c] / s[c].max(1e-8)).log2() / max * 255.).round() as u8
        }))
    });
    let mut second = vec![255, 216];
    second.extend(iso_segment(true, max));
    second.extend(xmp(&format!(r#"hdrgm:GainMapMin="0" hdrgm:GainMapMax="{max}" hdrgm:Gamma="1" hdrgm:OffsetSDR="0" hdrgm:OffsetHDR="0" hdrgm:HDRCapacityMin="0" hdrgm:HDRCapacityMax="{max}" hdrgm:BaseRenditionIsHDR="False">"#)));
    second.extend_from_slice(&jpeg(&gain)?[2..]);
    Ok(combine(main, second)?)
}
#[test]
fn iso_roundtrip() {
    let seg = iso_segment(true, 3.);
    let c = iso(&seg[4 + ISO.len()..]).unwrap()[1];
    assert!((c.apply(0.5, 255) - 4.).abs() < 0.0001);
    assert!(iso(&[0; 6]).is_none());
}

// Gain-map decoding stays in the source primaries until the final display transform.
struct Reconstruction {
    linear: [f32; 256],
    gain: [[f32; 256]; 3],
    curves: [Curve; 3],
}
impl Reconstruction {
    fn new(curves: [Curve; 3], headroom: Option<f32>) -> Self {
        let gain = curves.map(|c| {
            let weight = headroom.map_or(1., |ratio| {
                let stops = ratio.max(1.).log2();
                if c.capacity_max <= c.capacity_min {
                    if stops > c.capacity_min { 1. } else { 0. }
                } else {
                    ((stops - c.capacity_min) / (c.capacity_max - c.capacity_min)).clamp(0., 1.)
                }
            });
            std::array::from_fn(|i| {
                let t = (i as f32 / 255.).powf(1. / c.gamma);
                ((c.min + (c.max - c.min) * t) * weight).exp2()
            })
        });
        Self {
            linear: std::array::from_fn(|i| crate::color::linear(i as f32 / 255.)),
            gain,
            curves,
        }
    }
    fn decode(&self, p: &[u8], g: &[u8]) -> [f32; 3] {
        std::array::from_fn(|i| {
            let c = self.curves[i];
            ((self.linear[p[i] as usize] + c.sdr) * self.gain[i][g[i] as usize] - c.hdr).max(0.)
        })
    }
}

// Independent contiguous blocks preserve pixel order. Avoid spawning for thumbnails.
fn render_blocks<T: Send>(
    base: &RgbImage,
    map: &RgbImage,
    out: &mut [[T; 4]],
    pixel: impl Fn(&[u8], &[u8]) -> [T; 4] + Sync,
) {
    assert_eq!(base.dimensions(), map.dimensions());
    assert_eq!(out.len(), base.len() / 3);
    let workers = std::thread::available_parallelism()
        .map_or(1, |n| n.get().min(8))
        .min(out.len().div_ceil(262144))
        .max(1);
    let block = out.len().div_ceil(workers).max(1);
    let render = |i: usize, dst: &mut [[T; 4]]| {
        let start = i * block * 3;
        for ((d, p), g) in dst
            .iter_mut()
            .zip(base.as_raw()[start..].chunks_exact(3))
            .zip(map.as_raw()[start..].chunks_exact(3))
        {
            *d = pixel(p, g);
        }
    };
    if workers == 1 {
        render(0, out);
        return;
    }
    std::thread::scope(|scope| {
        for (i, dst) in out.chunks_mut(block).enumerate() {
            let f = &render;
            scope.spawn(move || f(i, dst));
        }
    });
}
fn preview_planes(
    path: &std::path::Path,
    crop: crate::crop::Crop,
    limit: u32,
) -> crate::color::Result<(RgbImage, RgbImage, [Curve; 3], bool)> {
    use image::ImageDecoder;
    let mut dec = crate::crop::decoder(path)?;
    let (w, h) = dec.dimensions();
    if w as u64 * h as u64 > 110_000_000 {
        return Err("HDR 图片超出像素限制".into());
    }
    let icc = dec.icc_profile()?;
    let native = display_p3(icc.as_deref());
    let orientation = dec.orientation()?;
    let (map, curves) = map_for(path, crop)?;
    let mut photo = image::DynamicImage::from_decoder(dec)?;
    photo.apply_orientation(orientation);
    let mut photo = crop.apply(photo);
    let side = limit.clamp(1, 4096);
    if photo.width().max(photo.height()) > side {
        photo = photo.thumbnail(side, side)
    }
    if !native && icc.is_some() {
        photo = crate::crop::manage(photo, icc.as_deref(), false)?
    }
    let base = photo.into_rgb8();
    let map = if base.dimensions() == map.dimensions() {
        map
    } else {
        image::imageops::resize(
            &map,
            base.width(),
            base.height(),
            image::imageops::FilterType::Triangle,
        )
    };
    Ok((base, map, curves, native))
}
fn scrgb(rgb: [f32; 3], p3: bool, white: f32, peak: f32) -> [f32; 3] {
    let values = crate::color::convert(rgb, p3, false);
    // Retain negative scRGB components required for saturated P3 colours.
    let scale = (white / 80.).min((peak / 80.) / rgb.into_iter().fold(1f32, f32::max));
    values.map(|v| (v * scale).clamp(-125., 125.))
}
#[cfg(windows)]
pub fn present(path: &std::path::Path, crop: crate::crop::Crop) -> crate::color::Result<()> {
    unsafe extern "C" {
        fn ga_hdr(pixels: *const u16, w: u32, h: u32) -> bool;
        fn ga_luminance(white: *mut f32, peak: *mut f32);
    }
    let (base, map, curves, native) = preview_planes(path, crop, 4096)?;
    let (mut white, mut peak) = (203., 0.);
    unsafe { ga_luminance(&mut white, &mut peak) }
    if peak == 0. {
        peak = white * 5.
    }
    white = white.min(peak);
    let table = Reconstruction::new(curves, Some(peak / white));
    let (w, h) = base.dimensions();
    let mut pixels = vec![[0u16; 4]; base.len() / 3];
    render_blocks(&base, &map, &mut pixels, |p, g| {
        let [r, g, b] = scrgb(table.decode(p, g), native, white, peak)
            .map(|v| half::f16::from_f32(v).to_bits());
        [r, g, b, half::f16::ONE.to_bits()]
    });
    if !unsafe { ga_hdr(pixels.as_ptr().cast(), w, h) } {
        return Err("无法启动 scRGB 预览，请确认当前显示器已在 Windows 启用 HDR".into());
    }
    Ok(())
}
pub fn preview_proof(
    path: &std::path::Path,
    limit: u32,
) -> crate::color::Result<(image::RgbaImage, bool)> {
    let (base, map, curves, native) = preview_planes(path, Default::default(), limit)?;
    let table = Reconstruction::new(curves, None);
    let peak = curves.iter().map(|c| c.max).fold(0f32, f32::max).exp2();
    let mut out = vec![[0u8; 4]; base.len() / 3];
    render_blocks(&base, &map, &mut out, |p, g| {
        let rgb = table.decode(p, g);
        let high = rgb.into_iter().fold(0f32, f32::max);
        // A shared scale keeps highlight hue stable across the three channels.
        let scale = (1. + high / (peak * peak)) / (1. + high);
        let [r, g, b] = rgb.map(|x| (crate::color::encode(x * scale) * 255.).round() as u8);
        [r, g, b, 255]
    });
    Ok((
        image::RgbaImage::from_raw(base.width(), base.height(), out.into_flattened()).unwrap(),
        native,
    ))
}
#[test]
fn iso_only_rotated_source() -> crate::color::Result<()> {
    use image::ImageEncoder;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("source.jpg");
    let mut main = vec![];
    let mut enc = JpegEncoder::new(&mut main);
    enc.set_exif_metadata(
        b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".to_vec(),
    )?;
    enc.encode_image(&RgbImage::from_pixel(48, 24, image::Rgb([128; 3])))?;
    let mut second = vec![255, 216];
    second.extend(iso_segment(true, 3.));
    let map = RgbImage::from_fn(24, 12, |x, _| image::Rgb([if x < 12 { 0 } else { 255 }; 3]));
    second.extend_from_slice(&jpeg(&map)?[2..]);
    std::fs::write(&path, combine(main, second)?)?;
    let (view, _) = preview_proof(&path, 24)?;
    assert_eq!(view.dimensions(), (12, 24));
    assert!(view.get_pixel(6, 21)[0] > view.get_pixel(6, 2)[0] + 30);
    let (rotated, curves) = map_for(&path, Default::default())?;
    assert_eq!(rotated.dimensions(), (12, 24));
    assert!(rotated.get_pixel(6, 2)[0] < 5 && rotated.get_pixel(6, 21)[0] > 250);
    assert_eq!(curves[0].max, 3.);
    let output = rebuild(
        &path,
        jpeg(&crate::crop::oriented(&path)?.into_rgb8())?,
        Default::default(),
    )?;
    std::fs::write(&path, output)?;
    let (map, curves) = map_for(&path, Default::default())?;
    assert_eq!(map.dimensions(), (12, 24));
    assert!((curves[1].apply(0.25, map.get_pixel(6, 21)[1]) - 2.).abs() < 0.05);
    Ok(())
}
#[test]
fn adobe_rgb_channels() {
    let curves=adobe(r#"<hdrgm:GainMapMax><rdf:Seq><rdf:li>1</rdf:li><rdf:li>2</rdf:li><rdf:li>3</rdf:li></rdf:Seq></hdrgm:GainMapMax>"#).unwrap();
    assert_eq!(curves.map(|c| c.max), [1., 2., 3.]);
    assert!(adobe("BaseRenditionIsHDR=\"True\"").is_none())
}

#[test]
fn native_p3_hdr_keeps_profile_and_gain() -> crate::color::Result<()> {
    use image::ImageDecoder;
    let tmp = tempfile::tempdir()?;
    for native in [false, true] {
        for wide in [false, true] {
            let base = RgbImage::from_pixel(31, 17, image::Rgb([200, 121, 57]));
            let gain = RgbImage::from_pixel(15, 8, image::Rgb([110; 3]));
            let out = encode_space(base, gain, native, wide)?;
            let mut dec = image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(&out))?;
            assert_eq!(dec.icc_profile()?.as_deref(), Some(crate::color::icc(wide)));
            let file = tmp.path().join("hdr.jpg");
            std::fs::write(&file, &out)?;
            let (g, curves) = map_for(&file, Default::default())?;
            assert_eq!(g.dimensions(), (15, 8));
            assert!(
                (curves[0].apply(0.25, g.get_pixel(7, 4)[0]) - 0.25 * 5f32.powf(110. / 255.)).abs()
                    < 0.02
            );
            let rgb = image::load_from_memory(&out)?.into_rgb8();
            let expected = crate::color::convert(
                [200., 121., 57.].map(|v| crate::color::linear(v / 255.)),
                native,
                wide,
            )
            .map(|v| (crate::color::encode(v) * 255.).round() as u8);
            for i in 0..3 {
                assert!(rgb.get_pixel(15, 8)[i].abs_diff(expected[i]) < 4)
            }
        }
    }
    Ok(())
}

// Match the actual primaries and tone response, independent of profile name and metadata.
fn display_p3(profile: Option<&[u8]>) -> bool {
    use moxcms::{ColorProfile, Layout, TransformOptions};
    let Some(bytes) = profile else { return false };
    if bytes == crate::color::icc(true) {
        return true;
    }
    if bytes == crate::color::icc(false) {
        return false;
    }
    let Ok(input) = ColorProfile::new_from_slice(bytes) else {
        return false;
    };
    if input.color_space != moxcms::DataColorSpace::Rgb {
        return false;
    }
    let Ok(t) = input.create_transform_16bit(
        Layout::Rgb,
        &ColorProfile::new_display_p3(),
        Layout::Rgb,
        TransformOptions::default(),
    ) else {
        return false;
    };
    let samples = [
        50000, 15000, 15000, 15000, 50000, 15000, 15000, 15000, 50000, 8192, 8192, 8192, 32768,
        32768, 32768,
    ];
    let mut out = [0u16; 15];
    t.transform(&samples, &mut out).is_ok()
        && out.iter().zip(samples).all(|(x, y)| x.abs_diff(y) < 650)
}
#[test]
fn identify_external_icc() {
    for (p, wide) in [
        (moxcms::ColorProfile::new_display_p3(), true),
        (moxcms::ColorProfile::new_srgb(), false),
    ] {
        assert_eq!(display_p3(Some(&p.encode().unwrap())), wide)
    }
    assert!(!display_p3(Some(b"invalid")));
}

// A relative gain map represents highlights above the edited SDR reference.
// Grade that reference in its original primaries before converting the pair.
pub fn post_film(
    base: image::Rgb32FImage,
    map: RgbImage,
    native: bool,
    wide: bool,
    edit: &crate::editor::Edit,
    capacity: f32,
) -> crate::color::Result<Vec<u8>> {
    let mut frame = image::DynamicImage::ImageRgb32F(base);
    if edit.post {
        let mut grade = edit.clone();
        grade.p3 = native;
        frame = grade.grade(frame, None, Default::default(), false)?;
    }
    let rgb = frame.into_rgb32f();
    let bytes = pack(rgb.as_raw());
    let base = RgbImage::from_raw(rgb.width(), rgb.height(), bytes).ok_or("HDR 数据异常")?;
    Ok(encode_range(base, map, native, wide, capacity)?)
}
fn pack(input: &[f32]) -> Vec<u8> {
    let mut data = vec![0u8; input.len()];
    let mut offset = 0;
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::*;
        // SSE2 is guaranteed on Windows x64. Both slices cover each complete vector.
        unsafe {
            let z = _mm_setzero_ps();
            while offset + 4 <= input.len() {
                let x = _mm_loadu_ps(input.as_ptr().add(offset));
                let clamped = _mm_min_ps(_mm_max_ps(x, z), _mm_set1_ps(1.));
                let scaled = _mm_mul_ps(clamped, _mm_set1_ps(255.));
                let floor = _mm_cvttps_epi32(scaled);
                let frac = _mm_sub_ps(scaled, _mm_cvtepi32_ps(floor));
                let i = _mm_sub_epi32(
                    floor,
                    _mm_castps_si128(_mm_cmpge_ps(frac, _mm_set1_ps(0.5))),
                );
                let short = _mm_packs_epi32(i, i);
                data[offset..offset + 4].copy_from_slice(
                    &_mm_cvtsi128_si32(_mm_packus_epi16(short, short)).to_le_bytes(),
                );
                offset += 4;
            }
        }
    }
    for i in offset..input.len() {
        data[i] = (input[i] * 255.).round() as u8;
    }
    data
}
#[test]
fn vector_packing_matches_scalar() {
    let mut samples: Vec<_> = (-123..12013).map(|i| i as f32 / 10001.).collect();
    samples.extend([f32::NAN, f32::INFINITY, 0.5, 0., 1.]);
    assert_eq!(
        pack(&samples),
        samples
            .iter()
            .map(|v| (v * 255.).round() as u8)
            .collect::<Vec<_>>()
    )
}
#[test]
fn hdr_grade_preserves_gain_and_changes_base() -> crate::color::Result<()> {
    let base = image::Rgb32FImage::from_pixel(32, 32, image::Rgb([0.3; 3]));
    let gain = RgbImage::from_pixel(16, 16, image::Rgb([120; 3]));
    let mut e = crate::editor::Edit::default();
    let before = post_film(base.clone(), gain.clone(), false, false, &e, 5.)?;
    e.post = true;
    e.values[0] = 100;
    let after = post_film(base, gain, false, false, &e, 5.)?;
    assert!(
        image::load_from_memory(&after)?.to_rgb8()[(5, 5)][0]
            > image::load_from_memory(&before)?.to_rgb8()[(5, 5)][0]
    );
    assert!(after.windows(2).filter(|p| *p == [255, 216]).count() >= 2);
    Ok(())
}
#[test]
fn gain_map_follows_monitor_capacity() {
    let curves=adobe(r#"hdrgm:GainMapMax="3" hdrgm:HDRCapacityMin="0" hdrgm:HDRCapacityMax="3" hdrgm:OffsetSDR="0" hdrgm:OffsetHDR="0""#).unwrap();
    for (ratio, expect) in [(1., 1.), (2., 2.), (4., 4.), (16., 8.)] {
        let table = Reconstruction::new(curves, Some(ratio));
        let rgb = table.decode(&[255; 3], &[255; 3]);
        assert!((rgb[0] - expect).abs() < 0.0001);
    }
}
#[test]
fn scrgb_preserves_p3_and_peak() {
    let red = scrgb([1., 0., 0.], true, 160., 600.);
    assert!(red[0] > 2. && red[1] < 0. && red[2] < 0.);
    assert_eq!(scrgb([5., 2.5, 1.], false, 160., 400.), [5., 2.5, 1.]);
}
#[test]
fn hdr_parallel_matches_reference() {
    let curves = adobe(
        r#"hdrgm:GainMapMax="2.5" hdrgm:Gamma="1.4" hdrgm:OffsetSDR="0.01" hdrgm:OffsetHDR="0.02""#,
    )
    .unwrap();
    let table = Reconstruction::new(curves, None);
    let base = RgbImage::from_fn(1025, 517, |x, y| {
        image::Rgb([x as u8, y as u8, (x + y) as u8])
    });
    let mut out = vec![[0f32; 4]; base.len() / 3];
    render_blocks(&base, &base, &mut out, |p, g| {
        let [r, g, b] = table.decode(p, g);
        [r, g, b, 1.]
    });
    for (p, q) in base.pixels().zip(out) {
        for i in 0..3 {
            assert!(
                (q[i] - curves[i].apply(crate::color::linear(p[i] as f32 / 255.), p[i])).abs()
                    < 0.00001
            );
        }
    }
}
#[test]
fn odd_hdr_dimensions() {
    for (gw, gh) in [(8, 5), (9, 6)] {
        let base = RgbImage::from_pixel(17, 11, image::Rgb([200, 150, 90]));
        let gain = RgbImage::from_pixel(gw, gh, image::Rgb([110; 3]));
        let bytes = encode_space(base, gain, true, false).unwrap();
        assert_eq!(image::load_from_memory(&bytes).unwrap().width(), 17);
    }
    assert!(encode_space(RgbImage::new(17, 11), RgbImage::new(10, 6), true, false).is_err());
}

#[test]
fn arri_p3_gain_capacity_roundtrip() -> crate::color::Result<()> {
    use image::ImageDecoder;
    for capacity in [5f32, 10.] {
        let base = RgbImage::from_pixel(35, 25, image::Rgb([224, 118, 96]));
        let map = RgbImage::from_pixel(17, 12, image::Rgb([255; 3]));
        let jpeg = encode_range(base, map, true, true, capacity)?;
        let mut dec = image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(&jpeg))?;
        assert_eq!(dec.icc_profile()?.as_deref(), Some(crate::color::icc(true)));
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("hdr.jpg");
        std::fs::write(&file, &jpeg)?;
        let (gain, curves) = map_for(&file, Default::default())?;
        assert_eq!(gain.dimensions(), (17, 12));
        assert!((curves[0].capacity_max - capacity.log2()).abs() < 1e-5);
        assert!((curves[0].apply(1., gain[(5, 4)][0]) - capacity).abs() < 1e-4);
        let body = String::from_utf8_lossy(&jpeg);
        assert!(body.contains(&format!("hdrgm:GainMapMax=\"{}\"", capacity.log2())));
    }
    Ok(())
}
