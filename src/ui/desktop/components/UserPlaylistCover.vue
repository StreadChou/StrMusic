<script setup>
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { loadSearchCover } from "../../../logic/searchService";
import DesktopIcon from "./DesktopIcon.vue";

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
const customImage = computed(() => props.playlist?.customCoverData || "");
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

onMounted(() => {
  void resolveCover(props.playlist);
});
watch(() => props.playlist, (playlist) => {
  image.value = playlist?.customCoverData || null;
  void resolveCover(playlist);
});
onBeforeUnmount(() => {
  active = false;
  requestId += 1;
});
</script>

<template>
  <span
    :class="['user-playlist-cover', { 'user-playlist-cover--fill': fill, 'user-playlist-cover--empty': !hasTracks }]"
    aria-hidden="true"
  >
    <img v-if="customImage && !image" :src="customImage" alt="" />
    <img v-else-if="image" :src="image" alt="" decoding="async" @error="image = null" />
    <img v-else class="user-playlist-logo" :src="appLogo" alt="" />
    <span v-if="showOverlay" class="user-playlist-cover-mask">
      <DesktopIcon :name="isLiked ? 'heart' : 'playlist'" />
    </span>
  </span>
</template>

<style scoped>
.user-playlist-cover {
  position: relative;
  display: grid;
  width: 44px;
  height: 44px;
  flex: 0 0 44px;
  place-items: center;
  overflow: hidden;
  border-radius: 7px;
  background: linear-gradient(145deg, #292a35, #17181f);
  color: #fff;
}
.user-playlist-cover--fill {
  width: 100%;
  height: 100%;
  min-width: 0;
  min-height: 0;
  flex: 1 1 auto;
  border-radius: 0;
}
.user-playlist-cover > img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.user-playlist-cover .user-playlist-logo {
  width: 72%;
  height: 72%;
  object-fit: contain;
  filter: saturate(.9);
}
.user-playlist-cover--empty {
  background:
    radial-gradient(circle at 32% 26%, rgba(250, 59, 85, .22), transparent 45%),
    linear-gradient(145deg, #252631, #15161d);
}
.user-playlist-cover-mask {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  background: linear-gradient(180deg, rgba(8, 9, 14, .06), rgba(8, 9, 14, .58));
  color: #fff;
  text-shadow: 0 2px 9px rgba(0, 0, 0, .5);
}
.user-playlist-cover-mask .desktop-icon {
  width: 30%;
  height: 30%;
  max-width: 34px;
  max-height: 34px;
  min-width: 12px;
  min-height: 12px;
  stroke-width: 2;
}
</style>
