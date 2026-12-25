<script setup>
import { computed, ref, watch } from "vue";
import { missingAssets, needsDcpImport } from "./resources";
import { importLLog, installedLooks } from "./original";
const importStatus = ref("");
const imported = ref([]);
installedLooks()
  .then((list) => (imported.value = list))
  .catch(() => {});
const files = ref(null);
async function refreshResources() {
  try {
    const r = await fetch("/resources", { cache: "no-store" });
    if (r.ok && r.headers.get("content-type")?.includes("text/plain"))
      files.value = new Set((await r.text()).split("\n"));
  } catch {
    files.value = null;
  }
}
function suffix(id) {
  if (draft.value.engine !== "leica_llog") return "";
  if (imported.value.includes(id)) return " · 已导入";
  return files.value?.has("film/llog/" + id + ".bin") ? " · 本地" : " · 需导入";
}
async function loadFiles(e) {
  importStatus.value = await importLLog(e.target.files);
  imported.value = await installedLooks();
  e.target.value = "";
}
import catalog from "./film.json";
import { Film } from "lucide-vue-next";
const props = defineProps(["value", "raw", "profiles", "busy", "error"]);
const emit = defineEmits(["apply", "profile", "tiff"]);
const { engines, filters, prints } = catalog;
const clone = (x) => JSON.parse(JSON.stringify(x));
function preset(engine = "fotufilm") {
  return {
    engine,
    style: engines[engine].looks[0].id,
    params: {},
    source: "",
    target:
      engine.startsWith("oppo") && props.profiles["oppo_x9u_wide.dcp"]?.bytes
        ? "oppo_x9u_wide.dcp"
        : "",
    noise: 0,
    edge: false,
    kernel: 0,
  };
}
const draft = ref(clone(props.value || preset()));
watch(
  () => props.value,
  (v) => {
    draft.value = clone(v || preset());
  },
);
function changeEngine(id) {
  draft.value = { ...preset(id), source: draft.value.source };
}
const styles = computed(() => engines[draft.value.engine].looks);
const groups = computed(() => [...new Set(styles.value.map((l) => l.group))]);
const look = computed(() =>
  styles.value.find((l) => l.id === draft.value.style),
);
const options = computed(() => {
  const id = draft.value.engine,
    f = look.value;
  const list = [];
  if (id === "jtl") return list;
  function range(k, t, min, max, step = 1, d = 0) {
    list.push({ k, t, min, max, step, d });
  }
  function choice(k, t, items, d) {
    list.push({
      k,
      t,
      items: Array.isArray(items)
        ? Object.fromEntries(items.map((i) => [i, i]))
        : items,
      d,
    });
  }
  function toggle(k, t, d = false) {
    list.push({ k, t, toggle: true, d });
  }
  range("ev", "显影曝光 EV", -4, 4, 0.1);
  if (id === "fotufilm") {
    choice(
      "f_med",
      "输出介质",
      {
        print: "相纸印放",
        "digital-reference": "数字参考",
        ...(!f.positive ? { negative: "负片" } : {}),
      },
      "print",
    );
    choice("f_ps", "相纸 / 拷贝片", prints, "");
    choice("f_sty", "显影风格", { 0: "参考", 1: "调色" }, 0);
    range("f_grd", "反差级别", 0, 5, 0.1, 2);
    if (f.pushes?.length) choice("f_push", "迫冲档位", [0, ...f.pushes], 0);
    range("f_exp", "过期年数", 0, 40);
    choice("f_flt", "拍摄滤镜", filters, "");
    choice(
      "f_shu",
      "长曝补偿 · 秒",
      [0, 1, 2, 4, 8, 15, 30, 60, 120, 300, 600],
      0,
    );
    if (f.dir) range("f_dir", "层间抑制", 0, 3, 0.05, 1);
    range("f_blc", "留银", 0, 1, 0.01);
    choice(
      "f_vk",
      "观察光源 K",
      { 0: "默认", 2856: 2856, 5003: 5003, 6504: 6504 },
      0,
    );
    range("f_cpf", "相机预闪", 0, 0.25, 0.005);
    range("f_ppf", "印放预闪", 0, 0.2, 0.005);
    toggle("f_pf", "启用印放滤色");
    range("f_mg", "品红", 0.1, 0.7, 0.01, 0.4);
    range("f_yl", "黄色", 0.2, 0.8, 0.01, 0.5);
    for (const [i, t] of Object.entries({ r: "红", g: "绿", b: "蓝" }))
      range("f_pl" + i, "印片光 · " + t, 1, 50, 1, 25);
    if (!f.positive) toggle("f_scn", "负片扫描");
    range("f_shd", "暗部细节", 0, 1, 0.01);
    range("f_hid", "高光细节", 0, 1, 0.01);
    toggle("f_grn", "胶片颗粒", true);
    toggle("f_hal", "光晕", true);
    choice("f_frm", "画幅", ["half", "135", "645", "6x6", "6x7", "4x5"], "135");
    choice(
      "f_lb",
      "增光",
      { off: "关闭", gentle: "轻柔", moderate: "适中", bold: "强烈" },
      "moderate",
    );
    range("f_gs", "颗粒种子", 0, 9999);
  } else if (id === "fuji_x100vi") {
    choice("dr", "动态范围", [100, 200], 100);
    range("hl", "高光", -2, 4, 0.5);
    range("sh", "阴影", -2, 4, 0.5);
    range("c", "色彩", -4, 4);
    range("wbr", "白平衡 · 红", -9, 9);
    range("wbb", "白平衡 · 蓝", -9, 9);
    range("cce", "彩色正片效果", 0, 2);
    range("fxb", "蓝色正片效果", 0, 2);
  } else if (id.startsWith("oppo")) {
    range("o_lmt", "色彩模式 · −1 自动", -1, 5, 1, -1);
    range("o_lux", "照度指数", 0, 1000, 1, 200);
    for (const [k, t] of Object.entries({
      tone: "影调",
      sat: "饱和",
      warm: "冷暖",
      tint: "色调",
    }))
      range("o_" + k, t, -100, 100);
  } else if (id.startsWith("leica_m")) {
    const n = id === "leica_m10r" ? 1 : 2;
    range("contrast", "对比度", -n, n);
    range("saturation", "饱和度", -n, n);
    toggle("mono", "黑白");
    if (id === "leica_m9" || id === "leica_m240p")
      choice(
        "enh",
        "增强",
        {
          off: "关闭",
          soft: "柔和",
          ...(id === "leica_m9" ? { range: "范围" } : { gamut: "色域" }),
        },
        "off",
      );
  } else if (id.startsWith("hassel")) {
    range("wbt", "色温偏移 K", -800, 800, 10);
    range("wbn", "色调偏移", -50, 50);
  }
  if (/^(leica_m|hassel)/.test(id))
    choice(
      "wb",
      "白平衡",
      {
        camera: "拍摄时",
        ...(id.startsWith("leica_m") ? { auto: "自动" } : {}),
        "2856K": "2856 K",
        "4000K": "4000 K",
        "5200K": "5200 K",
        "6500K": "6500 K",
        "7500K": "7500 K",
      },
      "camera",
    );
  return list;
});
const missing = computed(() =>
  missingAssets(draft.value, files.value, imported.value),
);
const locked = computed(() => needsDcpImport(draft.value.engine, props.profiles))
const needsTarget = computed(() => /^(fuji_x100vi|leica_m)/.test(draft.value.engine))
const targetMissing = computed(() => needsTarget.value && !props.profiles[draft.value.target]?.bytes)
const dirty = computed(
  () => JSON.stringify(props.value) !== JSON.stringify(draft.value),
);
</script>
<template>
  <details
    @toggle="$event.currentTarget.open && refreshResources()"
    class="film"
    :open="!!value"
  >
    <summary>
      <Film :size="18" /> 胶片显影
      <small>{{
        value
          ? engines[value.engine].looks.find((l) => l.id === value.style)?.label
          : "暗房"
      }}</small>
    </summary>
    <fieldset :disabled="busy">
      <label
        >显影引擎<select
          id="film-engine"
          :value="draft.engine"
          @change="changeEngine($event.target.value)"
        >
          <option v-for="(e, id) in engines" :key="id" :value="id">
            {{ e.name }}
          </option>
        </select></label
      >
      <label
        >胶片与风格<select
          id="film-style"
          v-model="draft.style"
          @change="draft.params = {}"
        >
          <optgroup v-for="g in groups" :key="g" :label="g">
            <option
              v-for="l in styles.filter((l) => l.group === g)"
              :key="l.id"
              :value="l.id"
            >
              {{ l.label }}{{ suffix(l.id) }}
            </option>
          </optgroup>
        </select></label
      >
      <div v-if="draft.engine === 'jtl'" class="credit">
        <a
          href="https://github.com/y-g-jiang/Jiangtherapee-To-Leica"
          target="_blank"
          rel="noopener noreferrer"
          >Jiangtherapee-to-Leica ↗</a
        >
        <p>
          姜尧耕 · 1.3.4 · {{ files?.has("jtl") ? "已集成" : "未检测到" }} ·
          仅限非商业使用。官方引擎读取原文件并自动曝光，首次显影会处理整张照片。
        </p>
        <button v-if="value?.engine === 'jtl' && !dirty" @click="emit('tiff')">
          导出 JTL 全图 TIFF
        </button>
      </div>
      <div v-else-if="draft.engine === 'leica_llog'">
        <p>
          需自备授权文件。可批量导入 Leica FOTOS 导出的 L-Log → Rec.709 文件，如
          llog_teal_65.cube 或 teal.bin。
        </p>
        <input
          type="file"
          id="llog-files"
          multiple
          accept=".bin,.cube"
          @change="loadFiles"
        />
        <p>{{ importStatus }}</p>
      </div>
      <p v-else>
        {{
          draft.engine === "fotufilm"
            ? "光谱显影 · 首次计算将缓存显影数据"
            : "GalleryAI 原版引擎 · 支持高精度输出"
        }}
      </p>
      <p v-if="needsTarget">在「相机与降噪」选择模拟机身对应的目标 DCP。源 DCP 用于校正拍摄相机。</p>
      <div v-if="locked" role="status">
        <p>请先导入至少一个 DCP 文件。未导入时仅可使用 JTL。</p>
        <button type="button" @click="emit('profile')">导入 DCP</button>
      </div>
      <p v-else-if="targetMissing" role="status">请导入并选择目标机身 DCP。</p>
      <div v-if="missing.length" class="missing" role="status">
        <b>缺少可选资源</b>
        <p>
          {{
            draft.engine === "jtl"
              ? "将独立程序解压至应用目录。"
              : draft.engine === "leica_llog"
                ? "可在上方导入对应文件。"
                : "请将有权使用的文件放入 film/data 下，或选择其他引擎。"
          }}
        </p>
        <code
          v-for="path in missing"
          :key="path"
          style="display: block; overflow-wrap: anywhere"
          >{{ path }}</code
        >
        <button @click="refreshResources">重新检查</button>
      </div>
      <div class="row">
        <button
          class="primary"
          :disabled="locked || !!missing.length || targetMissing"
          id="develop"
          @click="emit('apply', clone(draft))"
        >
          {{ busy ? "处理中…" : "应用显影" }}</button><button
          v-if="value"
          @click="emit('apply', null)"
        >
          关闭显影
        </button>
      </div>
      <p v-if="error" role="alert">{{ error }}</p>
      <p v-else-if="dirty && value">参数有改动，请重新应用后导出。</p>
      <template v-if="draft.engine !== 'jtl'"
        ><details>
          <summary>相机与降噪</summary>
          <label v-if="raw"
            >源相机 DCP<select v-model="draft.source">
              <option value="">LibRaw 线性 sRGB</option>
              <option
                v-for="n in catalog.cameras"
                :key="n"
                :value="'builtin/' + n"
              >
                本地 · {{ n }}
              </option>
              <option v-for="(_, name) in profiles" :key="name">
                {{ name }}
              </option>
            </select></label
          >
          <label v-if="/^(hassel|oppo|fuji|leica_m)/.test(draft.engine)"
            >目标机身 DCP<select id="target-dcp" v-model="draft.target">
              <option value="">{{needsTarget ? "请选择目标 DCP" : "原版目标 DCP"}}</option>
              <option v-for="(_, name) in profiles" :key="name">
                {{ name }}
              </option>
            </select></label
          >
          <button
            v-if="!locked && (raw || /^(hassel|oppo|fuji|leica_m)/.test(draft.engine))"
            @click="emit('profile')"
          >
            导入 DCP
          </button>
          <label v-if="draft.engine.startsWith('oppo')"
            >平滑内核<select v-model.number="draft.kernel">
              <option value="0">方框</option>
              <option value="1">高斯</option>
            </select></label
          >
          <label>
            <input
              id="edge-chroma"
              type="checkbox"
              v-model="draft.edge"
              @change="draft.edge && !draft.noise && (draft.noise = 2)"
            />
            保边色度降噪
          </label>
          <label
            v-if="
              draft.edge ||
              (!draft.engine.startsWith('oppo') &&
                !(draft.engine === 'fotufilm' && draft.params.f_grn !== false))
            "
          >
            {{ draft.edge ? "保边强度" : "原版色度降噪" }} {{ draft.noise }}
            <input
              id="chroma-level"
              type="range"
              min="0"
              max="3"
              v-model.number="draft.noise"
            />
          </label>
          <p v-if="draft.edge">
            按明暗和颜色差异减少彩噪，保留细小边缘。0 为关闭。建议在 1:1
            下检查胶片颗粒。
          </p>
        </details>
        <label v-for="o in options" :key="o.k">
          <input
            v-if="o.toggle"
            type="checkbox"
            :checked="draft.params[o.k] ?? o.d"
            @change="draft.params[o.k] = $event.target.checked"
          />{{ o.t }}
          <select
            v-if="o.items"
            :value="draft.params[o.k] ?? o.d"
            @change="draft.params[o.k] = $event.target.value"
          >
            <option v-for="(title, k) in o.items" :key="k" :value="k">
              {{ title }}
            </option>
          </select>
          <template v-else-if="!o.toggle"
            ><span>{{ draft.params[o.k] ?? o.d }}</span
            ><input
              type="range"
              :min="o.min"
              :max="o.max"
              :step="o.step"
              :value="draft.params[o.k] ?? o.d"
              @input="draft.params[o.k] = +$event.target.value"
          /></template>
        </label>
        <button class="primary" @click="emit('apply', clone(draft))">
          {{ busy ? "处理中…" : "应用参数" }}
        </button>
        <button @click="draft.params = {}">重置参数</button>
      </template>
    </fieldset>
  </details>
</template>
<style scoped>
.credit a {
  color: inherit;
  font-weight: 700;
  text-decoration: underline;
}
.film input[type="file"] {
  width: 100%;
}
.film {
  border: 1px solid #9d94ea59;
  border-radius: 22px;
  background: linear-gradient(135deg, #bba5ff22, #83ece01a);
  padding: 12px 14px;
  margin: 0 0 16px;
  backdrop-filter: blur(14px);
}
summary {
  cursor: pointer;
  display: flex;
  align-items: center;
  gap: 8px;
  font-weight: 650;
  padding: 4px 0;
}
summary::after {
  content: "＋";
  margin-left: auto;
}
details[open] > summary::after {
  content: "−";
}
small {
  opacity: 0.7;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  max-width: 100px;
}
fieldset {
  border: 0;
  min-width: 0;
  margin: 0;
  padding: 0;
}
.film select {
  display: block;
  width: 100%;
  margin-top: 6px;
}
fieldset details {
  margin-top: 12px;
  font-size: 13px;
}
.film [role="alert"] {
  color: #db6454;
  overflow-wrap: anywhere;
}
</style>
