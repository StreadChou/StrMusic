<script setup>
import { onBeforeUnmount, onMounted, ref } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { usePlayerStore } from "../../logic/playerStore";
import { defaultSearchSource, searchPlatforms } from "../../logic/searchService";
import DesktopSidebar from "./components/DesktopSidebar.vue";
import DesktopHeader from "./components/DesktopHeader.vue";
import DesktopPlayerBar from "./components/DesktopPlayerBar.vue";
import HomePage from "./pages/HomePage.vue";
import SearchPage from "./pages/SearchPage.vue";

const player = usePlayerStore();
const activeNav = ref("home");
const drawerOpen = ref(true);
const searchRoute = ref({ query: "", source: defaultSearchSource });
const headerQuery = ref("");
const routeHistory = ref([window.location.hash || "#/"]);
const routeHistoryIndex = ref(0);
const pageStyle = () => ({ minHeight: 0 });

function syncRoute() {
  const currentHash = window.location.hash || "#/";
  const knownIndex = routeHistory.value.lastIndexOf(currentHash);
  if (knownIndex >= 0) routeHistoryIndex.value = knownIndex;
  const [path, queryString] = window.location.hash.slice(1).split("?", 2);
  const params = new URLSearchParams(queryString);
  const query = path === "/search" ? params.get("query")?.trim() : "";
  if (query) {
    const source = searchPlatforms.find((platform) => platform.id === params.get("source"))?.id ?? defaultSearchSource;
    searchRoute.value = { query, source };
    headerQuery.value = query;
    activeNav.value = "search";
  } else {
    const navId = path.slice(1);
    headerQuery.value = "";
    activeNav.value = player.navigationItems.some((item) => item.id === navId) ? navId : "home";
  }
}
function navigate(hash) {
  if (window.location.hash !== hash) window.history.pushState(null, "", hash);
  routeHistory.value = routeHistory.value.slice(0, routeHistoryIndex.value + 1);
  if (routeHistory.value.at(-1) !== hash) routeHistory.value.push(hash);
  routeHistoryIndex.value = routeHistory.value.length - 1;
  syncRoute();
}
function goBack() {
  if (routeHistoryIndex.value > 0) window.history.back();
}
function goForward() {
  if (routeHistoryIndex.value < routeHistory.value.length - 1) window.history.forward();
}
function selectNavigation(id) {
  navigate(id === "home" ? "#/" : `#/${id}`);
}
function openSearch(query, source = defaultSearchSource) {
  const params = new URLSearchParams({ query, source });
  navigate(`#/search?${params.toString()}`);
}
onMounted(() => {
  syncRoute();
  window.addEventListener("popstate", syncRoute);
});
onBeforeUnmount(() => window.removeEventListener("popstate", syncRoute));

async function windowAction(action) {
  if (!isTauri()) return;
  const window = getCurrentWindow();
  if (action === "close") await window.close();
  if (action === "minimize") await window.minimize();
  if (action === "maximize") await window.toggleMaximize();
}

</script>

<template>
  <q-layout view="lHh Lpr lFf" class="desktop-shell">
    <q-drawer v-model="drawerOpen" show-if-above :width="224" :breakpoint="760" class="desktop-sidebar-drawer">
      <DesktopSidebar :active-id="activeNav" :items="player.navigationItems" @select="selectNavigation" @window-action="windowAction" />
    </q-drawer>
    <q-page-container class="desktop-page-container">
      <q-page class="desktop-content-page" :style-fn="pageStyle">
        <DesktopHeader
          v-model="headerQuery"
          :can-go-back="routeHistoryIndex > 0"
          :can-go-forward="routeHistoryIndex < routeHistory.length - 1"
          @back="goBack"
          @forward="goForward"
          @search="openSearch"
        />
        <HomePage v-if="activeNav === 'home'" />
        <SearchPage
          v-else-if="activeNav === 'search'"
          :query="searchRoute.query"
          :source="searchRoute.source"
          @search="openSearch"
        />
        <main v-else class="empty-content-center" aria-label="内容区域">
          {{ player.navigationItems.find((item) => item.id === activeNav)?.label }}
        </main>
      </q-page>
    </q-page-container>
    <DesktopPlayerBar v-if="player.hasCurrentTrack" :player="player" />
  </q-layout>
</template>
