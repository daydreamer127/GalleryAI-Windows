<script setup>
import {
  onUnmounted,
  ref,
  reactive,
  shallowRef,
  computed,
  watch,
  onMounted,
} from "vue";
import { CCard, CButton, CProgress, CProgressBar } from "@coreui/vue";
import {
  Images,
  FolderOpen,
  Heart,
  Settings2,
  Video,
  Aperture,
  ScanText,
  Search,
  RefreshCw,
  Plus,
  Sun,
  Moon,
  Layers3,
  CheckSquare,
  HardDrive,
  Camera,
  ChevronRight,
  Trash2,
} from "lucide-vue-next";
import { get, set, del } from "idb-keyval";
import { indexPhoto, item, installModel } from "./media";
import { parseDcp } from "./dcp";
import { parseCube } from "./engine";
import Tile from "./Tile.vue";
import Editor from "./Editor.vue";
const menu = [
  [Images, "全部媒体"],
  [Layers3, "相册"],
  [Heart, "我的收藏"],
  [Video, "视频"],
  [Camera, "RAW"],
  [ScanText, "智能索引"],
  [Settings2, "设置"],
];
const page = ref(0),
  album = ref(""),
  q = ref(""),
  sort = ref("最近优先"),
  multi = ref(false),
  selected = ref(new Set()),
  viewer = ref(null),
  main = ref();
const files = ref(),
  folder = ref(),
  lutInput = ref(),
  library = shallowRef([]),
  db = reactive({}),
  progress = ref(""),
  notice = ref(""),
  handle = shallowRef(),
  busy = ref(false);
const prefs = reactive({
  theme: "dark",
  glass: true,
  blur: 26,
  width: 202,
  badges: true,
  animate: true,
  exif: false,
  hdr: true,
  ...JSON.parse(localStorage.getItem("preferences") || "{}"),
});
const endpoint = reactive({ url: "", key: "", model: "" });
const modelNames = reactive({ subject: "", nima: "" });
const luts = shallowRef({}),
  profiles = shallowRef({}),
  dcpInput = ref();
async function addProfiles(e) {
  const next = { ...profiles.value };
  for (const f of e.target.files)
    try {
      if (f.size > 32000000) throw Error("文件超过 32 MB");
      const bytes = await f.arrayBuffer();
      next[f.name] = { ...parseDcp(bytes), bytes };
    } catch (err) {
      tell(f.name + " · " + err.message);
    }
  e.target.value = "";
  profiles.value = next;
  await set("profiles", next);
}
function removeProfile(name) {
  const next = { ...profiles.value };
  delete next[name];
  profiles.value = next;
  set("profiles", next);
}
watch(prefs, () => localStorage.setItem("preferences", JSON.stringify(prefs)));
let timer;
function tell(msg) {
  notice.value = String(msg);
  clearTimeout(timer);
  timer = setTimeout(() => (notice.value = ""), 6500);
}
const dateOf = (e) => new Date(db[e.id]?.date || e.date);
function matches(e) {
  const d = dateOf(e),
    now = new Date(),
    year = d.getFullYear(),
    month = d.getMonth() + 1;
  const when = [
    year + "年",
    month + "月",
    d.toLocaleDateString("sv-SE"),
    ["冬天", "春天", "夏天", "秋天", "冬天"][Math.floor(month / 3)],
    year === now.getFullYear()
      ? "今年"
      : year === now.getFullYear() - 1
        ? "去年"
        : "",
    d.toDateString() === now.toDateString() ? "今天" : "",
    d.toDateString() ===
    new Date(
      now.getFullYear(),
      now.getMonth(),
      now.getDate() - 1,
    ).toDateString()
      ? "昨天"
      : "",
  ];
  const r = db[e.id];
  const hay = [e.path, e.kind, r?.tags?.join(" "), r?.camera, r?.text, ...when]
    .join(" ")
    .toLowerCase();
  return q.value
    .toLowerCase()
    .trim()
    .replace(/(去年|今年|\d{4}年)(?=.)/g, "$1 ")
    .split(/\s+/)
    .every((word) => hay.includes(word));
}
const favorites = computed(() => library.value.filter((e) => db[e.id]?.fav));
const source = computed(() =>
  page.value === 2
    ? favorites.value
    : library.value.filter((e) =>
        page.value === 1
          ? !album.value || e.album === album.value
          : page.value === 3
            ? e.kind === "视频"
            : page.value === 4
              ? e.kind === "RAW"
              : true,
      ),
);
const visible = computed(() =>
  source.value
    .filter(matches)
    .sort((a, b) =>
      sort.value === "文件名"
        ? a.path.localeCompare(b.path, "zh-CN", { numeric: true })
        : (dateOf(b) - dateOf(a)) * (sort.value === "最近优先" ? 1 : -1),
    ),
);
const groups = computed(() => {
  const m = new Map();
  for (const e of visible.value) {
    const key =
      page.value === 1 && !album.value
        ? e.album
        : sort.value === "文件名"
          ? "按名称"
          : dateOf(e).toLocaleDateString("zh-CN", {
              year: "numeric",
              month: "long",
            });
    if (!m.has(key)) m.set(key, []);
    m.get(key).push(e);
  }
  return m;
});
const photos = computed(() => library.value.filter((e) => e.kind !== "视频"));
const stats = computed(() => [
  photos.value.length,
  new Set(library.value.map((e) => e.album)).size,
  favorites.value.length,
  library.value.length - photos.value.length,
  library.value.filter((e) => e.kind === "RAW").length,
  photos.value.filter((e) => db[e.id]?.tags).length,
]);
const indexed = computed(
  () => photos.value.filter((e) => db[e.id]?.text !== undefined).length,
);
function go(i, name = "") {
  page.value = i;
  album.value = name;
  q.value = "";
  multi.value = false;
  selected.value.clear();
  main.value?.scrollTo(0, 0);
}
function toggle(id) {
  selected.value.has(id) ? selected.value.delete(id) : selected.value.add(id);
  multi.value = !!selected.value.size;
}
function star(e, value = !db[e.id]?.fav) {
  db[e.id] = { ...db[e.id], fav: value };
  save();
}
function save() {
  set("metadata", JSON.parse(JSON.stringify(db))).catch(() =>
    tell("无法写入本地索引"),
  );
}
function batch(value) {
  for (const id of selected.value) db[id] = { ...db[id], fav: value };
  save();
  multi.value = false;
  selected.value.clear();
}
function accept(entries, replace = false) {
  const media = entries.filter(Boolean);
  if (!media.length && !replace) return tell("没有可打开的媒体文件");
  library.value = [
    ...new Map(
      [...(replace ? [] : library.value), ...media].map((e) => [e.id, e]),
    ).values(),
  ];
  go(0);
}
function input(e) {
  const picked = Array.from(e.target.files);
  const dcp = picked.filter((f) => /\.dcp$/i.test(f.name));
  const images = picked.map((f) => item(f)).filter(Boolean);
  if (dcp.length)
    addProfiles({ target: { files: dcp } }).then(() =>
      tell("DCP 库现有 " + Object.keys(profiles.value).length + " 项"),
    );
  if (images.length || !dcp.length) accept(images);
  e.target.value = "";
}
async function scan(dir, path, entries) {
  for await (const child of dir.values()) {
    if (child.kind === "directory")
      await scan(child, path + "/" + child.name, entries);
    else
      try {
        entries.push(item(await child.getFile(), path + "/" + child.name));
      } catch {}
  }
}
async function openDir(reuse = false) {
  if (!window.showDirectoryPicker) return folder.value.click();
  try {
    const dir = reuse ? handle.value : await window.showDirectoryPicker();
    if (!dir || (await dir.requestPermission({ mode: "read" })) !== "granted")
      return tell("未获读取权限");
    busy.value = true;
    const entries = [];
    await scan(dir, dir.name, entries);
    handle.value = dir;
    accept(entries, true);
    await set("directory", dir);
  } catch (err) {
    if (err.name !== "AbortError") {
      tell("无法直接打开目录，可使用兼容导入");
      folder.value.click();
    }
  } finally {
    busy.value = false;
  }
}
function command({ detail }) {
  if (detail === "theme") {
    prefs.theme = prefs.theme === "dark" ? "light" : "dark";
    return;
  }
  viewer.value = null;
  go({ library: 0, ai: 5, settings: 6 }[detail] ?? 0);
}
onUnmounted(() => window.removeEventListener("gallery-command", command));
onMounted(async () => {
  window.addEventListener("gallery-command", command);
  Object.assign(db, (await get("metadata")) || {});
  profiles.value = (await get("profiles")) || {};
  luts.value = (await get("luts")) || {};
  Object.assign(modelNames, (await get("modelNames")) || {});
  handle.value = await get("directory");
  if (
    handle.value &&
    (await handle.value.queryPermission({ mode: "read" })) === "granted"
  )
    await openDir(true);
});
let cancel = false;
const running = ref(false),
  done = ref(0),
  total = ref(0),
  errors = ref(0);
async function run(ocr) {
  if (running.value) return;
  const todo = photos.value.filter((e) =>
    ocr ? db[e.id]?.text === undefined : !db[e.id]?.tags,
  );
  if (!todo.length) return tell("当前照片已完成此项索引");
  running.value = true;
  cancel = false;
  done.value = errors.value = 0;
  total.value = todo.length;
  for (const entry of todo) {
    if (cancel) break;
    progress.value = entry.file.name;
    try {
      const result = await indexPhoto(entry, ocr);
      db[entry.id] = { ...db[entry.id], ...result };
    } catch (e) {
      console.error(e);
      errors.value++;
      tell("索引失败 · " + entry.file.name + " " + e.message);
    }
    if (++done.value % 10 === 0) save();
  }
  save();
  progress.value = "";
  running.value = false;
}
async function addLuts(e) {
  const next = { ...luts.value };
  for (const f of e.target.files)
    try {
      if (f.size > 16000000) throw Error();
      next[f.name] = parseCube(await f.text());
    } catch {
      tell("无法解析 " + f.name);
    }
  e.target.value = "";
  luts.value = next;
  await set("luts", next);
}
function removeLut(name) {
  const copy = { ...luts.value };
  delete copy[name];
  luts.value = copy;
  set("luts", copy);
}
async function loadModel(key, e) {
  const file = e.target.files[0];
  if (!file) return;
  try {
    tell("正在验证模型…");
    await installModel(key, file);
    modelNames[key] = file.name;
    await set("modelNames", { ...modelNames });
    tell("已安装 " + file.name);
  } catch (err) {
    tell("模型加载失败 " + err.message);
  }
  e.target.value = "";
}
async function clearData() {
  if (!confirm("清除本地收藏、索引、编辑记录和目录授权记录？原文件不受影响。"))
    return;
  await Promise.all(["metadata", "directory"].map((k) => del(k)));
  location.reload();
}
const count = ref(180);
watch([page, q, album, sort], () => {
  count.value = 180;
  main.value?.scrollTo(0, 0);
  selected.value.clear();
});
const shown = computed(() => {
  let remaining = count.value;
  const result = [];
  for (const [name, list] of groups.value) {
    if (remaining <= 0) break;
    result.push([name, list.slice(0, remaining), list.length]);
    remaining -= list.length;
  }
  return result;
});
function scroll(e) {
  const el = e.target;
  if (el.scrollHeight - el.scrollTop - el.clientHeight < 500)
    count.value += 180;
}
function edited(entry, edit) {
  db[entry.id] = { ...db[entry.id], edit };
  save();
}
</script>
<template>
  <div
    class="shell"
    :class="[prefs.theme, { still: !prefs.animate, glass: prefs.glass }]"
    :style="{ '--blur': prefs.blur + 'px' }"
    @dragover.prevent
    @drop.prevent="
      !viewer && accept(Array.from($event.dataTransfer.files, (f) => item(f)))
    "
  >
    <aside class="rail">
      <div class="brand"><Aperture :size="32" />Gallery<span>AI</span></div>
      <small>个人空间</small>
      <button
        v-for="([icon, label], i) in menu"
        :key="i"
        class="nav"
        :class="{ active: page === i, divide: i === 5 }"
        @click="go(i)"
      >
        <component :is="icon" />{{ label
        }}<small v-if="i < 6">{{ i === 0 ? library.length : stats[i] }}</small>
      </button>
      <div class="grow"></div>
      <CCard class="local"
        ><div class="row"><HardDrive />本机图库</div>
        <p>
          {{
            running
              ? "正在索引 " + done + " / " + total
              : "已分类 " + stats[5] + " / " + photos.length + " 张照片"
          }}
        </p>
        <CProgress
          ><CProgressBar
            :value="(100 * stats[5]) / (photos.length || 1)" /></CProgress
      ></CCard>
    </aside>
    <div class="body">
      <header class="row">
        <label class="search row"
          ><Search /><input
            v-model="q"
            @focus="page > 4 && go(0)"
            placeholder="搜索照片、文字、日期或相机"
            type="search"
        /></label>
        <div class="grow"></div>
        <button
          class="icon"
          title="切换外观"
          @click="prefs.theme = prefs.theme === 'light' ? 'dark' : 'light'"
        >
          <Sun v-if="prefs.theme === 'dark'" /><Moon v-else />
        </button>
        <button
          class="icon"
          v-if="handle"
          title="重新扫描上次的文件夹"
          @click="openDir(true)"
        >
          <RefreshCw />
        </button>
        <button @click="files.click()"><Plus />导入文件</button>
        <CButton class="primary" @click="openDir(false)" :disabled="busy"
          ><FolderOpen />{{ busy ? "扫描中…" : "打开文件夹" }}</CButton
        >
        <input
          hidden
          type="file"
          multiple
          ref="files"
          id="files"
          @change="input"
        />
        <input
          hidden
          type="file"
          multiple
          webkitdirectory
          ref="folder"
          id="folder"
          @change="input"
        />
        <input
          hidden
          type="file"
          multiple
          accept=".dcp"
          ref="dcpInput"
          id="dcp"
          @change="addProfiles"
        />
        <input
          hidden
          type="file"
          multiple
          accept=".cube"
          ref="lutInput"
          id="cube"
          @change="addLuts"
        />
      </header>
      <main ref="main" @scroll="scroll">
        <div class="row headline">
          <button v-if="album" @click="go(1)">相册 <ChevronRight /></button>
          <h1>{{ album || menu[page][1] }}</h1>
          <small v-if="page < 5">{{ visible.length }} 项</small>
          <div class="grow"></div>
          <template v-if="page < 5 && library.length">
            <input
              title="缩略图大小"
              v-model.number="prefs.width"
              type="range"
              min="130"
              max="340"
              class="density"
            />
            <select v-model="sort">
              <option>最近优先</option>
              <option>最早优先</option>
              <option>文件名</option>
            </select>
            <button
              v-if="page !== 1 || album"
              @click="
                multi = !multi;
                selected.clear();
              "
            >
              <CheckSquare />{{ multi ? "取消" : "选择" }}
            </button>
          </template>
        </div>
        <template v-if="page < 5">
          <div class="stats" v-if="page === 0 && !q">
            <CCard v-for="i in [0, 1, 2, 3]" :key="i" @click="go(i)"
              ><component :is="menu[i][0]" />
              <div>
                <small>{{ i ? menu[i][1] : "照片" }}</small><strong>{{
                  stats[i]
                }}</strong>
              </div></CCard
            >
          </div>
          <section v-if="!library.length" class="empty">
            <div class="art" aria-hidden="true">
              <div></div>
              <div></div>
              <div>
                <svg viewBox="0 0 160 112" fill="none">
                  <defs>
                    <linearGradient id="sky" x2=".5" y2="1">
                      <stop stop-color="#7775c3" />
                      <stop offset=".72" stop-color="#e8c4eb" />
                      <stop offset="1" stop-color="#ffccaa" />
                    </linearGradient>
                  </defs>
                  <rect width="160" height="112" fill="url(#sky)" />
                  <circle cx="108" cy="42" r="16" fill="#fff6d6" />
                  <path d="M0 89L43 42L59 52L72 42L120 89Z" fill="#886caa" />
                  <path
                    d="M0 97L28 71L46 77L95 57L108 67L160 35V112H0Z"
                    fill="#564c8e"
                  />
                  <path
                    d="M0 75Q51 69 78 92Q119 72 160 72V112H0Z"
                    fill="#353958"
                  />
                  <path
                    d="M84 112Q60 105 85 99T82 91Q119 96 94 101T127 112Z"
                    fill="#a8bbfc"
                  />
                </svg>
              </div>
            </div>
            <h2>从本机打开你的图库</h2>
            <p>拖入照片和视频，或选择文件夹浏览子目录</p>
            <button
              class="primary"
              @click="handle ? openDir(true) : openDir(false)"
            >
              <FolderOpen />{{
                handle ? "重新打开 " + handle.name : "选择文件夹"
              }}
            </button>
            <button class="link" @click="folder.click()">兼容导入</button>
          </section>
          <p v-else-if="!visible.length">
            暂无匹配项目。可在智能索引中识别图片和文字。
          </p>
          <div
            v-else-if="page === 1 && !album"
            class="grid"
            :style="{ '--size': prefs.width + 'px' }"
          >
            <Tile
              v-for="[name, list] of groups"
              :key="name"
              :entry="list[0]"
              album
              @click="go(1, name)"
              >{{ name }} · {{ list.length }}</Tile
            >
          </div>
          <template v-else>
            <div class="row toolbar" v-if="multi">
              <b>已选 {{ selected.size }}</b
              ><button @click="selected = new Set(visible.map((e) => e.id))">
                全选</button
              ><button @click="batch(true)">加入收藏</button
              ><button @click="batch(false)">取消收藏</button>
            </div>
            <section v-for="[name, list, n] of shown" :key="name">
              <h3>
                {{ name }} <small>{{ n }}</small>
              </h3>
              <div class="grid" :style="{ '--size': prefs.width + 'px' }">
                <Tile
                  v-for="e in list"
                  :key="e.id"
                  :entry="e"
                  :multi="multi"
                  :badges="prefs.badges"
                  :fav="db[e.id]?.fav"
                  :selected="selected.has(e.id)"
                  @toggle="toggle(e.id)"
                  @star="star(e)"
                  @click="multi ? toggle(e.id) : (viewer = e)"
                />
              </div>
            </section>
            <button v-if="visible.length > count" @click="count += 180">
              加载更多
            </button>
          </template>
        </template>
        <section v-if="page === 5" class="settings">
          <CCard
            ><h2>本地识别</h2>
            <p>
              MobileNet V2 识别物体，Pico 检测人像。可同时运行中英文
              OCR，识别结果可通过顶部搜索框查询。
            </p>
            <h3>
              图像分类 {{ stats[5] }} / {{ photos.length }}　文字识别
              {{ indexed }} / {{ photos.length }}
            </h3>
            <CProgress
              ><CProgressBar :value="(100 * done) / (total || 1)"
            /></CProgress>
            <p v-if="total">
              {{ running ? "处理中" : "本次处理" }} {{ done }} /
              {{ total }}　失败 {{ errors }}　{{ progress }}
            </p>
            <div class="row">
              <button
                class="primary"
                :disabled="running || !photos.length"
                @click="run(true)"
              >
                分类并识别文字</button
              ><button
                :disabled="running || !photos.length"
                @click="run(false)"
              >
                仅分类</button
              ><button v-if="running" @click="cancel = true">停止</button>
            </div>
          </CCard>
          <CCard
            ><h2>构图模型</h2>
            <p>可选用自己的 ONNX 模型。未安装时使用正脸检测与边缘重心。</p>
            <label v-for="(name, key) in modelNames" :key="key"
              >{{ key === "subject" ? "U²-Net 主体分割" : "NIMA 美学评分" }} ·
              {{ name || "未安装"
              }}<input
                type="file"
                accept=".onnx"
                @change="loadModel(key, $event)" /></label
          ></CCard>
        </section>
        <section v-if="page === 6" class="settings">
          <CCard
            ><h2>图库与导出</h2>
            <label
              v-for="(label, key) in {
                glass: 'Liquid Glass 玻璃面板',
                badges: '显示格式角标',
                animate: '界面动效',
                exif: '继承 JPEG 拍摄信息（含 GPS）',
                hdr: '识别 Ultra HDR 并优先显示原图',
              }"
              :key="key"
              >{{ label }}<input type="checkbox" v-model="prefs[key]"
            /></label>
            <label v-if="prefs.glass"
              >背景模糊 · {{ prefs.blur }} px<input
                type="range"
                min="4"
                max="48"
                v-model.number="prefs.blur"
            /></label>
            <div class="row">
              <button @click="folder.click()">兼容导入文件夹</button
              ><button :disabled="running" @click="clearData">
                <Trash2 />清除图库记录
              </button>
            </div></CCard
          >
          <CCard
            ><h2>DCP 相机配置</h2>
            <p>
              支持原版 Adobe RC 和 TIFF
              文件。显影后应用色相、外观表、曲线和曝光偏移。
            </p>
            <label v-for="(profile, name) of profiles" :key="name"
              >{{ name }} · {{ profile.name }} · {{ profile.camera
              }}<button @click="removeProfile(name)">移除</button></label
            >
            <button @click="dcpInput.click()">导入 .dcp</button></CCard
          >
          <CCard
            ><h2>3D LUT 影调库</h2>
            <label v-for="name of Object.keys(luts)" :key="name"
              >{{ name }}<button @click="removeLut(name)">移除</button></label
            ><button @click="lutInput.click()">导入 .cube</button></CCard
          >
          <CCard
            ><h2>云端评议</h2>
            <p>
              仅点击编辑器中的发送按钮并确认后，才会向所填服务发送预览图。配置只在本次运行有效。接口需允许跨域请求。
            </p>
            <input
              v-model.trim="endpoint.url"
              placeholder="完整 HTTPS 或本机地址，含 /chat/completions" />
            <input
              v-model.trim="endpoint.model"
              placeholder="视觉模型名称" /><input
              v-model="endpoint.key"
              type="password"
              placeholder="API Key（可选）"
              autocomplete="off"
          /></CCard>
        </section>
      </main>
    </div>
    <Editor
      v-if="viewer"
      :key="viewer.id"
      :entry="viewer"
      :record="db[viewer.id] || {}"
      :luts="luts"
      :profiles="profiles"
      @profile="dcpInput.click()"
      :prefs="prefs"
      :endpoint="endpoint"
      @back="viewer = null"
      @star="star(viewer)"
      @edit="edited(viewer, $event)"
      @import="lutInput.click()"
      @move="
        viewer =
          visible[
            (visible.indexOf(viewer) + $event + visible.length) % visible.length
          ] || null
      "
      @notice="tell"
    />
    <div v-if="notice" class="toast" @click="notice = ''">{{ notice }}</div>
  </div>
</template>
