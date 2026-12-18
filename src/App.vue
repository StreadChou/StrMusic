<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import DesktopApp from "./ui/desktop/DesktopApp.vue";
import MobileApp from "./ui/mobile/MobileApp.vue";
import { startLibrarySync } from "./logic/syncStore";

let stopLibrarySync;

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
  stopLibrarySync = startLibrarySync();
  compactQuery.addEventListener?.("change", updateViewport);
});

onBeforeUnmount(() => {
  stopLibrarySync?.();
  compactQuery.removeEventListener?.("change", updateViewport);
});
</script>

<template>
  <MobileApp v-if="useMobile" />
  <DesktopApp v-else />
</template>
