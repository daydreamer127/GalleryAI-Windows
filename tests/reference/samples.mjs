// Exact 8-bit sRGB transfer, evaluated once for every possible channel value.
const linear16 = Uint16Array.from({ length: 256 }, (_, i) => {
  const x = i / 255;
  return Math.round(
    65535 * (x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4),
  );
});
export function unpackRGB(data, rgb, start) {
  for (let i = 0, j = start; i < data.length; i += 4) {
    rgb[j++] = linear16[data[i]];
    rgb[j++] = linear16[data[i + 1]];
    rgb[j++] = linear16[data[i + 2]];
  }
}
