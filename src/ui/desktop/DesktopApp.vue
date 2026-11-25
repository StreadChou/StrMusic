<script setup>
import { onBeforeUnmount, onMounted, ref } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { usePlayerStore } from "../../logic/playerStore";
import { defaultSearchSource, defaultSearchType, searchPlatforms } from "../../logic/searchService";
import DesktopSidebar from "./components/DesktopSidebar.vue";
import DesktopHeader from "./components/DesktopHeader.vue";
import DesktopPlayerBar from "./components/DesktopPlayerBar.vue";
import HomePage from "./pages/HomePage.vue";
import SearchPage from "./pages/SearchPage.vue";

const player = usePlayerStore();
const activeNav = ref("home");
const drawerOpen = ref(true);
const searchRoute = ref({ query: "", source: defaultSearchSource, searchType: defaultSearchType });
const headerQuery = ref("");
const canGoBack = ref(false);
const canGoForward = ref(false);
const pageStyle = () => ({ minHeight: 0 });

function syncRoute() {
  const state = window.history.state;
  canGoBack.value = Boolean(state?.canGoBack);
  canGoForward.value = Boolean(state?.canGoForward);
  const [path, queryString] = window.location.hash.slice(1).split("?", 2);
  if (path === "/search") {
    const params = new URLSearchParams(queryString);
    const saved = state?.search;
    const query = params.get("query")?.trim() ?? saved?.query ?? "";
    const sourceId = params.get("source") ?? saved?.source;
    const source = searchPlatforms.find((platform) => platform.id === sourceId)?.id ?? defaultSearchSource;
    const searchType = (params.get("type") ?? saved?.searchType) === "playlist" ? "playlist" : defaultSearchType;
    const search = { query, source, searchType };
    if (queryString !== undefined) window.history.replaceState({ ...state, search }, "", "#/search");
    searchRoute.value = search;
    headerQuery.value = search.query;
    activeNav.value = "search";
  } else {
    const navId = path.slice(1);
    activeNav.value = player.navigationItems.some((item) => item.id === navId) ? navId : "home";
  }
}
function navigate(hash, state = {}) {
  if ((window.location.hash || "#/") === hash) return;
  window.history.replaceState({ ...window.history.state, canGoForward: true }, "");
  window.history.pushState({ ...state, canGoBack: true }, "", hash);
  syncRoute();
}
function goBack() {
  if (canGoBack.value) window.history.back();
}
function goForward() {
  if (canGoForward.value) window.history.forward();
}
function selectNavigation(id) {
  navigate(id === "home" ? "#/" : `#/${id}`);
}
function openSearch(query, source = searchRoute.value.source || defaultSearchSource, searchType = searchRoute.value.searchType || defaultSearchType) {
  const search = { query, source, searchType };
  if (activeNav.value === "search") {
    window.history.replaceState({ ...window.history.state, search }, "");
    searchRoute.value = search;
    headerQuery.value = query;
  } else {
    navigate("#/search", { search });
  }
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
          :can-go-back="canGoBack"
          :can-go-forward="canGoForward"
          @back="goBack"
          @forward="goForward"
          @search="openSearch"
        />
        <HomePage v-if="activeNav === 'home'" />
        <SearchPage
          v-else-if="activeNav === 'search' && searchRoute.query"
          :query="searchRoute.query"
          :source="searchRoute.source"
          :search-type="searchRoute.searchType"
          @search="openSearch"
        />
        <main v-else-if="activeNav === 'search'" class="empty-content-center">输入关键词搜索歌曲或歌单</main>
        <main v-else class="empty-content-center" aria-label="内容区域">
          {{ player.navigationItems.find((item) => item.id === activeNav)?.label }}
        </main>
      </q-page>
    </q-page-container>
    <DesktopPlayerBar v-if="player.hasCurrentTrack" :player="player" />
  </q-layout>
</template>
