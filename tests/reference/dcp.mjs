// Port of GalleryAI DcpProfile.kt and DcpRenderer.kt. Both byte orders, TIFF and Adobe RC.
const tags = new Set([
  50708, 50721, 50722, 50778, 50779, 50931, 50936, 50937, 50938, 50939, 50940,
  50964, 50965, 50981, 50982, 51107, 51108, 51109,
]);
export function parseDcp(buffer) {
  const v = new DataView(buffer),
    order = v.getUint16(0),
    le = order === 0x4949;
  const short = (i) => v.getUint16(i, le),
    long = (i) => v.getUint32(i, le),
    signed = (i) => v.getInt32(i, le);
  if ((!le && order !== 0x4d4d) || ![42, 0x4352].includes(short(2)))
    throw Error("无效 DCP 文件头");
  const start = long(4),
    n = short(start),
    t = {};
  if (start + 2 + n * 12 > buffer.byteLength) throw Error("目录越界");
  for (let i = 0; i < n; i++) {
    const e = start + 2 + i * 12,
      tag = short(e),
      type = short(e + 2),
      len = long(e + 4);
    if (!tags.has(tag) || !len) continue;
    const stride = { 1: 1, 2: 1, 3: 2, 4: 4, 5: 8, 10: 8, 11: 4 }[type];
    if (!stride) continue;
    const pos = len * stride <= 4 ? e + 8 : long(e + 8);
    if (len > 4000000 || pos + stride * len > buffer.byteLength)
      throw Error("数据越界");
    if (type === 2 || type === 1) {
      t[tag] = new TextDecoder()
        .decode(new Uint8Array(buffer, pos, len))
        .split("\0")[0];
      continue;
    }
    const data = new Float32Array(len);
    for (let j = 0, p = pos; j < len; j++, p += stride) {
      data[j] =
        type === 3
          ? short(p)
          : type === 4
            ? long(p)
            : type === 5
              ? long(p) / long(p + 4)
              : type === 10
                ? signed(p) / signed(p + 4)
                : v.getFloat32(p, le);
      if (!Number.isFinite(data[j])) throw Error("数值异常");
    }
    t[tag] = data;
  }
  for (const [key, dim] of [
    [50938, 50937],
    [50939, 50937],
    [50982, 50981],
  ]) {
    if (!t[key]) continue;
    const d = t[dim];
    if (
      d?.length !== 3 ||
      !d.every((x) => Number.isInteger(x) && x > 0) ||
      d[0] * d[1] * d[2] * 3 !== t[key].length
    )
      throw Error("表维度不匹配");
  }
  if (t[50940]?.length % 2) throw Error("曲线不完整");
  if (
    ![50938, 50939, 50982, 50940, 50721, 50722, 50964, 50965, 51109].some(
      (k) => t[k],
    )
  )
    throw Error("无可识别的配置");
  return { name: t[50936] || t[50931] || "DCP", camera: t[50708] || "", t };
}
const linear = Float64Array.from({ length: 256 }, (_, i) =>
  i <= 10 ? i / 3294.6 : ((i / 255 + 0.055) / 1.055) ** 2.4,
);
const encode = (x) =>
  255 * (x <= 0.0031308 ? 12.92 * x : 1.055 * x ** (1 / 2.4) - 0.055);
function curveAt(c, x) {
  let l = 0,
    r = c.length / 2 - 1;
  if (x <= c[0]) return c[1];
  if (x >= c[2 * r]) return c[2 * r + 1];
  while (r - l > 1) {
    const mid = (r + l) >> 1;
    if (c[2 * mid] <= x) l = mid;
    else r = mid;
  }
  return (
    c[2 * l + 1] +
    ((c[2 * r + 1] - c[2 * l + 1]) * (x - c[2 * l])) / (c[2 * r] - c[2 * l])
  );
}
function hsv(rgb, table, d, coeff) {
  const r = rgb[0],
    g = rgb[1],
    b = rgb[2],
    mx = Math.max(r, g, b),
    delta = mx - Math.min(r, g, b);
  let h =
    delta < 1e-6
      ? 0
      : mx === r
        ? ((g - b) / delta + 6) % 6
        : mx === g
          ? 2 + (b - r) / delta
          : 4 + (r - g) / delta;
  let s = mx > 1e-6 ? delta / mx : 0;
  const H = (h * d[0]) / 6,
    S = s * (d[1] - 1),
    V = Math.min(1, mx) * (d[2] - 1);
  const hi = H | 0,
    si = S | 0,
    vi = V | 0;
  coeff.fill(0);
  for (let a = 0; a < 2; a++)
    for (let j = 0; j < 2; j++)
      for (let k = 0; k < 2; k++) {
        const w =
          (a ? H - hi : 1 - H + hi) *
          (j ? S - si : 1 - S + si) *
          (k ? V - vi : 1 - V + vi);
        if (!w) continue;
        const idx = ((((hi + a) % d[0]) * d[1] + si + j) * d[2] + vi + k) * 3;
        for (let c = 0; c < 3; c++) coeff[c] += w * table[idx + c];
      }
  h = (((h + coeff[0] / 60) % 6) + 6) % 6;
  s = Math.min(1, Math.max(0, s * coeff[1]));
  const value = mx * coeff[2];
  for (let i = 0; i < 3; i++) {
    const k = (h + 5 - i * 2) % 6;
    rgb[i] = value * (1 - s * Math.max(0, Math.min(k, 4 - k, 1)));
  }
}
function sample(v) {
  if (Number.isInteger(v) && v >= 0 && v <= 255) return linear[v];
  const x = v / 255;
  return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4;
}
export function applyDcp(p, { t }, weight = 1, strength = 1) {
  const hs =
    t[50938] && t[50939]
      ? t[50938].map((x, i) => x + (t[50939][i] - x) * weight)
      : t[50939] || t[50938];
  const curve = t[50940],
    gain = 2 ** (t[51109]?.[0] || 0);
  const coeff = new Float64Array(3),
    rgb = new Float64Array(3);
  for (let i = 0; i < p.length; i += 4) {
    const r = sample(p[i]),
      g = sample(p[i + 1]),
      b = sample(p[i + 2]);
    const R = (rgb[0] = 0.52926168 * r + 0.33008034 * g + 0.14061497 * b);
    const G = (rgb[1] = 0.09835864 * r + 0.87348126 * g + 0.02817143 * b);
    const B = (rgb[2] = 0.01688048 * r + 0.11767523 * g + 0.865652 * b);
    if (hs) hsv(rgb, hs, t[50937], coeff);
    if (t[50982]) hsv(rgb, t[50982], t[50981], coeff);
    if (curve) {
      const lo = Math.min(...rgb),
        hi = Math.max(...rgb),
        y = curveAt(curve, lo),
        m = hi === lo ? 0 : (curveAt(curve, hi) - y) / (hi - lo);
      for (let j = 0; j < 3; j++) rgb[j] = y + (rgb[j] - lo) * m;
    }
    const x = R + (rgb[0] * gain - R) * strength,
      y = G + (rgb[1] * gain - G) * strength,
      z = B + (rgb[2] * gain - B) * strength;
    p[i] = encode(2.03439957 * x - 0.72744969 * y - 0.30679042 * z);
    p[i + 1] = encode(-0.2288079 * x + 1.23170156 * y - 0.00291685 * z);
    p[i + 2] = encode(-0.00856766 * x - 0.15324988 * y + 1.16157764 * z);
  }
}
