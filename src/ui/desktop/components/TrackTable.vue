<script setup>
import { computed, onBeforeUnmount, ref } from "vue";
import { usePlayerStore } from "../../../logic/playerStore";
import { platformDisplayName } from "../../../logic/settingsStore";
import { useUserLibrary } from "../../../logic/userLibraryStore";
import DesktopIcon from "./DesktopIcon.vue";
import PlayingWave from "./PlayingWave.vue";
import SearchCover from "./SearchCover.vue";

const props = defineProps({
  rows: { type: Array, default: () => [] },
  total: { type: Number, default: 0 },
  source: { type: String, default: "" },
  sourceName: { type: String, default: "" },
  ariaLabel: { type: String, default: "歌曲列表" },
  rowHeight: { type: Number, default: 58 },
  sequenceStart: { type: Number, default: 1 },
  indexMode: { type: String, default: "sequence", validator: (value) => ["sequence", "rank"].includes(value) },
  emphasizeTop: { type: Number, default: 0 },
  likeEnabled: { type: Boolean, default: true },
});
const emit = defineEmits(["virtual-scroll"]);
const player = usePlayerStore();
const library = useUserLibrary();
const scrollArea = ref(null);
const columnCount = ref(6);
function updateColumns({ width }) {
  // Quasar's spacer rows must span only the columns visible at this container width.
  columnCount.value = width <= 459 ? 4 : width <= 579 ? 5 : 6;
}
const likeError = ref("");
let likeErrorTimer = 0;
const rowCount = computed(() => Math.max(Number(props.total) || 0, props.rows.length));

function trackWithSource(track) {
  const source = track.source || props.source;
  return {
    ...track,
    ...(source ? { source } : {}),
    ...(source ? {
      source_name: platformDisplayName(source, track.source_name || props.sourceName),
    } : {}),
  };
}

function isCurrentTrack(track) {
  const source = track.source || props.source;
  const current = player.currentTrack;
  return Boolean(current && source && String(current.id) === String(track.id) && current.source === source);
}

function playTrack(index) {
  player.playFromList(props.rows, index, props.source);
}

function isLiked(track) {
  return library.isTrackLiked(trackWithSource(track));
}

function isLikePending(track) {
  return library.isLikePending(trackWithSource(track));
}

async function toggleLike(track) {
  if (!props.likeEnabled) return;
  const playable = trackWithSource(track);
  likeError.value = "";
  window.clearTimeout(likeErrorTimer);
  try {
    await library.toggleTrackLike(playable);
  } catch (cause) {
    likeError.value = String(cause?.message || cause || "喜欢操作失败");
    likeErrorTimer = window.setTimeout(() => {
      likeError.value = "";
    }, 4200);
  }
}

function indexLabel(track, index) {
  if (props.indexMode === "rank" && Number(track.rank) > 0) return track.rank;
  return props.sequenceStart + index;
}

function isTopRank(track) {
  return props.indexMode === "rank"
    && props.emphasizeTop > 0
    && Number(track.rank) > 0
    && Number(track.rank) <= props.emphasizeTop;
}

function trackKey(track, index) {
  return `${track.source || props.source || "track"}:${track.id || index}:${index}`;
}

function formatDuration(seconds) {
  const value = Number(seconds) || 0;
  if (!value) return "—";
  return `${String(Math.floor(value / 60)).padStart(2, "0")}:${String(value % 60).padStart(2, "0")}`;
}

function rowsForRange(from, size) {
  return Array.from({ length: size }, (_, offset) => props.rows[from + offset] || null);
}

onBeforeUnmount(() => window.clearTimeout(likeErrorTimer));
</script>

<template>
  <div class="track-table">
    <q-resize-observer :debounce="0" @resize="updateColumns" />
    <p v-if="likeError" class="track-table-error" role="alert">{{ likeError }}</p>
    <div
      ref="scrollArea"
      data-page-scroll class="track-table-scroll"
      role="region"
      tabindex="0"
      :aria-label="ariaLabel"
    >
      <q-virtual-scroll
        type="table"
        flat
        square
        separator="none"
        class="track-table-virtual"
        :items-size="rowCount"
        :items-fn="rowsForRange"
        :virtual-scroll-item-size="rowHeight"
        :virtual-scroll-sticky-size-start="38"
        :table-colspan="columnCount"
        :scroll-target="scrollArea"
        @virtual-scroll="emit('virtual-scroll', $event)"
      >
        <template #before>
          <caption class="track-table-caption">{{ ariaLabel }}</caption>
          <thead>
            <tr>
              <th scope="col" class="track-number-column">#</th>
              <th scope="col" class="track-title-column">标题</th>
              <th scope="col" class="track-artist-column">歌手</th>
              <th scope="col" class="track-album-column">专辑</th>
              <th scope="col" class="track-like-column">喜欢</th>
              <th scope="col" class="track-duration-column">时长</th>
            </tr>
          </thead>
        </template>

        <template #default="{ item: track, index }">
          <tr
            v-if="track"
            :key="trackKey(track, index)"
            class="track-table-row"
            :class="{ 'track-table-row--active': isCurrentTrack(track) }"
            @click="playTrack(index)"
          >
            <td class="track-index-cell">
              <PlayingWave v-if="isCurrentTrack(track)" :playing="player.isPlaying" />
              <span v-else :class="{ 'track-index--top': isTopRank(track) }">{{ indexLabel(track, index) }}</span>
            </td>
            <td>
              <div class="track-title-cell">
                <button type="button" class="track-cover-button" :aria-label="`播放 ${track.title}`" @click.stop="playTrack(index)">
                  <SearchCover :cover="track.cover" />
                </button>
                <div class="track-title-copy">
                  <strong :title="track.title">{{ track.title }}</strong>
                  <small v-if="track.artist" :title="track.artist">{{ track.artist }}</small>
                </div>
              </div>
            </td>
            <td class="track-artist-cell" :title="track.artist">{{ track.artist || "未知歌手" }}</td>
            <td class="track-album-cell" :title="track.album">{{ track.album || "未知专辑" }}</td>
            <td class="track-like-cell">
              <button
                v-if="likeEnabled"
                type="button"
                class="track-like-button"
                :class="{ 'is-liked': isLiked(track) }"
                :aria-label="isLiked(track) ? `从我喜欢的音乐移除 ${track.title}` : `将 ${track.title} 加入我喜欢的音乐`"
                :aria-pressed="isLiked(track)"
                :disabled="isLikePending(track)"
                :title="isLiked(track) ? '取消喜欢' : '喜欢'"
                @click.stop="toggleLike(track)"
              >
                <DesktopIcon name="heart" />
              </button>
            </td>
            <td class="track-duration-cell">{{ formatDuration(track.duration_seconds) }}</td>
          </tr>
          <tr v-else :key="`placeholder-${index}`" class="track-table-row track-table-row--placeholder" aria-hidden="true">
            <td class="track-index-cell"><span class="track-placeholder-index"></span></td>
            <td>
              <div class="track-title-cell">
                <span class="track-placeholder-cover"></span>
                <span class="track-title-copy">
                  <span class="track-placeholder-line track-placeholder-line--title"></span>
                  <span class="track-placeholder-line track-placeholder-line--album"></span>
                </span>
              </div>
            </td>
            <td class="track-artist-cell"><span class="track-placeholder-line track-placeholder-line--artist"></span></td>
            <td class="track-album-cell"><span class="track-placeholder-line track-placeholder-line--album"></span></td>
            <td class="track-like-cell"><span class="track-placeholder-like"></span></td>
            <td class="track-duration-cell"><span class="track-placeholder-line track-placeholder-line--duration"></span></td>
          </tr>
        </template>
      </q-virtual-scroll>
    </div>
  </div>
</template>

<style scoped>
.track-table {
  container-type: inline-size;
  position: relative;
  display: flex;
  min-width: 0;
  min-height: 0;
  flex: 1;
  flex-direction: column;
}
.track-table-error {
  position: absolute;
  z-index: 4;
  top: 46px;
  right: 12px;
  max-width: min(420px, calc(100% - 24px));
  margin: 0;
  padding: 7px 10px;
  border: 1px solid rgba(250, 59, 85, .34);
  border-radius: 6px;
  background: rgba(43, 20, 27, .95);
  color: #ffb5bf;
  font-size: 12px;
  line-height: 1.45;
  box-shadow: 0 8px 24px rgba(0, 0, 0, .3);
}
.track-table-scroll {
  min-width: 0;
  min-height: 0;
  flex: 1;
  overflow: auto;
  outline: none;
  overscroll-behavior: contain;
  scrollbar-width: thin;
}
.track-table-scroll:focus-visible {
  box-shadow: inset 0 0 0 1px rgba(250, 59, 85, .34);
}
.track-table :deep(.q-virtual-scroll),
.track-table :deep(.q-markup-table),
.track-table :deep(.q-table__container) {
  background: transparent;
  box-shadow: none;
}
.track-table :deep(.q-markup-table) {
  overflow: visible;
}
.track-table :deep(.q-virtual-scroll__padding) {
  background: none;
}
.track-table :deep(table) {
  width: 100%;
  min-width: 580px;
  table-layout: fixed;
  border-collapse: separate;
  border-spacing: 0;
  color: #c4c4cc;
  font-size: 13px;
}
.track-table-caption {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
  white-space: nowrap;
}
.track-table :deep(thead th) {
  position: sticky;
  z-index: 2;
  top: 0;
  height: 38px;
  padding: 0 12px;
  border-bottom: 1px solid var(--line);
  background: transparent;
  -webkit-backdrop-filter: blur(16px);
  backdrop-filter: blur(18px);
  color: var(--muted);
  font-size: 12px;
  font-weight: 600;
  text-align: left;
}
.track-table :deep(.track-number-column) { width: 50px; text-align: center; }
.track-table :deep(.track-title-column) { width: 32%; }
.track-table :deep(.track-artist-column) { width: 17%; }
.track-table :deep(.track-album-column) { width: 21%; }
.track-table :deep(.track-like-column) { width: 52px; text-align: center; }
.track-table :deep(.track-duration-column) { width: 62px; text-align: right; }
.track-table :deep(.track-table-row) { height: 58px; cursor: pointer; }
.track-table :deep(.track-table-row td) {
  height: 58px;
  padding: 7px 12px;
  overflow: hidden;
  border-bottom: 1px solid rgba(255, 255, 255, .045);
  background: transparent;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.track-table :deep(.track-table-row:hover td) {
  background: rgba(255, 255, 255, .035);
}
.track-table :deep(.track-table-row--active td),
.track-table :deep(.track-table-row--active:hover td) {
  background: rgba(250, 59, 85, .09);
}
.track-table :deep(.track-table-row--placeholder) {
  cursor: default;
}
.track-table :deep(.track-table-row--placeholder:hover td) {
  background: transparent;
}
.track-table :deep(.track-index-cell) {
  color: #8d8d99;
  font-variant-numeric: tabular-nums;
  font-weight: 620;
  text-align: center;
}
.track-table :deep(.track-index--top) {
  color: #ff8e9c;
}
.track-table :deep(.track-title-cell) {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 10px;
}
.track-table :deep(.track-title-copy) {
  display: grid;
  min-width: 0;
  gap: 2px;
}
.track-table :deep(.track-cover-button) {
  position: relative;
  display: grid;
  width: 38px;
  height: 38px;
  flex: 0 0 38px;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 7px;
  background: transparent;
  cursor: pointer;
}
.track-table :deep(.track-cover-button:focus-visible) {
  outline: 2px solid rgba(250, 59, 85, .72);
  outline-offset: 2px;
}
.track-table :deep(.track-cover-button .song-cover) {
  width: 38px;
  height: 38px;
  flex-basis: 38px;
  border-radius: 7px;
}
.track-table :deep(.track-title-copy strong),
.track-table :deep(.track-title-copy small) {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.track-table :deep(.track-title-copy strong) {
  color: var(--text);
  font-size: 13px;
  font-weight: 580;
}
.track-table :deep(.track-title-copy small) {
  color: var(--muted);
  font-size: 12px;
  font-weight: 400;
  display: none;
}
.track-table :deep(.track-like-cell) {
  text-align: center;
}
.track-table :deep(.track-like-button) {
  display: grid;
  width: 27px;
  height: 27px;
  place-items: center;
  margin: 0 auto;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--muted);
  cursor: pointer;
}
.track-table :deep(.track-like-button:hover:not(:disabled)) {
  background: rgba(250, 59, 85, .12);
  color: #ff93a3;
}
.track-table :deep(.track-like-button:focus-visible) {
  outline: 2px solid rgba(250, 59, 85, .65);
  outline-offset: 1px;
}
.track-table :deep(.track-like-button:disabled) {
  cursor: wait;
  opacity: .45;
}
.track-table :deep(.track-like-button .desktop-icon) {
  width: 17px;
  height: 17px;
  color: currentColor;
  stroke-width: 1.6;
}
.track-table :deep(.track-like-button.is-liked) {
  color: var(--red);
}
.track-table :deep(.track-like-button.is-liked .desktop-icon) {
  fill: currentColor;
}
.track-table :deep(.track-duration-cell) {
  color: var(--muted);
  font-variant-numeric: tabular-nums;
  text-align: right;
}
.track-placeholder-cover,
.track-placeholder-index,
.track-placeholder-like,
.track-placeholder-line {
  display: block;
  background: rgba(255, 255, 255, .075);
  animation: track-placeholder-pulse 1.45s ease-in-out infinite;
}
.track-placeholder-cover {
  width: 38px;
  height: 38px;
  flex: 0 0 38px;
  border-radius: 7px;
}
.track-placeholder-index {
  width: 12px;
  height: 9px;
  margin: 0 auto;
  border-radius: 4px;
}
.track-placeholder-like {
  width: 16px;
  height: 16px;
  margin: 0 auto;
  border-radius: 50%;
}
.track-placeholder-line {
  height: 8px;
  border-radius: 4px;
}
.track-placeholder-line--title { width: min(190px, 70%); }
.track-placeholder-line--artist { width: 76px; }
.track-placeholder-line--album { width: min(150px, 70%); }
.track-placeholder-line--duration {
  width: 32px;
  margin-left: auto;
}
@keyframes track-placeholder-pulse {
  0%, 100% { opacity: .45; }
  50% { opacity: 1; }
}
@container (max-width: 579px) {
  .track-table :deep(table) { min-width: 0; }
  .track-table :deep(.track-title-column) { width: auto; }
  .track-table :deep(.track-album-column),
  .track-table :deep(.track-album-cell) { display: none; }
}
@container (max-width: 459px) {
  .track-table :deep(.track-artist-column),
  .track-table :deep(.track-artist-cell) { display: none; }
  .track-table :deep(.track-title-copy small) { display: block; }
  .track-table :deep(.track-number-column) { width: 32px; }
  .track-table :deep(.track-like-column) { width: 38px; }
  .track-table :deep(.track-duration-column) { width: 50px; }
  .track-table :deep(thead th), .track-table :deep(.track-table-row td) { padding-inline: 5px; }
}
@media (prefers-reduced-motion: reduce) {
  .track-placeholder-cover,
  .track-placeholder-index,
  .track-placeholder-like,
  .track-placeholder-line {
    animation: none;
  }
}
</style>
