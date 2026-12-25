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
    let size = second.len() as u32;
    let mut out = vec![255, 216];
    out.extend(xmp(&format!(r#"xmlns:Container="http://ns.google.com/photos/1.0/container/" xmlns:Item="http://ns.google.com/photos/1.0/container/item/"><Container:Directory><rdf:Seq><rdf:li rdf:parseType="Resource"><Container:Item Item:Semantic="Primary" Item:Mime="image/jpeg"/></rdf:li><rdf:li rdf:parseType="Resource"><Container:Item Item:Semantic="GainMap" Item:Mime="image/jpeg" Item:Length="{size}"/></rdf:li></rdf:Seq></Container:Directory>"#)));
    let main = jpeg(base)?;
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
