import { get, set, keys } from "idb-keyval";
import { parseCube } from "./engine";
import catalog from "./film.json";

export const included = ["pure", "cine", "classic"];
export async function installedLooks() {
  return (await keys())
    .filter((k) => typeof k === "string" && k.startsWith("llog:"))
    .map((k) => k.slice(5));
}
export async function importLLog(files) {
  const loaded = [],
    bad = [];
  for (const f of files) {
    try {
      const key = f.name
        .toLowerCase()
        .replace(/\.(cube|bin)$/, "")
        .replace(/^leica_(.+?)_rec2020_llog_to_rec709_gamma24_(33|65)_?$/, "$1")
        .replace(/^llog_/, "")
        .replace(/_(33|65)$/, "");
      if (
        !catalog.engines.leica_llog.looks.some((l) => l.id === key) ||
        f.size > 32000000
      )
        throw Error();
      let bytes;
      if (/\.cube$/i.test(f.name)) {
        const { n, data } = parseCube(await f.text());
        bytes = new ArrayBuffer(20 + data.byteLength);
        new Uint8Array(bytes).set(new TextEncoder().encode("ARRILUT"));
        new Uint32Array(bytes, 8, 3).set([2, n, 1]);
        new Float32Array(bytes, 20).set(data);
      } else {
        bytes = await f.arrayBuffer();
        const [v, n, count] = new Uint32Array(bytes, 8, 3);
        if (
          new TextDecoder().decode(bytes.slice(0, 8)) !== "ARRILUT\0" ||
          ![1, 2].includes(v) ||
          count !== 1 ||
          n < 2 ||
          n > 65 ||
          bytes.byteLength !== 20 + 6 * v * n ** 3
        )
          throw Error();
      }
      await set("llog:" + key, bytes);
      loaded.push(key);
    } catch {
      bad.push(f.name);
    }
  }
  return (
    "已导入 " +
    loaded.length +
    " 项" +
    (bad.length ? "，未识别或保存失败 · " + bad.join("、") : "")
  );
}
export async function loadLLog(style) {
  const bytes = await get("llog:" + style);
  if (!bytes && included.includes(style)) return null;
  if (!bytes)
    throw Error(
      "缺少 L-Log 原版转换文件，请导入 llog_" +
        style +
        "_65.cube、33 阶文件或 " +
        style +
        ".bin",
    );
  return bytes;
}
export async function renderJtl(entry, mode, format = "jpg") {
  const ext = entry.file.name.split(".").pop().toLowerCase();
  if (!/^[a-z0-9]{2,5}$/.test(ext) || entry.file.size > 550000000)
    throw Error("JTL 输入格式或大小不支持");
  const response = await fetch("/develop", {
    method: "POST",
    headers: {
      "Content-Type": "application/octet-stream",
      "X-GalleryAI": "film-v1",
      "X-JTL": [mode, ext, format].join("/"),
    },
    body: entry.file,
  });
  if (!response.ok)
    throw Error((await response.text()).slice(0, 240) || "JTL 运行失败");
  return new Blob([await response.arrayBuffer()], {
    type: format === "jpg" ? "image/jpeg" : "image/tiff",
  });
}

// render_pair produces an uncompressed, single-strip little-endian sRGB TIFF.
// Keep the last full render until the editor closes or the profile changes.
let recent;
export function releaseJtl(file) {
  if (recent?.file === file) recent = null;
}
export function jtlMaster(entry, mode) {
  if (recent?.file === entry.file && recent.mode === mode)
    return recent.promise;
  const promise = renderJtl(entry, mode, "tif")
    .then(async (blob) => {
      const bytes = await blob.arrayBuffer(),
        v = new DataView(bytes);
      const u16 = (p) => v.getUint16(p, true),
        u32 = (p) => v.getUint32(p, true);
      if (u32(0) !== 0x002a4949) throw Error("JTL TIFF 字节序异常");
      const start = u32(4),
        count = u16(start),
        tags = {};
      for (let i = 0; i < count; i++) {
        const p = start + 2 + i * 12;
        tags[u16(p)] =
          u32(p + 4) === 1 && u16(p + 2) === 3 ? u16(p + 8) : u32(p + 8);
      }
      const w = tags[256],
        h = tags[257],
        off = tags[273];
      if (
        !w ||
        !h ||
        tags[259] !== 1 ||
        tags[262] !== 2 ||
        tags[277] !== 3 ||
        tags[278] < h ||
        tags[279] !== w * h * 6 ||
        u16(tags[258]) !== 16 ||
        off + w * h * 6 > bytes.byteLength
      )
        throw Error("无法读取 JTL 16 位成片");
      return {
        w,
        h,
        linear: false,
        rgb: new Uint16Array(bytes, off, w * h * 3),
        blob,
      };
    })
    .catch((e) => {
      if (recent?.promise === promise) recent = null;
      throw e;
    });
  recent = { file: entry.file, mode, promise };
  return promise;
}
