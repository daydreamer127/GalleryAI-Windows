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
pub fn encode_space(
    mut base: RgbImage,
    mut gain: RgbImage,
    native: bool,
    wide: bool,
) -> image::ImageResult<Vec<u8>> {
    use image::ImageEncoder;
    if native != wide {
        // Convert both radiances before deriving the new per-channel gain.
        for (x, y, g) in gain.enumerate_pixels_mut() {
            let mut sum = [0f32; 3];
            let mut high = [0f32; 3];
            let ratio = g.0.map(|v| 5f32.powf(v as f32 / 255.));
            for j in y * 2..if y + 1 == base.height() / 2 {
                base.height()
            } else {
                y * 2 + 2
            } {
                for i in x * 2..if x + 1 == base.width() / 2 {
                    base.width()
                } else {
                    x * 2 + 2
                } {
                    let p = base.get_pixel_mut(i, j);
                    let v = p.0.map(|b| crate::color::linear(b as f32 / 255.));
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
            g.0 =
                std::array::from_fn(|c| ((high[c] / sum[c].max(1e-8)).log(5.) * 255.).round() as u8)
        }
    }
    let mut main = vec![];
    let mut encoder = JpegEncoder::new_with_quality(&mut main, 98);
    encoder
        .set_icc_profile(crate::color::icc(wide).to_vec())
        .map_err(image::ImageError::Unsupported)?;
    encoder.encode_image(&base)?;
    let mut second = xmp(
        r#"hdrgm:GainMapMin="0" hdrgm:GainMapMax="2.321928095" hdrgm:Gamma="1" hdrgm:OffsetSDR="0" hdrgm:OffsetHDR="0" hdrgm:HDRCapacityMin="0" hdrgm:HDRCapacityMax="2.321928095" hdrgm:BaseRenditionIsHDR="False">"#,
    );
    second.extend(iso_segment(true, 2.321928));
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
// Compress the fivefold linear headroom into an SDR preview.
pub fn proof(base: &mut RgbImage, gain: &RgbImage) {
    for (x, y, p) in base.enumerate_pixels_mut() {
        let g = gain.get_pixel(
            (x / 2).min(gain.width() - 1),
            (y / 2).min(gain.height() - 1),
        );
        for c in 0..3 {
            let s = p[c] as f32 / 255.;
            let linear = if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            };
            let v = linear * 5f32.powf(g[c] as f32 / 255.);
            let mapped = v * (1. + v / 25.) / (1. + v);
            let encoded = if mapped <= 0.0031308 {
                12.92 * mapped
            } else {
                1.055 * mapped.powf(1. / 2.4) - 0.055
            };
            p[c] = (encoded * 255.).round() as u8;
        }
    }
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
    min: f32,
    max: f32,
    gamma: f32,
    sdr: f32,
    hdr: f32,
}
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
    if read(false)? > read(false)? {
        return None;
    }
    let mut channel = || {
        Some(Curve {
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
    let min = field("GainMapMin", 0.)?;
    let max = field("GainMapMax", 1.)?;
    let gamma = field("Gamma", 1.)?;
    let sdr = field("OffsetSDR", 1. / 64.)?;
    let hdr = field("OffsetHDR", 1. / 64.)?;
    Some(std::array::from_fn(|i| Curve {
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
                !(0.0001..=100.).contains(&c.gamma)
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
    let wide = image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(&main))?
        .icc_profile()?
        .as_deref()
        == Some(crate::color::icc(true));
    let native = display_p3(crate::crop::decoder(path)?.icc_profile()?.as_deref());
    let base = image::load_from_memory(&main)?.into_rgb8();
    let (w, h) = (base.width().div_ceil(2), base.height().div_ceil(2));
    let map = image::imageops::resize(&map, w, h, image::imageops::FilterType::Triangle);
    let max = curves.iter().map(|v| v.max).fold(1f32, f32::max).min(16.);
    let gain = RgbImage::from_fn(w, h, |x, y| {
        let mut s = [0f32; 3];
        let mut t = [0f32; 3];
        for j in 2 * y..(2 * y + 2).min(base.height()) {
            for i in 2 * x..(2 * x + 2).min(base.width()) {
                let low = base
                    .get_pixel(i, j)
                    .0
                    .map(|v| crate::color::linear(v as f32 / 255.));
                let src = crate::color::convert(low, wide, native);
                let target = crate::color::convert(
                    std::array::from_fn(|c| {
                        curves[c].apply(src[c].max(0.), map.get_pixel(x, y)[c])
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

#[cfg(windows)]
pub fn present(path: &std::path::Path, crop: crate::crop::Crop) -> crate::color::Result<()> {
    unsafe extern "C" {
        fn ga_hdr(pixels: *const u16, w: u32, h: u32) -> bool;
    }
    let (map, curves) = map_for(path, crop)?;
    use image::ImageDecoder;
    let mut dec = crate::crop::decoder(path)?;
    let native = display_p3(dec.icc_profile()?.as_deref());
    let orientation = dec.orientation()?;
    let mut photo = image::DynamicImage::from_decoder(dec)?;
    photo.apply_orientation(orientation);
    let mut photo = crop.apply(photo);
    if photo.width().max(photo.height()) > 4096 {
        photo = photo.thumbnail(4096, 4096)
    }
    let base = photo.into_rgb8();
    let (w, h) = base.dimensions();
    let map = image::imageops::resize(&map, w, h, image::imageops::FilterType::Triangle);
    let mut pixels = Vec::with_capacity(w as usize * h as usize * 4);
    for (p, g) in base.pixels().zip(map.pixels()) {
        let radiance = std::array::from_fn(|c| {
            curves[c].apply(crate::color::linear(p[c] as f32 / 255.), g[c])
        });
        for v in crate::color::convert(radiance, native, false) {
            // scRGB 1.0 corresponds to 80 nit. SDR reference white is 203 nit.
            pixels.push(half::f16::from_f32((v * 203. / 80.).min(125.)).to_bits())
        }
        pixels.push(half::f16::ONE.to_bits())
    }
    if !unsafe { ga_hdr(pixels.as_ptr(), w, h) } {
        return Err("无法启动 scRGB 预览，请确认当前显示器已在 Windows 启用 HDR".into());
    }
    Ok(())
}
pub fn preview_proof(path: &std::path::Path) -> crate::color::Result<image::RgbaImage> {
    use image::ImageDecoder;
    let mut dec = crate::crop::decoder(path)?;
    let native = display_p3(dec.icc_profile()?.as_deref());
    let mut base = image::DynamicImage::from_decoder(dec)?.into_rgb8();
    let (map, _) = map_for(path, Default::default())?;
    proof(&mut base, &map);
    let photo = image::DynamicImage::ImageRgb8(base);
    Ok(if native {
        crate::crop::to_srgb(photo)
    } else {
        photo
    }
    .into_rgba8())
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
    Ok(encode_space(base, map, native, wide)?)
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
    let before = post_film(base.clone(), gain.clone(), false, false, &e)?;
    e.post = true;
    e.values[0] = 100;
    let after = post_film(base, gain, false, false, &e)?;
    assert!(
        image::load_from_memory(&after)?.to_rgb8()[(5, 5)][0]
            > image::load_from_memory(&before)?.to_rgb8()[(5, 5)][0]
    );
    assert!(after.windows(2).filter(|p| *p == [255, 216]).count() >= 2);
    Ok(())
}
