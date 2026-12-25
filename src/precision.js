// The GPU and CPU consume identical floating-point inputs. Quantize once, only
// when writing a display bitmap or final TIFF samples. All rows are top-down.
import { applyDcp } from "./dcp";
import { grade } from "./engine";
import { ref } from "vue";
export const backend = ref("自动");
export const acceleration = ref(localStorage.getItem("fpBackend") !== "cpu");
export function setAcceleration(value) {
  acceleration.value = value;
  localStorage.setItem("fpBackend", value ? "auto" : "cpu");
  backend.value = value ? "自动" : "CPU";
  if (value) {
    if (device === false) device = null;
    if (previewDevice === false) previewDevice = null;
  }
}
const EDGE = 512;
const vertex = `#version 300 es
void main(){
 vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);
 gl_Position=vec4(p*2.-1.,0.,1.);
}`;
const fragment = `#version 300 es
precision highp float;
precision highp int;
uniform highp sampler2D image;
uniform mat3 tone;
uniform vec3 offset;
uniform bool linearInput;
uniform bool p3;
layout(location=0) out uvec4 result;
vec3 decode(vec3 v){
 return mix(pow(max((v+.055)/1.055,vec3(0)),vec3(2.4)),v/12.92,lessThanEqual(v,vec3(.04045)));
}
vec3 encode(vec3 v){
 return mix(1.055*pow(max(v,vec3(0)),vec3(1./2.4))-.055,12.92*v,lessThanEqual(v,vec3(.0031308)));
}
void main(){
 vec3 rgb=texelFetch(image,ivec2(gl_FragCoord.xy),0).rgb;
 rgb=tone*(linearInput?encode(rgb):rgb)+offset;
 if(p3){
  rgb=encode(mat3(.82246197,.0331942,.01708263,.17753803,.9668058,.07239744,0.,0.,.91051993)*decode(rgb));
 }
 result=uvec4(floor(clamp(rgb,0.,1.)*65535.+.5),65535.);
}`;
let device, previewDevice;
function init(display = false) {
  const gl = document.createElement("canvas").getContext("webgl2", {
    antialias: false,
    depth: false,
    stencil: false,
    alpha: false,
  });
  if (!gl) throw Error("WebGL 2 不可用");
  gl.canvas.width = gl.canvas.height = EDGE;
  const displayShader = fragment
    .replace("out uvec4 result", "out vec4 result")
    .replace(
      "result=uvec4(floor(clamp(rgb,0.,1.)*65535.+.5),65535.);",
      "result=vec4(rgb,1.);",
    );
  const program = gl.createProgram();
  for (const [kind, src] of [
    [gl.VERTEX_SHADER, vertex],
    [gl.FRAGMENT_SHADER, display ? displayShader : fragment],
  ]) {
    const shader = gl.createShader(kind);
    gl.shaderSource(shader, src);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS))
      throw Error(gl.getShaderInfoLog(shader));
    gl.attachShader(program, shader);
    gl.deleteShader(shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS))
    throw Error(gl.getProgramInfoLog(program));
  gl.useProgram(program);
  const texture = (type) => {
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texStorage2D(gl.TEXTURE_2D, 1, type, EDGE, EDGE);
    for (const key of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER])
      gl.texParameteri(gl.TEXTURE_2D, key, gl.NEAREST);
    return tex;
  };
  if (!display) {
    const output = texture(gl.RGBA32UI);
    gl.bindFramebuffer(gl.FRAMEBUFFER, gl.createFramebuffer());
    gl.framebufferTexture2D(
      gl.FRAMEBUFFER,
      gl.COLOR_ATTACHMENT0,
      gl.TEXTURE_2D,
      output,
      0,
    );
    if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE)
      throw Error("整数帧缓冲不可用");
  }
  texture(gl.RGBA32F);
  gl.disable(gl.DITHER);
  const loc = (k) => gl.getUniformLocation(program, k);
  const dst = display ? null : new Uint32Array(EDGE * EDGE * 4);
  return (src, w, h, m, linear, p3) => {
    if (gl.isContextLost()) throw Error("显卡上下文已释放");
    gl.viewport(0, 0, w, h);
    gl.uniformMatrix3fv(loc("tone"), false, m.subarray(0, 9));
    gl.uniform3fv(loc("offset"), m.subarray(9));
    gl.uniform1i(loc("linearInput"), +linear);
    gl.uniform1i(loc("p3"), +p3);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, w, h, gl.RGBA, gl.FLOAT, src);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    if (display) {
      if (gl.getError() !== gl.NO_ERROR) throw Error("GPU 预览失败");
      return gl.canvas;
    }
    gl.readPixels(0, 0, w, h, gl.RGBA_INTEGER, gl.UNSIGNED_INT, dst);
    if (gl.getError() !== gl.NO_ERROR || dst[3] !== 65535)
      throw Error("GPU 色彩变换失败");
    return dst;
  };
}
const decode = (x) => (x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4);
const encode = (x) =>
  x <= 0.0031308 ? x * 12.92 : 1.055 * x ** (1 / 2.4) - 0.055;
const clamp = (x) => Math.max(0, Math.min(1, x));
function matrix(edit = {}) {
  // Evaluate the affine display controls on a basis to obtain the shader columns.
  function transform(r, g, b) {
    function brightness(n) {
      r *= n;
      g *= n;
      b *= n;
    }
    function contrast(n) {
      r = (r - 0.5) * n + 0.5;
      g = (g - 0.5) * n + 0.5;
      b = (b - 0.5) * n + 0.5;
    }
    function sat(n) {
      const y = 0.213 * r + 0.715 * g + 0.072 * b;
      r = y + n * (r - y);
      g = y + n * (g - y);
      b = y + n * (b - y);
    }
    brightness(2 ** (edit.ev ?? 0));
    contrast((edit.contrast ?? 100) / 100);
    sat((edit.sat ?? 100) / 100);
    switch (edit.look) {
      case "暖阳":
        [r, g, b] = [
          0.76 * r + 0.24 * (0.393 * r + 0.769 * g + 0.189 * b),
          0.76 * g + 0.24 * (0.349 * r + 0.686 * g + 0.168 * b),
          0.76 * b + 0.24 * (0.272 * r + 0.534 * g + 0.131 * b),
        ];
        sat(1.16);
        brightness(1.04);
        break;
      case "青蓝": {
        const a = Math.PI / 15,
          c = Math.cos(a),
          s = Math.sin(a),
          y = 0.213 * r + 0.715 * g + 0.072 * b;
        [r, g, b] = [
          y + c * (r - y) + s * (b - y),
          y + c * (g - y) + s * (0.143 * r + 0.14 * g - 0.283 * b),
          y + c * (b - y) + s * (y - r),
        ];
        sat(0.8);
        contrast(1.1);
        break;
      }
      case "银盐":
        r = g = b = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        contrast(1.17);
        break;
      case "柔雾":
        contrast(0.85);
        brightness(1.09);
        sat(0.82);
        break;
      case "浓郁":
        contrast(1.13);
        sat(1.27);
        break;
    }
    return [r, g, b];
  }
  const base = transform(0, 0, 0);
  return new Float32Array([
    ...[
      [1, 0, 0],
      [0, 1, 0],
      [0, 0, 1],
    ].flatMap((v) => transform(...v).map((x, i) => x - base[i])),
    ...base,
  ]);
}
function cpu(data, m, linear, p3, scale) {
  for (let i = 0; i < data.length; i += 4) {
    let a = data[i],
      b = data[i + 1],
      c = data[i + 2];
    if (linear) {
      a = encode(a);
      b = encode(b);
      c = encode(c);
    }
    let x = a * m[0] + b * m[3] + c * m[6] + m[9],
      y = a * m[1] + b * m[4] + c * m[7] + m[10],
      z = a * m[2] + b * m[5] + c * m[8] + m[11];
    if (p3) {
      const r = decode(x),
        g = decode(y),
        v = decode(z);
      x = encode(0.82246197 * r + 0.17753803 * g);
      y = encode(0.0331942 * r + 0.9668058 * g);
      z = encode(0.01708263 * r + 0.07239744 * g + 0.91051993 * v);
    }
    data[i] = clamp(x) * scale;
    data[i + 1] = clamp(y) * scale;
    data[i + 2] = clamp(z) * scale;
  }
  return data;
}
function pipeline(frame, edit = {}, p3 = false, profile, lut, display = false) {
  const tone = matrix(edit),
    identity = matrix(),
    scratch = new Float32Array(EDGE * EDGE * 4);
  const factor = frame.rgb instanceof Uint16Array ? 1 / 65535 : 1;
  return (x, y, w, h) => {
    const src = scratch.subarray(0, w * h * 4);
    for (let row = 0, j = 0; row < h; row++) {
      let i = 3 * ((y + row) * frame.w + x);
      for (let k = 0; k < w; k++, j += 4) {
        src[j] = frame.rgb[i++] * factor;
        src[j + 1] = frame.rgb[i++] * factor;
        src[j + 2] = frame.rgb[i++] * factor;
      }
    }
    const filters = !!(profile || lut);
    if (filters) {
      cpu(src, tone, frame.linear, false, 255);
      if (profile)
        applyDcp(src, profile, edit.daylight / 100, edit.strength / 100);
      if (lut) {
        for (let i = 0; i < src.length; i++)
          src[i] = Math.min(255, Math.max(0, src[i]));
        grade(src, lut, edit.amount / 100, edit.protect);
      }
      for (let i = 0; i < src.length; i++) src[i] /= 255;
    }
    const m = filters ? identity : tone,
      linear = frame.linear && !filters;
    if (acceleration.value && (display ? previewDevice : device) !== false) {
      try {
        const compute = display
          ? (previewDevice ??= init(true))
          : (device ??= init());
        const result = compute(src, w, h, m, linear, p3);
        backend.value = "WebGL 2";
        return result;
      } catch (err) {
        console.warn("GPU 回退", err.message);
        if (display) previewDevice = false;
        else device = false;
      }
    }
    backend.value = "CPU";
    return cpu(src, m, linear, p3, 65535);
  };
}
export async function displayFrame(frame, edit = {}, profile, lut) {
  const tile = pipeline(frame, edit, false, profile, lut, true);
  const canvas = document.createElement("canvas");
  canvas.width = frame.w;
  canvas.height = frame.h;
  const ctx = canvas.getContext("2d", { alpha: false });
  // Draw the GL texture directly to the display surface. Only TIFF reads
  // integer shader results back to JS. GL starts at the lower left.
  for (let y = 0; y < frame.h; y += EDGE) {
    for (let x = 0; x < frame.w; x += EDGE) {
      const w = Math.min(EDGE, frame.w - x),
        h = Math.min(EDGE, frame.h - y),
        out = tile(x, y, w, h);
      if (out instanceof HTMLCanvasElement) {
        ctx.setTransform(1, 0, 0, -1, x, y + h);
        ctx.drawImage(out, 0, EDGE - h, w, h, 0, 0, w, h);
      } else {
        const image = new ImageData(w, h);
        for (let i = 0; i < out.length; i += 4) {
          for (let c = 0; c < 3; c++) image.data[i + c] = out[i + c] / 257;
          image.data[i + 3] = 255;
        }
        ctx.putImageData(image, x, y);
      }
    }
    if (frame.w * frame.h > 4000000)
      await new Promise((resolve) => setTimeout(resolve, 0));
  }
  return createImageBitmap(canvas);
}
function header(w, h, icc) {
  const count = 12,
    extra = 8 + 2 + count * 12 + 4,
    offset = extra + 12 + icc.length;
  const buffer = new ArrayBuffer(offset),
    v = new DataView(buffer);
  const u16 = (p, n) => v.setUint16(p, n, true),
    u32 = (p, n) => v.setUint32(p, n, true);
  u16(0, 0x4949);
  u16(2, 42);
  u32(4, 8);
  u16(8, count);
  let p = 10;
  function tag(t, type, n, value) {
    u16(p, t);
    u16(p + 2, type);
    u32(p + 4, n);
    u32(p + 8, value);
    p += 12;
  }
  tag(256, 4, 1, w);
  tag(257, 4, 1, h);
  tag(258, 3, 3, extra);
  tag(259, 3, 1, 1);
  tag(262, 3, 1, 2);
  tag(273, 4, 1, offset);
  tag(277, 3, 1, 3);
  tag(278, 4, 1, h);
  tag(279, 4, 1, 6 * w * h);
  tag(284, 3, 1, 1);
  tag(339, 3, 3, extra + 6);
  tag(34675, 7, icc.length, extra + 12);
  for (let i = 0; i < 3; i++) {
    u16(extra + 2 * i, 16);
    u16(extra + 6 + 2 * i, 1);
  }
  new Uint8Array(buffer, extra + 12).set(icc);
  return buffer;
}
export async function tiff16(frame, area, edit, space, profile, lut, progress) {
  const { x, y, w, h } = area;
  if (x < 0 || y < 0 || x + w > frame.w || y + h > frame.h || !w || !h)
    throw Error("裁剪超出实际图像尺寸");
  const response = await fetch(space === "p3" ? "/p3.icc" : "/srgb.icc");
  if (!response.ok) throw Error("缺少 ICC 配置");
  const icc = new Uint8Array(await response.arrayBuffer());
  const parts = [header(w, h, icc)],
    tile = pipeline(frame, edit, space === "p3" && !frame.p3, profile, lut);
  const step = Math.min(EDGE, Math.max(1, Math.floor(2000000 / w)));
  for (let top = 0; top < h; top += step) {
    const rows = Math.min(step, h - top),
      pixels = new Uint16Array(rows * w * 3);
    for (let left = 0; left < w; left += EDGE) {
      const cols = Math.min(EDGE, w - left),
        out = tile(x + left, y + top, cols, rows);
      for (let j = 0, i = 0; j < rows; j++) {
        let k = 3 * (j * w + left);
        for (let col = 0; col < cols; col++, i += 4) {
          for (let c = 0; c < 3; c++) pixels[k++] = Math.round(out[i + c]);
        }
      }
    }
    parts.push(new Blob([pixels]));
    progress(Math.round((100 * (top + rows)) / h));
    await new Promise((resolve) => setTimeout(resolve, 0));
  }
  return new Blob(parts, { type: "image/tiff" });
}
