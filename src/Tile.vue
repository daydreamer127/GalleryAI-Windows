<script setup>
import { ref, onMounted, onUnmounted } from "vue";
import { decode, resize } from "./media";
import { Heart, Check, Play, ImageOff } from "lucide-vue-next";
const props = defineProps([
  "entry",
  "fav",
  "selected",
  "album",
  "multi",
  "badges",
]);
defineEmits(["toggle", "star"]);
const root = ref(),
  src = ref(""),
  error = ref(false);
let observer,
  ticket = 0;
function release() {
  ticket++;
  URL.revokeObjectURL(src.value);
  src.value = "";
}
onMounted(() => {
  observer = new IntersectionObserver(
    async ([state]) => {
      release();
      if (!state.isIntersecting) return;
      const seq = ticket;
      const entry = props.entry;
      try {
        if (entry.kind === "RAW") {
          const photo = await decode(entry, true);
          const c = resize(photo, 480);
          photo.close();
          const blob = await new Promise((resolve) => c.toBlob(resolve));
          if (seq === ticket) src.value = URL.createObjectURL(blob);
        } else src.value = URL.createObjectURL(entry.file);
      } catch {
        error.value = true;
      }
    },
    { rootMargin: "250px" },
  );
  observer.observe(root.value);
});
onUnmounted(() => {
  observer.disconnect();
  release();
});
</script>
<template>
  <div
    class="tile"
    ref="root"
    :class="{ selected }"
    tabindex="0"
    role="button"
    :title="entry.path"
    @keydown.enter.self="$el.click()"
  >
    <ImageOff v-if="error" /><template v-else-if="src">
      <video
        v-if="entry.kind === '视频'"
        :src="src + '#t=0.1'"
        muted
        preload="metadata"
        @error="error = true"
      />
      <img
        v-else
        :src="src"
        decoding="async"
        :alt="entry.file.name"
        @error="error = true"
      />
    </template>
    <template v-if="!album">
      <button
        class="choose"
        :class="{ on: selected || multi }"
        aria-label="选择"
        @click.stop="$emit('toggle')"
      >
        <Check v-if="selected" :size="15" />
      </button>
      <button
        class="star"
        :class="{ on: fav }"
        aria-label="收藏"
        @click.stop="$emit('star')"
      >
        <Heart :size="17" :fill="fav ? '#ff7582' : 'none'" />
      </button>
      <span v-if="badges && entry.kind !== '照片'" class="badge"
        ><Play v-if="entry.kind === '视频'" :size="12" />{{
          entry.ext.toUpperCase()
        }}</span
      >
    </template>
    <div class="caption">
      <slot>{{ entry.file.name }}</slot>
    </div>
  </div>
</template>
