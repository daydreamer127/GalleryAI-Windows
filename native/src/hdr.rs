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
pub fn encode(base: &RgbImage, gain: &RgbImage) -> image::ImageResult<Vec<u8>> {
    let mut second = xmp(
        r#"hdrgm:GainMapMin="0" hdrgm:GainMapMax="2.321928095" hdrgm:Gamma="1" hdrgm:OffsetSDR="0" hdrgm:OffsetHDR="0" hdrgm:HDRCapacityMin="0" hdrgm:HDRCapacityMax="2.321928095" hdrgm:BaseRenditionIsHDR="False">"#,
    );
    second.splice(0..0, [255, 216]);
    second.extend_from_slice(&jpeg(gain)?[2..]);
    combine(jpeg(base)?, second)
}
fn combine(main: Vec<u8>, second: Vec<u8>) -> image::ImageResult<Vec<u8>> {
    let size = second.len() as u32;
    let mut out = vec![255, 216];
    out.extend(xmp(&format!(r#"xmlns:Container="http://ns.google.com/photos/1.0/container/" xmlns:Item="http://ns.google.com/photos/1.0/container/item/"><Container:Directory><rdf:Seq><rdf:li rdf:parseType="Resource"><Container:Item Item:Semantic="Primary" Item:Mime="image/jpeg"/></rdf:li><rdf:li rdf:parseType="Resource"><Container:Item Item:Semantic="GainMap" Item:Mime="image/jpeg" Item:Length="{size}"/></rdf:li></rdf:Seq></Container:Directory>"#)));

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
// Preserve per-channel transfer metadata while recropping the source gain JPEG.
pub fn rebuild(
    path: &std::path::Path,
    main: Vec<u8>,
    crop: crate::crop::Crop,
) -> crate::color::Result<Vec<u8>> {
    use image::ImageDecoder;
    let mut dec = image::ImageReader::open(path)?.into_decoder()?;
    if dec.orientation()? != image::metadata::Orientation::NoTransforms {
        return Err("带旋转标记的 HDR 请导出 SDR".into());
    }
    let (w, h) = dec.dimensions();
    let data = std::fs::read(path)?;
    let mut index = None;
    for (i, _) in data
        .windows(2)
        .enumerate()
        .filter(|(_, m)| *m == [255, 216])
    {
        if i == 0 {
            continue;
        }
        let mut pos = i + 2;
        let mut metadata = vec![];
        while let Some([255, marker, a, b]) = data.get(pos..pos + 4) {
            if !(224..=239).contains(marker) {
                break;
            }
            let n = u16::from_be_bytes([*a, *b]) as usize;
            if n < 2 {
                break;
            }
            let Some(seg) = data.get(pos..pos + 2 + n) else {
                break;
            };
            if *marker == 225 && seg.windows(6).any(|v| v == b"hdrgm:") {
                let xml = String::from_utf8_lossy(seg);
                if xml.contains("BaseRenditionIsHDR=\"True\"") {
                    return Err("不支持 HDR 基础图".into());
                }
                metadata.extend_from_slice(seg)
            }
            pos += n + 2
        }
        if !metadata.is_empty() {
            index = Some((i, metadata));
            break;
        }
    }
    let (i, meta) = index.ok_or("未发现支持的 Adobe XMP 增益图")?;
    let map = image::load_from_memory(&data[i..])?.into_rgb8();
    let (x, y, cw, ch) = crop.bounds(w, h);
    let (mw, mh) = map.dimensions();
    let scale = |a: u32, b: u32, c: u32| ((a as u64 * b as u64) / c as u64) as u32;
    let left = scale(x, mw, w);
    let top = scale(y, mh, h);
    let part = image::imageops::crop_imm(
        &map,
        left,
        top,
        (scale(x + cw, mw, w) - left).max(1),
        (scale(y + ch, mh, h) - top).max(1),
    )
    .to_image();
    let mut second = vec![255, 216];
    second.extend(meta);
    second.extend_from_slice(&jpeg(&part)?[2..]);
    Ok(combine(main, second)?)
}
