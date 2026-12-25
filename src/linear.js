// Keep at most one photograph and one decode mode in the interactive cache.
let cached;
export function releaseRaw(file) {
  if (cached?.file === file) cached = null;
}
export function linearRaw(file, mode) {
  if (cached?.file === file && cached.mode === mode) return cached.promise;
  const promise = read(file, mode).catch((err) => {
    if (cached?.promise === promise) cached = null;
    throw err;
  });
  cached = { file, mode, promise };
  return promise;
}
async function read(file, mode) {
  const response = await fetch("/develop", {
    method: "POST",
    headers: {
      "X-GalleryAI": "film-v1",
      "Content-Type": "application/octet-stream",
      "X-Raw": mode,
    },
    body: file,
  });
  if (!response.ok) throw Error("LibRaw " + response.status);
  const bytes = await response.arrayBuffer();
  if (bytes.byteLength < 24) throw Error("原生解码器不可用");
  const [magic, w, h] = new Uint32Array(bytes, 0, 3);
  if (magic !== 0x31574152 || bytes.byteLength !== 24 + w * h * 6)
    throw Error("RAW 尺寸异常");
  return {
    w,
    h,
    wb: Array.from(new Float32Array(bytes, 12, 3)),
    rgb: new Uint16Array(bytes, 24),
    linear: true,
    native: true,
  };
}
// Pixel-area integration on linear samples. Preview and export share the same demosaic.
export function reduce(frame, cap) {
  const { w: W, h: H, rgb, wb } = frame;
  if (Math.max(W, H) <= cap) return frame;
  const scale = cap / Math.max(W, H),
    w = Math.max(1, Math.round(W * scale)),
    h = Math.max(1, Math.round(H * scale));
  const out = new Uint16Array(3 * w * h);
  const dx = W / w,
    dy = H / h;
  for (let y = 0, j = 0; y < h; y++) {
    const y0 = y * dy,
      y1 = Math.min(H, (y + 1) * dy);
    for (let x = 0; x < w; x++) {
      const x0 = x * dx,
        x1 = Math.min(W, (x + 1) * dx);
      let r = 0,
        g = 0,
        b = 0;
      for (let iy = Math.floor(y0); iy < y1; iy++) {
        const fy = Math.min(iy + 1, y1) - Math.max(iy, y0);
        for (let ix = Math.floor(x0); ix < x1; ix++) {
          const a = fy * (Math.min(ix + 1, x1) - Math.max(ix, x0)),
            i = (iy * W + ix) * 3;
          r += a * rgb[i];
          g += a * rgb[i + 1];
          b += a * rgb[i + 2];
        }
      }
      out[j++] = Math.round(r / (dx * dy));
      out[j++] = Math.round(g / (dx * dy));
      out[j++] = Math.round(b / (dx * dy));
    }
  }
  return { w, h, rgb: out, wb, linear: true, native: true };
}
