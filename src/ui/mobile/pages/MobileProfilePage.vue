<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import {
  favoriteToPlaylist,
  useFavoritePlaylists,
} from "../../../logic/favoritePlaylistStore";
import { usePlayerStore } from "../../../logic/playerStore";
import { useUserLibrary } from "../../../logic/userLibraryStore";
import MobileCover from "../components/MobileCover.vue";
import MobileEmptyState from "../components/MobileEmptyState.vue";
import MobileIcon from "../components/MobileIcon.vue";
import MobilePlaylistEditSheet from "../components/MobilePlaylistEditSheet.vue";
import MobileTrackList from "../components/MobileTrackList.vue";
import MobileUserCover from "../components/MobileUserCover.vue";
import { showMobileToast } from "../useMobileToast";
import { profilePageState } from "../mobilePageState";

const emit = defineEmits([
  "open-menu",
  "search",
  "open-playlist",
  "open-favorite-playlist",
  "open-discover",
]);

const tabs = [
  { id: "liked", label: "我的喜欢" },
  { id: "playlists", label: "我的歌单" },
  { id: "favorites", label: "收藏的歌单" },
];

const player = usePlayerStore();
const library = useUserLibrary();
const favorites = useFavoritePlaylists();
const { activeSection } = profilePageState;
const searchOpen = ref(false);
const searchDraft = ref("");
const searchInput = ref(null);
const pageScroll = ref(null);
const createOpen = ref(false);
const createBusy = ref(false);
const createError = ref("");

const {
  likedPlaylist,
  likedTracks,
  playlists,
  loaded,
  error,
  loadUserLibrary,
} = library;
const {
  favorites: favoritePlaylists,
  loaded: favoritesLoaded,
  error: favoritesError,
  loadFavoritePlaylists,
} = favorites;

const likedCount = computed(
  () => likedTracks.value.length || Number(likedPlaylist.value?.trackCount) || 0,
);
const playlistCount = computed(() => playlists.value.length);
const favoriteCount = computed(() => favoritePlaylists.value.length);
const mineBusy = computed(() => !loaded.value && !error.value);
const favoriteBusy = computed(() => !favoritesLoaded.value && !favoritesError.value);
const favoriteItems = computed(() => favoritePlaylists.value.map((favorite) => ({
  favorite,
  playlist: favoriteToPlaylist(favorite),
})));

function openSearch() {
  searchOpen.value = true;
}

function focusSearchInput() {
  if (searchOpen.value) searchInput.value?.focus();
}

function closeSearch() {
  searchOpen.value = false;
  searchDraft.value = "";
}

function handleHeaderBack() {
  if (searchOpen.value) closeSearch();
  else emit("open-menu");
}

function submitSearch() {
  const query = searchDraft.value.trim();
  if (!query) {
    searchInput.value?.focus();
    return;
  }
  emit("search", query);
}

function handleSearchAction() {
  if (searchOpen.value) submitSearch();
  else openSearch();
}

function clearSearch() {
  searchDraft.value = "";
  void nextTick(() => searchInput.value?.focus());
}

function selectSection(id) {
  if (activeSection.value === id) return;
  activeSection.value = id;
  profilePageState.scrollTop = 0;
  void nextTick(() => {
    if (pageScroll.value) pageScroll.value.scrollTop = 0;
  });
}

function playLiked() {
  if (!likedTracks.value.length) return;
  player.setQueue(likedTracks.value, { index: 0, autoplay: true });
}

function openCreate() {
  createError.value = "";
  createOpen.value = true;
}

function closeCreate() {
  if (createBusy.value) return;
  createOpen.value = false;
  createError.value = "";
}

async function submitCreate(values) {
  createBusy.value = true;
  createError.value = "";
  try {
    const created = await library.createPlaylist(values);
    createOpen.value = false;
    showMobileToast(`已创建「${created.title}」`);
    emit("open-playlist", created);
  } catch (cause) {
    createError.value = String(cause?.message || cause || "创建歌单失败");
  } finally {
    createBusy.value = false;
  }
}

function playlistMeta(playlist) {
  return [
    `${Number(playlist?.trackCount) || 0} 首歌曲`,
    playlist?.author || "",
  ].filter(Boolean).join(" · ");
}

function favoriteMeta(playlist) {
  return [
    `${Number(playlist?.song_count) || 0} 首歌曲`,
    playlist?.source_name || playlist?.author || "",
  ].filter(Boolean).join(" · ");
}

onMounted(() => {
  void loadUserLibrary().catch(() => {});
  void loadFavoritePlaylists().catch(() => {});
  void nextTick(() => {
    if (pageScroll.value) pageScroll.value.scrollTop = profilePageState.scrollTop;
  });
});

onBeforeUnmount(() => {
  profilePageState.scrollTop = pageScroll.value?.scrollTop || 0;
});
</script>

<template>
  <main ref="pageScroll" class="mobile-page-scroll profile-page" aria-label="我的">
    <div class="mobile-page-body profile-page-body">
      <header :class="['m-topbar', 'profile-header', { 'is-searching': searchOpen }]">
        <button
          type="button"
          class="profile-header-button"
          :aria-label="searchOpen ? '退出搜索' : '打开菜单'"
          @click="handleHeaderBack"
        >
          <MobileIcon :name="searchOpen ? 'back' : 'menu'" />
        </button>

        <div class="profile-header-panel">
          <Transition name="profile-header-panel" mode="out-in" @after-enter="focusSearchInput">
            <nav v-if="!searchOpen" key="tabs" class="profile-header-tabs" aria-label="我的内容">
              <button
                v-for="tab in tabs"
                :key="tab.id"
                type="button"
                :class="{ 'is-active': activeSection === tab.id }"
                :aria-current="activeSection === tab.id ? 'page' : undefined"
                @click="selectSection(tab.id)"
              >{{ tab.label }}</button>
            </nav>
            <form v-else key="search" class="profile-header-search" role="search" @submit.prevent="submitSearch">
              <MobileIcon name="search" />
              <input
                ref="searchInput"
                v-model="searchDraft"
                type="search"
                inputmode="search"
                enterkeyhint="search"
                autocomplete="off"
                placeholder="搜索歌曲、歌手或歌单"
                aria-label="搜索歌曲、歌手或歌单"
                @keydown.esc.prevent="closeSearch"
              />
              <button
                v-if="searchDraft"
                type="button"
                class="profile-header-search-clear"
                aria-label="清空搜索"
                @click="clearSearch"
              >
                <MobileIcon name="close" />
              </button>
            </form>
          </Transition>
        </div>

        <button
          type="button"
          :class="['profile-header-button', 'profile-header-search-action', { 'is-active': searchOpen }]"
          :aria-label="searchOpen ? '搜索' : '打开搜索'"
          @click="handleSearchAction"
        >
          <MobileIcon name="search" />
        </button>
      </header>

      <Transition name="profile-section" mode="out-in">
        <section v-if="activeSection === 'liked'" key="liked" class="profile-section">
          <div class="profile-list-head">
            <span>全部歌曲</span>
            <span class="profile-list-tools">
              <small>{{ likedCount }} TRACKS</small>
              <button type="button" :disabled="!likedTracks.length" @click="playLiked">
                <MobileIcon name="play" />
                播放全部
              </button>
            </span>
          </div>

          <div v-if="mineBusy" class="profile-track-skeleton" aria-busy="true">
            <div v-for="index in 6" :key="index">
              <span class="m-skeleton"></span>
              <span class="m-skeleton"></span>
              <span class="m-skeleton"></span>
            </div>
          </div>
          <div v-else-if="error && !likedTracks.length" class="m-state">
            <span class="m-state-mark"><MobileIcon name="heart" /></span>
            <strong>喜欢的音乐暂时打不开</strong>
            <p>{{ error }}</p>
            <button type="button" class="m-secondary-button" @click="loadUserLibrary({ force: true })">重新读取</button>
          </div>
          <MobileTrackList
            v-else-if="likedTracks.length"
            :tracks="likedTracks"
            empty-title="还没有喜欢的歌曲"
          />
          <MobileEmptyState
            v-else
            icon="heart"
            title="还没有喜欢的歌曲"
            description="在搜索结果、排行榜或公开歌单里点击爱心，歌曲会出现在这里。"
            action="去发现音乐"
            @action="emit('open-discover')"
          />
        </section>

        <section v-else-if="activeSection === 'playlists'" key="playlists" class="profile-section">
          <header class="profile-collection-head">
            <div>
              <p>{{ playlistCount }} 张歌单</p>
            </div>
            <button type="button" class="profile-create-button" @click="openCreate">
              <MobileIcon name="plus" />
              新建
            </button>
          </header>

          <div v-if="mineBusy" class="profile-collection-skeleton" aria-busy="true">
            <div v-for="index in 4" :key="index">
              <span class="m-skeleton"></span>
              <span class="m-skeleton"></span>
              <span class="m-skeleton"></span>
            </div>
          </div>
          <div v-else-if="error && !playlists.length" class="m-state">
            <span class="m-state-mark"><MobileIcon name="playlist" /></span>
            <strong>我的歌单暂时打不开</strong>
            <p>{{ error }}</p>
            <button type="button" class="m-secondary-button" @click="loadUserLibrary({ force: true })">重新读取</button>
          </div>
          <div v-else-if="playlists.length" class="profile-playlist-list" aria-label="我的歌单列表">
            <button
              v-for="playlist in playlists"
              :key="playlist.id"
              type="button"
              class="profile-playlist-row"
              @click="emit('open-playlist', playlist)"
            >
              <span class="profile-playlist-cover">
                <MobileUserCover :playlist="playlist" fill />
              </span>
              <span class="profile-playlist-copy">
                <strong :title="playlist.title">{{ playlist.title }}</strong>
                <small>{{ playlistMeta(playlist) }}</small>
              </span>
              <MobileIcon name="forward" />
            </button>
          </div>
          <MobileEmptyState
            v-else
            icon="playlist"
            title="还没有自建歌单"
            description="从一张空白歌单开始，把想反复听的音乐收在一起。"
            action="新建歌单"
            @action="openCreate"
          />
        </section>

        <section v-else key="favorites" class="profile-section">
          <header class="profile-collection-head">
            <div>
              <p>{{ favoriteCount }} 张公开歌单</p>
            </div>
          </header>

          <div v-if="favoriteBusy" class="profile-collection-skeleton" aria-busy="true">
            <div v-for="index in 4" :key="index">
              <span class="m-skeleton"></span>
              <span class="m-skeleton"></span>
              <span class="m-skeleton"></span>
            </div>
          </div>
          <div v-else-if="favoritesError && !favoriteItems.length" class="m-state">
            <span class="m-state-mark"><MobileIcon name="heart" /></span>
            <strong>收藏的歌单暂时打不开</strong>
            <p>{{ favoritesError }}</p>
            <button type="button" class="m-secondary-button" @click="loadFavoritePlaylists({ force: true })">重新读取</button>
          </div>
          <div v-else-if="favoriteItems.length" class="profile-playlist-list" aria-label="收藏的歌单列表">
            <button
              v-for="item in favoriteItems"
              :key="`${item.favorite.providerId}:${item.favorite.remoteId}`"
              type="button"
              class="profile-playlist-row"
              @click="emit('open-favorite-playlist', item.favorite)"
            >
              <span class="profile-playlist-cover">
                <MobileCover :cover="item.playlist.cover" fill />
              </span>
              <span class="profile-playlist-copy">
                <strong :title="item.playlist.title">{{ item.playlist.title }}</strong>
                <small>{{ favoriteMeta(item.playlist) }}</small>
              </span>
              <MobileIcon name="forward" />
            </button>
          </div>
          <MobileEmptyState
            v-else
            icon="heart"
            title="还没有收藏歌单"
            description="在公开歌单详情点击收藏，它会出现在这里。"
            action="去发现音乐"
            @action="emit('open-discover')"
          />
        </section>
      </Transition>
    </div>

    <MobilePlaylistEditSheet
      :open="createOpen"
      :busy="createBusy"
      :error="createError"
      @close="closeCreate"
      @save="submitCreate"
    />
  </main>
</template>

<style scoped>
.profile-page {
  background:
    radial-gradient(circle at 88% 1%, rgba(255, 77, 99, .09), transparent 30%),
    radial-gradient(circle at 5% 38%, rgba(240, 191, 135, .05), transparent 28%),
    transparent;
}

.profile-page-body {
  padding-bottom: calc(34px + var(--m-dock-clearance));
}

.profile-header {
  min-height: 62px;
  gap: 8px;
  padding: calc(var(--m-safe-top) + 8px) 14px 8px;
  border-bottom-color: transparent;
  background: rgba(8, 9, 13, .88);
  -webkit-backdrop-filter: blur(24px) saturate(1.2);
  backdrop-filter: blur(24px) saturate(1.2);
}

.profile-header-button {
  display: grid;
  width: 39px;
  height: 39px;
  flex: 0 0 39px;
  place-items: center;
  padding: 0;
  border: 1px solid transparent;
  border-radius: 50%;
  background: transparent;
  color: #f1efec;
  cursor: pointer;
  transition: background 180ms ease, border-color 180ms ease, color 180ms ease;
}

.profile-header-button:active {
  transform: scale(.94);
}

.profile-header-button > .mobile-icon {
  width: 21px;
  height: 21px;
  stroke-width: 2;
}

.profile-header-search-action {
  border-color: rgba(255, 255, 255, .09);
  background: rgba(255, 255, 255, .055);
}

.profile-header-search-action > .mobile-icon {
  width: 18px;
  height: 18px;
}

.profile-header-search-action.is-active {
  border-color: transparent;
  background: var(--m-red);
  color: #fff;
  box-shadow: 0 7px 18px rgba(255, 77, 99, .24);
}

.profile-header-panel {
  position: relative;
  min-width: 0;
  flex: 1;
}

.profile-header-tabs {
  display: grid;
  height: 41px;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  align-items: stretch;
}

.profile-header-tabs button {
  position: relative;
  min-width: 0;
  padding: 0 2px;
  border: 0;
  background: transparent;
  color: #777884;
  font: inherit;
  font-size: 11px;
  font-weight: 590;
  white-space: nowrap;
  cursor: pointer;
  transition: color 160ms ease;
}

.profile-header-tabs button::after {
  position: absolute;
  right: 50%;
  bottom: 2px;
  width: 17px;
  height: 2px;
  border-radius: 999px;
  background: transparent;
  content: "";
  transform: translateX(50%);
  transition: width 180ms ease, background 180ms ease;
}

.profile-header-tabs button.is-active {
  color: #f5f3ef;
  font-weight: 660;
}

.profile-header-tabs button.is-active::after {
  width: 20px;
  background: var(--m-red);
  box-shadow: 0 0 10px rgba(255, 77, 99, .38);
}

.profile-header-search {
  display: flex;
  height: 41px;
  align-items: center;
  gap: 9px;
  padding: 0 13px;
  border: 1px solid rgba(255, 77, 99, .46);
  border-radius: 999px;
  background: rgba(31, 32, 37, .98);
  box-shadow: 0 0 0 3px rgba(255, 77, 99, .08);
}

.profile-header-search > .mobile-icon {
  width: 18px;
  height: 18px;
  flex: 0 0 18px;
  color: #898a96;
  stroke-width: 2;
}

.profile-header-search input {
  min-width: 0;
  flex: 1;
  padding: 0;
  border: 0;
  outline: 0;
  background: transparent;
  color: #f4f2ef;
  font: inherit;
  font-size: 12px;
}

.profile-header-search input::placeholder {
  color: #878894;
}

.profile-header-search input::-webkit-search-cancel-button {
  display: none;
}

.profile-header-search-clear {
  display: grid;
  width: 25px;
  height: 25px;
  flex: 0 0 25px;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: rgba(255, 255, 255, .08);
  color: #a7a8b1;
}

.profile-header-search-clear .mobile-icon {
  width: 12px;
  height: 12px;
}

.profile-header-panel-enter-active,
.profile-header-panel-leave-active {
  transition: opacity 150ms ease, transform 190ms cubic-bezier(.22, 1, .36, 1);
}

.profile-header-panel-enter-from {
  opacity: 0;
  transform: translateX(10px) scale(.97);
}

.profile-header-panel-leave-to {
  opacity: 0;
  transform: translateX(-8px) scale(.98);
}

.profile-section {
  min-height: 380px;
}

.profile-section-enter-active,
.profile-section-leave-active {
  transition: opacity 150ms ease, transform 210ms cubic-bezier(.22, 1, .36, 1);
}

.profile-section-enter-from {
  opacity: 0;
  transform: translateY(7px);
}

.profile-section-leave-to {
  opacity: 0;
  transform: translateY(-4px);
}

.profile-collection-head p {
  margin: 0;
  color: #858590;
  font-size: 9px;
  line-height: 1.45;
}

.profile-list-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 14px;
  margin: 25px 20px 9px;
  padding: 0 3px;
}

.profile-list-head span {
  color: #e5e2dd;
  font-size: 13px;
  font-weight: 630;
}

.profile-list-head small {
  color: #585964;
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 7px;
  letter-spacing: .1em;
}

.profile-list-tools {
  display: inline-flex;
  align-items: center;
  gap: 11px;
}

.profile-list-tools button {
  display: inline-flex;
  min-height: 31px;
  align-items: center;
  gap: 4px;
  padding: 0 11px;
  border: 1px solid rgba(255, 255, 255, .11);
  border-radius: 999px;
  background: rgba(255, 255, 255, .045);
  color: #e6e3de;
  font: inherit;
  font-size: 9px;
  font-weight: 590;
  cursor: pointer;
}

.profile-list-tools button:disabled {
  cursor: default;
  opacity: .4;
}

.profile-list-tools button .mobile-icon {
  width: 11px;
  height: 11px;
  fill: currentColor;
}

.profile-track-skeleton,
.profile-collection-skeleton {
  display: grid;
  gap: 7px;
  padding: 0 19px;
}

.profile-track-skeleton > div {
  display: flex;
  min-height: 68px;
  align-items: center;
  gap: 11px;
}

.profile-track-skeleton > div span:first-child {
  width: 50px;
  height: 50px;
  flex: 0 0 50px;
  border-radius: 12px;
}

.profile-track-skeleton > div span:nth-child(2) {
  width: min(60%, 190px);
  height: 11px;
}

.profile-track-skeleton > div span:last-child {
  width: 42px;
  height: 8px;
  margin-left: auto;
}

.profile-collection-head {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 16px;
  margin: 20px 20px 15px;
}

.profile-collection-head > div {
  display: grid;
  min-width: 0;
  gap: 2px;
}

.profile-create-button {
  display: inline-flex;
  min-height: 34px;
  flex: 0 0 auto;
  align-items: center;
  gap: 4px;
  padding: 0 12px;
  border: 1px solid rgba(255, 255, 255, .11);
  border-radius: 999px;
  background: rgba(255, 255, 255, .045);
  color: #dedcd8;
  font: inherit;
  font-size: 9.5px;
  font-weight: 590;
  cursor: pointer;
}

.profile-create-button .mobile-icon {
  width: 13px;
  height: 13px;
  stroke-width: 2;
}

.profile-playlist-list {
  display: grid;
  margin: 0 12px;
}

.profile-playlist-row {
  display: flex;
  min-width: 0;
  min-height: 76px;
  align-items: center;
  gap: 13px;
  padding: 9px 8px;
  border: 0;
  border-bottom: 1px solid rgba(255, 255, 255, .055);
  border-radius: 15px;
  background: transparent;
  color: inherit;
  text-align: left;
  cursor: pointer;
  transition: background 150ms ease;
}

.profile-playlist-row:last-child {
  border-bottom-color: transparent;
}

.profile-playlist-row:active {
  background: rgba(255, 255, 255, .045);
}

.profile-playlist-cover {
  display: block;
  width: 58px;
  height: 58px;
  flex: 0 0 58px;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, .08);
  border-radius: 15px;
  background: rgba(255, 255, 255, .045);
  box-shadow: 0 9px 20px rgba(0, 0, 0, .17);
}

.profile-playlist-cover :deep(.m-cover),
.profile-playlist-cover :deep(.m-user-cover) {
  width: 100%;
  height: 100%;
  border-radius: 0;
}

.profile-playlist-copy {
  display: grid;
  min-width: 0;
  flex: 1;
  gap: 4px;
}

.profile-playlist-copy strong,
.profile-playlist-copy small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.profile-playlist-copy strong {
  color: #eeeeec;
  font-size: 13.5px;
  font-weight: 610;
  letter-spacing: -.015em;
}

.profile-playlist-copy small {
  color: #7d7e89;
  font-size: 9.5px;
}

.profile-playlist-row > .mobile-icon {
  width: 14px;
  height: 14px;
  flex: 0 0 14px;
  color: #555661;
}

.profile-collection-skeleton > div {
  display: flex;
  min-height: 76px;
  align-items: center;
  gap: 13px;
}

.profile-collection-skeleton > div span:first-child {
  width: 58px;
  height: 58px;
  flex: 0 0 58px;
  border-radius: 15px;
}

.profile-collection-skeleton > div span:nth-child(2) {
  width: min(64%, 210px);
  height: 11px;
}

.profile-collection-skeleton > div span:last-child {
  width: 62px;
  height: 8px;
  margin-left: auto;
}

.profile-section :deep(.m-state) {
  min-height: 300px;
}

@media (prefers-reduced-motion: reduce) {
  .profile-header-panel-enter-active,
  .profile-header-panel-leave-active,
  .profile-section-enter-active,
  .profile-section-leave-active {
    transition: none;
  }
}

@media (max-width: 360px) {
  .profile-header {
    gap: 5px;
    padding-right: 9px;
    padding-left: 9px;
  }

  .profile-header-tabs button {
    font-size: 10px;
  }

}
</style>
