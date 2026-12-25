// Display-referred diagnostics. The input is a private copy of the preview.
export function measure(data, mark) {
  const bins = Array.from({ length: 3 }, () => new Uint32Array(256));
  let high = 0,
    low = 0;
  for (let i = 0; i < data.length; i += 4) {
    const r = data[i],
      g = data[i + 1],
      b = data[i + 2];
    bins[0][r]++;
    bins[1][g]++;
    bins[2][b]++;
    const hot = Math.max(r, g, b) === 255,
      dark = Math.max(r, g, b) === 0;
    if (hot) high++;
    if (dark) low++;
    if (mark) {
      data[i] = hot ? 255 : 44;
      data[i + 1] = hot ? 61 : 141;
      data[i + 2] = hot ? 79 : 255;
      data[i + 3] = hot || dark ? 190 : 0;
    }
  }
  const peak = Math.log1p(Math.max(...bins.map((a) => Math.max(...a)), 1));
  const paths = bins.map(
    (a) =>
      "M0 80 " +
      Array.from(
        a,
        (n, i) => "L" + i + " " + (80 - (78 * Math.log1p(n)) / peak).toFixed(2),
      ).join(" ") +
      " L255 80 Z",
  );
  const percent = (n) => ((400 * n) / data.length).toFixed(2) + "%";
  return { paths, high: percent(high), low: percent(low) };
}
