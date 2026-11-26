<script setup>
import { onBeforeUnmount, onMounted, ref } from "vue";
import { loadSearchCover } from "../../../logic/searchService";
import DesktopIcon from "./DesktopIcon.vue";

const props = defineProps({
  cover: { type: Object, default: null },
  fill: { type: Boolean, default: false },
});
const frame = ref(null);
const image = ref(null);
let observer;
let active = true;

async function load() {
  const preview = await loadSearchCover(props.cover);
  if (active) image.value = preview;
}

onMounted(() => {
  if (!props.cover) return;
  if (typeof IntersectionObserver === "undefined") {
    void load();
    return;
  }
  observer = new IntersectionObserver((entries) => {
    if (!active || !entries.some((entry) => entry.isIntersecting)) return;
    observer.disconnect();
    void load();
  }, { root: frame.value.closest(".search-results"), rootMargin: "96px 0px" });
  observer.observe(frame.value);
});

onBeforeUnmount(() => {
  active = false;
  observer?.disconnect();
});
</script>

<template>
  <span ref="frame" :class="['song-cover', { 'song-cover--fill': fill }]" aria-hidden="true">
    <img v-if="image" :src="image" alt="" decoding="async" @error="image = null" />
    <DesktopIcon v-else name="music" />
  </span>
</template>

<style scoped>
.song-cover { display: grid; width: 48px; height: 48px; flex: 0 0 48px; place-items: center; overflow: hidden; border-radius: 8px; background: #282833; color: var(--muted); }
.song-cover img { display: block; width: 100%; height: 100%; object-fit: cover; }
.song-cover--fill { width: 100%; height: 100%; min-width: 0; min-height: 0; flex: 1 1 auto; border-radius: 0; }
</style>
