import { copyFileSync, mkdirSync } from "node:fs";
mkdirSync("public/runtime", { recursive: true });
function copy(path, name = path.split("/").pop()) {
  copyFileSync("node_modules/" + path, "public/runtime/" + name);
}
for (const name of ["index.js", "worker.js", "libraw.wasm"])
  copy("libraw-wasm/dist/" + name);
copy("onnxruntime-web/dist/ort-wasm-simd-threaded.wasm");
copy("tesseract.js/dist/worker.min.js");
copy("tesseract.js-core/tesseract-core-lstm.wasm.js");
for (const lang of ["eng", "chi_sim"])
  copy(
    "@tesseract.js-data/" +
      lang +
      "/4.0.0_best_int/" +
      lang +
      ".traineddata.gz",
  );
copy("open-ultrahdr-wasm/pkg/open_ultrahdr.wasm");
copy("onnxruntime-web/dist/ort-wasm-simd-threaded.mjs");
import { build } from "esbuild";
await build({
  entryPoints: ["src/hdr-worker.js"],
  outfile: "public/runtime/hdr.js",
  bundle: true,
  format: "esm",
  external: ["fs", "module", "node:*"],
  minify: true,
});
