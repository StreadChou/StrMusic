<script setup>
import { computed, onBeforeUnmount, onMounted, ref, toRaw, watch } from "vue";
import { favoriteToPlaylist, loadFavoritePlaylists } from "../../logic/favoritePlaylistStore";
import { usePlayerStore } from "../../logic/playerStore";
import {
  defaultSearchSource,
  defaultSearchType,
  searchPlatforms,
} from "../../logic/searchService";
import { useUserLibrary } from "../../logic/userLibraryStore";
import "./mobile.css";
import MobileNowPlayingBar from "./components/MobileNowPlayingBar.vue";
import MobileNowPlaying from "./components/MobileNowPlaying.vue";
import MobileIcon from "./components/MobileIcon.vue";
import MobileSheet from "./components/MobileSheet.vue";
import MobileTabBar from "./components/MobileTabBar.vue";
import MobileToast from "./components/MobileToast.vue";
import MobileDiscoverPage from "./pages/MobileDiscoverPage.vue";
import MobileHomePage from "./pages/MobileHomePage.vue";
import MobileLibraryPage from "./pages/MobileLibraryPage.vue";
import MobileMusicSourcesPage from "./pages/MobileMusicSourcesPage.vue";
import MobilePlaylistDetailPage from "./pages/MobilePlaylistDetailPage.vue";
import MobileProfilePage from "./pages/MobileProfilePage.vue";
import MobileRankingsPage from "./pages/MobileRankingsPage.vue";
import MobileSearchPage from "./pages/MobileSearchPage.vue";
import MobileSettingsPage from "./pages/MobileSettingsPage.vue";
import { installMobileViewportGuards } from "./mobileViewportGuards";

const player = usePlayerStore();
const userLibrary = useUserLibrary();
const nowPlayingOpen = ref(false);
const nowPlayingQueueOpen = ref(false);
const menuOpen = ref(false);
const settingsPage = ref(null);
const headerPinned = ref(false);
const lastSearch = ref({
  query: "",
  source: defaultSearchSource,
  searchType: defaultSearchType,
});
const route = ref(parseRoute());
const nowPlayingHistoryKey = "mobileNowPlaying";
let removeViewportGuards = null;

const routeKey = computed(() => {
  if (route.value.name === "playlist-detail") {
    return [
      "playlist-detail",
      route.value.kind,
      route.value.source,
      route.value.remoteId || route.value.playlistId || "",
    ].join(":");
  }
  return route.value.name;
});
watch(routeKey, () => {
  headerPinned.value = false;
  menuOpen.value = false;
});
const activeTab = computed(() => {
  switch (route.value.name) {
    case "home": return "home";
    case "playlists": return "playlists";
    case "rankings": return "rankings";
    case "playlist-detail":
      return route.value.kind === "remote" && route.value.origin !== "profile"
        ? "playlists"
        : "profile";
    case "library": return "profile";
    case "profile":
    case "settings":
    case "music-sources": return "profile";
    default: return "home";
  }
});

function parseRoute() {
  const raw = window.location.hash.slice(1) || "/";
  const [path, queryString] = raw.split("?", 2);
  const state = window.history.state || {};
  const params = new URLSearchParams(queryString || "");

  if (path === "/search") {
    const stateSearch = state.search || {};
    const sourceId = params.get("source") || stateSearch.source;
    const source = searchPlatforms.some((platform) => platform.id === sourceId)
      ? sourceId
      : defaultSearchSource;
    const query = String(params.get("query") ?? stateSearch.query ?? "").trim();
    if (!query) return { name: "home" };
    const search = {
      query,
      source,
      searchType: (params.get("type") ?? stateSearch.searchType) === "playlist"
        ? "playlist"
        : defaultSearchType,
    };
    lastSearch.value = search;
    return { name: "search", ...search };
  }

  const playlistDetail = (kind, { source = "", remoteId = "", playlistId = null } = {}) => {
    const saved = kind === "remote" ? state.playlist : null;
    const validSaved = saved?.source === source && String(saved?.id) === remoteId;
    return {
      name: "playlist-detail",
      kind,
      source,
      remoteId,
      playlistId,
      playlist: kind === "remote"
        ? (validSaved ? saved : { source, id: remoteId, title: "歌单详情", source_name: "" })
        : null,
      origin: kind === "remote" && state.playlistOrigin !== "profile"
        ? "playlists"
        : "profile",
    };
  };
  if (path === "/playlist/liked" || path === "/library/liked") {
    return playlistDetail("liked");
  }
  const localCanonical = /^\/playlist\/local\/(\d{1,20})$/.exec(path);
  if (localCanonical) {
    return playlistDetail("local", { playlistId: Number(localCanonical[1]) });
  }
  const localLegacy = /^\/library\/playlist\/(\d{1,20})$/.exec(path);
  if (localLegacy) {
    return playlistDetail("local", { playlistId: Number(localLegacy[1]) });
  }
  const remoteCanonical = /^\/playlist\/remote\/(kw|kg|tx|wy|mg)\/(\d{1,20})$/.exec(path);
  if (remoteCanonical) {
    return playlistDetail("remote", {
      source: remoteCanonical[1],
      remoteId: remoteCanonical[2],
    });
  }
  const remoteLegacy = /^\/playlist\/(kw|kg|tx|wy|mg)\/(\d{1,20})$/.exec(path);
  if (remoteLegacy) {
    return playlistDetail("remote", {
      source: remoteLegacy[1],
      remoteId: remoteLegacy[2],
    });
  }
  if (path === "/library") return { name: "library" };
  if (path === "/playlists") return { name: "playlists" };
  if (path === "/rankings") return { name: "rankings" };
  if (path === "/profile") return { name: "profile" };
  if (path === "/settings") {
    const section = params.get("section");
    const sections = ["quality", "playback", "lyrics", "platforms", "sync", "language", "update"];
    return { name: "settings", section: sections.includes(section) ? section : "" };
  }
  if (path === "/music-sources") return { name: "music-sources" };
  return { name: "home" };
}

function syncRoute() {
  route.value = parseRoute();
}

function handlePageScroll(event) {
  const target = event.target;
  if (!(target instanceof HTMLElement) || !target.classList.contains("mobile-page-scroll")) {
    return;
  }
  headerPinned.value = target.scrollTop > 8;
}

function isNowPlayingHistoryEntry() {
  return window.history.state?.[nowPlayingHistoryKey] === true;
}

function navigate(path, state = {}) {
  const hash = `#${path}`;
  if (window.location.hash === hash) {
    if (Object.keys(state).length) {
      window.history.replaceState({ ...window.history.state, ...state }, "", hash);
      route.value = parseRoute();
    }
    return;
  }
  window.history.pushState({ fromApp: true, ...state }, "", hash);
  route.value = parseRoute();
}

function goBack(fallback = "/") {
  if (window.history.state?.fromApp && window.history.length > 1) {
    window.history.back();
    return;
  }
  navigate(fallback, {});
}

function selectTab(tab) {
  if (tab === "home") navigate("/");
  else if (tab === "playlists") navigate("/playlists");
  else if (tab === "rankings") navigate("/rankings");
  else if (tab === "profile") navigate("/profile");
}

const menuItems = [
  { id: "home", icon: "home", title: "首页", description: "每日推荐与继续播放" },
  { id: "playlists", icon: "playlist", title: "歌单", description: "浏览各平台精选歌单" },
  { id: "rankings", icon: "ranking", title: "排行榜", description: "查看平台实时榜单" },
  { id: "profile", icon: "user", title: "我的", description: "喜欢、自建与收藏的歌单" },
  { id: "music-sources", icon: "source", title: "自定义音乐源", description: "管理 LX Music 音乐源" },
  { id: "settings", icon: "settings", title: "设置", description: "播放、歌词与界面选项" },
];

function selectMenu(id) {
  menuOpen.value = false;
  if (id === "home" || id === "playlists" || id === "rankings" || id === "profile") {
    selectTab(id);
  }
  else if (id === "music-sources") navigate("/music-sources");
  else if (id === "settings") navigate("/settings");
}

function submitSearch(query, source = lastSearch.value.source, searchType = lastSearch.value.searchType) {
  const normalizedQuery = String(query || "").trim();
  if (!normalizedQuery) return;
  const search = {
    query: normalizedQuery,
    source: searchPlatforms.some((platform) => platform.id === source)
      ? source
      : defaultSearchSource,
    searchType: searchType === "playlist" ? "playlist" : defaultSearchType,
  };
  lastSearch.value = search;
  if (route.value.name === "search") {
    window.history.replaceState({ ...window.history.state, search }, "", "#/search");
    route.value = parseRoute();
    return;
  }
  navigate("/search", { search });
}

function openPlaylist(playlist, origin = "playlists") {
  if (!playlist?.source || playlist?.id == null) return;
  navigate(`/playlist/remote/${playlist.source}/${playlist.id}`, {
    playlist: toRaw(playlist),
    playlistOrigin: origin,
  });
}

function openFavoritePlaylist(favorite) {
  openPlaylist(favoriteToPlaylist(favorite), "profile");
}

function openUserPlaylist(playlist) {
  const id = Number(playlist?.id);
  if (!id) return;
  navigate(`/playlist/local/${id}`, { playlistOrigin: "profile" });
}

function openLiked() {
  navigate("/playlist/liked", { playlistOrigin: "profile" });
}

function playlistBackFallback() {
  if (route.value.name !== "playlist-detail") return "/";
  if (route.value.kind === "remote" && route.value.origin !== "profile") {
    return "/playlists";
  }
  return "/profile";
}

function openNav(id) {
  if (id === "playlists") navigate("/playlists");
  else if (id === "rankings") navigate("/rankings");
  else if (id === "library") navigate("/profile");
  else if (id === "profile") navigate("/profile");
  else if (id === "music-sources") navigate("/music-sources");
  else if (id === "settings") navigate("/settings");
}

function openNowPlaying({ queue = false } = {}) {
  if (!player.hasCurrentTrack || nowPlayingOpen.value) return;
  nowPlayingQueueOpen.value = queue;
  // Android forwards the system back gesture to WebView history, so the player needs its own entry.
  window.history.pushState({
    ...(window.history.state || {}),
    [nowPlayingHistoryKey]: true,
  }, "");
  nowPlayingOpen.value = true;
}

function closeNowPlaying() {
  if (!nowPlayingOpen.value) return;
  if (isNowPlayingHistoryEntry()) {
    window.history.back();
    return;
  }
  nowPlayingOpen.value = false;
}

function handlePopState() {
  if (!nowPlayingOpen.value && route.value.section === "sync" && window.location.hash === "#/settings"
    && settingsPage.value?.backWithinSync()) {
    window.history.pushState({ fromApp: true }, "", "#/settings?section=sync");
    return;
  }
  if (!isNowPlayingHistoryEntry()) nowPlayingOpen.value = false;
  syncRoute();
}

watch(() => player.queueLength, (length) => {
  if (!length) closeNowPlaying();
});

onMounted(() => {
  document.documentElement.classList.add("mobile-ui");
  removeViewportGuards = installMobileViewportGuards();
  window.addEventListener("popstate", handlePopState);
  void userLibrary.loadUserLibrary().catch(() => {});
  void loadFavoritePlaylists().catch(() => {});
  if (!window.location.hash) {
    window.history.replaceState({ fromApp: false }, "", "#/");
  }
  if (isNowPlayingHistoryEntry()) {
    window.history.replaceState({
      ...window.history.state,
      [nowPlayingHistoryKey]: false,
    }, "");
  }
});

onBeforeUnmount(() => {
  removeViewportGuards?.();
  document.documentElement.classList.remove("mobile-ui");
  window.removeEventListener("popstate", handlePopState);
  if (isNowPlayingHistoryEntry()) {
    window.history.replaceState({
      ...window.history.state,
      [nowPlayingHistoryKey]: false,
    }, "");
  }
});
</script>

<template>
  <div
    :class="[
      'mobile-shell',
      {
        'is-header-pinned': headerPinned,
        'has-now-playing': !nowPlayingOpen && player.hasCurrentTrack,
      },
    ]"
  >
    <div class="mobile-page-host" @scroll.capture.passive="handlePageScroll">
      <Transition name="m-route" mode="out-in">
        <MobileHomePage
          v-if="route.name === 'home'"
          key="home"
          @search="submitSearch"
          @open-menu="menuOpen = true"
          @open-profile="navigate('/profile')"
          @open-playlist="openPlaylist"
          @open-user-playlist="openUserPlaylist"
          @open-liked="openLiked"
          @open-nav="openNav"
        />
        <MobileDiscoverPage
          v-else-if="route.name === 'playlists'"
          key="playlists"
          @search="submitSearch"
          @open-menu="menuOpen = true"
          @open-profile="navigate('/profile')"
          @open-playlist="openPlaylist"
        />
        <MobileRankingsPage
          v-else-if="route.name === 'rankings'"
          key="rankings"
          @search="submitSearch"
          @open-menu="menuOpen = true"
          @open-profile="navigate('/profile')"
        />
        <MobileSearchPage
          v-else-if="route.name === 'search'"
          key="search"
          :query="route.query"
          :source="route.source"
          :search-type="route.searchType"
          @search="submitSearch"
          @back="goBack('/')"
          @open-playlist="openPlaylist"
        />
        <MobileLibraryPage
          v-else-if="route.name === 'library'"
          key="library"
          @search="submitSearch"
          @open-discover="navigate('/playlists')"
          @open-menu="menuOpen = true"
          @open-profile="navigate('/profile')"
          @open-liked="openLiked"
          @open-playlist="openUserPlaylist"
          @open-favorite-playlist="openFavoritePlaylist"
        />
        <MobileProfilePage
          v-else-if="route.name === 'profile'"
          key="profile"
          @open-menu="menuOpen = true"
          @search="submitSearch"
          @open-playlist="openUserPlaylist"
          @open-favorite-playlist="openFavoritePlaylist"
          @open-discover="navigate('/playlists')"
        />
        <MobilePlaylistDetailPage
          v-else-if="route.name === 'playlist-detail'"
          :key="routeKey"
          :kind="route.kind"
          :source="route.source || ''"
          :remote-id="route.remoteId || ''"
          :playlist-id="route.playlistId || null"
          :initial-playlist="route.playlist"
          @back="goBack(playlistBackFallback())"
          @open-local-playlist="openUserPlaylist"
          @discover="navigate('/playlists')"
          @deleted="navigate('/profile')"
        />
        <MobileSettingsPage
          v-else-if="route.name === 'settings'"
          key="settings"
          ref="settingsPage"
          :section="route.section"
          @back="goBack(route.section ? '/settings' : '/profile')"
          @open-section="navigate(`/settings?section=${$event}`)"
          @open-sources="navigate('/music-sources')"
        />
        <MobileMusicSourcesPage
          v-else-if="route.name === 'music-sources'"
          key="music-sources"
          @back="goBack('/profile')"
        />
      </Transition>
    </div>

    <MobileSheet
      :open="menuOpen"
      title="导航"
      kicker="STRMUSIC / MENU"
      subtitle="快速前往首页、歌单、榜单与应用设置。"
      compact
      @close="menuOpen = false"
    >
      <nav class="mobile-nav-menu" aria-label="快捷导航">
        <button
          v-for="item in menuItems"
          :key="item.id"
          type="button"
          class="mobile-nav-menu-item"
          @click="selectMenu(item.id)"
        >
          <span class="mobile-nav-menu-icon"><MobileIcon :name="item.icon" /></span>
          <span>
            <strong>{{ item.title }}</strong>
            <small>{{ item.description }}</small>
          </span>
          <MobileIcon name="forward" />
        </button>
      </nav>
    </MobileSheet>

    <MobileNowPlayingBar
      v-if="!nowPlayingOpen && player.hasCurrentTrack"
      :track="player.currentTrack"
      :playing="player.isPlaying"
      :loading="player.isLoading"
      :error="player.error"
      :position-seconds="player.positionSeconds"
      :duration-seconds="player.durationSeconds"
      :has-previous="player.hasPrevious"
      :has-next="player.hasNext"
      @open="openNowPlaying()"
      @toggle-play="player.togglePlay"
      @previous="player.previous"
      @next="player.next"
      @queue="openNowPlaying({ queue: true })"
    />
    <MobileTabBar v-if="!nowPlayingOpen" :active="activeTab" @select="selectTab" />
    <Transition name="now-playing-mobile">
      <MobileNowPlaying
        v-if="nowPlayingOpen"
        :player="player"
        :start-with-queue="nowPlayingQueueOpen"
        @close="closeNowPlaying"
      />
    </Transition>
    <MobileToast />
  </div>
</template>

<style scoped>
.mobile-nav-menu {
  display: grid;
  gap: 5px;
}

.mobile-nav-menu-item {
  display: flex;
  min-height: 52px;
  align-items: center;
  gap: 11px;
  padding: 7px 10px;
  border: 0;
  border-radius: 14px;
  background: transparent;
  color: inherit;
  font: inherit;
  text-align: left;
  cursor: pointer;
}

.mobile-nav-menu-item:active {
  background: rgba(255, 255, 255, .055);
}

.mobile-nav-menu-icon {
  display: grid;
  width: 34px;
  height: 34px;
  flex: 0 0 34px;
  place-items: center;
  border-radius: 10px;
  background: rgba(255, 255, 255, .055);
  color: #d7d5d2;
}

.mobile-nav-menu-icon .mobile-icon {
  width: 17px;
  height: 17px;
}

.mobile-nav-menu-item > span:nth-child(2) {
  display: grid;
  min-width: 0;
  flex: 1;
  gap: 2px;
}

.mobile-nav-menu-item strong {
  color: var(--m-text);
  font-size: 12px;
  font-weight: 620;
}

.mobile-nav-menu-item small {
  overflow: hidden;
  color: var(--m-faint);
  font-size: 9px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mobile-nav-menu-item > .mobile-icon {
  width: 15px;
  height: 15px;
  color: #5f606b;
}

.now-playing-mobile-enter-active,
.now-playing-mobile-leave-active {
  transition: opacity 220ms ease;
}

.now-playing-mobile-enter-from,
.now-playing-mobile-leave-to {
  opacity: 0;
}

@media (prefers-reduced-motion: reduce) {
  .now-playing-mobile-enter-active,
  .now-playing-mobile-leave-active {
    transition: none;
  }
}
</style>
