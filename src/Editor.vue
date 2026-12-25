<script setup>
import Inspect from "./Inspect.vue";
import FilmPanel from "./FilmPanel.vue";
import { jtlMaster, releaseJtl } from "./original";
import { develop, linear } from "./film";
import {
  displayFrame,
  tiff16,
  acceleration,
  setAcceleration,
  backend,
} from "./precision";
import { releaseRaw } from "./linear";
import {
  ref,
  shallowRef,
  reactive,
  watch,
  computed,
  onMounted,
  onUnmounted,
  nextTick,
} from "vue";
import {
  Heart,
  ChevronLeft,
  ChevronRight,
  Download,
  RotateCcw,
  Minus,
  Plus,
  ArrowLeft,
  Cloud,
  Grid3x3,
} from "lucide-vue-next";
import { analyze, prepare } from "./engine";
import {
  decode,
  checkHDR,
  canvas,
  render,
  crop,
  looks,
  download,
  infer,
  resize,
} from "./media";
import { suggest } from "./composition";
import { output } from "./export";
const props = defineProps([
  "profiles",
  "entry",
  "record",
  "prefs",
  "endpoint",
  "luts",
]);
const emit = defineEmits([
  "profile",
  "back",
  "move",
  "star",
  "edit",
  "notice",
  "import",
]);
const entry = props.entry;
const raw = entry.kind === "RAW",
  video = entry.kind === "视频";
const url = URL.createObjectURL(entry.file);
const defaults = {
  film: null,
  dcp: "",
  strength: 100,
  daylight: 100,
  ratio: 0,
  scale: 1,
  x: 0,
  y: 0,
  ev: 0,
  sat: 100,
  contrast: 100,
  look: "原色",
  lut: "",
  protect: true,
  amount: 100,
  wb: true,
};
const edit = reactive({ ...defaults, ...props.record.edit });
if (edit.film?.engine === "portrait") {
  edit.film = null;
  emit("notice", "旧版近似风格已停用，请重新选择 JTL 显影模式");
}
const photo = shallowRef(),
  pic = ref(),
  surface = ref(),
  revision = ref(0),
  focus = ref({ x: 0.5, y: 0.5 }),
  status = ref("正在读取…"),
  hdr = ref(false),
  keep = ref(false),
  original = ref(false),
  grid = ref(false),
  saving = ref(false),
  review = ref(""),
  nima = ref(""),
  cloudBusy = ref(false);
const ratios = [
  ["原图", 0],
  ["方形", 1],
  ["3:2", 1.5],
  ["4:3", 4 / 3],
  ["16:9", 16 / 9],
  ["4:5", 0.8],
  ["2:3", 2 / 3],
  ["9:16", 9 / 16],
];
const rect = computed(
  () => photo.value && crop(photo.value, focus.value, edit),
);
const viewport = reactive({ z: 1, x: 0, y: 0 });
let drag,
  frame,
  version = 0;
const controller = new AbortController();
function zoom(z) {
  viewport.z = Math.min(12, Math.max(1, z));
  if (viewport.z === 1) viewport.x = viewport.y = 0;
}
function down(e) {
  drag = [e.clientX - viewport.x, e.clientY - viewport.y];
  e.currentTarget.setPointerCapture(e.pointerId);
}
function pan(e) {
  if (drag && viewport.z > 1) {
    viewport.x = e.clientX - drag[0];
    viewport.y = e.clientY - drag[1];
  }
}
const quality = ref(2048),
  space = ref("srgb"),
  progress = ref(0),
  rawMode = ref("");
async function inspectDetail() {
  if (!photo.value || processing.value || saving.value) return;
  quality.value = 0;
  if (
    edit.film &&
    (filmPhoto.value?.width !== photo.value.width ||
      filmPhoto.value?.height !== photo.value.height)
  )
    await applyFilm(edit.film);
  if (!pic.value || filmError.value) return;
  fit();
  await nextTick();
  draw();
  await new Promise((resolve) => requestAnimationFrame(resolve));
  if (!pic.value) return;
  const r = pic.value.getBoundingClientRect();
  viewport.z = Math.max(
    1,
    Math.max(rect.value.w / r.width, rect.value.h / r.height) /
      devicePixelRatio,
  );
  schedule();
}
async function refreshPreview() {
  if (edit.film) await applyFilm(edit.film);
  else if (raw) await load();
}
const filmPhoto = shallowRef(),
  processing = ref(false),
  filmError = ref("");
async function applyFilm(settings) {
  const id = version;
  processing.value = true;
  filmError.value = "";
  try {
    const image = settings
      ? await develop(
          entry,
          photo.value,
          settings,
          props.profiles,
          quality.value,
        )
      : null;
    if (id !== version) {
      image?.close();
      return;
    }
    filmPhoto.value?.close();
    filmPhoto.value = image;
    if (settings) Object.assign(edit, { lut: "", dcp: "", look: "原色" });
    edit.film = settings;
    original.value = false;
    schedule();
  } catch (e) {
    filmError.value = e.message;
    emit("notice", "显影失败 · " + e.message);
  } finally {
    if (id === version) processing.value = false;
  }
}
function paint(c, image, limit, settings, area) {
  const sx = image.width / photo.value.width,
    sy = image.height / photo.value.height;
  render(
    c,
    image,
    { x: area.x * sx, y: area.y * sy, w: area.w * sx, h: area.h * sy },
    settings,
    settings.film ? null : props.luts[settings.lut],
    limit,
    settings.film ? null : props.profiles[settings.dcp],
  );
}
function snapshot() {
  const image = (edit.film && filmPhoto.value) || photo.value;
  const c = canvas(1, 1);
  paint(c, image, 4096, edit, {
    x: 0,
    y: 0,
    w: photo.value.width,
    h: photo.value.height,
  });
  return c;
}
function draw() {
  if (!photo.value || !pic.value) return;
  paint(
    pic.value,
    (edit.film && filmPhoto.value) || photo.value,
    Math.min(
      quality.value || Infinity,
      Math.ceil(
        Math.max(2048, window.innerWidth * devicePixelRatio) * viewport.z,
      ),
    ),
    edit,
    rect.value,
  );
  revision.value++;
}
function schedule() {
  cancelAnimationFrame(frame);
  frame = requestAnimationFrame(draw);
}
function fit() {
  zoom(1);
  original.value = false;
}
watch(edit, () => {
  emit("edit", { ...edit });
  original.value = false;
  schedule();
});
watch(() => viewport.z, schedule);
watch(
  () => props.profiles,
  () => {
    if (edit.film) return;
    edit.dcp = Object.keys(props.profiles).at(-1) || "";
    schedule();
  },
);
watch(
  () => props.luts,
  () => {
    if (edit.film) return;
    edit.lut = Object.keys(props.luts).at(-1) || "";
    schedule();
  },
);
watch(
  () => edit.wb,
  () => {
    if (raw) load();
  },
);
async function load() {
  const id = ++version;
  status.value = "正在读取…";
  photo.value?.close();
  photo.value = null;
  try {
    let image;
    if (raw) {
      const frame = await linear(entry, null, "", false, edit.wb);
      rawMode.value = frame.native ? "LibRaw 原生" : "LibRaw WASM";
      image = await displayFrame(frame);
    } else image = await decode(entry, false, edit.wb);
    if (id !== version) {
      image.close();
      return;
    }
    photo.value = image;
    await prepare();
    if (id !== version) return;
    focus.value = analyze(image);
    status.value = focus.value.face ? "正脸定位" : "边缘重心定位";
    await nextTick();
    schedule();
    if (edit.film) await applyFilm(edit.film);
    if (id !== version) return;
    if (
      props.prefs.hdr &&
      (await checkHDR(entry).catch((e) => {
        console.error(e);
        return false;
      }))
    ) {
      hdr.value = true;
      keep.value = true;
      original.value = !props.record.edit;
    }
    if (id !== version) return;
    try {
      const ai = await infer(image, "subject");
      if (id !== version) return;
      if (ai && !focus.value.face) {
        focus.value = ai;
        status.value = "U²-Net 主体定位";
        schedule();
      }
      nima.value = await infer(image, "nima");
    } catch (e) {
      emit("notice", "外部模型不可用，已保留基础构图。" + e.message);
    }
  } catch (e) {
    status.value = "无法解码此文件 · " + e.message;
  }
}
const proposals = computed(() =>
  photo.value ? suggest(photo.value, focus.value, ratios.slice(1)) : [],
);
function choose(r) {
  edit.ratio = r;
  edit.x = edit.y = 0;
  fit();
}
function recommend() {
  const c = resize(photo.value, 180),
    d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
  let light = 0,
    warm = 0;
  for (let i = 0; i < d.length; i += 4) {
    light += 0.299 * d[i] + 0.587 * d[i + 1] + 0.114 * d[i + 2];
    warm += d[i] - d[i + 2];
  }
  edit.ev =
    Math.round(
      Math.max(
        -1,
        Math.min(1, Math.log2(118 / Math.max(1, (light * 4) / d.length))),
      ) * 10,
    ) / 10;
  edit.look = focus.value.face ? "柔雾" : warm > 0 ? "青蓝" : "暖阳";
}
const filmHdr = ref(false);
const supportsHdr = computed(
  () =>
    ["oppo_x9u_master", "hasselblad_x2d"].includes(edit.film?.engine) ||
    (edit.film?.engine === "leica_m9" && edit.film.params.enh === "range"),
);
async function tiff() {
  if (!edit.film || saving.value) return;
  saving.value = true;
  try {
    download(
      (await jtlMaster(entry, edit.film.style)).blob,
      entry.file.name.replace(/\.[^.]+$/, "") + "-JTL.tif",
    );
  } catch (e) {
    emit("notice", e.message);
  } finally {
    saving.value = false;
  }
}
async function masterFrame(settings, gain = null, nativeP3 = false) {
  return settings.film
    ? develop(
        entry,
        photo.value,
        settings.film,
        props.profiles,
        false,
        gain,
        true,
        nativeP3,
      )
    : linear(entry, photo.value, "", false, settings.wb);
}
function actualCrop(frame, area) {
  const sx = frame.w / photo.value.width,
    sy = frame.h / photo.value.height;
  const x = Math.min(frame.w - 1, Math.round(area.x * sx)),
    y = Math.min(frame.h - 1, Math.round(area.y * sy));
  return {
    x,
    y,
    w: Math.min(frame.w - x, Math.max(1, Math.round(area.w * sx))),
    h: Math.min(frame.h - y, Math.max(1, Math.round(area.h * sy))),
  };
}
async function saveMaster() {
  if (saving.value || processing.value || !photo.value) return;
  saving.value = true;
  progress.value = 0;
  try {
    const settings = JSON.parse(JSON.stringify(edit)),
      area = rect.value,
      profile = space.value;
    const frame = await masterFrame(settings, null, profile === "p3");
    const blob = await tiff16(
      frame,
      actualCrop(frame, area),
      settings,
      profile,
      settings.film ? null : props.profiles[settings.dcp],
      settings.film ? null : props.luts[settings.lut],
      (p) => (progress.value = p),
    );
    download(
      blob,
      entry.file.name.replace(/\.[^.]+$/, "") + "-" + profile + "-16.tif",
    );
  } catch (e) {
    emit("notice", "TIFF 导出失败 · " + e.message);
  } finally {
    saving.value = false;
    progress.value = 0;
  }
}
async function save() {
  if (!photo.value || saving.value) return;
  saving.value = true;
  try {
    const c = canvas(1, 1),
      area = rect.value;
    const settings = JSON.parse(JSON.stringify(edit));
    const gain = filmHdr.value && supportsHdr.value ? {} : null;
    if (raw || settings.film) {
      const frame = await masterFrame(settings, gain);
      const image = await displayFrame(
        frame,
        settings,
        settings.film ? null : props.profiles[settings.dcp],
        settings.film ? null : props.luts[settings.lut],
      );
      try {
        paint(c, image, Infinity, defaults, area);
      } finally {
        image.close();
      }
    } else paint(c, photo.value, Infinity, settings, area);
    const blob = await output(
      c,
      entry,
      area,
      props.prefs.exif,
      keep.value && !settings.film,
      gain,
    );
    download(blob, entry.file.name.replace(/\.[^.]+$/, "") + "-GalleryAI.jpg");
  } catch (e) {
    emit("notice", "导出失败 · " + e.message);
  } finally {
    saving.value = false;
  }
}
async function cloud() {
  const { url, key, model } = props.endpoint;
  if (!url || !model) return emit("notice", "请在设置里填写视觉服务地址和模型");
  try {
    const api = new URL(url);
    if (
      api.protocol !== "https:" &&
      !(
        api.protocol === "http:" &&
        ["127.0.0.1", "localhost"].includes(api.hostname)
      )
    )
      throw Error("请使用 HTTPS 或本机服务");
    if (!confirm("向 " + api.origin + " 发送这张照片的编辑预览图进行评议？"))
      return;
    cloudBusy.value = true;
    const data = resize(pic.value, 960).toDataURL("image/jpeg", 0.85);
    const res = await fetch(api, {
      method: "POST",
      redirect: "error",
      signal: controller.signal,
      credentials: "omit",
      headers: {
        "Content-Type": "application/json",
        ...(key ? { Authorization: "Bearer " + key } : {}),
      },
      body: JSON.stringify({
        model,
        messages: [
          {
            role: "user",
            content: [
              {
                type: "text",
                text: "请用中文给出简短的主体、构图、裁剪和影调建议。",
              },
              { type: "image_url", image_url: { url: data } },
            ],
          },
        ],
      }),
    });
    if (!res.ok) throw Error("HTTP " + res.status);
    review.value = (await res.json()).choices[0].message.content;
  } catch (e) {
    if (!controller.signal.aborted)
      emit("notice", "云端评议失败 · " + e.message);
  } finally {
    cloudBusy.value = false;
  }
}
function key(e) {
  if (e.key === "Escape") emit("back");
  if (["INPUT", "SELECT", "VIDEO"].includes(e.target.tagName)) return;
  if (["ArrowLeft", "ArrowRight"].includes(e.key))
    emit("move", e.key === "ArrowLeft" ? -1 : 1);
}
onMounted(() => {
  if (!video) load();
  window.addEventListener("keydown", key);
});
onUnmounted(() => {
  releaseRaw(entry.file);
  releaseJtl(entry.file);
  version++;
  filmPhoto.value?.close();
  controller.abort();
  window.removeEventListener("keydown", key);
  cancelAnimationFrame(frame);
  photo.value?.close();
  URL.revokeObjectURL(url);
});
</script>
<template>
  <div class="editor">
    <header class="row">
      <button @click="emit('back')"><ArrowLeft />返回</button
      ><b class="grow">{{ entry.file.name }}</b
      ><small v-if="rect"
        >{{ rect.w }} × {{ rect.h }} {{ hdr ? "Ultra HDR" : "" }}</small
      >
      <button aria-label="收藏" @click="emit('star')">
        <Heart :fill="record.fav ? '#f5728a' : 'none'" />
      </button>
      <button @click="download(entry.file, entry.file.name)">保存原件</button>
      <button
        v-if="!video"
        class="primary"
        :disabled="!photo || saving || processing || (edit.film && !filmPhoto)"
        id="save"
        @click="save"
      >
        <Download />{{ saving ? "导出中…" : "导出副本" }}
      </button>
    </header>
    <div class="row workspace">
      <div
        class="stage grow"
        @wheel.prevent="zoom(viewport.z * ($event.deltaY < 0 ? 1.2 : 0.83))"
        @pointerdown="!video && down($event)"
        @pointermove="pan"
        @lostpointercapture="drag = null"
      >
        <video
          v-if="video"
          controls
          :src="url"
          @error="emit('notice', '当前系统不支持此视频编码')"
        />
        <div
          v-else-if="photo"
          ref="surface"
          class="surface"
          :style="{
            transform:
              'translate(' +
              viewport.x +
              'px,' +
              viewport.y +
              'px) scale(' +
              viewport.z +
              ')',
          }"
        >
          <img v-if="original && !raw" :src="url" draggable="false" />
          <canvas v-show="!original || raw" ref="pic" />
          <div class="guides" v-if="grid"></div>
        </div>
        <p v-else>{{ status }}</p>
      </div>
      <aside v-if="!video" class="tools">
        <Inspect
          v-if="photo"
          :pic="pic"
          :surface="surface"
          :photo="photo"
          :area="rect"
          :zoom="viewport.z"
          :revision="revision"
          :busy="processing || saving || (edit.film && !filmPhoto)"
          :snapshot="snapshot"
          :original="original && !raw"
          @edit-view="original = false"
        />
        <FilmPanel
          v-if="photo"
          :raw="raw"
          :profiles="profiles"
          :value="edit.film"
          :error="filmError"
          :busy="processing || saving"
          @apply="applyFilm"
          @tiff="tiff"
          @profile="emit('profile')"
        />
        <details class="master" v-if="photo">
          <summary>高精度输出 · 16 位 TIFF</summary>
          <fieldset :disabled="processing || saving">
            <label v-if="edit.film?.engine !== 'jtl'"
              >显影预览
              <select
                id="quality"
                v-model.number="quality"
                @change="refreshPreview"
              >
                <option :value="1024">快速 · 1024 px</option>
                <option :value="2048">精细 · 2048 px</option>
                <option :value="4096">高清 · 4096 px</option>
                <option :value="0">原尺寸</option>
              </select>
            </label>
            <label
              ><input
                id="gpu"
                type="checkbox"
                :checked="acceleration"
                @change="
                  setAcceleration($event.target.checked);
                  refreshPreview();
                "
              />
              GPU 色彩处理</label
            >
            <p id="backend">{{ rawMode }} · {{ backend }} · 512 px 分块</p>
            <label
              >输出色域<select id="space" v-model="space">
                <option value="srgb">sRGB</option>
                <option value="p3">Display P3</option>
              </select></label
            >
            <p v-if="space === 'p3'">
              原生 P3 成片直接导出，其余成片转为 P3。预览使用 sRGB。
            </p>
            <button
              id="master"
              class="primary"
              :disabled="edit.film && !filmPhoto"
              @click="saveMaster"
            >
              {{
                saving
                  ? "处理中 " + (progress ? progress + "%" : "…")
                  : "导出 16 位 TIFF"
              }}
            </button>
            <p>
              包含裁剪和当前调整，嵌入 ICC。SDR 输出，不含 HDR 增益图。{{
                !raw ? "普通照片按浏览器解码精度输入。" : ""
              }}
            </p>
          </fieldset>
        </details>
        <h2>智能构图</h2>
        <p>
          {{ status }} <span v-if="nima">· NIMA {{ nima }} / 10</span>
        </p>
        <template v-if="photo">
          <div class="proposals">
            <button
              v-for="option in proposals"
              :key="option.name"
              @click="
                Object.assign(edit, option.edit);
                fit();
              "
            >
              <b>{{ option.name }}</b><small>{{ option.rating }} 分</small>
            </button>
          </div>
          <p>推荐裁剪 · 本地规则评分</p>
          <div class="ratios">
            <button
              v-for="[name, r] of ratios"
              :key="name"
              :class="{ active: edit.ratio === r }"
              @click="choose(r)"
            >
              {{ name }}
            </button>
          </div>
          <label
            v-for="[key, title, min, max, step] of [
              ['scale', '裁剪倍率', 1, 3, 0.01],
              ['x', '水平偏移', -1, 1, 0.01],
              ['y', '垂直偏移', -1, 1, 0.01],
            ]"
            :key="key"
            >{{ title }} <span>{{ edit[key] }}</span><input
              type="range"
              v-model.number="edit[key]"
              :min="min"
              :max="max"
              :step="step"
          /></label>
          <hr />
          <h2>{{ raw ? "RAW 显影" : "影调与色彩" }}</h2>
          <label v-if="raw && !edit.film && !processing"
            ><input
              type="checkbox"
              v-model="edit.wb"
            />使用相机白平衡（关闭后自动）</label
          >
          <div class="row">
            <select v-model="edit.look">
              <option v-for="(_, name) in looks" :key="name">
                {{ name }}
              </option></select
            ><button @click="recommend">自动影调</button>
          </div>
          <label
            v-for="[key, title, min, max, step] of [
              ['ev', '曝光 EV', -3, 3, 0.1],
              ['contrast', '对比度', 0, 200, 1],
              ['sat', '饱和度', 0, 200, 1],
            ]"
            :key="key"
            >{{ title }} <span>{{ edit[key] }}</span><input
              type="range"
              v-model.number="edit[key]"
              :min="min"
              :max="max"
              :step="step"
          /></label>
          <hr />
          <template v-if="!edit.film"
            ><h2>相机配置</h2>
            <div class="row">
              <select id="profiles" class="grow" v-model="edit.dcp">
                <option value="">无 DCP</option>
                <option v-for="name of Object.keys(profiles)" :key="name">
                  {{ name }}
                </option></select
              ><button @click="emit('profile')">导入 DCP</button>
            </div>
            <template v-if="profiles[edit.dcp]"
              ><p>
                {{ profiles[edit.dcp].name }} · {{ profiles[edit.dcp].camera }}
              </p>
              <label
                >日光权重 {{ edit.daylight }}%<input
                  type="range"
                  v-model.number="edit.daylight"
              /></label>
              <label
                >DCP 强度 {{ edit.strength }}%<input
                  type="range"
                  v-model.number="edit.strength" /></label
            ></template>
            <hr />
            <div class="row">
              <select class="grow" v-model="edit.lut">
                <option value="">无 LUT</option>
                <option v-for="name of Object.keys(luts)" :key="name">
                  {{ name }}
                </option></select
              ><button @click="emit('import')">导入 LUT</button>
            </div>
            <template v-if="edit.lut"
              ><label
                >强度 {{ edit.amount }}%<input
                  type="range"
                  v-model.number="edit.amount" /></label
              ><label
                ><input
                  type="checkbox"
                  v-model="edit.protect"
                />减弱肤色区域调色</label
              ></template
            > </template
          ><label v-if="supportsHdr"
            ><input type="checkbox" id="film-hdr" v-model="filmHdr" />导出 Ultra
            HDR 显影增益图</label
          ><label v-if="hdr && !edit.film"
            ><input type="checkbox" v-model="keep" />导出时重建 HDR
            增益图</label
          >
          <hr />
          <button @click="cloud" :disabled="cloudBusy">
            <Cloud />{{ cloudBusy ? "评议中…" : "发送预览图进行云端评议" }}
          </button>
          <p>{{ review }}</p>
          <p>{{ record.camera }} {{ record.tags?.join(" · ") }}</p>
          <p class="ocr">{{ record.text }}</p>
        </template>
      </aside>
    </div>
    <footer class="row">
      <button @click="emit('move', -1)"><ChevronLeft />上一项</button>
      <template v-if="!video"
        ><button @click="zoom(viewport.z / 1.25)"><Minus /></button
        ><button @click="zoom(1)">{{ Math.round(viewport.z * 100) }}%</button
        ><button @click="zoom(viewport.z * 1.25)"><Plus /></button
        ><button @click="grid = !grid" :class="{ active: grid }">
          <Grid3x3 />
        </button>
        <button
          id="detail"
          :disabled="processing || saving"
          @click="inspectDetail"
          title="原尺寸显影并检查像素"
        >
          1∶1
        </button>
        <button
          v-if="!raw"
          @click="original = !original"
          :class="{ active: original }"
        >
          {{ original ? "查看编辑" : "对比原图" }}
        </button>
        <button
          :disabled="processing || saving"
          @click="
            applyFilm(null);
            Object.assign(edit, defaults);
            fit();
          "
        >
          <RotateCcw />重置
        </button></template
      >
      <button @click="emit('move', 1)">下一项<ChevronRight /></button>
    </footer>
  </div>
</template>
