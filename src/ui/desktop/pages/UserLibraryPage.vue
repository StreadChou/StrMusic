<script setup>
import { computed } from "vue";
import { useFavoritePlaylists } from "../../../logic/favoritePlaylistStore";
import { useUserLibrary } from "../../../logic/userLibraryStore";
import { usePlayerStore } from "../../../logic/playerStore";
import { librarySections } from "../../../logic/routes";
import DesktopIcon from "../components/DesktopIcon.vue";
import SearchCover from "../components/SearchCover.vue";
import TrackTable from "../components/TrackTable.vue";
import UserPlaylistCover from "../components/UserPlaylistCover.vue";

const props = defineProps({ section: { type: String, required: true } });
const emit = defineEmits([
  "open-section", "open-liked", "open-playlist", "open-favorite-playlist", "create-playlist", "open-discover",
]);
const player = usePlayerStore();
const library = useUserLibrary();
const favorites = useFavoritePlaylists();
const { likedTracks, playlists } = library;
const showingFavorites = computed(() => props.section === "favorites");
const store = computed(() => showingFavorites.value ? favorites : library);
const lists = computed(() => showingFavorites.value ? favorites.favorites.value : playlists.value);
const emptyTitle = { liked: "还没有喜欢的歌曲", playlists: "还没有自建歌单", favorites: "还没有收藏的歌单" };

function retry() {
  const reload = showingFavorites.value ? favorites.loadFavoritePlaylists : library.loadUserLibrary;
  void reload({ force: true }).catch(() => {});
}
</script>

<template>
  <main class="library-page" aria-label="我的音乐">
    <header>
      <h1 class="page-heading">我的音乐</h1>
      <button v-if="section === 'playlists' && playlists.length" type="button" class="action" @click="emit('create-playlist')">
        <DesktopIcon name="plus" />新建歌单
      </button>
    </header>
    <nav aria-label="我的内容">
      <button v-for="tab in librarySections" :key="tab.id" type="button"
        :aria-current="section === tab.id ? 'page' : undefined" @click="emit('open-section', tab.id)">
        {{ tab.label }}
      </button>
    </nav>
    <div v-if="store.error.value" class="state" role="alert">
      <span>{{ store.error.value }}</span>
      <button class="secondary" type="button" @click="retry">重试</button>
    </div>
    <div v-else-if="!store.loaded.value" class="state" role="status">正在读取音乐库…</div>
    <template v-else-if="section === 'liked' && likedTracks.length">
      <div class="actions">
        <button type="button" class="action" @click="player.setQueue(likedTracks, { index: 0, autoplay: true })">
          <DesktopIcon name="play" />播放全部
        </button>
        <button type="button" class="secondary" @click="emit('open-liked')">歌单详情 <DesktopIcon name="forward" /></button>
        <span>{{ likedTracks.length }} 首歌曲</span>
      </div>
      <TrackTable :rows="likedTracks" aria-label="我喜欢的音乐" />
    </template>
    <section v-else-if="section !== 'liked' && lists.length" :key="section" data-page-scroll class="playlist-grid">
      <button v-for="item in lists" :key="showingFavorites ? `${item.providerId}:${item.remoteId}` : item.id"
        type="button" class="playlist-card" @click="emit(showingFavorites ? 'open-favorite-playlist' : 'open-playlist', item)">
        <div class="playlist-card-cover">
          <SearchCover v-if="showingFavorites" :cover="item.cover" fill />
          <UserPlaylistCover v-else :playlist="item" fill />
        </div>
        <strong :title="item.title">{{ item.title }}</strong>
        <span>{{ item.trackCount || item.songCount || 0 }} 首歌曲</span>
        <span v-if="item.description || item.author" :title="item.description || item.author">{{ item.description || item.author }}</span>
      </button>
    </section>
    <div v-else class="state">
      <DesktopIcon :name="section === 'liked' ? 'heart' : 'playlist'" />
      <strong>{{ emptyTitle[section] }}</strong>
      <button v-if="section === 'playlists'" type="button" class="secondary" @click="emit('create-playlist')">创建第一张歌单</button>
      <button v-else type="button" class="secondary" @click="emit('open-discover')">去歌单广场 <DesktopIcon name="arrow" /></button>
    </div>
  </main>
</template>

<style scoped>
.library-page {
  display: flex;
  min-height: 0;
  flex: 1;
  flex-direction: column;
  padding: 24px var(--page-edge) 28px;
}
header, nav, .actions, button:not(.playlist-card) {
  display: flex;
  align-items: center;
  gap: 8px;
}
header { justify-content: space-between; margin-bottom: 12px; }
.page-heading { margin: 0; }
nav { gap: 26px; margin-bottom: 20px; border-bottom: 1px solid var(--line); }
button { background: transparent; border: 0; cursor: pointer; color: inherit; }
nav button {
  min-height: 44px;
  padding: 0;
  font-size: 15px;
  font-weight: 560;
  color: var(--muted);
  border-bottom: 2px solid transparent;
}
nav button[aria-current] { border-color: var(--red); color: var(--text); }
nav button:hover { color: white; }
.playlist-grid { overflow: auto; padding: 4px 0 16px; }
.actions { gap: 14px; margin-bottom: 16px; }
.actions span { color: var(--muted); font-size: 13px; }
.action, .secondary { border-radius: 20px; min-height: 36px; padding: 0 16px; font-size: 13px; }
.action { background: var(--red); color: white; }
.action:hover { filter: brightness(1.1); }
.secondary { background: rgba(255,255,255,.06); }
.secondary:hover { background: rgba(255,255,255,.11); }
.action .desktop-icon, .secondary .desktop-icon { width: 16px; }
.state { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 16px; color: var(--muted); }
.state > .desktop-icon { width: 40px; height: 40px; color: var(--muted-deep); }
.state strong { font-size: 16px; color: var(--text); font-weight: 580; }
</style>
