<script setup>
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { usePlayerStore } from "../../logic/playerStore";
import { usePageScroll } from "../shared/usePageScroll";
import { useNavigation } from "../../logic/navigation";
import { primaryNavigation, toolsNavigation, routeHash } from "../../logic/routes";
import "./mobile.css";
import MobileNowPlayingBar from "./components/MobileNowPlayingBar.vue";
import MobileNowPlaying from "./components/MobileNowPlaying.vue";
import MobileIcon from "./components/MobileIcon.vue";
import MobileSheet from "./components/MobileSheet.vue";
import MobileTabBar from "./components/MobileTabBar.vue";
import MobileToast from "./components/MobileToast.vue";
import MobileDiscoverPage from "./pages/MobileDiscoverPage.vue";
import MobileHomePage from "./pages/MobileHomePage.vue";
import MobilePlaylistDetailPage from "./pages/MobilePlaylistDetailPage.vue";
import MobileProfilePage from "./pages/MobileProfilePage.vue";
import MobileRankingsPage from "./pages/MobileRankingsPage.vue";
import MobileSearchPage from "./pages/MobileSearchPage.vue";
import MobileSettingsPage from "./pages/MobileSettingsPage.vue";
import { installMobileViewportGuards } from "./mobileViewportGuards";

const player = usePlayerStore();
const {
  route, activeNav, activeTab, navigate, selectTab, openSearch, openPlaylist, openUserPlaylist, openLiked,
  openFavoritePlaylist, openLibrary, openSettings, afterDelete, goBack, setSettingsBackHandler,
  nowPlayingOpen, nowPlayingQueueOpen, openNowPlaying, closeNowPlaying,
} = useNavigation();
const pageHost = ref(null);
usePageScroll(pageHost, route);
const menuItems = [...primaryNavigation, ...toolsNavigation];
const menuOpen = ref(false);
const settingsPage = ref(null);
const headerPinned = ref(false);
let removeViewportGuards;

watch(() => route.value.name, () => {
  menuOpen.value = false;
});

watch(() => route.value.name, () => {
  const page = pageHost.value?.querySelector(".mobile-page-scroll");
  headerPinned.value = page?.scrollTop > 8;
}, { flush: "post" });

function selectMenu(id) {
  menuOpen.value = false;
  selectTab(id);
}

function handlePageScroll(event) {
  const target = event.target;
  if (!(target instanceof HTMLElement) || !target.classList.contains("mobile-page-scroll")) {
    return;
  }
  headerPinned.value = target.scrollTop > 8;
}

onMounted(() => {
  document.documentElement.classList.add("mobile-ui");
  removeViewportGuards = installMobileViewportGuards();
  setSettingsBackHandler(() => settingsPage.value?.backWithinSection());
});

onBeforeUnmount(() => {
  setSettingsBackHandler(null);
  removeViewportGuards?.();
  document.documentElement.classList.remove("mobile-ui");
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
    <div ref="pageHost" class="mobile-page-host" :inert="nowPlayingOpen" @scroll.capture.passive="handlePageScroll">
      <KeepAlive :include="['MobileHomePage', 'MobileDiscoverPage', 'MobileRankingsPage', 'MobileSearchPage', 'MobileProfilePage']">
        <MobileHomePage
          v-if="route.name === 'home'"
          key="home"
          @search="openSearch"
          @open-menu="menuOpen = true"
          @open-profile="selectTab('library')"
          @open-playlist="openPlaylist"
          @open-user-playlist="openUserPlaylist"
          @open-liked="openLiked"
          @open-nav="navigate"
        />
        <MobileDiscoverPage
          v-else-if="route.name === 'playlists'"
          key="playlists"
          :route="route"
          @search="openSearch"
          @open-menu="menuOpen = true"
          @open-profile="selectTab('library')"
          @open-playlist="openPlaylist"
        />
        <MobileRankingsPage
          v-else-if="route.name === 'rankings'"
          key="rankings"
          :route="route"
          @search="openSearch"
          @open-menu="menuOpen = true"
          @open-profile="selectTab('library')"
        />
        <MobileSearchPage
          v-else-if="route.name === 'search'"
          key="search"
          :route="route"
          @search="openSearch"
          @back="goBack"
          @open-playlist="openPlaylist"
        />
        <MobileProfilePage
          v-else-if="route.name === 'library'"
          key="library"
          :section="route.section"
          @open-section="openLibrary"
          @open-liked="openLiked"
          @open-menu="menuOpen = true"
          @search="openSearch"
          @open-playlist="openUserPlaylist"
          @open-favorite-playlist="openFavoritePlaylist"
          @open-discover="navigate('playlists')"
        />
        <MobilePlaylistDetailPage
          v-else-if="route.name === 'playlist-detail'"
          :key="routeHash(route)"
          :kind="route.kind"
          :source="route.source || ''"
          :remote-id="route.remoteId || ''"
          :playlist-id="route.playlistId || null"
          :initial-playlist="route.playlist"
          @back="goBack"
          @open-local-playlist="openUserPlaylist"
          @discover="navigate('playlists')"
          @deleted="afterDelete"
        />
        <MobileSettingsPage
          v-else-if="route.name === 'settings'"
          key="settings"
          ref="settingsPage"
          :section="route.section"
          @back="goBack"
          @open-section="openSettings"
        />
      </KeepAlive>
    </div>

    <MobileSheet
      :open="menuOpen"
      title="导航"
      compact
      @close="menuOpen = false"
    >
      <nav class="mobile-nav-menu" aria-label="快捷导航">
        <button
          v-for="item in menuItems"
          :key="item.id"
          type="button"
          class="mobile-nav-menu-item"
          :aria-current="item.id === activeNav ? 'page' : undefined"
          @click="selectMenu(item.id)"
        >
          <span class="mobile-nav-menu-icon"><MobileIcon :name="item.icon" /></span>
          <strong>{{ item.label }}</strong>
          <MobileIcon :name="item.id === activeNav ? 'check' : 'forward'" />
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

.mobile-nav-menu-item strong {
  flex: 1;
  font-size: 15px;
  font-weight: 550;
}
.mobile-nav-menu-item > .mobile-icon { width: 17px; color: var(--m-muted); }
.mobile-nav-menu-item[aria-current],
.mobile-nav-menu-item[aria-current] .mobile-icon { color: var(--m-red); }
.mobile-nav-menu-item:nth-child(5) { border-top: 1px solid var(--m-line); border-radius: 0; padding-top: 12px; }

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
