<script setup>
import { computed, nextTick, onMounted, ref, watch } from "vue";
import { useDesktopWindow } from "./useDesktopWindow";
import { usePlayerStore } from "../../logic/playerStore";
import { useStatusBarLyrics } from "../../logic/useStatusBarLyrics";
import { usePageScroll } from "../shared/usePageScroll";
import { useNavigation } from "../../logic/navigation";
import { loadSearchCover } from "../../logic/searchService";
import { discoverPlaylists } from "../../logic/playlistService";
import { useFavoritePlaylists } from "../../logic/favoritePlaylistStore";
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
  error: userLibraryError,
} = userLibrary;
const { native, maximized, fullscreen, windowAction } = useDesktopWindow();
const {
  route, activeNav, navigate, selectTab, canGoBack, canGoForward, goBack, goForward,
  openSearch, openPlaylist, openFavoritePlaylist, openLiked, openUserPlaylist,
  openLibrary, afterDelete, openSettings, nowPlayingOpen, openNowPlaying, closeNowPlaying,
} = useNavigation();
const pageHost = ref(null);
usePageScroll(pageHost, route);
const drawerOpen = ref(true);
const headerQuery = ref("");
const header = ref(null);
const pageStyle = () => ({ minHeight: 0 });
const playlist = computed(() => route.value.playlist);
const playlistId = computed(() => route.value.kind === "liked" ? likedPlaylist.value?.id : route.value.playlistId);
const coverImage = ref(null);
const backdropCover = ref(null);
const defaultBackdrop = `${import.meta.env.BASE_URL}background.webp`;
const createOpen = ref(false);
const createBusy = ref(false);
const createError = ref("");
const nowPlayingReady = ref(nowPlayingOpen.value);
let nowPlayingReturnFocus = null;
const activeUserPlaylist = computed(() => {
  if (route.value.kind === "liked") return likedPlaylist.value;
  if (route.value.kind === "local") {
    return userLibrary.getCachedUserPlaylist(playlistId.value);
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
}, { immediate: true });

watch(() => route.value.query, query => {
  if (query === undefined) return;
  headerQuery.value = query;
  if (!query) nextTick(() => header.value?.focusSearch());
}, { immediate: true });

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
watch(nowPlayingOpen, open => {
  if (open) nowPlayingReturnFocus = document.activeElement;
});
function restoreNowPlayingFocus() {
  nowPlayingReady.value = false;
  if (nowPlayingReturnFocus?.isConnected) nowPlayingReturnFocus.focus({ preventScroll: true });
  nowPlayingReturnFocus = null;
}
onMounted(() => {
  void discoverPlaylists().catch(() => {});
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
    <div ref="pageHost" class="desktop-workspace" :inert="nowPlayingOpen">
      <q-drawer v-model="drawerOpen" show-if-above behavior="desktop" :width="210" :breakpoint="760" class="desktop-sidebar-drawer">
        <DesktopSidebar
          :active-id="activeNav"
          :route="route"
          :liked-playlist="likedPlaylist"
          :user-playlists="userPlaylists"
          :favorite-playlists="visibleFavorites"
          :native="native"
          :maximized="maximized"
          @select="selectTab"
          @open-library="openLibrary"
          @open-playlist="openFavoritePlaylist"
          @open-liked="openLiked"
          @open-user-playlist="openUserPlaylist"
          @create-user-playlist="openCreatePlaylist"
          @window-action="windowAction"
        />
      </q-drawer>
      <q-page-container class="desktop-page-container">
        <q-page class="desktop-content-page" :style-fn="pageStyle">
          <DesktopHeader
            ref="header"
            v-model="headerQuery"
            :can-go-back="canGoBack || route.name === 'playlist-detail' || Boolean(route.section && route.name === 'settings')"
            :can-go-forward="canGoForward"
            :native="native"
            :maximized="maximized"
            @back="goBack"
            @forward="goForward"
            @search="openSearch"
            @window-action="windowAction"
          />
          <KeepAlive>
            <HomePage v-if="route.name === 'home'" @open-playlist="openPlaylist" @open-nav="navigate" @open-liked="openLiked" />
            <UserLibraryPage
              v-else-if="route.name === 'library'"
              :section="route.section"
              @open-section="openLibrary"
              @open-liked="openLiked"
              @open-playlist="openUserPlaylist"
              @open-favorite-playlist="openFavoritePlaylist"
              @create-playlist="openCreatePlaylist"
              @open-discover="navigate('playlists')"
            />
            <PlaylistHubPage v-else-if="route.name === 'playlists'" :route="route" @open-playlist="openPlaylist" />
            <RankingsPage v-else-if="route.name === 'rankings'" :route="route" />
            <SearchPage v-else-if="route.name === 'search'" :route="route" @search="openSearch" @open-playlist="openPlaylist" />
          </KeepAlive>
          <SettingsPage v-if="route.name === 'settings'" :section="route.section" @open-section="openSettings" />
          <PlaylistPage v-else-if="playlist" :key="playlist.source + playlist.id" :playlist="playlist" :image="coverImage" @open-user-playlist="openUserPlaylist" />
          <UserPlaylistPage
            v-else-if="playlistId"
            :key="playlistId"
            :playlist-id="playlistId"
            :liked="route.kind === 'liked'"
            @search="openSearch()"
            @deleted="afterDelete"
          />
          <main v-else-if="route.kind === 'liked'" class="empty-content-center" role="status">
            <template v-if="userLibraryError">
              <span>{{ userLibraryError }}</span>
              <button type="button" @click="userLibrary.loadUserLibrary({ force: true }).catch(() => {})">重试</button>
            </template>
            <span v-else-if="userLibraryLoading">正在读取我喜欢的音乐…</span>
            <span v-else>请在应用中打开我喜欢的音乐。</span>
          </main>
        </q-page>
      </q-page-container>
    </div>
    <DesktopPlayerBar
      v-if="player.hasCurrentTrack"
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
