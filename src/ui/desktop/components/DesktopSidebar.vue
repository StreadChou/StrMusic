<script setup>
import { primaryNavigation, toolsNavigation } from "../../../logic/routes";
import DesktopIcon from "./DesktopIcon.vue";
import SearchCover from "./SearchCover.vue";
import UserPlaylistCover from "./UserPlaylistCover.vue";

const appLogo = `${import.meta.env.BASE_URL}logo.png`;

defineProps({
  activeId: { type: String, required: true },
  route: { type: Object, required: true },
  likedPlaylist: { type: Object, default: null },
  userPlaylists: { type: Array, default: () => [] },
  favoritePlaylists: { type: Array, default: () => [] },
  native: Boolean,
  maximized: Boolean,
});
const emit = defineEmits([
  "select",
  "open-library",
  "open-playlist",
  "open-liked",
  "open-user-playlist",
  "create-user-playlist",
  "window-action",
]);
</script>

<template>
  <aside class="desktop-sidebar">
    <div class="sidebar-windowbar" data-tauri-drag-region>
      <div v-if="native" class="window-controls sidebar-window-controls" data-tauri-drag-region>
        <button class="window-control close" type="button" aria-label="关闭窗口，后台运行" title="关闭窗口，后台运行" @click="emit('window-action', 'close')"></button>
        <button class="window-control minimize" type="button" aria-label="最小化窗口" title="最小化窗口" @click="emit('window-action', 'minimize')"></button>
        <button class="window-control maximize" type="button" :aria-label="maximized ? '还原窗口' : '最大化窗口'" :title="maximized ? '还原窗口' : '最大化窗口'" @click="emit('window-action', 'maximize')"></button>
      </div>
      <img class="sidebar-brand-logo" :src="appLogo" alt="" data-tauri-drag-region />
      <span class="sidebar-window-title" data-tauri-drag-region>StrMusic</span>
    </div>
    <q-list class="sidebar-nav" aria-label="主导航">
      <q-item v-for="item in primaryNavigation" :key="item.id" clickable :aria-current="activeId === item.id ? 'page' : undefined" :class="['sidebar-nav-item', { 'sidebar-nav-item--active': activeId === item.id }]" @click="emit('select', item.id)">
        <q-item-section avatar class="sidebar-nav-icon"><DesktopIcon :name="item.icon" /></q-item-section>
        <q-item-section><q-item-label>{{ item.label }}</q-item-label></q-item-section>
      </q-item>
    </q-list>
    <div class="sidebar-divider"></div>
    <div class="sidebar-playlist-scroll">
      <section class="sidebar-playlist-section" aria-label="我的歌单">
        <div class="sidebar-playlists"><button type="button" @click="emit('open-library', 'playlists')">我的歌单 <DesktopIcon name="forward" /></button><button type="button" aria-label="新建歌单" title="新建歌单" @click="emit('create-user-playlist')"><DesktopIcon name="plus" /></button></div>
        <button v-if="likedPlaylist" type="button" class="sidebar-favorite-item sidebar-liked-item" :aria-current="route.kind === 'liked' ? 'page' : undefined" title="我喜欢的音乐" @click="emit('open-liked')">
          <UserPlaylistCover :playlist="likedPlaylist" />
          <span class="sidebar-favorite-text">
            <strong>我喜欢的音乐</strong>
            <small>{{ likedPlaylist.trackCount || 0 }} 首歌曲</small>
          </span>
        </button>
        <button v-for="playlist in userPlaylists" :key="playlist.id" type="button" class="sidebar-favorite-item" :aria-current="route.playlistId === playlist.id ? 'page' : undefined" :title="playlist.title" @click="emit('open-user-playlist', playlist)">
          <UserPlaylistCover :playlist="playlist" />
          <span class="sidebar-favorite-text">
            <strong>{{ playlist.title }}</strong>
            <small>{{ playlist.trackCount || 0 }} 首歌曲</small>
          </span>
        </button>
        <p v-if="!userPlaylists.length" class="sidebar-playlist-empty sidebar-local-playlist-empty">还没有自建歌单</p>
      </section>
      <section class="sidebar-playlist-section sidebar-favorite-section" aria-label="收藏的歌单">
        <div class="sidebar-playlists"><button type="button" aria-label="查看全部收藏歌单" @click="emit('open-library', 'favorites')">收藏的歌单 <DesktopIcon name="forward" /></button></div>
        <p v-if="!favoritePlaylists.length" class="sidebar-playlist-empty">还没有收藏歌单</p>
        <button v-for="favorite in favoritePlaylists" :key="`${favorite.providerId}-${favorite.remoteId}`" type="button" class="sidebar-favorite-item" :aria-current="route.source === favorite.providerId && route.remoteId === String(favorite.remoteId) ? 'page' : undefined" :title="favorite.title" @click="emit('open-playlist', favorite)">
          <SearchCover :cover="favorite.cover" />
          <span class="sidebar-favorite-text">
            <strong>{{ favorite.title }}</strong>
            <small>{{ favorite.songCount || 0 }} 首歌曲</small>
          </span>
        </button>
      </section>
    </div>
    <nav class="sidebar-tools" aria-label="应用工具">
      <button v-for="item in toolsNavigation" :key="item.id" type="button" :aria-current="activeId === item.id ? 'page' : undefined" @click="emit('select', item.id)">
        <DesktopIcon :name="item.icon" />{{ item.label }}
      </button>
    </nav>
  </aside>
</template>
