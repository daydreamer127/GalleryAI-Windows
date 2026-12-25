import { canvas, jpeg } from "./media";
import { hdrTask } from "./hdr";
import exifr from "exifr";
async function dataURL(blob) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result);
    reader.onerror = reject;
    reader.readAsDataURL(blob);
  });
}
export async function output(c, entry, rect, exif, hdr, filmGain = null) {
  let blob = await jpeg(c);
  if (exif && /^jpe?g$/.test(entry.ext)) {
    const { default: p } = await import("piexifjs");
    const meta = p.load(await dataURL(entry.file));
    meta["0th"][274] = 1;
    meta["0th"][256] = c.width;
    meta["0th"][257] = c.height;
    meta.Exif[40962] = c.width;
    meta.Exif[40963] = c.height;
    meta.thumbnail = null;
    meta["1st"] = {};
    const url = p.insert(p.dump(meta), await dataURL(blob));
    blob = new Blob(
      [Uint8Array.from(atob(url.split(",")[1]), (b) => b.charCodeAt(0))],
      { type: "image/jpeg" },
    );
  }
  if (!hdr && !filmGain) return blob;
  let gains, m;
  if (!filmGain) {
    if ((await exifr.orientation(entry.file)) > 1)
      throw Error("带旋转标记的增益图暂不支持，请改用 SDR 导出");
    const decoded = await hdrTask("decode", await entry.file.arrayBuffer());
    m = decoded.metadata;
    if (m.baseRenditionIsHdr) throw Error("暂不支持 HDR 基础图");
    const map = await createImageBitmap(
      new Blob([decoded.gainMap], { type: "image/jpeg" }),
    );
    const ctx = canvas(c.width, c.height).getContext("2d");
    const sx = map.width / decoded.width,
      sy = map.height / decoded.height;
    ctx.drawImage(
      map,
      rect.x * sx,
      rect.y * sy,
      rect.w * sx,
      rect.h * sy,
      0,
      0,
      c.width,
      c.height,
    );
    map.close();
    gains = ctx.getImageData(0, 0, c.width, c.height).data;
  }
  const pixels = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
  const stride = filmGain ? Math.floor(filmGain.width / 2) : 0;
  const rows = filmGain ? Math.floor(filmGain.height / 2) : 0;
  const rgb = new Float32Array(c.width * c.height * 3);
  for (let i = 0, j = 0; i < pixels.length; i += 4, j += 3) {
    for (let k = 0; k < 3; k++) {
      const s = pixels[i + k] / 255;
      const linear = s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
      if (filmGain) {
        const x = Math.min(
          stride - 1,
          Math.floor((rect.x + ((i / 4) % c.width)) / 2),
        );
        const y = Math.min(
          rows - 1,
          Math.floor((rect.y + Math.floor(i / 4 / c.width)) / 2),
        );
        rgb[j + k] =
          linear * 5 ** (filmGain.bytes[(y * stride + x) * 3 + k] / 255);
        continue;
      }
      const weight = (gains[i + k] / 255) ** (1 / m.gamma[k]);
      const stop = m.gainMapMin[k] * (1 - weight) + m.gainMapMax[k] * weight;
      rgb[j + k] = Math.max(
        0,
        (linear + m.offsetSdr[k]) * 2 ** stop - m.offsetHdr[k],
      );
    }
    // Linear sRGB to BT.2020 for the libultrahdr encoder.
    const r = rgb[j],
      g = rgb[j + 1],
      b = rgb[j + 2];
    rgb[j] = 0.627404 * r + 0.329283 * g + 0.043313 * b;
    rgb[j + 1] = 0.069097 * r + 0.91954 * g + 0.011363 * b;
    rgb[j + 2] = 0.016391 * r + 0.088013 * g + 0.895596 * b;
  }
  const encoded = await hdrTask("encode", await blob.arrayBuffer(), rgb.buffer);
  if (!(await hdrTask("check", encoded.slice(0))))
    throw Error("增益图编码未通过校验");
  return new Blob([encoded], { type: "image/jpeg" });
}
