<script setup>
import { onBeforeUnmount, ref, watch } from "vue";
import { loadSearchCover } from "../../../logic/searchService";
import MobileIcon from "./MobileIcon.vue";

const props = defineProps({
  cover: { type: Object, default: null },
  fill: { type: Boolean, default: false },
  emptyIcon: { type: String, default: "music" },
});

const image = ref(null);
let active = true;
let requestId = 0;

async function resolveImage(cover) {
  const id = ++requestId;
  image.value = null;
  if (!cover) return;
  const result = await loadSearchCover(cover).catch(() => null);
  if (!active || id !== requestId) return;
  image.value = result;
}

watch(() => props.cover, (cover) => {
  void resolveImage(cover);
}, { immediate: true });

onBeforeUnmount(() => {
  active = false;
  requestId += 1;
});
</script>

<template>
  <span :class="['m-cover', { 'm-cover--fill': fill }]" aria-hidden="true">
    <img v-if="image" :src="image" alt="" decoding="async" @error="image = null" />
    <MobileIcon v-else :name="emptyIcon" />
  </span>
</template>

<style scoped>
.m-cover > .mobile-icon {
  width: 28%;
  height: 28%;
  min-width: 14px;
  min-height: 14px;
  max-width: 52px;
  max-height: 52px;
}
</style>
