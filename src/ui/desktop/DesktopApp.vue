<script setup>
import { computed, onBeforeUnmount, onMounted, ref, toRaw, watch } from "vue";
import { useDesktopWindow } from "./useDesktopWindow";
import { usePlayerStore } from "../../logic/playerStore";
import { useStatusBarLyrics } from "../../logic/useStatusBarLyrics";
import { defaultSearchSource, defaultSearchType, loadSearchCover, searchPlatforms } from "../../logic/searchService";
import { discoverPlaylists } from "../../logic/playlistService";
import { favoriteToPlaylist, loadFavoritePlaylists, useFavoritePlaylists } from "../../logic/favoritePlaylistStore";
import { useUserLibrary } from "../../logic/userLibraryStore";
import DesktopSidebar from "./components/DesktopSidebar.vue";
import DesktopHeader from "./components/DesktopHeader.vue";
import DesktopPlayerBar from "./components/DesktopPlayerBar.vue";
import DesktopNowPlayingDialog from "./components/DesktopNowPlayingDialog.vue";
import UserPlaylistEditDialog from "./components/UserPlaylistEditDialog.vue";
import HomePage from "./pages/HomePage.vue";
import SearchPage from "./pages/SearchPage.vue";
import PlaylistPage from "./pages/PlaylistPage.vue";
import PlaylistHubPage from "./pages/PlaylistHubPage.vue";
import RankingsPage from "./pages/RankingsPage.vue";
import MusicSourcesPage from "./pages/MusicSourcesPage.vue";
import SettingsPage from "./pages/SettingsPage.vue";
import UserLibraryPage from "./pages/UserLibraryPage.vue";
import UserPlaylistPage from "./pages/UserPlaylistPage.vue";

const player = usePlayerStore();
useStatusBarLyrics(player);
const { visibleFavorites } = useFavoritePlaylists();
const userLibrary = useUserLibrary();
const {
  likedPlaylist,
  playlists: userPlaylists,
  loading: userLibraryLoading,
  loaded: userLibraryLoaded,
  error: userLibraryError,
} = userLibrary;
const { native, maximized, fullscreen, windowAction } = useDesktopWindow();
const activeNav = ref("home");
const drawerOpen = ref(true);
const searchRoute = ref({ query: "", source: defaultSearchSource, searchType: defaultSearchType });
const headerQuery = ref("");
const canGoBack = ref(false);
const canGoForward = ref(false);
const pageStyle = () => ({ minHeight: 0 });
const playlist = ref(null);
const libraryDetail = ref(null);
const coverImage = ref(null);
const backdropCover = ref(null);
const defaultBackdrop = `${import.meta.env.BASE_URL}background.webp`;
const createOpen = ref(false);
const createBusy = ref(false);
const createError = ref("");
const nowPlayingOpen = ref(false);
const nowPlayingReady = ref(false);
let nowPlayingReturnFocus = null;
const activeUserPlaylist = computed(() => {
  if (libraryDetail.value?.kind === "liked") return likedPlaylist.value;
  if (libraryDetail.value?.kind === "custom") {
    return userLibrary.getCachedUserPlaylist(libraryDetail.value.id);
  }
  return null;
});
watch([playlist, activeUserPlaylist], async ([current, currentUser], _, onCleanup) => {
  let active = true;
  onCleanup(() => { active = false; });
  coverImage.value = null;
  if (currentUser?.customCoverData) {
    backdropCover.value = currentUser.customCoverData;
    return;
  }
  const cover = current?.cover || currentUser?.cover;
  if (!cover) {
    backdropCover.value = null;
    return;
  }
  let image = null;
  try {
    image = await loadSearchCover(cover);
    if (active && image) {
      const preview = new Image();
      preview.src = image;
      await preview.decode();
    }
  } catch {
    image = null;
  }
  if (active) {
    if (current) coverImage.value = image;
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
    libraryDetail.value = null;
    activeNav.value = "playlist-detail";
    return;
  }
  playlist.value = null;
  const likedDetail = path === "/library/liked";
  const userDetail = /^\/library\/playlist\/(\d{1,20})$/.exec(path);
  if (likedDetail) {
    libraryDetail.value = { kind: "liked" };
    activeNav.value = "library";
    return;
  }
  if (userDetail) {
    libraryDetail.value = { kind: "custom", id: Number(userDetail[1]) };
    activeNav.value = "library";
    return;
  }
  libraryDetail.value = null;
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
function openLikedPlaylist() {
  navigate("#/library/liked");
}
function openUserPlaylist(item) {
  navigate(`#/library/playlist/${Number(item.id)}`);
}
function openLibrary() {
  navigate("#/library");
}
function openCreatePlaylist() {
  createError.value = "";
  createOpen.value = true;
}
function closeCreatePlaylist() {
  if (createBusy.value) return;
  createOpen.value = false;
  createError.value = "";
}
async function submitCreatePlaylist(values) {
  createBusy.value = true;
  createError.value = "";
  try {
    const created = await userLibrary.createPlaylist(values);
    createOpen.value = false;
    window.Quasar?.Notify?.create({
      message: `已创建「${created.title}」`,
      type: "positive",
      icon: false,
      position: "top-right",
      timeout: 2400,
      progress: true,
    });
    openUserPlaylist(created);
  } catch (cause) {
    createError.value = String(cause?.message || cause || "创建歌单失败");
  } finally {
    createBusy.value = false;
  }
}
function openEmptySearch() {
  navigate("#/search");
}
function openNowPlaying() {
  if (nowPlayingOpen.value || !player.hasCurrentTrack) return;
  nowPlayingReturnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  nowPlayingReady.value = false;
  nowPlayingOpen.value = true;
}
function closeNowPlaying() {
  nowPlayingOpen.value = false;
}
function restoreNowPlayingFocus() {
  nowPlayingReady.value = false;
  if (nowPlayingReturnFocus?.isConnected) nowPlayingReturnFocus.focus({ preventScroll: true });
  nowPlayingReturnFocus = null;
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
  void userLibrary.loadUserLibrary().catch(() => {});
  void discoverPlaylists({ source: "kw", sort: "hot", page: 1 }).catch((error) => {
    console.warn("歌单目录预加载失败", error);
  });
  syncRoute();
  window.addEventListener("popstate", syncRoute);
});
onBeforeUnmount(() => window.removeEventListener("popstate", syncRoute));
watch(() => player.queueLength, (length) => {
  if (!length) closeNowPlaying();
});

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
        <DesktopSidebar
          :active-id="activeNav"
          :items="player.navigationItems"
          :liked-playlist="likedPlaylist"
          :user-playlists="userPlaylists"
          :favorite-playlists="visibleFavorites"
          :native="native"
          :maximized="maximized"
          @select="selectNavigation"
          @open-playlist="openFavoritePlaylist"
          @open-liked="openLikedPlaylist"
          @open-user-playlist="openUserPlaylist"
          @create-user-playlist="openCreatePlaylist"
          @window-action="windowAction"
        />
      </q-drawer>
      <q-page-container class="desktop-page-container">
        <q-page class="desktop-content-page" :style-fn="pageStyle">
          <DesktopHeader
            v-model="headerQuery"
            :can-go-back="canGoBack"
            :can-go-forward="canGoForward"
            :native="native"
            :maximized="maximized"
            @back="goBack"
            @forward="goForward"
            @search="openSearch"
            @window-action="windowAction"
          />
          <HomePage
            v-if="activeNav === 'home'"
            @open-playlist="openPlaylist"
            @open-nav="selectNavigation"
          />
          <UserLibraryPage
            v-if="activeNav === 'library' && !libraryDetail"
            @open-liked="openLikedPlaylist"
            @open-playlist="openUserPlaylist"
            @open-favorite-playlist="openFavoritePlaylist"
            @create-playlist="openCreatePlaylist"
          />
          <UserPlaylistPage
            v-else-if="libraryDetail?.kind === 'liked' && likedPlaylist?.id"
            :playlist-id="likedPlaylist.id"
            liked
            @search="openEmptySearch"
            @deleted="openLibrary"
          />
          <UserPlaylistPage
            v-else-if="libraryDetail?.kind === 'custom'"
            :playlist-id="libraryDetail.id"
            @search="openEmptySearch"
            @deleted="openLibrary"
          />
          <main v-else-if="libraryDetail?.kind === 'liked'" class="empty-content-center" role="status">
            <template v-if="userLibraryError">
              <span>{{ userLibraryError }}</span>
              <button type="button" @click="userLibrary.loadUserLibrary({ force: true })">重试</button>
            </template>
            <span v-else-if="userLibraryLoading">正在读取我喜欢的音乐…</span>
            <span v-else-if="!userLibraryLoaded">我喜欢的音乐需要桌面应用的本地存储支持。</span>
            <span v-else>我喜欢的音乐正在初始化，请稍后重试。</span>
          </main>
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
          <PlaylistPage v-if="playlist" :key="`${playlist.source}-${playlist.id}`" :playlist="playlist" :image="coverImage" @open-user-playlist="openUserPlaylist" />
          <main v-else-if="activeNav === 'search' && !searchRoute.query" class="empty-content-center">输入关键词搜索歌曲或歌单</main>
          <main v-else-if="activeNav !== 'search' && activeNav !== 'home' && activeNav !== 'library' && activeNav !== 'playlists' && activeNav !== 'rankings' && activeNav !== 'music-sources' && activeNav !== 'settings'" class="empty-content-center" aria-label="内容区域">
            {{ player.navigationItems.find((item) => item.id === activeNav)?.label }}
          </main>
        </q-page>
      </q-page-container>
    </div>
    <DesktopPlayerBar
      v-if="player.queueLength > 0"
      :player="player"
      :inert="nowPlayingOpen"
      :aria-hidden="nowPlayingOpen ? 'true' : undefined"
      @open-details="openNowPlaying"
    />
    <Transition
      name="now-playing-dialog"
      @before-enter="nowPlayingReady = false"
      @after-enter="nowPlayingReady = true"
      @after-leave="restoreNowPlayingFocus"
    >
      <DesktopNowPlayingDialog
        v-if="nowPlayingOpen"
        :player="player"
        :native="native"
        :maximized="maximized"
        :ready="nowPlayingReady"
        @close="closeNowPlaying"
        @window-action="windowAction"
      />
    </Transition>
    <UserPlaylistEditDialog
      :open="createOpen"
      :busy="createBusy"
      :error="createError"
      @close="closeCreatePlaylist"
      @save="submitCreatePlaylist"
    />
  </q-layout>
</template>
