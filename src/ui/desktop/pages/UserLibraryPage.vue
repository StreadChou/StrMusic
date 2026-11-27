<script setup>
import { computed, onMounted, ref } from "vue";
import { useFavoritePlaylists } from "../../../logic/favoritePlaylistStore";
import { useUserLibrary } from "../../../logic/userLibraryStore";
import DesktopIcon from "../components/DesktopIcon.vue";
import SearchCover from "../components/SearchCover.vue";
import UserPlaylistCover from "../components/UserPlaylistCover.vue";

const emit = defineEmits([
  "open-liked",
  "open-playlist",
  "open-favorite-playlist",
  "create-playlist",
]);
const titleTabs = [
  { id: "mine", label: "我的歌单" },
  { id: "favorites", label: "收藏的歌单" },
];
const activeTitleTab = ref("mine");
const orderedTitleTabs = computed(() => (
  activeTitleTab.value === "mine" ? titleTabs : [...titleTabs].reverse()
));
const activeTitleLabel = computed(
  () => titleTabs.find((tab) => tab.id === activeTitleTab.value)?.label || titleTabs[0].label,
);
const {
  likedPlaylist,
  playlists,
  loading,
  loaded,
  error,
  loadUserLibrary,
} = useUserLibrary();
const {
  favorites,
  loading: favoritesLoading,
  loaded: favoritesLoaded,
  error: favoritesError,
  loadFavoritePlaylists,
} = useFavoritePlaylists();
const myPlaylists = computed(() => [likedPlaylist.value, ...playlists.value]);

onMounted(() => {
  void loadUserLibrary().catch(() => {});
  void loadFavoritePlaylists().catch(() => {});
});

function selectTitleTab(id) {
  if (activeTitleTab.value === id) return;
  activeTitleTab.value = id;
}

function playlistKey(playlist) {
  return playlist.kind === "liked" ? "liked" : playlist.id;
}

function openMyPlaylist(playlist) {
  if (playlist.kind === "liked") {
    emit("open-liked");
    return;
  }
  emit("open-playlist", playlist);
}
</script>

<template>
  <main class="user-library-page" :aria-label="activeTitleLabel">
    <header class="user-library-heading">
      <div class="user-library-heading-copy">
        <span class="user-library-kicker">LIBRARY / PLAYLISTS</span>
        <div class="user-library-title-line">
          <h1 class="user-library-visually-hidden">{{ activeTitleLabel }}</h1>
          <TransitionGroup
            name="library-title-swap"
            tag="div"
            class="user-library-title-switcher"
            role="group"
            aria-label="歌单分类"
          >
            <button
              v-for="tab in orderedTitleTabs"
              :key="tab.id"
              type="button"
              class="user-library-title-tab"
              :class="{ 'is-active': activeTitleTab === tab.id }"
              :aria-pressed="activeTitleTab === tab.id"
              @click="selectTitleTab(tab.id)"
            >{{ tab.label }}</button>
          </TransitionGroup>
        </div>
      </div>
      <button type="button" class="user-library-create" @click="emit('create-playlist')">
        <DesktopIcon name="playlist" />创建歌单
      </button>
    </header>

    <Transition name="library-view" mode="out-in">
      <section v-if="activeTitleTab === 'mine'" key="mine" class="user-library-playlists" aria-label="我的歌单">
        <div v-if="loading && !loaded" class="user-library-state" role="status">
          <q-spinner-dots color="primary" size="30px" />
          <span>正在读取本地音乐库…</span>
        </div>
        <div v-else-if="error" class="user-library-state user-library-state-error" role="alert">
          <span>{{ error }}</span>
          <button type="button" @click="loadUserLibrary({ force: true })">重试</button>
        </div>
        <div v-else class="user-library-grid">
          <button v-for="playlist in myPlaylists" :key="playlistKey(playlist)" type="button" class="user-playlist-card" @click="openMyPlaylist(playlist)">
            <div class="user-playlist-card-cover">
              <UserPlaylistCover :playlist="playlist" fill />
            </div>
            <strong :title="playlist.title">{{ playlist.title }}</strong>
            <span>{{ playlist.trackCount }} 首歌曲</span>
            <small v-if="playlist.description" :title="playlist.description">{{ playlist.description }}</small>
          </button>
        </div>
      </section>

      <section v-else key="favorites" class="user-library-playlists" aria-label="收藏的歌单">
        <div v-if="favoritesLoading && !favoritesLoaded" class="user-library-state" role="status">
          <q-spinner-dots color="primary" size="30px" />
          <span>正在读取收藏歌单…</span>
        </div>
        <div v-else-if="favoritesError" class="user-library-state user-library-state-error" role="alert">
          <span>{{ favoritesError }}</span>
          <button type="button" @click="loadFavoritePlaylists({ force: true })">重试</button>
        </div>
        <div v-else-if="favorites.length" class="user-library-grid">
          <button
            v-for="favorite in favorites"
            :key="`${favorite.providerId}:${favorite.remoteId}`"
            type="button"
            class="user-playlist-card"
            @click="emit('open-favorite-playlist', favorite)"
          >
            <div class="user-playlist-card-cover">
              <SearchCover :cover="favorite.cover" fill />
            </div>
            <strong :title="favorite.title">{{ favorite.title }}</strong>
            <span>{{ favorite.songCount || 0 }} 首歌曲</span>
            <small v-if="favorite.description || favorite.author" :title="favorite.description || favorite.author">
              {{ favorite.description || favorite.author }}
            </small>
          </button>
        </div>
        <div v-else class="user-library-empty">
          <div><DesktopIcon name="heart" /></div>
          <strong>还没有收藏歌单</strong>
          <span>在公开歌单详情页点击收藏后，歌单会出现在这里。</span>
        </div>
      </section>
    </Transition>
  </main>
</template>

<style scoped>
.user-library-page {
  display: flex;
  min-height: 0;
  flex: 1;
  flex-direction: column;
  overflow: auto;
  padding: 28px clamp(20px, 4vw, 46px) 34px;
}
.user-library-heading {
  display: flex;
  flex-shrink: 0;
  align-items: flex-end;
  justify-content: space-between;
  gap: 24px;
  margin-bottom: 18px;
  padding-bottom: 15px;
  border-bottom: 1px solid var(--line);
}
.user-library-heading-copy {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 5px;
}
.user-library-kicker {
  color: #8c8c98;
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 9px;
  letter-spacing: .18em;
}
.user-library-title-line {
  display: flex;
  min-width: 0;
  align-items: baseline;
}
.user-library-visually-hidden {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  overflow: hidden;
  clip: rect(0 0 0 0);
  clip-path: inset(50%);
  white-space: nowrap;
  border: 0;
}
.user-library-title-switcher {
  display: flex;
  min-width: 0;
  align-items: baseline;
  gap: 14px;
}
.user-library-title-tab {
  margin: 0;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--muted);
  font-family: inherit;
  font-size: 12px;
  font-weight: 550;
  letter-spacing: 0;
  line-height: 1.2;
  cursor: pointer;
  transition:
    color .25s ease,
    font-size .5s cubic-bezier(.22, 1, .36, 1),
    font-weight .25s ease,
    letter-spacing .5s cubic-bezier(.22, 1, .36, 1);
}
.user-library-title-tab.is-active {
  color: var(--text);
  font-size: clamp(23px, 3vw, 31px);
  font-weight: 660;
  letter-spacing: -.035em;
  cursor: default;
}
.user-library-title-tab:not(.is-active):hover { color: var(--text); }
.user-library-title-tab:focus-visible {
  border-radius: 3px;
  outline: 2px solid rgba(250, 59, 85, .65);
  outline-offset: 4px;
}
.library-title-swap-move { transition: transform .5s cubic-bezier(.22, 1, .36, 1); }
.library-view-enter-active,
.library-view-leave-active { transition: opacity .18s ease, transform .18s ease; }
.library-view-enter-from { opacity: 0; transform: translateY(5px); }
.library-view-leave-to { opacity: 0; transform: translateY(-4px); }
.user-library-create {
  display: inline-flex;
  min-height: 34px;
  flex: 0 0 auto;
  align-items: center;
  gap: 7px;
  padding: 0 13px;
  border: 0;
  border-radius: 8px;
  background: var(--red);
  color: #fff;
  font-size: 12px;
  cursor: pointer;
}
.user-library-create:hover { background: #ff4d65; }
.user-library-create .desktop-icon { width: 15px; height: 15px; }
.user-library-state { display: flex; flex: 1; min-height: 300px; flex-direction: column; align-items: center; justify-content: center; gap: 13px; color: var(--muted); font-size: 12px; }
.user-library-state-error button { padding: 6px 12px; border: 1px solid rgba(255, 255, 255, .14); border-radius: 6px; background: rgba(255, 255, 255, .05); color: var(--text); cursor: pointer; }
.user-library-playlists { flex-shrink: 0; }
.user-library-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 22px 15px; }
.user-playlist-card { min-width: 0; padding: 0; border: 0; background: transparent; color: inherit; text-align: left; cursor: pointer; }
.user-playlist-card-cover { aspect-ratio: 1; margin-bottom: 9px; overflow: hidden; border-radius: 10px; background: rgba(255, 255, 255, .05); box-shadow: 0 10px 24px rgba(0, 0, 0, .18); transition: transform .22s ease, box-shadow .22s ease; }
.user-playlist-card:hover .user-playlist-card-cover { transform: translateY(-3px); box-shadow: 0 14px 28px rgba(0, 0, 0, .3); }
.user-playlist-card strong, .user-playlist-card > span, .user-playlist-card > small { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.user-playlist-card strong { font-size: 13px; font-weight: 600; }
.user-playlist-card > span { margin-top: 4px; color: var(--muted); font-size: 11px; }
.user-playlist-card > small { margin-top: 3px; color: #797985; font-size: 10px; }
.user-library-empty { display: flex; min-height: 230px; flex-direction: column; align-items: center; justify-content: center; gap: 9px; border: 1px dashed rgba(255, 255, 255, .1); border-radius: 12px; color: var(--muted); text-align: center; }
.user-library-empty > div { display: grid; width: 48px; height: 48px; place-items: center; margin-bottom: 2px; border-radius: 50%; background: rgba(255, 255, 255, .05); color: #898995; }
.user-library-empty .desktop-icon { width: 21px; height: 21px; }
.user-library-empty strong { color: var(--text); font-size: 14px; font-weight: 560; }
.user-library-empty > span { max-width: 430px; font-size: 11px; line-height: 1.65; }
.user-library-empty button { margin-top: 5px; padding: 7px 11px; border: 1px solid rgba(250, 59, 85, .3); border-radius: 6px; background: rgba(250, 59, 85, .13); color: #ffc0c8; font-size: 11px; cursor: pointer; }
@media (max-width: 760px) {
  .user-library-page { padding: 22px 18px 28px; }
  .user-library-heading { align-items: flex-start; flex-direction: column; gap: 12px; }
  .user-library-grid { grid-template-columns: repeat(auto-fill, minmax(136px, 1fr)); gap: 18px 11px; }
}
@media (prefers-reduced-motion: reduce) {
  .user-library-title-tab,
  .library-title-swap-move,
  .library-view-enter-active,
  .library-view-leave-active { transition: none; }
}
</style>
