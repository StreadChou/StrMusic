<script setup>
import { onBeforeUnmount, onMounted, ref, toRaw, watch } from "vue";
import { useDesktopWindow } from "./useDesktopWindow";
import { usePlayerStore } from "../../logic/playerStore";
import { defaultSearchSource, defaultSearchType, loadSearchCover, searchPlatforms } from "../../logic/searchService";
import { discoverPlaylists } from "../../logic/playlistService";
import { favoriteToPlaylist, loadFavoritePlaylists, useFavoritePlaylists } from "../../logic/favoritePlaylistStore";
import DesktopSidebar from "./components/DesktopSidebar.vue";
import DesktopHeader from "./components/DesktopHeader.vue";
import DesktopPlayerBar from "./components/DesktopPlayerBar.vue";
import HomePage from "./pages/HomePage.vue";
import SearchPage from "./pages/SearchPage.vue";
import PlaylistPage from "./pages/PlaylistPage.vue";
import PlaylistHubPage from "./pages/PlaylistHubPage.vue";
import RankingsPage from "./pages/RankingsPage.vue";
import MusicSourcesPage from "./pages/MusicSourcesPage.vue";
import SettingsPage from "./pages/SettingsPage.vue";

const player = usePlayerStore();
const { visibleFavorites } = useFavoritePlaylists();
const { native, maximized, fullscreen, windowAction } = useDesktopWindow();
const activeNav = ref("home");
const drawerOpen = ref(true);
const searchRoute = ref({ query: "", source: defaultSearchSource, searchType: defaultSearchType });
const headerQuery = ref("");
const canGoBack = ref(false);
const canGoForward = ref(false);
const pageStyle = () => ({ minHeight: 0 });
const playlist = ref(null);
const coverImage = ref(null);
const backdropCover = ref(null);
const defaultBackdrop = `${import.meta.env.BASE_URL}background.webp`;
watch(playlist, async (current, _, onCleanup) => {
  let active = true;
  onCleanup(() => { active = false; });
  coverImage.value = null;
  if (!current?.cover) {
    backdropCover.value = null;
    return;
  }
  let image = null;
  try {
    image = await loadSearchCover(current.cover);
    if (active && image) {
      const preview = new Image();
      preview.src = image;
      await preview.decode();
    }
  } catch {
    image = null;
  }
  if (active) {
    coverImage.value = image;
    backdropCover.value = image;
  }
}, { flush: "sync" });

function syncRoute() {
  const state = window.history.state;
  canGoBack.value = Boolean(state?.canGoBack);
  canGoForward.value = Boolean(state?.canGoForward);
  const [path, queryString] = window.location.hash.slice(1).split("?", 2);
  const detail = /^\/playlist\/(kw|kg|tx|wy|mg)\/(\d{1,20})$/.exec(path);
  if (detail) {
    const [, source, id] = detail;
    const saved = state?.playlist;
    playlist.value = saved?.source === source && saved.id === id ? saved : { source, id, title: "歌单详情" };
    activeNav.value = "playlist-detail";
    return;
  }
  playlist.value = null;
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
function openPlaylist(item) {
  navigate(`#/playlist/${item.source}/${item.id}`, { playlist: toRaw(item) });
}
function openFavoritePlaylist(favorite) {
  openPlaylist(favoriteToPlaylist(favorite));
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
  void loadFavoritePlaylists().catch(() => {});
  void discoverPlaylists({ source: "kw", sort: "hot", page: 1 }).catch((error) => {
    console.warn("歌单目录预加载失败", error);
  });
  syncRoute();
  window.addEventListener("popstate", syncRoute);
});
onBeforeUnmount(() => window.removeEventListener("popstate", syncRoute));

</script>

<template>
  <q-layout view="hHh lpr lFf" class="desktop-shell" :class="{ 'rounded-window': native && !maximized && !fullscreen }">
    <div class="desktop-backdrop" aria-hidden="true">
      <img :src="defaultBackdrop" alt="" />
      <Transition name="backdrop-fade">
        <div v-if="backdropCover" :key="backdropCover" class="backdrop-cover"><img :src="backdropCover" alt="" /></div>
      </Transition>
    </div>
    <div class="desktop-workspace">
      <q-drawer v-model="drawerOpen" show-if-above :behavior="native ? 'desktop' : 'default'" :width="224" :breakpoint="760" class="desktop-sidebar-drawer">
        <DesktopSidebar :active-id="activeNav" :items="player.navigationItems" :favorite-playlists="visibleFavorites" :native="native" :maximized="maximized" @select="selectNavigation" @open-playlist="openFavoritePlaylist" @window-action="windowAction" />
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
          <PlaylistHubPage v-show="activeNav === 'playlists'" @open-playlist="openPlaylist" />
          <RankingsPage v-if="activeNav === 'rankings'" />
          <MusicSourcesPage v-if="activeNav === 'music-sources'" />
          <SettingsPage v-if="activeNav === 'settings'" />
          <SearchPage
            v-if="(activeNav === 'search' || playlist) && searchRoute.query"
            v-show="activeNav === 'search'"
            :query="searchRoute.query"
            :source="searchRoute.source"
            :search-type="searchRoute.searchType"
            @search="openSearch"
            @open-playlist="openPlaylist"
          />
          <PlaylistPage v-if="playlist" :key="`${playlist.source}-${playlist.id}`" :playlist="playlist" :image="coverImage" />
          <main v-else-if="activeNav === 'search' && !searchRoute.query" class="empty-content-center">输入关键词搜索歌曲或歌单</main>
          <main v-else-if="activeNav !== 'search' && activeNav !== 'home' && activeNav !== 'playlists' && activeNav !== 'rankings' && activeNav !== 'music-sources' && activeNav !== 'settings'" class="empty-content-center" aria-label="内容区域">
            {{ player.navigationItems.find((item) => item.id === activeNav)?.label }}
          </main>
        </q-page>
      </q-page-container>
    </div>
    <DesktopPlayerBar v-if="player.queueLength > 0" :player="player" />
  </q-layout>
</template>
