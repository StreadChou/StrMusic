<script setup>
import DesktopIcon from "./DesktopIcon.vue";
import SearchCover from "./SearchCover.vue";

const appLogo = `${import.meta.env.BASE_URL}logo.png`;

defineProps({
  activeId: { type: String, required: true },
  items: { type: Array, required: true },
  favoritePlaylists: { type: Array, default: () => [] },
  native: Boolean,
  maximized: Boolean,
});
const emit = defineEmits(["select", "open-playlist", "window-action"]);
</script>

<template>
  <aside class="desktop-sidebar">
    <div class="sidebar-windowbar" data-tauri-drag-region>
      <div v-if="native" class="window-controls" data-tauri-drag-region>
        <button class="window-control close" type="button" aria-label="关闭窗口，后台运行" title="关闭窗口，后台运行" @click="emit('window-action', 'close')"></button>
        <button class="window-control minimize" type="button" aria-label="最小化窗口" title="最小化窗口" @click="emit('window-action', 'minimize')"></button>
        <button class="window-control maximize" type="button" :aria-label="maximized ? '还原窗口' : '最大化窗口'" :title="maximized ? '还原窗口' : '最大化窗口'" @click="emit('window-action', 'maximize')"></button>
      </div>
      <img class="sidebar-brand-logo" :src="appLogo" alt="" data-tauri-drag-region />
      <span class="sidebar-window-title" data-tauri-drag-region>StrMusic</span>
    </div>
    <q-list class="sidebar-nav">
      <q-item v-for="item in items" :key="item.id" clickable :class="['sidebar-nav-item', { 'sidebar-nav-item--active': activeId === item.id }]" @click="emit('select', item.id)">
        <q-item-section avatar class="sidebar-nav-icon"><DesktopIcon :name="item.icon" /></q-item-section>
        <q-item-section><q-item-label>{{ item.label }}</q-item-label></q-item-section>
      </q-item>
    </q-list>
    <div class="sidebar-divider"></div>
    <div class="sidebar-playlist-scroll">
      <section class="sidebar-playlist-section" aria-label="我的歌单">
        <div class="sidebar-playlists"><span>我的歌单</span><button type="button" aria-label="新建歌单">＋</button></div>
        <p class="sidebar-playlist-empty">还没有创建歌单</p>
      </section>
      <section class="sidebar-playlist-section sidebar-favorite-section" aria-label="收藏的歌单">
        <div class="sidebar-playlists"><span>收藏的歌单</span><button type="button" disabled aria-label="查看全部收藏歌单" title="全部功能暂未实现">全部</button></div>
        <p v-if="!favoritePlaylists.length" class="sidebar-playlist-empty">还没有收藏歌单</p>
        <button v-for="favorite in favoritePlaylists" :key="`${favorite.providerId}-${favorite.remoteId}`" type="button" class="sidebar-favorite-item" :title="favorite.title" @click="emit('open-playlist', favorite)">
          <SearchCover :cover="favorite.cover" />
          <span class="sidebar-favorite-text">
            <strong>{{ favorite.title }}</strong>
            <small>{{ favorite.songCount || 0 }} 首歌曲</small>
          </span>
        </button>
      </section>
    </div>
  </aside>
</template>
