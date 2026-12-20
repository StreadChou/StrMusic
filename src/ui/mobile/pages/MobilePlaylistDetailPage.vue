<script setup>
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { useFavoritePlaylists } from "../../../logic/favoritePlaylistStore";
import { usePlayerStore } from "../../../logic/playerStore";
import { loadAllPlaylistTracks } from "../../../logic/playlistService";
import { loadSearchCover } from "../../../logic/searchService";
import { platformDisplayName } from "../../../logic/settingsStore";
import { usePlaylistTracks } from "../../../logic/usePlaylistTracks";
import { useUserLibrary } from "../../../logic/userLibraryStore";
import { coverSeed, coverTone } from "../utils";
import { showMobileToast } from "../useMobileToast";
import MobileCover from "../components/MobileCover.vue";
import MobileEmptyState from "../components/MobileEmptyState.vue";
import MobileIcon from "../components/MobileIcon.vue";
import MobilePlaylistCoverSheet from "../components/MobilePlaylistCoverSheet.vue";
import MobilePlaylistEditSheet from "../components/MobilePlaylistEditSheet.vue";
import MobileSheet from "../components/MobileSheet.vue";
import MobileSubHeader from "../components/MobileSubHeader.vue";
import MobileTrackList from "../components/MobileTrackList.vue";
import MobileUserCover from "../components/MobileUserCover.vue";

const props = defineProps({
  kind: { type: String, required: true },
  source: { type: String, default: "" },
  remoteId: { type: String, default: "" },
  playlistId: { type: Number, default: null },
  initialPlaylist: { type: Object, default: null },
});
const emit = defineEmits(["back", "open-local-playlist", "discover", "deleted"]);

const player = usePlayerStore();
const library = useUserLibrary();
const favorites = useFavoritePlaylists();
const isRemote = computed(() => props.kind === "remote");
const isLiked = computed(() => props.kind === "liked");
const isLocal = computed(() => props.kind === "local");
const remoteState = isRemote.value
  ? usePlaylistTracks(props.source, props.remoteId)
  : null;
const localLoading = ref(false);
const localError = ref("");
const actionError = ref("");
const favoriteLoading = ref(false);
const forkLoading = ref(false);
const editOpen = ref(false);
const coverOpen = ref(false);
const deleteOpen = ref(false);
const busy = ref(false);
const dialogError = ref("");

const remotePlaylist = computed(() => {
  const playlist = props.initialPlaylist || {};
  return {
    ...playlist,
    source: props.source,
    id: props.remoteId,
    title: playlist.title || "歌单详情",
    song_count: Number(playlist.song_count ?? playlist.songCount) || 0,
  };
});
const localDetail = computed(() => library.details.value[props.playlistId] || null);
const playlist = computed(() => {
  if (isRemote.value) return remotePlaylist.value;
  if (isLiked.value) return library.likedPlaylist.value;
  return localDetail.value?.playlist
    || (props.playlistId ? library.getCachedUserPlaylist(props.playlistId) : null);
});
const tracks = computed(() => {
  if (isRemote.value) return remoteState?.tracks.value || [];
  if (isLiked.value) return library.likedTracks.value;
  return localDetail.value?.tracks || [];
});
const loading = computed(
  () => (isRemote.value ? remoteState?.loading.value : localLoading.value) || false,
);
const listError = computed(
  () => (isRemote.value ? remoteState?.error.value : localError.value) || "",
);
const nextPage = computed(
  () => (isRemote.value ? remoteState?.nextPage.value : 0) || 0,
);
const title = computed(
  () => playlist.value?.title || (isLiked.value ? "我喜欢的音乐" : "歌单详情"),
);
const sourceLabel = computed(() => platformDisplayName(
  playlist.value?.source,
  "在线音乐",
));
const songCount = computed(
  () => Number(playlist.value?.song_count ?? playlist.value?.songCount)
    || Number(playlist.value?.trackCount)
    || tracks.value.length,
);
const trackCount = computed(
  () => Number(playlist.value?.trackCount) || tracks.value.length,
);
const createdAt = computed(() => {
  const value = Number(playlist.value?.createdAt || 0);
  if (!value) return "";
  return new Intl.DateTimeFormat("zh-CN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
  }).format(new Date(value * 1000));
});
const metaText = computed(() => {
  if (isRemote.value) {
    return [
      playlist.value?.author || "未知创建者",
      songCount.value ? `${songCount.value} 首歌曲` : "",
      sourceLabel.value,
    ].filter(Boolean).join(" · ");
  }
  return [
    `${trackCount.value} 首歌曲`,
    createdAt.value,
  ].filter(Boolean).join(" · ");
});
const displayDescription = computed(() => playlist.value?.description || "");
const favorite = computed(
  () => isRemote.value && favorites.isFavoritePlaylist(remotePlaylist.value),
);
const canDelete = computed(() => isLocal.value && Boolean(playlist.value));
const tone = computed(() => coverTone(coverSeed(playlist.value)));
const subheaderTitle = computed(() => {
  if (isLiked.value) return "喜欢的音乐";
  if (isLocal.value) return "我的歌单";
  return "歌单";
});
const playbackSource = computed(() => isRemote.value ? playlist.value.source : "");
const canLoadMore = computed(
  () => isRemote.value && Boolean(nextPage.value) && !loading.value && !listError.value,
);
const showLimitedTracks = computed(
  () => isRemote.value
    && !loading.value
    && tracks.value.length > 0
    && songCount.value > tracks.value.length
    && !nextPage.value,
);

async function loadLocal({ force = false } = {}) {
  if (isRemote.value) return;
  localLoading.value = true;
  localError.value = "";
  try {
    if (isLiked.value) {
      await library.loadUserLibrary({ force });
      return;
    }
    if (!props.playlistId) return;
    await library.loadUserPlaylist(props.playlistId, { force });
  } catch (cause) {
    localError.value = String(cause?.message || cause || "歌单加载失败");
  } finally {
    localLoading.value = false;
  }
}

function load() {
  actionError.value = "";
  if (isRemote.value) {
    void remoteState?.load();
    return;
  }
  void loadLocal({ force: true });
}

function loadMore() {
  if (!canLoadMore.value) return;
  void remoteState?.load();
}

function playAll() {
  if (tracks.value.length) player.setQueue(tracks.value, { source: playbackSource.value });
}

async function toggleFavorite() {
  if (!isRemote.value || favoriteLoading.value) return;
  favoriteLoading.value = true;
  actionError.value = "";
  try {
    const nextFavorite = await favorites.toggleFavoritePlaylist(remotePlaylist.value);
    showMobileToast(nextFavorite ? "已收藏这张歌单" : "已取消收藏");
  } catch (cause) {
    actionError.value = String(cause?.message || cause || "收藏操作失败");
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
  context.fillStyle = "#15171e";
  context.fillRect(0, 0, outputSize, outputSize);
  context.drawImage(image, (outputSize - width) / 2, (outputSize - height) / 2, width, height);
  try {
    return canvas.toDataURL("image/jpeg", 0.9);
  } catch {
    return null;
  }
}

async function resolveForkCover(allTracks) {
  let coverData = playlist.value.cover ? await loadSearchCover(playlist.value.cover) : null;
  let normalized = await toSquareJpegCover(coverData);
  if (normalized) return normalized;
  const firstCoverTrack = allTracks.find((track) => track.cover);
  if (!firstCoverTrack) return null;
  coverData = await loadSearchCover(firstCoverTrack.cover);
  normalized = await toSquareJpegCover(coverData);
  return normalized;
}

async function forkPlaylist() {
  if (!isRemote.value || forkLoading.value) return;
  forkLoading.value = true;
  actionError.value = "";
  try {
    const result = await loadAllPlaylistTracks(
      playlist.value.source,
      String(playlist.value.id),
    );
    const allTracks = (result.tracks || []).map((track) => ({
      ...track,
      source: playlist.value.source,
      source_name: sourceLabel.value,
    }));
    const coverData = await resolveForkCover(allTracks);
    const detail = await library.forkPlaylist({
      title: playlist.value.title,
      description: playlist.value.description || "",
      coverData,
      tracks: allTracks,
    });
    showMobileToast("已 Fork 到我的歌单");
    emit("open-local-playlist", detail.playlist);
  } catch (cause) {
    actionError.value = String(cause?.message || cause || "Fork 歌单失败");
  } finally {
    forkLoading.value = false;
  }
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
    showMobileToast("歌单信息已更新");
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
    showMobileToast("歌单封面已更新");
  } catch (cause) {
    dialogError.value = String(cause?.message || cause || "封面保存失败");
  } finally {
    busy.value = false;
  }
}

async function removePlaylist() {
  if (!playlist.value || !isLocal.value) return;
  busy.value = true;
  try {
    await library.removePlaylist(playlist.value);
    deleteOpen.value = false;
    showMobileToast("歌单已删除");
    emit("deleted");
  } catch (cause) {
    dialogError.value = String(cause?.message || cause || "删除歌单失败");
    showMobileToast(dialogError.value, "error");
  } finally {
    busy.value = false;
  }
}

watch(
  [() => props.kind, () => props.playlistId],
  () => {
    if (!isRemote.value) void loadLocal();
  },
  { immediate: true },
);

watch([tracks, playbackSource], ([items, source]) => {
  player.predictPlayback(items, { source });
}, { immediate: true });

onBeforeUnmount(() => player.clearPlaybackPrediction());
</script>

<template>
  <main
    :class="[
      'mobile-page-scroll',
      'playlist-detail-page',
      {
        'is-liked': isLiked,
        'is-remote': isRemote,
      },
    ]"
    :style="tone"
    aria-label="歌单详情"
  >
    <div class="mobile-page-body playlist-detail-body">
      <MobileSubHeader :title="subheaderTitle" @back="emit('back')">
        <template #actions>
          <button
            v-if="canDelete"
            type="button"
            class="m-icon-button m-icon-button--plain"
            aria-label="更多操作"
            @click="deleteOpen = true"
          >
            <MobileIcon name="more" />
          </button>
        </template>
      </MobileSubHeader>

      <div v-if="localLoading && !playlist && !isRemote" class="playlist-detail-loading">
        <span class="m-spinner"></span>
        <span>正在读取歌单…</span>
      </div>
      <div v-else-if="localError && !playlist && !isRemote" class="m-state">
        <span class="m-state-mark"><MobileIcon name="playlist" /></span>
        <strong>歌单暂时打不开</strong>
        <p>{{ localError }}</p>
        <button type="button" class="m-secondary-button" @click="load">重新读取</button>
      </div>
      <template v-else-if="playlist">
        <section class="playlist-detail-hero">
          <span class="playlist-detail-hero-glow" aria-hidden="true"></span>
          <div class="playlist-detail-cover">
            <MobileUserCover v-if="!isRemote" :playlist="playlist" fill />
            <MobileCover v-else :cover="playlist.cover" empty-icon="playlist" fill />
          </div>
          <div class="playlist-detail-info">
            <div class="playlist-detail-copy">
              <h1>{{ title }}</h1>
              <p v-if="displayDescription">{{ displayDescription }}</p>
              <small>{{ metaText }}</small>
            </div>

            <div class="playlist-detail-actions">
              <button
                type="button"
                class="m-primary-button playlist-detail-play"
                :disabled="!tracks.length"
                @click="playAll"
              >
                <MobileIcon name="play" />播放全部
              </button>
              <template v-if="isRemote">
                <button
                  type="button"
                  :class="['playlist-detail-icon-action', { 'is-active': favorite }]"
                  :disabled="favoriteLoading"
                  @click="toggleFavorite"
                >
                  <MobileIcon name="heart" />
                  <span>{{ favorite ? "已收藏" : "收藏" }}</span>
                </button>
                <button
                  type="button"
                  class="playlist-detail-icon-action"
                  :disabled="forkLoading"
                  @click="forkPlaylist"
                >
                  <MobileIcon name="playlist" />
                  <span>{{ forkLoading ? "复制中" : "Fork" }}</span>
                </button>
              </template>
              <template v-else>
                <button
                  type="button"
                  class="playlist-detail-icon-action"
                  aria-label="更换封面"
                  @click="openCover"
                >
                  <MobileIcon name="edit" />
                  <span>封面</span>
                </button>
                <button
                  v-if="isLocal"
                  type="button"
                  class="playlist-detail-icon-action"
                  aria-label="编辑歌单"
                  @click="openEdit"
                >
                  <MobileIcon name="settings" />
                  <span>编辑</span>
                </button>
              </template>
            </div>
          </div>
        </section>

        <p v-if="actionError" class="playlist-detail-error" role="alert">{{ actionError }}</p>

        <section class="playlist-detail-tracks" aria-label="歌单曲目">
          <div v-if="loading && !tracks.length" class="playlist-detail-skeleton" aria-busy="true">
            <div v-for="index in 6" :key="index">
              <span class="m-skeleton"></span>
              <span class="m-skeleton"></span>
              <span class="m-skeleton"></span>
            </div>
          </div>
          <div v-else-if="listError && !tracks.length" class="m-state">
            <span class="m-state-mark"><MobileIcon name="music" /></span>
            <strong>曲目加载失败</strong>
            <p>{{ listError }}</p>
            <button type="button" class="m-secondary-button" @click="load">重新加载</button>
          </div>
          <MobileTrackList
            v-else-if="tracks.length"
            :tracks="tracks"
            :source="isRemote ? playlist.source : ''"
            :source-name="isRemote ? sourceLabel : ''"
            :empty-title="isLiked ? '还没有喜欢的歌曲' : '这张歌单还是空的'"
          />
          <MobileEmptyState
            v-else
            :icon="isLiked ? 'heart' : 'playlist'"
            :title="isLiked ? '还没有喜欢的歌曲' : '这张歌单还是空的'"
            :description="isLiked
              ? '在搜索结果、排行榜或公开歌单里点击爱心，歌曲会出现在这里。'
              : isRemote
                ? '平台可能限制了曲目访问，可以稍后再试。'
                : '可以通过 Fork 公开歌单创建带曲目的歌单，或等待后续支持直接添加歌曲。'"
            :action="isLiked ? '去发现音乐' : ''"
            @action="emit('discover')"
          />

          <div v-if="listError && tracks.length" class="playlist-detail-inline-error">
            <span>{{ listError }}</span>
            <button type="button" @click="load">重试</button>
          </div>
          <button
            v-if="canLoadMore"
            type="button"
            class="playlist-detail-more m-secondary-button"
            @click="loadMore"
          >加载更多曲目</button>
          <p v-else-if="showLimitedTracks" class="playlist-detail-limited">
            平台当前公开了 {{ tracks.length }} 首曲目
          </p>
        </section>
      </template>
    </div>

    <MobilePlaylistEditSheet
      v-if="playlist && isLocal"
      :open="editOpen"
      :playlist="playlist"
      :busy="busy"
      :error="dialogError"
      @close="closeEdit"
      @save="saveEdit"
    />
    <MobilePlaylistCoverSheet
      v-if="playlist && !isRemote"
      :open="coverOpen"
      :playlist="playlist"
      :tracks="tracks"
      :busy="busy"
      :error="dialogError"
      @close="closeCover"
      @save="saveCover"
    />
    <MobileSheet
      :open="deleteOpen"
      title="删除这张歌单？"
      kicker="DELETE / PLAYLIST"
      subtitle="歌单会从音乐库中移除，已下载到其他列表中的歌曲不受影响。"
      compact
      @close="deleteOpen = false"
    >
      <div class="playlist-detail-delete">
        <span class="playlist-detail-delete-art">
          <MobileUserCover :playlist="playlist" fill />
        </span>
        <div>
          <strong>{{ playlist?.title }}</strong>
          <p>{{ trackCount }} 首歌曲</p>
        </div>
      </div>
      <p v-if="dialogError" class="playlist-detail-error" role="alert">{{ dialogError }}</p>
      <template #footer>
        <button type="button" class="m-secondary-button" :disabled="busy" @click="deleteOpen = false">保留歌单</button>
        <button type="button" class="playlist-detail-delete-button" :disabled="busy" @click="removePlaylist">
          {{ busy ? "正在删除…" : "确认删除" }}
        </button>
      </template>
    </MobileSheet>
  </main>
</template>

<style scoped>
.playlist-detail-page {
  background:
    radial-gradient(circle at 84% 4%, hsla(var(--cover-hue-alt), 52%, 32%, .16), transparent 31%),
    radial-gradient(circle at 8% 34%, hsla(var(--cover-hue), 46%, 25%, .1), transparent 29%),
    transparent;
}

.playlist-detail-page.is-liked {
  background:
    radial-gradient(circle at 84% 5%, rgba(255, 77, 99, .14), transparent 32%),
    radial-gradient(circle at 10% 34%, rgba(240, 191, 135, .05), transparent 28%),
    transparent;
}

.playlist-detail-body {
  padding-bottom: calc(30px + var(--m-dock-clearance));
}

.playlist-detail-loading {
  display: flex;
  min-height: 420px;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 13px;
  color: #7c7d88;
  font-size: 10px;
}

.playlist-detail-hero {
  position: relative;
  display: grid;
  grid-template-columns: clamp(98px, 30vw, 136px) minmax(0, 1fr);
  align-items: center;
  gap: 18px 16px;
  padding: 20px 20px 0;
}

.playlist-detail-hero-glow {
  position: absolute;
  z-index: -1;
  top: 0;
  left: 15%;
  width: 60%;
  height: 170px;
  border-radius: 50%;
  background: hsla(var(--cover-hue-alt), 55%, 44%, .08);
  filter: blur(55px);
}

.playlist-detail-cover {
  width: 100%;
  aspect-ratio: 1;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, .12);
  border-radius: 23px;
  background: rgba(255, 255, 255, .045);
  box-shadow: 0 20px 42px rgba(0, 0, 0, .3);
}

.playlist-detail-cover :deep(.m-user-cover),
.playlist-detail-cover :deep(.m-cover) {
  width: 100%;
  height: 100%;
  border-radius: inherit;
}

.playlist-detail-info { display: contents; }

.playlist-detail-copy {
  display: grid;
  min-width: 0;
  gap: 4px;
}

.playlist-detail-copy h1 {
  display: -webkit-box;
  overflow: hidden;
  margin: 0;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 3;
  color: #f8f4ef;
  font-size: clamp(20px, 5.5vw, 26px);
  font-weight: 680;
  letter-spacing: -.05em;
  line-height: 1.25;
  overflow-wrap: anywhere;
}

.playlist-detail-copy p {
  display: -webkit-box;
  overflow: hidden;
  margin: 0;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  color: #8b8892;
  font-size: 12px;
  line-height: 1.55;
}

.playlist-detail-copy small {
  overflow: hidden;
  color: var(--m-muted);
  font-size: 12px;
  line-height: 1.5;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.playlist-detail-actions {
  grid-column: 1 / -1;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.playlist-detail-actions > .playlist-detail-play {
  min-height: 42px;
  min-width: 96px;
  white-space: nowrap;
  flex: 1;
  padding: 0 8px;
}

.playlist-detail-play .mobile-icon {
  width: 14px;
  height: 14px;
  fill: currentColor;
}

.playlist-detail-icon-action {
  display: inline-flex;
  min-width: 68px;
  min-height: 42px;
  align-items: center;
  justify-content: center;
  gap: 5px;
  padding: 2px 10px;
  border: 1px solid rgba(255, 255, 255, .09);
  border-radius: 14px;
  background: rgba(255, 255, 255, .035);
  color: var(--m-text);
  font: inherit;
  font-size: 12px;
  cursor: pointer;
}

.playlist-detail-icon-action:disabled {
  cursor: default;
  opacity: .45;
}

.playlist-detail-icon-action .mobile-icon {
  width: 14px;
  height: 14px;
}

.playlist-detail-icon-action.is-active {
  border-color: rgba(255, 77, 99, .28);
  background: rgba(255, 77, 99, .09);
  color: #ff98a5;
}

.playlist-detail-icon-action.is-active .mobile-icon {
  fill: currentColor;
}

.playlist-detail-error {
  margin: 10px 22px 0;
  color: #ff9aa7;
  font-size: 9px;
  line-height: 1.5;
}

.playlist-detail-tracks {
  margin-top: 25px;
}

.playlist-detail-skeleton {
  display: grid;
  gap: 7px;
  padding: 0 19px;
}

.playlist-detail-skeleton > div {
  display: flex;
  min-height: 68px;
  align-items: center;
  gap: 11px;
}

.playlist-detail-skeleton > div span:first-child {
  width: 50px;
  height: 50px;
  flex: 0 0 50px;
  border-radius: 12px;
}

.playlist-detail-skeleton > div span:nth-child(2) {
  width: min(62%, 200px);
  height: 11px;
}

.playlist-detail-skeleton > div span:last-child {
  width: 42px;
  height: 8px;
  margin-left: auto;
}

.playlist-detail-inline-error {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  margin-top: 9px;
  color: #ff9ba7;
  font-size: 9px;
}

.playlist-detail-inline-error button {
  border: 0;
  background: transparent;
  color: #fff;
  font-size: 9px;
}

.playlist-detail-more {
  display: flex;
  width: fit-content;
  margin: 16px auto 0;
}

.playlist-detail-limited {
  margin: 17px 0 0;
  color: #5d5e69;
  font-size: 12px;
  text-align: center;
}

.playlist-detail-delete {
  display: flex;
  align-items: center;
  gap: 13px;
  padding: 13px;
  border: 1px solid rgba(255, 255, 255, .075);
  border-radius: 16px;
  background: rgba(255, 255, 255, .025);
}

.playlist-detail-delete-art {
  width: 54px;
  height: 54px;
  flex: 0 0 54px;
  overflow: hidden;
  border-radius: 13px;
}

.playlist-detail-delete-art :deep(.m-user-cover) {
  width: 100%;
  height: 100%;
  border-radius: inherit;
}

.playlist-detail-delete strong {
  color: #e5e3df;
  font-size: 12px;
}

.playlist-detail-delete p {
  margin: 3px 0 0;
  color: #6f707b;
  font-size: 12px;
}

.playlist-detail-delete-button {
  flex: 1;
  min-height: 42px;
  border: 1px solid rgba(255, 77, 99, .3);
  border-radius: 999px;
  background: rgba(255, 77, 99, .14);
  color: #ffc3ca;
  font: inherit;
  font-size: 11px;
  font-weight: 650;
}

@media (orientation: landscape) and (min-width: 500px) {
  .playlist-detail-hero {
    grid-template-columns: clamp(98px, 30dvh, 136px) minmax(0, 1fr);
    padding-top: 8px;
  }
  .playlist-detail-info { display: grid; min-width: 0; gap: 10px; }
  .playlist-detail-copy h1 { font-size: 21px; -webkit-line-clamp: 1; }
  .playlist-detail-copy p { -webkit-line-clamp: 1; }
  .playlist-detail-actions > .playlist-detail-play { flex: 0 1 140px; }
  .playlist-detail-tracks { margin-top: 14px; }
}
</style>
