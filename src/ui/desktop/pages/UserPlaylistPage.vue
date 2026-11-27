<script setup>
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { usePlayerStore } from "../../../logic/playerStore";
import { useUserLibrary } from "../../../logic/userLibraryStore";
import DesktopIcon from "../components/DesktopIcon.vue";
import TrackTable from "../components/TrackTable.vue";
import UserPlaylistCover from "../components/UserPlaylistCover.vue";
import UserPlaylistCoverDialog from "../components/UserPlaylistCoverDialog.vue";
import UserPlaylistEditDialog from "../components/UserPlaylistEditDialog.vue";

const props = defineProps({
  playlistId: { type: Number, required: true },
  liked: { type: Boolean, default: false },
});
const emit = defineEmits(["search", "deleted"]);
const player = usePlayerStore();
const library = useUserLibrary();
const loading = ref(false);
const loadError = ref("");
const editOpen = ref(false);
const coverOpen = ref(false);
const busy = ref(false);
const dialogError = ref("");
const confirmDelete = ref(false);

const detail = computed(() => library.details.value[props.playlistId] || null);
const playlist = computed(() => detail.value?.playlist || library.getCachedUserPlaylist(props.playlistId));
const tracks = computed(() => detail.value?.tracks || []);
const isLiked = computed(() => props.liked || playlist.value?.kind === "liked");
const title = computed(() => playlist.value?.title || (isLiked.value ? "我喜欢的音乐" : "歌单详情"));

async function load({ force = false } = {}) {
  loading.value = true;
  loadError.value = "";
  try {
    await library.loadUserPlaylist(props.playlistId, { force });
  } catch (cause) {
    loadError.value = String(cause?.message || cause || "歌单加载失败");
  } finally {
    loading.value = false;
  }
}

watch(() => props.playlistId, () => {
  confirmDelete.value = false;
  void load({ force: true });
}, { immediate: true });
watch(
  tracks,
  () => {
    player.predictPlayback(tracks.value, { count: 2 });
  },
  { immediate: true },
);
onBeforeUnmount(() => player.clearPlaybackPrediction());

function playAll() {
  if (!tracks.value.length) return;
  player.setQueue(tracks.value, { index: 0, autoplay: true });
}

function openEdit() {
  dialogError.value = "";
  editOpen.value = true;
}

function closeEdit() {
  if (busy.value) return;
  editOpen.value = false;
  dialogError.value = "";
}

async function saveEdit(values) {
  if (!playlist.value) return;
  busy.value = true;
  dialogError.value = "";
  try {
    await library.updatePlaylist(playlist.value, values);
    editOpen.value = false;
    notify("歌单信息已更新");
  } catch (cause) {
    dialogError.value = String(cause?.message || cause || "歌单保存失败");
  } finally {
    busy.value = false;
  }
}

function openCover() {
  dialogError.value = "";
  coverOpen.value = true;
}

function closeCover() {
  if (busy.value) return;
  coverOpen.value = false;
  dialogError.value = "";
}

async function saveCover(cover) {
  if (!playlist.value) return;
  busy.value = true;
  dialogError.value = "";
  try {
    await library.updatePlaylistCover(playlist.value, cover);
    coverOpen.value = false;
    notify("歌单封面已更新");
  } catch (cause) {
    dialogError.value = String(cause?.message || cause || "封面保存失败");
  } finally {
    busy.value = false;
  }
}

async function remove() {
  if (!playlist.value || isLiked.value) return;
  if (!confirmDelete.value) {
    confirmDelete.value = true;
    return;
  }
  busy.value = true;
  dialogError.value = "";
  try {
    await library.removePlaylist(playlist.value);
    notify("歌单已删除");
    emit("deleted");
  } catch (cause) {
    dialogError.value = String(cause?.message || cause || "删除歌单失败");
  } finally {
    busy.value = false;
    confirmDelete.value = false;
  }
}

function notify(message, type = "positive") {
  window.Quasar?.Notify?.create({
    message,
    type,
    icon: false,
    position: "top-right",
    timeout: type === "negative" ? 4200 : 2400,
    progress: true,
  });
}

function formatDate(seconds) {
  if (!seconds) return "";
  return new Intl.DateTimeFormat("zh-CN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
  }).format(new Date(seconds * 1000));
}
</script>

<template>
  <main class="user-playlist-page" aria-label="用户歌单详情">
    <div v-if="loading && !playlist" class="user-playlist-state" role="status">
      <q-spinner-dots color="primary" size="30px" />
      <span>正在读取歌单…</span>
    </div>
    <div v-else-if="loadError && !playlist" class="user-playlist-state user-playlist-state-error" role="alert">
      <span>{{ loadError }}</span>
      <button type="button" @click="load({ force: true })">重试</button>
    </div>
    <template v-else-if="playlist">
      <header class="user-playlist-hero">
        <div class="user-playlist-hero-art">
          <UserPlaylistCover :playlist="playlist" fill />
        </div>
        <div class="user-playlist-hero-info">
          <small>{{ isLiked ? "SPECIAL PLAYLIST · 我喜欢的音乐" : "MY PLAYLIST · 我的歌单" }}</small>
          <h1>{{ title }}</h1>
          <p v-if="playlist.description" class="user-playlist-description" :title="playlist.description">{{ playlist.description }}</p>
          <p class="user-playlist-meta">
            {{ playlist.trackCount }} 首歌曲
            <span v-if="formatDate(playlist.createdAt)"> · 创建于 {{ formatDate(playlist.createdAt) }}</span>
          </p>
          <div class="user-playlist-actions">
            <button type="button" :disabled="!tracks.length" title="将歌单加入播放列表并从第一首开始" @click="playAll"><DesktopIcon name="play" />播放全部</button>
            <button type="button" @click="openCover"><DesktopIcon name="edit" />更换封面</button>
            <template v-if="!isLiked">
              <button type="button" @click="openEdit"><DesktopIcon name="edit" />编辑信息</button>
              <button type="button" class="delete" :disabled="busy" :class="{ confirming: confirmDelete }" @click="remove">{{ confirmDelete ? "确认删除" : "删除歌单" }}</button>
            </template>
          </div>
          <p v-if="loadError" class="user-playlist-inline-error" role="alert">{{ loadError }}</p>
          <p v-if="dialogError && !coverOpen && !editOpen" class="user-playlist-inline-error" role="alert">{{ dialogError }}</p>
        </div>
      </header>

      <TrackTable
        v-if="tracks.length"
        class="user-playlist-track-table"
        :rows="tracks"
        aria-label="歌单曲目"
      />
      <div v-else class="user-playlist-empty">
        <div><DesktopIcon :name="isLiked ? 'heart' : 'playlist'" /></div>
        <strong>{{ isLiked ? "还没有喜欢的歌曲" : "这张歌单还是空的" }}</strong>
        <span v-if="isLiked">在搜索结果或公开歌单的歌曲列表点击爱心，歌曲会加入这里。</span>
        <span v-else>目前可以通过 Fork 公开歌单创建带曲目的歌单，后续会支持直接向自建歌单添加歌曲。</span>
        <button v-if="isLiked" type="button" @click="emit('search')">去搜索音乐</button>
      </div>
    </template>

    <UserPlaylistEditDialog
      v-if="playlist && !isLiked"
      :open="editOpen"
      :playlist="playlist"
      :busy="busy"
      :error="dialogError"
      @close="closeEdit"
      @save="saveEdit"
    />
    <UserPlaylistCoverDialog
      v-if="playlist"
      :open="coverOpen"
      :playlist="playlist"
      :tracks="tracks"
      :busy="busy"
      :error="dialogError"
      @close="closeCover"
      @save="saveCover"
    />
  </main>
</template>

<style scoped>
.user-playlist-page { display: flex; min-height: 0; flex: 1; flex-direction: column; overflow: hidden; padding: 24px clamp(20px, 4vw, 42px); }
.user-playlist-state { display: flex; flex: 1; flex-direction: column; align-items: center; justify-content: center; gap: 13px; color: var(--muted); font-size: 12px; }
.user-playlist-state-error button { padding: 6px 12px; border: 1px solid rgba(255,255,255,.14); border-radius: 6px; background: rgba(255,255,255,.05); color: var(--text); cursor: pointer; }
.user-playlist-hero { display: flex; flex-shrink: 0; gap: clamp(15px, 2.6vw, 28px); margin-bottom: 20px; }
.user-playlist-hero-art { width: clamp(110px, 14vw, 150px); height: clamp(110px, 14vw, 150px); flex: 0 0 clamp(110px, 14vw, 150px); overflow: hidden; border-radius: 12px; background: rgba(255,255,255,.05); box-shadow: 0 16px 36px rgba(0,0,0,.24); }
.user-playlist-hero-info { display: flex; min-width: 0; flex-direction: column; align-items: flex-start; justify-content: center; }
.user-playlist-hero-info > small { color: #ff91a0; font-family: "SFMono-Regular", monospace; font-size: 9px; letter-spacing: .1em; }
.user-playlist-hero-info h1 { margin: 6px 0 7px; font-size: clamp(22px, 3vw, 34px); font-weight: 650; line-height: 1.2; overflow-wrap: anywhere; }
.user-playlist-description { display: -webkit-box; max-width: 720px; margin: 0 0 5px; overflow: hidden; -webkit-box-orient: vertical; -webkit-line-clamp: 2; color: #c2c2cb; font-size: 12px; line-height: 1.55; }
.user-playlist-meta { margin: 0; color: var(--muted); font-size: 11px; }
.user-playlist-actions { display: flex; flex-wrap: wrap; gap: 9px; margin-top: 10px; }
.user-playlist-actions button { display: inline-flex; min-height: 33px; align-items: center; gap: 6px; padding: 0 11px; border: 1px solid rgba(255,255,255,.13); border-radius: 7px; background: rgba(255,255,255,.055); color: var(--text); font-size: 11px; cursor: pointer; }
.user-playlist-actions button:hover:not(:disabled) { background: rgba(255,255,255,.1); }
.user-playlist-actions button:disabled { cursor: not-allowed; opacity: .4; }
.user-playlist-actions button:first-child { border-color: transparent; background: var(--red); }
.user-playlist-actions button:first-child:hover:not(:disabled) { background: #ff4d65; }
.user-playlist-actions button.delete { color: #d59ba2; }
.user-playlist-actions button.delete.confirming { border-color: rgba(250,59,85,.38); background: rgba(250,59,85,.14); color: #ffb0ba; }
.user-playlist-actions .desktop-icon { width: 14px; height: 14px; }
.user-playlist-inline-error { margin: 8px 0 0; color: #ff9aa8; font-size: 11px; }
.user-playlist-track-table { flex: 1; }
.user-playlist-empty { display: flex; flex: 1; min-height: 230px; flex-direction: column; align-items: center; justify-content: center; gap: 9px; color: var(--muted); text-align: center; }
.user-playlist-empty > div { display: grid; width: 54px; height: 54px; place-items: center; margin-bottom: 2px; border: 1px solid var(--line); border-radius: 50%; color: #858591; }
.user-playlist-empty .desktop-icon { width: 23px; height: 23px; }
.user-playlist-empty strong { color: var(--text); font-size: 15px; font-weight: 560; }
.user-playlist-empty span { max-width: 480px; font-size: 11px; line-height: 1.6; }
.user-playlist-empty button { margin-top: 6px; padding: 7px 12px; border: 1px solid rgba(250,59,85,.32); border-radius: 6px; background: rgba(250,59,85,.13); color: #ffc0c8; font-size: 11px; cursor: pointer; }
@media (max-width: 620px) {
  .user-playlist-page { padding: 20px 16px; }
  .user-playlist-hero { gap: 13px; }
  .user-playlist-hero-art { width: 88px; height: 88px; flex-basis: 88px; }
  .user-playlist-actions { gap: 6px; }
  .user-playlist-actions button { padding-inline: 8px; }
}
</style>
