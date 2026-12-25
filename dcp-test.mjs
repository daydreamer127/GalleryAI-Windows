import { readdirSync, readFileSync } from "node:fs";
import { parseDcp, applyDcp } from "./src/dcp.js";
import assert from "node:assert/strict";
const dir = process.argv[2] || "../app/src/main/assets/dcp";
for (const file of readdirSync(dir).filter((f) => f.endsWith(".dcp"))) {
  const bytes = Uint8Array.from(readFileSync(dir + "/" + file));
  const d = parseDcp(bytes.buffer);
  const source = Uint8ClampedArray.from([150, 97, 25, 255, 90, 112, 159, 255]);
  const out = source.slice();
  applyDcp(out, d, 0.45);
  console.log(file, d.name, d.camera, d.t[50937], out.join(","));
  assert.notDeepEqual(out, source);
  assert.throws(() => parseDcp(bytes.slice(0, 36).buffer));
}
