<script setup>
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { useFavoritePlaylists } from "../../../logic/favoritePlaylistStore";
import { loadAllPlaylistTracks } from "../../../logic/playlistService";
import { loadSearchCover } from "../../../logic/searchService";
import { platformDisplayName } from "../../../logic/settingsStore";
import { usePlaylistTracks } from "../../../logic/usePlaylistTracks";
import { usePlayerStore } from "../../../logic/playerStore";
import { useUserLibrary } from "../../../logic/userLibraryStore";
import DesktopIcon from "../components/DesktopIcon.vue";
import TrackTable from "../components/TrackTable.vue";

const props = defineProps({ playlist: { type: Object, required: true }, image: { type: String, default: null } });
const emit = defineEmits(["open-user-playlist"]);
const { tracks, loading, error, nextPage, load } = usePlaylistTracks(props.playlist.source, props.playlist.id);
const player = usePlayerStore();
const library = useUserLibrary();
const { isFavoritePlaylist, toggleFavoritePlaylist } = useFavoritePlaylists();
const favorite = computed(() => isFavoritePlaylist(props.playlist));
const sourceLabel = computed(
  () => platformDisplayName(props.playlist.source, "在线音乐"),
);
const favoriteLoading = ref(false);
const favoriteError = ref("");
const forkLoading = ref(false);
const forkError = ref("");
function playAll() {
  if (tracks.value.length) player.setQueue(tracks.value, { source: props.playlist.source });
}
watch(
  [tracks, () => props.playlist.source],
  () => {
    player.predictPlayback(tracks.value, { source: props.playlist.source });
  },
  { immediate: true },
);
onBeforeUnmount(() => player.clearPlaybackPrediction());
async function toggleFavorite() {
  if (favoriteLoading.value) return;
  favoriteLoading.value = true;
  favoriteError.value = "";
  try {
    await toggleFavoritePlaylist(props.playlist);
  } catch (cause) {
    favoriteError.value = String(cause?.message || cause || "收藏操作失败");
  } finally {
    favoriteLoading.value = false;
  }
}

async function toSquareJpegCover(source) {
  if (!source) return null;
  const image = new Image();
  image.src = source;
  try {
    await image.decode();
  } catch {
    return null;
  }
  if (!image.naturalWidth || !image.naturalHeight) return null;
  const canvas = document.createElement("canvas");
  const outputSize = 512;
  canvas.width = outputSize;
  canvas.height = outputSize;
  const context = canvas.getContext("2d");
  if (!context) return null;
  const scale = Math.max(outputSize / image.naturalWidth, outputSize / image.naturalHeight);
  const width = image.naturalWidth * scale;
  const height = image.naturalHeight * scale;
  context.fillStyle = "#171820";
  context.fillRect(0, 0, outputSize, outputSize);
  context.drawImage(image, (outputSize - width) / 2, (outputSize - height) / 2, width, height);
  try {
    return canvas.toDataURL("image/jpeg", 0.9);
  } catch {
    return null;
  }
}

async function resolveForkCover(allTracks) {
  let coverData = props.image;
  if (!coverData && props.playlist.cover) {
    coverData = await loadSearchCover(props.playlist.cover);
  }
  let normalized = await toSquareJpegCover(coverData);
  if (normalized) return normalized;
  const firstCoverTrack = allTracks.find((track) => track.cover);
  if (!firstCoverTrack) return null;
  coverData = await loadSearchCover(firstCoverTrack.cover);
  normalized = await toSquareJpegCover(coverData);
  return normalized;
}

async function forkPlaylist() {
  if (forkLoading.value) return;
  forkLoading.value = true;
  forkError.value = "";
  try {
    const result = await loadAllPlaylistTracks(props.playlist.source, String(props.playlist.id));
    const allTracks = (result.tracks || []).map((track) => ({
      ...track,
      source: props.playlist.source,
      source_name: sourceLabel.value,
    }));
    const coverData = await resolveForkCover(allTracks);
    const detail = await library.forkPlaylist({
      title: props.playlist.title,
      description: props.playlist.description || "",
      coverData,
      tracks: allTracks,
    });
    window.Quasar?.Notify?.create({
      message: "已 Fork 到我的歌单",
      type: "positive",
      icon: false,
      position: "top-right",
      timeout: 2400,
      progress: true,
    });
    emit("open-user-playlist", detail.playlist);
  } catch (cause) {
    forkError.value = String(cause?.message || cause || "Fork 歌单失败");
  } finally {
    forkLoading.value = false;
  }
}
</script>

<template>
  <main class="playlist-page" aria-label="歌单详情">
    <header class="playlist-hero">
      <div class="hero-art"><img v-if="image" :src="image" alt="" /><DesktopIcon v-else name="playlist" /></div>
      <div class="hero-info">
        <small>{{ sourceLabel }} · 歌单</small>
        <h1 :title="playlist.title">{{ playlist.title }}</h1>
        <p v-if="playlist.description" class="hero-description" :title="playlist.description">{{ playlist.description }}</p>
        <p class="hero-meta">{{ playlist.author || '未知创建者' }}<span v-if="playlist.song_count"> · {{ playlist.song_count }} 首歌曲</span></p>
        <div class="hero-actions">
          <button type="button" :disabled="!tracks.length" title="将歌单加入播放列表并从第一首开始" @click="playAll"><DesktopIcon name="play" />播放全部</button>
          <button type="button" :aria-pressed="favorite" :disabled="favoriteLoading" :title="favorite ? '取消收藏' : '收藏歌单'" @click="toggleFavorite"><DesktopIcon name="heart" />{{ favorite ? '已收藏' : '收藏' }}</button>
          <button type="button" class="fork" :disabled="forkLoading" title="复制整张歌单到我的歌单" @click="forkPlaylist"><DesktopIcon name="playlist" />{{ forkLoading ? '正在 Fork…' : 'Fork' }}</button>
        </div>
        <p v-if="favoriteError" class="favorite-error" role="alert">{{ favoriteError }}</p>
        <p v-if="forkError" class="favorite-error" role="alert">{{ forkError }}</p>
      </div>
    </header>
    <TrackTable v-if="tracks.length" class="playlist-track-table" :rows="tracks" :source="playlist.source" :source-name="sourceLabel" aria-label="歌单曲目" />
    <div class="track-status" aria-live="polite">
      <span v-if="loading">正在加载曲目…</span>
      <template v-else-if="error">{{ error }} <button type="button" @click="load">重试</button></template>
      <button v-else-if="nextPage" type="button" @click="load">加载更多曲目</button>
      <span v-else-if="!tracks.length">暂无可展示的曲目</span>
      <span v-else-if="playlist.song_count > tracks.length">平台公开了 {{ tracks.length }} 首曲目</span>
    </div>
  </main>
</template>

<style scoped>
.playlist-page { display: flex; min-height: 0; flex: 1; flex-direction: column; overflow: auto; padding: 24px var(--page-edge); }
.playlist-hero { display: flex; align-items: center; flex-shrink: 0; gap: clamp(15px, 2.6vw, 28px); margin-bottom: 20px; }
.hero-art { position: relative; flex: 0 0 clamp(110px, 14vw, 150px); aspect-ratio: 1; display: grid; place-items: center; overflow: hidden; border-radius: 12px; background: #ffffff14; }
.hero-art img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
.hero-art .desktop-icon { width: 35%; height: 35%; opacity: .5; }
.hero-info { min-width: 0; display: flex; flex-direction: column; align-items: flex-start; }
.hero-info h1 { display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; font-size: clamp(22px, 2.6vw, 32px); font-weight: 650; line-height: 1.25; margin: 5px 0 8px; overflow-wrap: anywhere; }
.hero-description { display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; margin: 0 0 6px; line-height: 1.5; font-size: 13px; }
.hero-info small, .hero-meta { color: var(--muted); font-size: 13px; }
.hero-meta { margin: 0; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.hero-actions { display: flex; flex-wrap: wrap; gap: 9px; margin-top: 12px; }
.hero-actions button, .track-status button { display: inline-flex; align-items: center; gap: 6px; color: white; background: #ffffff10; border: 1px solid #ffffff20; border-radius: 20px; padding: 7px 14px; font-size: 13px; cursor: pointer; }
.hero-actions button:disabled { cursor: default; opacity: .5; }
.hero-actions button:hover:not(:disabled), .track-status button:hover { filter: brightness(1.12); }
.hero-actions button:first-child { background: var(--red); border-color: transparent; }
.hero-actions .desktop-icon { width: 15px; height: 15px; }
.hero-actions button[aria-pressed="true"] { border-color: rgba(250, 59, 85, .65); background: rgba(250, 59, 85, .16); color: #ffdce2; }
.hero-actions button.fork { border-color: rgba(255, 255, 255, .18); }
.hero-actions button.fork:hover:not(:disabled) { border-color: rgba(250, 59, 85, .5); background: rgba(250, 59, 85, .12); }
.favorite-error { margin: 8px 0 0; color: #ff9aa8; font-size: 11px; }
.playlist-track-table { flex: 1; min-height: 155px; }
.track-status { min-height: 30px; flex-shrink: 0; padding: 12px 0 0; color: #bfbfc6; text-align: center; font-size: 12px; }
</style>
