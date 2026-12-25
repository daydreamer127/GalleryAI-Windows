import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { missingAssets, needsDcpImport } from "./src/resources.js";
import { unpackRGB } from "./src/samples.js";
import { measure } from "./src/inspect.js";
const read = (name) => readFileSync(name, "utf8");
const catalog = JSON.parse(read("src/film.json"));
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
assert.deepEqual(
  missingAssets({ engine: "leica_llog", style: "teal" }, new Set(), ["teal"]),
  [],
);
assert.deepEqual(
  missingAssets(
    { engine: "hasselblad_x2d", target: "custom.dcp" },
    new Set(["film/anycam/hasselblad_x2d.bin"]),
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
  /JTL-|prepare_assets|prepare_leica|Copy-Item film\/data/i,
);
console.log(count, "styles checked. Transfer, histogram and build policy OK.");
