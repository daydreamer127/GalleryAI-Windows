import { crop, canvas, resize } from "./media";
// Rescore different placements and scales. All scores use the same source subject.
function score(image, focus, rect) {
  const { x, y, w, h } = rect;
  const fx = (focus.x * image.width - x) / w,
    fy = (focus.y * image.height - y) / h;
  const safety = Math.min(fx, fy, 1 - fx, 1 - fy);
  const thirds = (v) => Math.min(Math.abs(v - 1 / 3), Math.abs(v - 2 / 3));
  const placement = Math.max(0, 1 - Math.hypot(thirds(fx), thirds(fy)) * 3);
  const n = 72,
    c = canvas(n, n),
    ctx = c.getContext("2d");
  ctx.drawImage(image, x, y, w, h, 0, 0, n, n);
  const data = ctx.getImageData(0, 0, n, n).data,
    luma = new Float32Array(n * n);
  let mx = 0,
    my = 0,
    energy = 0,
    border = 0,
    clip = 0;
  for (let i = 0; i < luma.length; i++) {
    const v = (luma[i] =
      data[4 * i] * 0.299 + data[4 * i + 1] * 0.587 + data[4 * i + 2] * 0.114);
    if (v < 8 || v > 247) clip++;
  }
  for (let j = 1; j < n - 1; j++)
    for (let i = 1; i < n - 1; i++) {
      const k = j * n + i,
        g =
          Math.abs(luma[k + 1] - luma[k - 1]) +
          Math.abs(luma[k + n] - luma[k - n]);
      energy += g;
      mx += g * i;
      my += g * j;
      if (Math.min(i, j, n - i - 1, n - j - 1) < 6) border += g;
    }
  const balance = energy
    ? Math.max(
        0,
        1 - 2 * Math.hypot(mx / energy / n - 0.5, my / energy / n - 0.5),
      )
    : 0;
  const boundary = energy ? Math.max(0, 1 - border / energy) : 1;
  const exposure = 1 - clip / (n * n);
  const detail = Math.min(1, energy / (n * n * 35));
  const safe = Math.max(0, Math.min(1, safety / (focus.face ? 0.23 : 0.14)));
  return Math.round(
    100 *
      safe *
      (placement * 0.23 +
        balance * 0.23 +
        boundary * 0.2 +
        exposure * 0.14 +
        detail * 0.2),
  );
}
export function suggest(source, focus, ratios) {
  const image = resize(source, 400);
  const candidates = [];
  for (const [name, ratio] of ratios) {
    let best;
    for (const scale of [1, 1.15, 1.35]) {
      const base = { ratio, x: 0, y: 0, scale };
      const { w, h } = crop(image, focus, base);
      for (const offset of [0, -1 / 6, 1 / 6]) {
        const edit = { ...base, x: (offset * w) / image.width };
        const rect = crop(image, focus, edit);
        const rating = score(image, focus, rect);
        const rank =
          rating - 8 * (1 - (rect.w * rect.h) / (image.width * image.height));
        if (!best || rank > best.rank) best = { name, edit, rating, rank };
      }
    }
    candidates.push(best);
  }
  return candidates.sort((a, b) => b.rank - a.rank).slice(0, 3);
}
