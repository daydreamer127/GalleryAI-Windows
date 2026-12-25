export function needsDcpImport(engine, profiles) {
  return engine !== "jtl" &&
    !Object.values(profiles || {}).some((profile) => profile?.bytes?.byteLength > 0);
}

// All names are relative to the user's optional film/data directory.
export function missingAssets(draft, files, imported) {
  if (!files) return [];
  const { engine, style, source, target } = draft;
  const required = [];
  const anycam = (...names) =>
    names.forEach((n) => required.push("film/anycam/" + n + ".bin"));
  if (engine === "jtl") return files.has("jtl") ? [] : ["JTL-1.3.4"];
  if (source?.startsWith("builtin/")) required.push("dcp/" + source.slice(8));
  switch (engine) {
    case "fuji_x100vi":
      required.push("film/x100vi_" + style + ".bin");
      break;
    case "fotufilm":
      required.push("film/fotufilm/fotufilm.bin");
      break;
    case "hasselblad_x2d":
      anycam("hasselblad_x2d");
      if (!target) required.push("film/anycam/hasselblad_x2d_adobe.dcp");
      break;
    case "oppo_x9u_master":
      required.push("film/oppo/oppo_master.bin");
      if (!target) required.push("dcp/oppo_x9u_wide.dcp");
      break;
    case "leica_m9":
      anycam("leica_m9", "awb_p3");
      break;
    case "leica_m10r":
      anycam("leica_m10r", "m10r_awb");
      break;
    case "leica_m240p":
      anycam("leica_m240p", "m240_awb");
      break;
    case "arri_logc3":
      required.push("film/arri/display_sdr.bin");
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
