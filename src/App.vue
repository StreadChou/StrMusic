<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import DesktopApp from "./ui/desktop/DesktopApp.vue";
import MobileApp from "./ui/mobile/MobileApp.vue";
import { startLibrarySync } from "./logic/syncStore";
import { startMusicSourceUpdates } from "./logic/musicSourceStore";
import { provideNavigation } from "./logic/navigation";
import { usePlayerStore } from "./logic/playerStore";
import { loadUserLibrary } from "./logic/userLibraryStore";
import { loadFavoritePlaylists } from "./logic/favoritePlaylistStore";

provideNavigation(usePlayerStore());
let stopLibrarySync;
let stopSourceUpdates;

const compactQuery = window.matchMedia("(max-width: 760px)");
const compactViewport = ref(compactQuery.matches);
const forcedMobile = new URLSearchParams(window.location.search).get("ui") === "mobile";
const mobileDevice = /Android|iPhone|iPad|iPod|Mobile/i.test(navigator.userAgent);
const useMobile = computed(
  () => forcedMobile || mobileDevice || compactViewport.value,
);

function updateViewport(event) {
  compactViewport.value = event.matches;
}

onMounted(() => {
  void loadUserLibrary().catch(() => {});
  void loadFavoritePlaylists().catch(() => {});
  stopLibrarySync = startLibrarySync();
  stopSourceUpdates = startMusicSourceUpdates();
  compactQuery.addEventListener?.("change", updateViewport);
});

onBeforeUnmount(() => {
  stopLibrarySync?.();
  stopSourceUpdates?.();
  compactQuery.removeEventListener?.("change", updateViewport);
});
</script>

<template>
  <MobileApp v-if="useMobile" />
  <DesktopApp v-else />
</template>
