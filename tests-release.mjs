import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { missingAssets, needsDcpImport } from "./tests/reference/resources.mjs";
import { unpackRGB } from "./tests/reference/samples.mjs";
import { measure } from "./tests/reference/inspect.mjs";
const read = (name) => readFileSync(name, "utf8");
assert.doesNotMatch(read("build.ps1"), /JAVA_HOME|jlink|kotlinc|\.jar\b/i);
assert.doesNotMatch(read("native/src/lut.rs"), /java\.exe|\.jar\b/i);
assert.doesNotMatch(read("build.ps1"), /labels\.py|\.apk/i);
assert.match(read("build.ps1"), /--verify-ai/);
assert.doesNotMatch(read("film/install_profiles.py"), /hasselblad_x2d\.bin|urlretrieve/);
assert.doesNotMatch(read("native/src/intelligence.rs"), /labels\.py/);
const catalog = JSON.parse(read("native/data/film.json"));
const available = process.argv[2]
  ? new Set(read(process.argv[2]).trim().split(/\r?\n/))
  : null;
let count = 0;
for (const [engine, profile] of Object.entries(catalog.engines)) {
  for (const profiles of [{}, { bad: {} }, { empty: { bytes: new ArrayBuffer(0) } }])
    assert.equal(needsDcpImport(engine, profiles), engine !== "jtl", engine);
  assert.equal(needsDcpImport(engine, { valid: { bytes: new ArrayBuffer(16) } }), false);
  for (const { id: style } of profile.looks) {
    const draft = { engine, style };
    const need = missingAssets(draft, new Set(), []);
    assert.ok(need.length, engine + " " + style);
    assert.deepEqual(
      missingAssets(draft, new Set(engine === "jtl" ? ["jtl"] : need), []),
      [],
    );
    if (available && engine !== "leica_llog" && engine !== "jtl")
      assert.deepEqual(
        missingAssets(draft, available, []),
        [],
        engine + " " + style,
      );
    count++;
  }
}
const runtime = ["optics/filter.py","optics/runtime/python.exe","optics/render.py","optics/pipeline.py","optics/runtime/python312.dll"];
assert.deepEqual(
  missingAssets({ engine: "leica_llog", style: "cine" }, new Set(runtime), ["cine"]),
  [],
);
assert.deepEqual(
  missingAssets(
    { engine: "hasselblad_x2d", target: "hasselblad_x2d_adobe.dcp" },
    new Set([...runtime,"optics/upstream/assets/x2d/hasselblad_x2d.bin"]),
    [],
  ),
  [],
);
const data = Uint8Array.from(
  { length: 256 * 4 },
  (_, i) => (i * 61 + 23) % 256,
);
const rgb = new Uint16Array(256 * 3);
for (let i = 0; i < 256; i += 73)
  unpackRGB(data.subarray(i * 4, (i + 73) * 4), rgb, 3 * i);
for (let i = 0; i < rgb.length; i++) {
  const x = data[i + Math.floor(i / 3)] / 255;
  assert.equal(
    rgb[i],
    Math.round(
      65535 * (x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4),
    ),
  );
}
const sample = Uint8Array.of(
  0,
  0,
  0,
  255,
  0,
  1,
  2,
  255,
  2,
  255,
  3,
  255,
  255,
  255,
  255,
  255,
);
const stats = measure(sample, true);
assert.equal(stats.high, "50.00%");
assert.equal(stats.low, "25.00%");
assert.equal(JSON.parse(read("package.json")).license, "GPL-3.0-or-later");
assert.doesNotMatch(
  read("build.ps1"),
  /JTL-1\.|Jiangtherapee.*\.exe|prepare_assets|prepare_leica|Copy-Item film\/data/i,
);
console.log(count, "styles checked. Transfer, histogram and build policy OK.");

const jtl = JSON.parse(read("native/controls.json")).jtl;
assert.equal(jtl.styles.length, catalog.engines.jtl.looks.length);
for (const group of jtl.styles) {
  const keys = jtl.groups[group].map(o => o.k);
  assert.deepEqual(keys, ["auto_ev","ev","strength","shoulder","chroma","brightness","contrast","vibrance","saturation","grain","grain_iso","preview_edge"]);
  const edge = jtl.groups[group].find(o => o.k === "preview_edge");
  assert.deepEqual(edge.items.map(pair => pair[0]), ["512", "1024", "1600"]);
  assert.equal(edge.d, "1600");
  const grain = jtl.groups[group].find(o => o.k === "grain");
  assert.deepEqual([grain.min,grain.max,grain.step],[0,140,1]);
}
assert.match(read("native/src/jtl.rs"), /--serve/);
assert.doesNotMatch(read("native/src/jtl.rs"), /result\.tif/);
assert.doesNotMatch(read("native/src/jtl.rs"), /--render-pair|PySide6|JTL-1\.3\.4/);
assert.doesNotMatch(read("jtl/upstream.sha256"), /  (app|grade_ui|repository_star|startup_notices)\.py/);
assert.match(read("build.ps1"), /jtl\/smoke\.py/);

const controls = JSON.parse(read("native/controls.json"));
for (const group of controls.arri_logc3.groups) {
  const output = group.find(item => item.k === "arri_display");
  assert.equal(output.d, "classic");
  assert.deepEqual(output.items.map(([key]) => key), ["classic", "natural", "hdr"]);
}
assert.deepEqual(missingAssets({engine:"arri_logc3",style:"standard",arri_display:"natural"},new Set(runtime),[]),
  ["film/arri/LUTs/ARRI_LogC3-to-St2084_2K_P3-D65_DW203_v2_65.cube"]);
const parameters = JSON.parse(read("optics/parameters.json"));
for (const [engine, mapping] of Object.entries(parameters)) {
  const keys = new Set(controls[engine].groups.flat().map(o => o.k));
  for (const key of [...Object.keys(mapping), "boost", "adaptive", "backend"]) {
    assert.ok(keys.has(key), engine + " missing control " + key);
  }
}

for (const name of ["build.ps1", "native/src/film.rs", "native/src/lut.rs",
                    "native/src/intelligence.rs", "native/src/catalog.rs"]) {
  assert.doesNotMatch(read(name), /film\.jar|film\/src\/|static JVM:/, name);
}
for (const [id, engine] of Object.entries(controls)) {
  if (id === "jtl") continue;
  for (const group of engine.groups) {
    const backend = group.find(o => o.k === "backend");
    assert.deepEqual(backend.items.map(([key])=>key), ["auto","cuda","cpu"], id);
  }
}

const pkg = JSON.parse(read("package.json"));
assert.equal(pkg.version, "1.4.2");
assert.match(read("native/Cargo.toml"), /^version = "1\.4\.2"$/m);
assert.doesNotMatch(read("native/controls.mjs"), /\.vue|new Function|eval\(/);
const assets = JSON.parse(read("optics/vendor.json"));
const cubes = assets.flatMap(pack => Object.values(pack.files).map(([name]) => name));
assert.equal(new Set(cubes).size, 92);
assert.equal(cubes.length, 92);
const leicaLooks = catalog.engines.leica_llog.looks.map(({ id }) => id);
assert.deepEqual(leicaLooks, ["pure", "cine", "classic"]);
assert.deepEqual(cubes.filter(name => name.startsWith("llog/")).sort(),
  leicaLooks.map(id => `llog/${id}.cube`).sort());
assert.ok(assets.every(pack => ["arri.canto.de", "leica-camera.com"].includes(new URL(pack.url).hostname) && pack.url.startsWith("https://")));
assert.ok(read("native/src/main.rs").includes("optics::prepare_resources()"));
const targets = JSON.parse(read("tools/targets.json"));
assert.equal(Object.keys(targets).length, 7);
for (const [id, [file, hash]] of Object.entries(targets)) {
  assert.ok(catalog.engines[id], id);
  assert.ok(read("native/src/targets.rs").includes(file));
  assert.match(hash, /^[0-9a-f]{64}$/);
}
assert.equal(targets.fuji_x100vi[0], "Fujifilm X100VI Adobe Standard.dcp");
assert.ok(read("ai/prepare_models.py").includes("convert_gaic.py"));
assert.ok(read("native/src/main.rs").includes("gaic_mobilenetv2.onnx"));

import {execFileSync} from "node:child_process";
import {existsSync} from "node:fs";
if (existsSync(".git")) {
  const tracked = execFileSync("git", ["ls-files", "-z"], {encoding:"utf8"}).split("\0");
  assert.deepEqual(tracked.filter(name=>/^dcp\/|\.dcp$/i.test(name)), [], "Source tree must not ship camera files");
}

for (const file of ["build.ps1","Install-AnyCam.ps1","native/gallery.rc","RELEASE-1.4.2.md"]) {
  assert.ok(read(file).includes("GuangyuPhoto.exe"), file);
}
assert.match(read("native/gallery.rc"), /ProductName", "Guangyu photo/);
assert.doesNotMatch(read("licenses/Dependencies.txt"), /^(wry-|webview2-|node_modules\/)/m);
assert.doesNotMatch(read("native/Cargo.lock"), /^name = "(wry|webview2-com)"$/m);

// ORT resolves its DLL on the first tensor allocation, even before model.run.
const inference = read("native/src/inference.rs").split("pub fn predict(")[1];
assert.match(inference, /let handle = session\(path\)\?;[\s\S]*Tensor::from_array/);
assert.ok(inference.indexOf("session(path)") < inference.indexOf("Tensor::from_array"));
