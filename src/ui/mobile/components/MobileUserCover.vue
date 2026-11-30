<script setup>
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { loadSearchCover } from "../../../logic/searchService";
import MobileIcon from "./MobileIcon.vue";

const props = defineProps({
  playlist: { type: Object, default: null },
  fill: { type: Boolean, default: false },
});

const appLogo = `${import.meta.env.BASE_URL}logo.png`;
const image = ref(null);
let active = true;
let requestId = 0;

const isLiked = computed(() => props.playlist?.kind === "liked");
const hasTracks = computed(() => Number(props.playlist?.trackCount || 0) > 0);
const showOverlay = computed(
  () => hasTracks.value && props.playlist?.coverMode !== "custom",
);

async function resolveCover(playlist) {
  const id = ++requestId;
  if (!playlist) {
    image.value = null;
    return;
  }
  if (playlist.customCoverData) {
    image.value = playlist.customCoverData;
    return;
  }
  image.value = null;
  if (!playlist.cover) return;
  const resolved = await loadSearchCover(playlist.cover);
  if (active && id === requestId) image.value = resolved;
}

watch(() => props.playlist, (playlist) => {
  void resolveCover(playlist);
}, { immediate: true });

onBeforeUnmount(() => {
  active = false;
  requestId += 1;
});
</script>

<template>
  <span
    :class="[
      'm-user-cover',
      {
        'm-user-cover--fill': fill,
        'm-user-cover--empty': !hasTracks,
      },
    ]"
    aria-hidden="true"
  >
    <img v-if="image" :src="image" alt="" decoding="async" @error="image = null" />
    <img v-else class="m-user-cover-logo" :src="appLogo" alt="" />
    <span v-if="showOverlay" class="m-user-cover-mask">
      <MobileIcon :name="isLiked ? 'heart' : 'playlist'" />
    </span>
  </span>
</template>

<style scoped>
.m-user-cover-mask :deep(.mobile-icon) {
  fill: rgba(255, 255, 255, .04);
}
</style>
