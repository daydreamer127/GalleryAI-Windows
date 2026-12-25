<script setup>
import { ref, shallowRef, watch, computed, onUnmounted } from "vue";
import { resize } from "./media";
import { measure } from "./inspect";
const props = defineProps([
  "surface",
  "pic",
  "photo",
  "area",
  "revision",
  "snapshot",
  "busy",
  "original",
  "zoom",
]);
const emit = defineEmits(["editView"]);
const open = ref(false),
  split = ref(false),
  mark = ref(false),
  pos = ref(50),
  saved = shallowRef(),
  stats = shallowRef(),
  reference = ref(),
  mask = ref();
const active = computed(
  () => open.value && !props.original && !!props.surface && !!props.pic,
);
function pin() {
  saved.value = props.snapshot();
  split.value = true;
  pos.value = 50;
  emit("editView");
}
function move(e) {
  if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
  const r = props.pic.getBoundingClientRect();
  const w = Math.min(r.width, (r.height * props.pic.width) / props.pic.height);
  if (w)
    pos.value = Math.min(
      100,
      Math.max(
        0,
        Math.round(100 * ((e.clientX - r.left - (r.width - w) / 2) / w)),
      ),
    );
}
function paintA() {
  if (!active.value || !split.value || !reference.value) return;
  const src = saved.value || props.photo,
    a = props.area,
    c = reference.value;
  const sx = src.width / props.photo.width,
    sy = src.height / props.photo.height;
  const s = Math.min(1, 4096 / Math.max(props.pic.width, props.pic.height));
  c.width = Math.max(1, Math.round(props.pic.width * s));
  c.height = Math.max(1, Math.round(props.pic.height * s));
  c.getContext("2d").drawImage(
    src,
    a.x * sx,
    a.y * sy,
    a.w * sx,
    a.h * sy,
    0,
    0,
    c.width,
    c.height,
  );
}
let timer;
function inspect() {
  clearTimeout(timer);
  if (!active.value) return;
  timer = setTimeout(() => {
    if (!active.value) return;
    const c = resize(props.pic, 1024);
    const image = c.getContext("2d").getImageData(0, 0, c.width, c.height);
    stats.value = measure(image.data, mark.value);
    if (mark.value && mask.value) {
      mask.value.width = c.width;
      mask.value.height = c.height;
      mask.value.getContext("2d").putImageData(image, 0, 0);
    }
  }, 90);
}
const bounds = ref({});
let observer;
watch(
  () => props.pic,
  (pic) => {
    observer?.disconnect();
    if (!pic) return;
    observer = new ResizeObserver(fit);
    observer.observe(pic);
  },
  { immediate: true },
);
function fit() {
  const c = props.pic;
  if (!c || !active.value) return;
  const scale = Math.min(c.clientWidth / c.width, c.clientHeight / c.height);
  bounds.value = {
    width: c.width * scale + "px",
    height: c.height * scale + "px",
    left: c.offsetLeft + (c.clientWidth - c.width * scale) / 2 + "px",
    top: c.offsetTop + (c.clientHeight - c.height * scale) / 2 + "px",
    "--inv": 1 / props.zoom,
  };
}
watch([active, () => props.revision, () => props.zoom], fit, { flush: "post" });
watch([active, () => props.revision, mark], inspect, { flush: "post" });
// Exposure changes on B do not invalidate A. Only repaint after geometry changes.
const geometry = computed(() => {
  if (!active.value || !split.value) return "";
  const a = props.area;
  return [
    props.revision && props.pic.width,
    props.pic.height,
    a.x,
    a.y,
    a.w,
    a.h,
  ].join("/");
});
watch([active, split, saved, geometry], paintA, {
  flush: "post",
});
onUnmounted(() => {
  observer?.disconnect();
  clearTimeout(timer);
});
</script>
<template>
  <details class="inspect" @toggle="open = $event.currentTarget.open">
    <summary>分屏对比与直方图</summary>
    <button v-if="original" @click="emit('editView')">返回编辑预览</button>
    <template v-else-if="open">
      <div class="row">
        <button id="split" :class="{ active: split }" @click="split = !split">
          {{ split ? "关闭分屏" : "A/B 分屏" }}
        </button>
        <button id="pin" :disabled="busy" @click="pin">
          {{ saved ? "更新 A" : "当前存为 A" }}
        </button>
      </div>
      <label v-if="split"
        >A · {{ saved ? "已固定" : "原图" }} <span>B · 当前</span>
        <input id="divider" type="range" min="0" max="100" v-model.number="pos"
      /></label>
      <button v-if="saved" @click="saved = null">A 恢复原图</button>
      <svg
        v-if="stats"
        viewBox="0 0 255 80"
        role="img"
        aria-label="当前预览 RGB 直方图"
      >
        <path stroke="#ffffff28" d="M64 0V80 M128 0V80 M192 0V80 M0 40H255" />
        <path
          v-for="(d, i) in stats.paths"
          :key="i"
          :d="d"
          :fill="['#ff465a', '#3ae88b', '#438bff'][i]"
          style="mix-blend-mode: screen"
          opacity=".78"
        />
      </svg>
      <div v-if="stats" class="readout">
        <b>纯黑 {{ stats.low }}</b
        ><b>高光 {{ stats.high }}</b>
      </div>
      <label
        ><input type="checkbox" id="clip" v-model="mark" /> 标记明暗极值</label
      >
      <p>
        B 全图 sRGB 预览采样，纵轴为对数。蓝色为纯黑，红色为任一通道达到
        255。标记不写入成片。
      </p>
    </template>
  </details>
  <Teleport v-if="active && (split || mark)" :to="surface">
    <div class="proof" :style="bounds">
      <canvas
        v-if="mark"
        ref="mask"
        class="mask"
        :style="{ clipPath: split ? 'inset(0 0 0 ' + pos + '%)' : 'none' }"
      />
      <canvas
        v-if="split"
        ref="reference"
        class="reference"
        :style="{ clipPath: 'inset(0 ' + (100 - pos) + '% 0 0)' }"
      />
      <div
        v-if="split"
        class="handle"
        :style="{ left: pos + '%' }"
        @pointerdown.stop.prevent="
          $event.currentTarget.setPointerCapture($event.pointerId)
        "
        @pointermove.stop="move"
      >
        <i>‹ ›</i>
      </div>
    </div>
  </Teleport>
</template>
<style scoped>
.inspect {
  margin: 0 0 12px;
  padding: 12px;
  background: var(--control);
  border: 1px solid var(--border);
  border-radius: 18px;
}
summary {
  cursor: pointer;
  font-weight: 600;
}
.inspect[open] summary {
  margin-bottom: 12px;
}
.inspect p,
.readout {
  font-size: 12px;
  line-height: 1.6;
  color: var(--sub);
  margin: 6px 0;
}
.inspect .row,
.readout {
  display: flex;
  justify-content: space-between;
}
.inspect svg {
  height: auto;
  aspect-ratio: 255 / 80;
  display: block;
  width: 100%;
  border-radius: 10px;
  margin: 14px 0 6px;
  background: #11151b;
}
.readout b {
  color: #639fff;
}
.readout b + b {
  color: #f66973;
}
.surface .proof {
  position: absolute;
  pointer-events: none;
  overflow: hidden;
  z-index: 2;
}
.proof canvas {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
}
.handle {
  position: absolute;
  top: 0;
  bottom: 0;
  width: 24px;
  transform: translateX(-50%) scaleX(var(--inv));
  pointer-events: auto;
  cursor: ew-resize;
  touch-action: none;
  background: linear-gradient(
    90deg,
    transparent 11px,
    white 11px 13px,
    transparent 13px
  );
  filter: drop-shadow(0 1px 3px #0008);
}
.handle i {
  position: absolute;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%) scaleY(var(--inv));
  font: 700 17px/30px sans-serif;
  width: 30px;
  text-align: center;
  color: #19231d;
  background: white;
  border-radius: 50%;
}
</style>
