<script setup>
import { computed, onMounted, ref } from "vue";
import { useFavoritePlaylists } from "../../../logic/favoritePlaylistStore";
import { useUserLibrary } from "../../../logic/userLibraryStore";
import MobileAppHeader from "../components/MobileAppHeader.vue";
import MobileIcon from "../components/MobileIcon.vue";
import MobilePlaylistCard from "../components/MobilePlaylistCard.vue";
import MobilePlaylistEditSheet from "../components/MobilePlaylistEditSheet.vue";
import { showMobileToast } from "../useMobileToast";

const emit = defineEmits([
  "search",
  "open-discover",
  "open-menu",
  "open-profile",
  "open-liked",
  "open-playlist",
  "open-favorite-playlist",
]);
const library = useUserLibrary();
const favorites = useFavoritePlaylists();
const activeSection = ref("mine");
const createOpen = ref(false);
const createBusy = ref(false);
const createError = ref("");

const {
  likedPlaylist,
  playlists,
  loading,
  loaded,
  error,
  loadUserLibrary,
} = library;
const {
  favorites: favoritePlaylists,
  loading: favoritesLoading,
  loaded: favoritesLoaded,
  error: favoritesError,
  loadFavoritePlaylists,
} = favorites;

const playlistCount = computed(
  () => playlists.value.length + (likedPlaylist.value ? 1 : 0),
);
const favoriteCount = computed(() => favoritePlaylists.value.length);
const mineLoading = computed(() => loading.value && !loaded.value);
const favoriteBusy = computed(() => favoritesLoading.value && !favoritesLoaded.value);

function openLiked() {
  emit("open-liked");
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

onMounted(() => {
  void loadUserLibrary().catch(() => {});
  void loadFavoritePlaylists().catch(() => {});
});
</script>

<template>
  <main class="mobile-page-scroll library-page" aria-label="音乐库">
    <div class="mobile-page-body">
      <MobileAppHeader
        @open-menu="emit('open-menu')"
        @search="emit('search', $event)"
        @open-profile="emit('open-profile')"
      />

      <nav class="library-tabs" aria-label="音乐库分类">
        <button type="button" :aria-pressed="activeSection === 'mine'" @click="activeSection = 'mine'">
          我的歌单 <span>{{ playlistCount }}</span>
        </button>
        <button type="button" :aria-pressed="activeSection === 'favorites'" @click="activeSection = 'favorites'">
          收藏歌单 <span>{{ favoriteCount }}</span>
        </button>
      </nav>

      <section v-if="activeSection === 'mine'" class="library-content" aria-label="我的歌单">
        <div v-if="mineLoading" class="library-skeleton" aria-busy="true">
          <div v-for="index in 4" :key="index">
            <span class="m-skeleton"></span>
            <span class="m-skeleton"></span>
          </div>
        </div>
        <div v-else-if="error" class="m-state">
          <span class="m-state-mark"><MobileIcon name="library" /></span>
          <strong>音乐库暂时打不开</strong>
          <p>{{ error }}</p>
          <button type="button" class="m-secondary-button" @click="loadUserLibrary({ force: true })">重新读取</button>
        </div>
        <div v-else class="library-grid">
          <MobilePlaylistCard
            v-if="likedPlaylist"
            :playlist="{ ...likedPlaylist, kind: 'liked' }"
            kind="liked"
            @open="openLiked"
          />
          <button type="button" class="library-create-card" @click="openCreate">
            <span><MobileIcon name="plus" /></span>
            <strong>新建歌单</strong>
            <small>从一张空白开始收藏</small>
          </button>
          <MobilePlaylistCard
            v-for="playlist in playlists"
            :key="playlist.id"
            :playlist="playlist"
            kind="user"
            @open="emit('open-playlist', $event)"
          />
        </div>
      </section>

      <section v-else class="library-content" aria-label="收藏的歌单">
        <div v-if="favoriteBusy" class="library-skeleton" aria-busy="true">
          <div v-for="index in 4" :key="index">
            <span class="m-skeleton"></span>
            <span class="m-skeleton"></span>
          </div>
        </div>
        <div v-else-if="favoritesError" class="m-state">
          <span class="m-state-mark"><MobileIcon name="heart" /></span>
          <strong>收藏暂时打不开</strong>
          <p>{{ favoritesError }}</p>
          <button type="button" class="m-secondary-button" @click="loadFavoritePlaylists({ force: true })">重新读取</button>
        </div>
        <div v-else-if="favoritePlaylists.length" class="library-grid">
          <MobilePlaylistCard
            v-for="favorite in favoritePlaylists"
            :key="`${favorite.providerId}:${favorite.remoteId}`"
            :playlist="{
              ...favorite,
              id: favorite.remoteId,
              source: favorite.providerId,
              song_count: favorite.songCount,
            }"
            @open="emit('open-favorite-playlist', $event)"
          />
        </div>
        <div v-else class="library-empty">
          <span class="m-state-mark"><MobileIcon name="heart" /></span>
          <strong>还没有收藏歌单</strong>
          <p>在公开歌单详情点击收藏，它会出现在这里。</p>
          <button type="button" class="m-secondary-button" @click="emit('open-discover')">去发现音乐</button>
        </div>
      </section>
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
.library-page {
  background:
    radial-gradient(circle at 88% 2%, rgba(240, 191, 135, .07), transparent 27%),
    transparent;
}

.library-tabs {
  display: flex;
  gap: 5px;
  margin: 18px 20px 16px;
  padding: 4px;
  border: 1px solid rgba(255, 255, 255, .075);
  border-radius: 13px;
  background: rgba(255, 255, 255, .03);
}

.library-tabs button {
  display: flex;
  min-height: 35px;
  flex: 1;
  align-items: center;
  justify-content: center;
  gap: 6px;
  border: 0;
  border-radius: 9px;
  background: transparent;
  color: #777884;
  font: inherit;
  font-size: 10px;
  font-weight: 590;
  cursor: pointer;
}

.library-tabs button[aria-pressed="true"] {
  background: rgba(255, 255, 255, .09);
  color: #f3f1ed;
  box-shadow: 0 5px 14px rgba(0, 0, 0, .12);
}

.library-tabs button span {
  display: grid;
  min-width: 17px;
  height: 17px;
  place-items: center;
  border-radius: 999px;
  background: rgba(255, 255, 255, .07);
  color: #8f909b;
  font-family: "SFMono-Regular", monospace;
  font-size: 7px;
}

.library-grid,
.library-skeleton {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 22px 13px;
  padding: 0 18px;
}

.library-create-card {
  display: grid;
  min-width: 0;
  aspect-ratio: 1;
  align-content: center;
  justify-items: center;
  gap: 5px;
  padding: 12px;
  border: 1px dashed rgba(255, 255, 255, .13);
  border-radius: 18px;
  background:
    radial-gradient(circle at 50% 30%, rgba(255, 77, 99, .1), transparent 50%),
    rgba(255, 255, 255, .015);
  color: #aaa9b3;
  cursor: pointer;
}

.library-create-card > span {
  display: grid;
  width: 38px;
  height: 38px;
  place-items: center;
  margin-bottom: 4px;
  border: 1px solid rgba(255, 255, 255, .11);
  border-radius: 50%;
  background: rgba(255, 255, 255, .04);
  color: #ff9daa;
}

.library-create-card .mobile-icon {
  width: 17px;
  height: 17px;
}

.library-create-card strong {
  color: #d9d7d3;
  font-size: 12px;
  font-weight: 590;
}

.library-create-card small {
  color: #666773;
  font-size: 8px;
}

.library-skeleton > div {
  display: grid;
  gap: 8px;
}

.library-skeleton span:first-child {
  aspect-ratio: 1;
  border-radius: 18px;
}

.library-skeleton span:last-child {
  width: 65%;
  height: 10px;
}

.library-empty {
  display: flex;
  min-height: 260px;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 9px;
  padding: 20px;
  color: #7e7f8b;
  text-align: center;
}

.library-empty strong {
  color: #e0deda;
  font-size: 14px;
}

.library-empty p {
  max-width: 250px;
  margin: 0 0 4px;
  font-size: 10px;
  line-height: 1.6;
}

@media (min-width: 560px) {
  .library-grid,
  .library-skeleton {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
}
</style>
