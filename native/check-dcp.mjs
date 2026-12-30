// Compare the reference DCP transform with the native editor without bundling profiles.
// node native/check-dcp.mjs path/to/appearance.dcp
import {execFileSync} from "node:child_process";
import {mkdtempSync, readFileSync, rmSync, writeFileSync} from "node:fs";
import {tmpdir} from "node:os";
import {join, resolve} from "node:path";
import {applyDcp, parseDcp} from "../tests/reference/dcp.mjs";

if (!process.argv[2]) throw Error("Pass a DCP profile as the first argument");
const file = resolve(process.argv[2]);
const profile = parseDcp(Uint8Array.from(readFileSync(file)).buffer);
const work = mkdtempSync(join(tmpdir(),"galleryai-dcp-"));
try {
  const exe = join(work,process.platform==="win32" ? "compare.exe" : "compare");
  const src = join(work,"compare.rs");
  writeFileSync(src, `
#[path=${JSON.stringify(join(import.meta.dirname,"src","color.rs"))}]
mod color;
fn main() {
    let file = std::env::args_os().nth(1).unwrap();
    for weight in [0.,0.5,1.] {
        let dcp = color::Profile::read(std::path::Path::new(&file),weight).unwrap();
        for r in 0..=6 { for g in 0..=6 { for b in 0..=6 {
            let rgb = dcp.apply([r,g,b].map(|v|v as f32/6.),0.8);
            println!("{} {} {}",rgb[0],rgb[1],rgb[2]);
        }}}
    }
}`);
  execFileSync("rustc",["--edition=2024","-Adead_code",src,"-o",exe]);
  const native=execFileSync(exe,[file],{encoding:"utf8"}).trim().split(/\s+/).map(Number);
  let max = 0, index = 0;
  for (const weight of [0,0.5,1]) {
    const rgba=[];
    for (let r=0;r<=6;r++) for (let g=0;g<=6;g++) for (let b=0;b<=6;b++)
      rgba.push(r*255/6,g*255/6,b*255/6,255);
    applyDcp(rgba,profile,weight,0.8);
    for (let i=0;i<rgba.length;i++) if (i%4!==3)
      max=Math.max(max,Math.abs(native[index++]*255-rgba[i]));
  }
  console.log({channels:index,maxErrorInByteUnits:max});
  if (index!==native.length || !Number.isFinite(max) || max>0.5) process.exitCode=1;
} finally {
  rmSync(work,{recursive:true,force:true});
}
