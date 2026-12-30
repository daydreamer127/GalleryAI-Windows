export function needsDcpImport(engine, profiles) {
  return engine !== "jtl" &&
    !Object.values(profiles || {}).some((profile) => profile?.bytes?.byteLength > 0);
}

// All names are relative to the user's optional film/data directory.
export function missingAssets(draft, files, imported) {
  if (!files) return [];
  const { engine, style, source, target } = draft;
  const required = [];
  const asset = name => required.push("optics/upstream/assets/" + name + ".bin");
  if (engine === "jtl") return files.has("jtl") ? [] : ["JTL-1.3.4"];
  required.push("optics/filter.py","optics/runtime/python.exe","optics/render.py", "optics/pipeline.py", "optics/runtime/python312.dll");
  if (source?.startsWith("builtin/")) required.push("dcp/" + source.slice(8));
  switch (engine) {
    case "nikonz8":
      asset("nikonz8/nikon_z8");
      break;
    case "fuji_x100vi":
      asset("fuji/x100vi_" + style);
      break;
    case "fotufilm":
      asset("film/fotufilm");
      break;
    case "hasselblad_x2d":
      asset("x2d/hasselblad_x2d");
      break;
    case "oppo_x9u_master":
      asset("oppo/oppo_master");

      break;
    case "leica_m9":
      asset("m9/leica_m9");
      asset("m9/awb_p3");
      break;
    case "leica_m10r":
      asset("m10r/leica_m10r");
      asset("m10r/m10r_awb");
      break;
    case "leica_m240p":
      asset("m240p/leica_m240p");
      asset("m240p/m240_awb");
      break;
    case "arri_logc3":
      required.push(["natural","hdr"].includes(draft.arri_display)
        ? "film/arri/LUTs/ARRI_LogC3-to-St2084_2K_P3-D65_DW203_v2_65.cube"
        : "film/arri/display_sdr.bin");
      if (style !== "standard")
        required.push("film/arri/look_" + style + ".bin");
      break;
    case "leica_llog":
      if (!imported.includes(style))
        required.push("film/llog/" + style + ".bin");
      break;
  }
  return required.filter((path) => !files.has(path));
}
