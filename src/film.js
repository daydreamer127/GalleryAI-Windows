import { needsDcpImport } from "./resources";
import { loadLLog, jtlMaster } from "./original";
import { canvas } from "./media";
import { unpackRGB } from "./samples";
import { linearRaw, reduce } from "./linear";
import { displayFrame } from "./precision";
export async function linear(entry, photo, source, preview, useWB = true) {
  const cap = preview === true ? 2048 : preview || Infinity;
  if (entry.kind !== "RAW") {
    const { width: w, height: h } = photo;
    if (w * h > 80000000) throw Error("单次显影最多支持 8000 万像素");
    const rows = Math.min(h, Math.max(1, Math.floor(1048576 / w)));
    const c = canvas(w, rows),
      ctx = c.getContext("2d", { willReadFrequently: true });
    const rgb = new Uint16Array(w * h * 3);
    ctx.globalCompositeOperation = "copy";
    for (let y = 0; y < h; y += rows) {
      const count = Math.min(rows, h - y);
      ctx.drawImage(photo, 0, y, w, count, 0, 0, w, count);
      unpackRGB(ctx.getImageData(0, 0, w, count).data, rgb, 3 * y * w);
      if (y + rows < h) await new Promise((resolve) => setTimeout(resolve, 0));
    }
    return reduce({ w, h, rgb, wb: [1, 1, 1], linear: true }, cap);
  }
  try {
    return reduce(
      await linearRaw(
        entry.file,
        source ? "sensor" : useWB ? "camera" : "auto",
      ),
      cap,
    );
  } catch (err) {
    console.warn("原生 LibRaw 不可用，转用 WASM", err.message);
  }
  const path = "/runtime/index.js";
  const { default: LibRaw } = await import(/* @vite-ignore */ path);
  const raw = new LibRaw();
  try {
    await raw.open(new Uint8Array(await entry.file.arrayBuffer()), {
      outputBps: 16,
      gamm: [1, 1],
      noAutoBright: true,
      halfSize: false,
      ...(source
        ? { outputColor: 0, userMul: [1, 1, 1, 1] }
        : { outputColor: 1, useCameraWb: useWB, useAutoWb: !useWB }),
    });
    const wb = source
      ? Array.from((await raw.metadata(true)).color_data.cam_mul).slice(0, 3)
      : [1, 1, 1];
    if (wb.length !== 3 || !wb.every((x) => x > 0 && Number.isFinite(x)))
      throw Error("缺少 RAW 白平衡信息");
    const { width, height, data, colors } = await raw.imageData();
    const input =
      data instanceof Uint16Array
        ? data
        : new Uint16Array(data.buffer, data.byteOffset, data.byteLength / 2);
    if (input.length !== width * height * colors || colors < 3)
      throw Error("需要 16 位 RGB 解码");
    const rgb = colors === 3 ? input : new Uint16Array(width * height * 3);
    if (colors !== 3)
      for (let i = 0; i < width * height; i++)
        for (let k = 0; k < 3; k++) rgb[3 * i + k] = input[i * colors + k];
    return reduce({ w: width, h: height, rgb, wb, linear: true }, cap);
  } finally {
    raw.dispose();
  }
}
export async function develop(
  entry,
  photo,
  settings,
  profiles,
  preview,
  gain = null,
  master = false,
  nativeP3 = false,
) {
  const { engine, style, params, source, target, noise, kernel } = settings;
  if (engine === "jtl") {
    const frame = await jtlMaster(entry, style);
    return master ? frame : displayFrame(frame);
  }
  if (needsDcpImport(engine, profiles))
    throw Error("请先导入至少一个 DCP 文件。未导入时仅可使用 JTL。");
  const library = engine === "leica_llog" ? await loadLLog(style) : null;
  const builtin = source?.startsWith("builtin/") ? source.slice(8) : "";
  function profile(name) {
    if (!name) return new ArrayBuffer(0);
    if (!profiles[name]?.bytes) throw Error("请重新导入 DCP · " + name);
    return profiles[name].bytes;
  }
  const src = profile(builtin ? "" : source),
    dest = profile(target);
  const { w, h, rgb, wb } = await linear(entry, photo, source, preview);
  if (w * h > 80000000) throw Error("单次显影最多支持 8000 万像素");
  const options = Object.entries(params)
    .map(([key, v]) => key + "=" + v)
    .join(";");
  const header = new TextEncoder().encode(
    [
      engine,
      style,
      options,
      [
        w,
        h,
        ...wb,
        source ? 0 : -0.935,
        1,
        +!!preview,
        noise,
        kernel,
        gain ? 1 : 0,
        library ? 1 : 0,
        1,
        settings.edge ? 1 : 0,
        nativeP3 ? 1 : 0,
      ].join(","),
      builtin,
    ].join("\n"),
  );
  function field(data) {
    const length = new DataView(new ArrayBuffer(4));
    length.setUint32(0, data.byteLength);
    return [length, data];
  }
  const response = await fetch("/develop", {
    method: "POST",
    headers: {
      "Content-Type": "application/octet-stream",
      "X-GalleryAI": "film-v1",
    },
    body: new Blob([
      ...field(header),
      ...field(src),
      ...field(dest),
      ...(library ? field(library) : []),
      rgb,
    ]),
  });
  if (!response.ok) throw Error((await response.text()).slice(0, 240));
  const bytes = await response.arrayBuffer();
  const n = w * h * 12;
  if (
    bytes.byteLength !==
    n +
      (nativeP3 ? 1 : 0) +
      (gain ? Math.floor(w / 2) * Math.floor(h / 2) * 3 : 0)
  )
    throw Error("浮点显影数据长度异常");
  if (gain) {
    gain.width = w;
    gain.height = h;
    gain.bytes = new Uint8Array(bytes, n);
  }
  const frame = {
    w,
    h,
    rgb: new Float32Array(bytes, 0, w * h * 3),
    p3: nativeP3 && new Uint8Array(bytes, n, 1)[0] === 1,
    linear: false,
  };
  if (master) return frame;
  return displayFrame(frame);
}
