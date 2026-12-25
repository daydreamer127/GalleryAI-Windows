// Pico cascade, 2013 facefinder format. Evaluate upright faces on a bounded proxy.
let codes, floats;
export async function prepare() {
  if (!codes) {
    const buffer = await (await fetch("/facefinder")).arrayBuffer();
    codes = new Int8Array(buffer);
    floats = new Float32Array(buffer);
  }
}
function detect(gray, w, h) {
  function score(x, y, s) {
    let sum = 0,
      threshold;
    for (let p = 16; p < codes.length; p += 512) {
      let node = 1;
      for (let d = 0; d < 6; d++) {
        const k = p + 4 * (node - 1);
        const a =
          (y + ((codes[k] * s) >> 8)) * w + x + ((codes[k + 1] * s) >> 8);
        const b =
          (y + ((codes[k + 2] * s) >> 8)) * w + x + ((codes[k + 3] * s) >> 8);
        node = node * 2 + (gray[a] <= gray[b]);
      }
      sum += floats[p / 4 + node - 1];
      threshold = floats[p / 4 + 127];
      if (sum <= threshold) return 0;
    }
    return sum - threshold;
  }
  const hits = [];
  for (let s = 26; s < Math.min(w, h); s = Math.ceil(s * 1.14)) {
    const r = Math.ceil(s / 2),
      step = Math.max(2, Math.round(s * 0.08));
    for (let y = r; y < h - r; y += step)
      for (let x = r; x < w - r; x += step) {
        const q = score(x, y, s);
        if (q > 0) hits.push({ x, y, s, q });
      }
  }
  let best = 0,
    face;
  for (const a of hits.slice(0, 500)) {
    let confidence = 0;
    for (const b of hits)
      if (Math.hypot(a.x - b.x, a.y - b.y) < a.s * 0.28) confidence += b.q;
    if (confidence > 5 && confidence * a.s > best) {
      best = confidence * a.s;
      face = { x: a.x / w, y: a.y / h, face: true };
    }
  }
  return face;
}
// GalleryAI CompositionRules grayscale and Sobel, with a desktop crop heuristic.
export function analyze(photo) {
  const c = document.createElement("canvas"),
    ctx = c.getContext("2d");
  const scale = Math.min(1, 400 / Math.max(photo.width, photo.height));
  const w = (c.width = Math.max(1, Math.round(photo.width * scale))),
    h = (c.height = Math.max(1, Math.round(photo.height * scale)));
  ctx.drawImage(photo, 0, 0, w, h);
  const data = ctx.getImageData(0, 0, w, h).data,
    g = new Uint8Array(w * h);
  for (let i = 0; i < g.length; i++)
    g[i] =
      0.299 * data[i * 4] + 0.587 * data[i * 4 + 1] + 0.114 * data[i * 4 + 2];
  const face = detect(g, w, h);
  if (face) return face;
  let sx = 0,
    sy = 0,
    total = 0;
  for (let y = 1; y < h - 1; y++)
    for (let x = 1; x < w - 1; x++) {
      const i = y * w + x,
        a = g[i + w + 1] - g[i - w - 1],
        b = g[i - w + 1] - g[i + w - 1];
      const weight = Math.hypot(
        a + b + 2 * (g[i + 1] - g[i - 1]),
        a - b + 2 * (g[i + w] - g[i - w]),
      );
      sx += weight * x;
      sy += weight * y;
      total += weight;
    }
  return total ? { x: sx / total / w, y: sy / total / h } : { x: 0.5, y: 0.5 };
}
export function parseCube(text) {
  let n = 0,
    values = [];
  for (const line of text.split(/\r?\n/)) {
    const clean = line.split("#")[0].trim();
    if (!clean) continue;
    const parts = clean.split(/\s+/);
    if (parts[0] === "TITLE") continue;
    if (parts[0] === "LUT_3D_SIZE") {
      n = Number(parts[1]);
      continue;
    }
    if (parts[0] === "DOMAIN_MIN" || parts[0] === "DOMAIN_MAX") {
      if (
        parts.length !== 4 ||
        parts
          .slice(1)
          .some((v) => Number(v) !== (parts[0] === "DOMAIN_MIN" ? 0 : 1))
      )
        throw Error();
      continue;
    }
    const row = parts.map(Number);
    if (row.length !== 3 || !row.every(Number.isFinite)) throw Error();
    values.push(...row);
  }
  if (!Number.isInteger(n) || n < 2 || n > 65 || values.length !== 3 * n ** 3)
    throw Error();
  return { n, data: new Float32Array(values) };
}
// GalleryAI Lut3D.sample: red-fastest sRGB lattice with trilinear interpolation.
export function grade(p, l, amount = 1, protect = true) {
  const { n, data: d } = l,
    scale = (n - 1) / 255,
    u = 3 * n,
    v = u * n;
  for (let i = 0; i < p.length; i += 4) {
    const r = p[i] * scale,
      g = p[i + 1] * scale,
      b = p[i + 2] * scale;
    const x = Math.min(n - 2, r | 0),
      y = Math.min(n - 2, g | 0),
      z = Math.min(n - 2, b | 0);
    const fr = r - x,
      fg = g - y,
      fb = b - z;
    const mix =
      amount *
      (protect && r > g && g > b && r - b > 0.08 * n && r > 0.32 * n
        ? 0.55
        : 1);
    for (let c = 0; c < 3; c++) {
      const j = x * 3 + y * u + z * v + c,
        k = j + v;
      const a = d[j] + fr * (d[j + 3] - d[j]),
        e = d[j + u] + fr * (d[j + u + 3] - d[j + u]);
      const m = d[k] + fr * (d[k + 3] - d[k]),
        t = d[k + u] + fr * (d[k + u + 3] - d[k + u]);
      const lo = a + fg * (e - a),
        hi = m + fg * (t - m);
      p[i + c] += mix * (255 * (lo + fb * (hi - lo)) - p[i + c]);
    }
  }
}
