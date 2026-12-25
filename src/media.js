import { analyze, prepare, grade } from "./engine";
import { get, set } from "idb-keyval";
import exifr from "exifr";
import labels from "./label_zh.json";
import { applyDcp } from "./dcp";
import { hdrTask } from "./hdr";
export function canvas(w, h) {
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  return c;
}
export function resize(photo, max) {
  const s = Math.min(1, max / Math.max(photo.width, photo.height));
  const c = canvas(
    Math.max(1, Math.round(photo.width * s)),
    Math.max(1, Math.round(photo.height * s)),
  );
  c.getContext("2d").drawImage(photo, 0, 0, c.width, c.height);
  return c;
}
export function item(file, path = file.webkitRelativePath || file.name) {
  const ext = file.name.split(".").pop().toLowerCase();
  const kind = /^(mp4|webm|mov|m4v|mkv|ogv)$/.test(ext)
    ? "视频"
    : /^(dng|nef|arw|cr2|cr3|raf|rw2|orf|pef|srw)$/.test(ext)
      ? "RAW"
      : /^(jpe?g|avif|webp|png|gif|bmp|heic|heif)$/.test(ext)
        ? "照片"
        : null;
  if (!kind) return;
  return {
    id: JSON.stringify([path, file.size, file.lastModified]),
    path,
    album: path.includes("/")
      ? path.slice(0, path.lastIndexOf("/"))
      : "单独导入",
    file,
    kind,
    ext,
    date: file.lastModified,
  };
}
export async function decode(entry, halfSize = false, wb = true) {
  if (entry.kind !== "RAW") return createImageBitmap(entry.file);
  const path = "/runtime/index.js";
  const { default: LibRaw } = await import(/* @vite-ignore */ path);
  const raw = new LibRaw();
  try {
    await raw.open(new Uint8Array(await entry.file.arrayBuffer()), {
      useCameraWb: wb,
      useAutoWb: !wb,
      outputBps: 8,
      halfSize,
    });
    const { width, height, data, colors } = await raw.imageData();
    const frame = new ImageData(width, height);
    for (let i = 0, j = 0; i < frame.data.length; i += 4, j += colors) {
      frame.data[i] = data[j];
      frame.data[i + 1] = data[j + 1];
      frame.data[i + 2] = data[j + 2];
      frame.data[i + 3] = 255;
    }
    return createImageBitmap(frame);
  } finally {
    raw.dispose();
  }
}
let ocr, classes;
async function textIn(photo) {
  if (!ocr)
    ocr = import("tesseract.js").then(({ createWorker }) =>
      createWorker(["chi_sim", "eng"], 1, {
        workerPath: location.origin + "/runtime/worker.min.js",
        workerBlobURL: false,
        corePath: location.origin + "/runtime/tesseract-core-lstm.wasm.js",
        langPath: location.origin + "/runtime",
        errorHandler: console.error,
      }),
    );
  const { data } = await (await ocr).recognize(resize(photo, 1800));
  return data.text
    .trim()
    .replace(/([\u4e00-\u9fff])\s+(?=[\u4e00-\u9fff])/g, "$1");
}
const models = new Map();
export async function installModel(key, file) {
  const bytes = await file.arrayBuffer();
  const session = await createModel(bytes);
  await set(key, bytes);
  models.set(key, Promise.resolve(session));
}
async function createModel(bytes) {
  const ort = await import("onnxruntime-web/wasm");
  ort.env.wasm.numThreads = 1;
  ort.env.wasm.wasmPaths = location.origin + "/runtime/";
  const session = await ort.InferenceSession.create(bytes, {
    executionProviders: ["wasm"],
  });
  return { session, ort };
}
export async function infer(photo, key) {
  if (!models.has(key)) {
    const bytes = key === "classify" ? "/mobilenet.onnx" : await get(key);
    if (!bytes) return;
    models.set(key, createModel(bytes));
  }
  const { session, ort } = await models.get(key);
  const nima = key === "nima",
    n = key === "subject" ? 320 : 224,
    c = canvas(n, n),
    ctx = c.getContext("2d");
  ctx.drawImage(photo, 0, 0, n, n);
  const pixels = ctx.getImageData(0, 0, n, n).data;
  const data = new Float32Array(n * n * 3);
  for (let i = 0; i < n * n; i++)
    for (let j = 0; j < 3; j++) {
      const v = pixels[i * 4 + j];
      if (nima) data[i * 3 + j] = v / 127.5 - 1;
      else
        data[j * n * n + i] =
          (v / 255 - [0.485, 0.456, 0.406][j]) / [0.229, 0.224, 0.225][j];
    }
  const result = await session.run({
    [session.inputNames[0]]: new ort.Tensor(
      "float32",
      data,
      nima ? [1, n, n, 3] : [1, 3, n, n],
    ),
  });
  const values = result[session.outputNames[0]].data;
  if (nima) {
    if (values.length !== 10) throw Error("NIMA 输出需要 10 个概率值");
    return values.reduce((sum, v, i) => sum + v * (i + 1), 0).toFixed(2);
  }
  if (key === "subject") {
    if (values.length !== n * n) throw Error("主体模型需要 320 × 320 掩码");
    let x = 0,
      y = 0,
      count = 0;
    values.forEach((v, i) => {
      if (v > 0.5) {
        x += i % n;
        y += Math.floor(i / n);
        count++;
      }
    });
    if (count > n * n * 0.005 && count < n * n * 0.95)
      return { x: x / count / n, y: y / count / n, subject: true };
    return;
  }
  classes ??= (await (await fetch("/classes.txt")).text()).trim().split("\n");
  return [...values.keys()]
    .sort((a, b) => values[b] - values[a])
    .slice(0, 3)
    .map((i) => {
      const name = classes[i],
        zh = labels[name[0].toUpperCase() + name.slice(1)];
      const group =
        i < 7
          ? "鱼"
          : i < 25 || (i >= 80 && i < 101) || (i >= 127 && i <= 146)
            ? "鸟"
            : i >= 151 && i <= 268
              ? "狗"
              : i >= 281 && i <= 285
                ? "猫"
                : i >= 924 && i <= 969
                  ? "食物"
                  : "";
      return [zh || group, name].filter(Boolean).join(" ");
    });
}
export async function indexPhoto(entry, withText) {
  const photo = await decode(entry, true);
  try {
    await prepare();
    const focus = analyze(photo),
      tags = await infer(photo, "classify");
    if (focus.face) tags.unshift("人像");
    const exif = await exifr
      .parse(entry.file, ["Make", "Model", "DateTimeOriginal", "LensModel"])
      .catch(() => null);
    const date = exif?.DateTimeOriginal?.getTime?.() || entry.date;
    const result = {
      tags,
      date,
      camera: [exif?.Make, exif?.Model, exif?.LensModel]
        .filter(Boolean)
        .join(" "),
    };
    if (withText) result.text = await textIn(photo);
    return result;
  } finally {
    photo.close();
  }
}
export async function checkHDR(entry) {
  if (!/^jpe?g$/.test(entry.ext)) return false;
  return hdrTask("check", await entry.file.arrayBuffer());
}
export function crop(photo, focus, edit) {
  const W = photo.width,
    H = photo.height,
    r = edit.ratio || W / H;
  const w = Math.max(1, Math.round(Math.min(W, H * r) / edit.scale)),
    h = Math.max(1, Math.round(Math.min(H, W / r) / edit.scale));
  const x = Math.round(
    Math.min(W - w, Math.max(0, focus.x * W - w / 2 + edit.x * W)),
  );
  const y = Math.round(
    Math.min(
      H - h,
      Math.max(0, focus.y * H - h * (focus.face ? 0.4 : 0.5) + edit.y * H),
    ),
  );
  return { x, y, w, h };
}
export const looks = {
  原色: "",
  暖阳: "sepia(.24) saturate(1.16) brightness(1.04)",
  青蓝: "hue-rotate(12deg) saturate(.8) contrast(1.1)",
  银盐: "grayscale(1) contrast(1.17)",
  柔雾: "contrast(.85) brightness(1.09) saturate(.82)",
  浓郁: "contrast(1.13) saturate(1.27)",
};
export function render(c, photo, rect, edit, lut, limit = Infinity, profile) {
  const { x, y, w, h } = rect,
    s = Math.min(1, limit / Math.max(w, h));
  c.width = Math.max(1, Math.round(w * s));
  c.height = Math.max(1, Math.round(h * s));
  const ctx = c.getContext("2d");
  ctx.fillStyle = "#fff";
  ctx.fillRect(0, 0, c.width, c.height);
  ctx.filter =
    "brightness(" +
    2 ** edit.ev +
    ") contrast(" +
    edit.contrast +
    "%) saturate(" +
    edit.sat +
    "%) " +
    looks[edit.look];
  ctx.drawImage(photo, x, y, w, h, 0, 0, c.width, c.height);
  if (lut || profile) {
    const frame = ctx.getImageData(0, 0, c.width, c.height);
    if (profile)
      applyDcp(frame.data, profile, edit.daylight / 100, edit.strength / 100);
    if (lut) grade(frame.data, lut, edit.amount / 100, edit.protect);
    ctx.putImageData(frame, 0, 0);
  }
}
export const jpeg = (c) =>
  new Promise((resolve, reject) =>
    c.toBlob(
      (blob) =>
        blob ? resolve(blob) : reject(Error("图像尺寸超过可导出范围")),
      "image/jpeg",
      0.98,
    ),
  );
export function download(blob, name) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 60000);
}
