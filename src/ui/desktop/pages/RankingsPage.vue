<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { defaultSearchSource, searchPlatforms } from "../../../logic/searchService";
import { usePlayerStore } from "../../../logic/playerStore";
import { useRankings } from "../../../logic/useRankings";
import DesktopIcon from "../components/DesktopIcon.vue";
import SearchCover from "../components/SearchCover.vue";

const ROW_HEIGHT = 58;
const OVERSCAN_ROWS = 5;
const MAX_VIRTUAL_TRACKS = 1000;

const source = ref(defaultSearchSource);
const player = usePlayerStore();
const scrollArea = ref(null);
const scrollTop = ref(0);
const viewportHeight = ref(0);
let resizeObserver = null;
const {
  boards,
  boardLoading,
  boardError,
  selectedBoard,
  selectedBoardId,
  tracks,
  trackLoading,
  loadingAll,
  trackError,
  total,
  selectBoard,
  requestAllTracks,
  retryBoards,
  retryTracks,
} = useRankings(() => source.value);

const numberFormatter = new Intl.NumberFormat("zh-CN");
const compactFormatter = new Intl.NumberFormat("zh-CN", {
  notation: "compact",
  maximumFractionDigits: 1,
});

const currentSourceLabel = computed(
  () => searchPlatforms.find((platform) => platform.id === source.value)?.label || source.value,
);
const displayTotal = computed(() => total.value || selectedBoard.value?.track_count || 0);
const virtualTotal = computed(
  () => Math.min(MAX_VIRTUAL_TRACKS, Math.max(total.value, tracks.value.length)),
);
const virtualHeight = computed(() => virtualTotal.value * ROW_HEIGHT);
const virtualStart = computed(
  () => Math.max(0, Math.floor(scrollTop.value / ROW_HEIGHT) - OVERSCAN_ROWS),
);
const virtualOffset = computed(() => virtualStart.value * ROW_HEIGHT);
const visibleRows = computed(() => {
  const start = virtualStart.value;
  const visibleCount = Math.ceil(
    Math.max(viewportHeight.value, ROW_HEIGHT) / ROW_HEIGHT,
  ) + OVERSCAN_ROWS * 2;
  const end = Math.min(virtualTotal.value, start + visibleCount);
  return Array.from({ length: Math.max(0, end - start) }, (_, offset) => {
    const index = start + offset;
    return { index, track: tracks.value[index] || null };
  });
});

function measureViewport() {
  viewportHeight.value = scrollArea.value?.clientHeight || 0;
}

function resetScroll() {
  if (scrollArea.value) scrollArea.value.scrollTop = 0;
  scrollTop.value = 0;
}

function handleScroll(event) {
  const top = Math.max(0, event.currentTarget.scrollTop || 0);
  scrollTop.value = top;
  if (top > 0) requestAllTracks();
}

function selectSource(sourceId) {
  if (source.value !== sourceId) source.value = sourceId;
}

function boardMeta(board) {
  if (board.update_note) return board.update_note;
  if (board.track_count) return `${formatNumber(board.track_count)} 首曲目`;
  return "平台实时榜单";
}

function formatNumber(value) {
  return numberFormatter.format(Number(value) || 0);
}

function formatCompact(value) {
  return compactFormatter.format(Number(value) || 0);
}

function formatDuration(seconds) {
  const value = Number(seconds) || 0;
  if (!value) return "—";
  return `${Math.floor(value / 60)}:${String(value % 60).padStart(2, "0")}`;
}

function toTrack(track) {
  return {
    ...track,
    source: source.value,
    source_name: currentSourceLabel.value,
  };
}

function isCurrentTrack(track) {
  return player.currentTrack?.id === track.id && player.currentTrack?.source === source.value;
}

function playTrack(track) {
  player.play(toTrack(track));
}

function playAll() {
  if (tracks.value.length) {
    player.setQueue(tracks.value.map(toTrack), { index: 0, autoplay: true });
  }
}

watch(selectedBoardId, async () => {
  resetScroll();
  await nextTick();
  measureViewport();
}, { flush: "post" });

onMounted(() => {
  measureViewport();
  if (typeof ResizeObserver !== "undefined" && scrollArea.value) {
    resizeObserver = new ResizeObserver(measureViewport);
    resizeObserver.observe(scrollArea.value);
  }
});

onBeforeUnmount(() => {
  resizeObserver?.disconnect();
});
</script>

<template>
  <main class="rankings-page" aria-label="排行榜">
    <header class="rankings-heading">
      <div class="rankings-heading-copy">
        <span class="rankings-kicker">LIVE CHARTS</span>
        <div class="rankings-title-line">
          <h1>排行榜</h1>
          <p>跟随各音乐平台，发现此刻正在流行的声音</p>
        </div>
      </div>
      <nav class="rankings-platforms" aria-label="榜单平台">
        <button
          v-for="platform in searchPlatforms"
          :key="platform.id"
          type="button"
          :aria-pressed="source === platform.id"
          @click="selectSource(platform.id)"
        >{{ platform.label }}</button>
      </nav>
    </header>

    <div class="rankings-workspace">
      <aside class="ranking-directory" aria-label="平台榜单目录">
        <header class="ranking-directory-header">
          <div>
            <strong>{{ currentSourceLabel }}</strong>
            <span>{{ boardLoading ? "同步中" : `${boards.length} 个榜单` }}</span>
          </div>
          <DesktopIcon name="ranking" />
        </header>

        <div v-if="boardLoading" class="ranking-directory-state" role="status">
          <q-spinner-dots color="primary" size="26px" />
          <span>正在获取平台榜单…</span>
        </div>
        <div v-else-if="boardError" class="ranking-directory-state ranking-directory-error" role="alert">
          <span>{{ boardError }}</span>
          <button type="button" @click="retryBoards">重试</button>
        </div>
        <div v-else class="ranking-board-scroll">
          <button
            v-for="board in boards"
            :key="board.id"
            type="button"
            class="ranking-board-item"
            :class="{ 'ranking-board-item--active': selectedBoardId === board.id }"
            :aria-pressed="selectedBoardId === board.id"
            @click="selectBoard(board.id)"
          >
            <span class="ranking-board-cover"><SearchCover :cover="board.cover" fill /></span>
            <span class="ranking-board-copy">
              <strong :title="board.name">{{ board.name }}</strong>
              <small>{{ boardMeta(board) }}</small>
            </span>
          </button>
        </div>
      </aside>

      <section class="rankings-detail" :aria-busy="trackLoading || loadingAll">
        <template v-if="selectedBoard">
          <header :key="selectedBoard.id" class="ranking-hero">
            <div class="ranking-hero-art">
              <SearchCover :cover="selectedBoard.cover" fill />
            </div>
            <div class="ranking-hero-copy">
              <span class="ranking-hero-source">{{ currentSourceLabel }} · 平台榜单</span>
              <h2>{{ selectedBoard.name }}</h2>
              <p class="ranking-hero-description">
                {{ selectedBoard.description || "平台榜单与曲目会实时更新。" }}
              </p>
              <div class="ranking-hero-meta">
                <span v-if="displayTotal">{{ formatNumber(displayTotal) }} 首曲目</span>
                <span v-if="selectedBoard.update_note">{{ selectedBoard.update_note }}</span>
                <span v-if="selectedBoard.play_count">{{ formatCompact(selectedBoard.play_count) }} 次播放</span>
              </div>
              <button type="button" class="ranking-play-all" :disabled="!tracks.length" @click="playAll">
                <DesktopIcon name="play" />播放全部
              </button>
            </div>
          </header>

          <section class="ranking-track-panel" aria-label="榜单曲目">
            <header class="ranking-columns" aria-hidden="true">
              <span>#</span>
              <span>歌曲</span>
              <span class="ranking-column-album">专辑</span>
              <span class="ranking-column-duration">时长</span>
            </header>
            <div
              ref="scrollArea"
              class="ranking-track-scroll"
              tabindex="0"
              :aria-label="`榜单曲目，共 ${formatNumber(displayTotal)} 首`"
              @scroll.passive="handleScroll"
            >
              <div v-if="trackLoading && !tracks.length" class="ranking-track-state" role="status">
                <q-spinner-dots color="primary" size="28px" />
                <span>正在加载榜单曲目…</span>
              </div>
              <div v-else-if="trackError && !tracks.length" class="ranking-track-state ranking-track-state--error" role="alert">
                <span>{{ trackError }}</span>
                <button type="button" @click="retryTracks">重试</button>
              </div>
              <div v-else-if="!virtualTotal" class="ranking-track-state" role="status">
                <DesktopIcon name="music" />
                <span>这个榜单暂时没有公开曲目</span>
              </div>
              <div
                v-else
                class="ranking-track-canvas"
                role="list"
                :aria-label="`榜单曲目，共 ${formatNumber(virtualTotal)} 首`"
                :style="{ height: `${virtualHeight}px` }"
              >
                <div class="ranking-track-window" :style="{ transform: `translateY(${virtualOffset}px)` }">
                  <div
                    v-for="row in visibleRows"
                    :key="row.track ? `${row.track.rank}-${row.track.id}` : `placeholder-${row.index}`"
                    class="ranking-track-row"
                    :class="{
                      'ranking-track-row--placeholder': !row.track,
                      'ranking-track-row--active': row.track && isCurrentTrack(row.track),
                    }"
                    role="listitem"
                    :tabindex="row.track ? 0 : -1"
                    @click="row.track && playTrack(row.track)"
                    @keydown.enter="row.track && playTrack(row.track)"
                  >
                    <template v-if="row.track">
                      <span class="ranking-position" :class="{ 'ranking-position--podium': row.track.rank <= 3 }">{{ row.track.rank }}</span>
                      <div class="ranking-track-main">
                        <span class="ranking-track-cover"><SearchCover :cover="row.track.cover" /></span>
                        <span class="ranking-track-copy">
                          <strong :title="row.track.title">{{ row.track.title }}</strong>
                          <small :title="row.track.artist">{{ row.track.artist || "未知歌手" }}</small>
                        </span>
                      </div>
                      <span class="ranking-album" :title="row.track.album">{{ row.track.album || "—" }}</span>
                      <span class="ranking-duration">{{ formatDuration(row.track.duration_seconds) }}</span>
                    </template>
                    <template v-else>
                      <span class="ranking-position">{{ row.index + 1 }}</span>
                      <div class="ranking-track-main">
                        <span class="ranking-track-cover ranking-track-skeleton"></span>
                        <span class="ranking-track-copy">
                          <span class="ranking-placeholder-line ranking-placeholder-line--title"></span>
                          <span class="ranking-placeholder-line ranking-placeholder-line--artist"></span>
                        </span>
                      </div>
                      <span class="ranking-album"><span class="ranking-placeholder-line ranking-placeholder-line--album"></span></span>
                      <span class="ranking-duration"><span class="ranking-placeholder-line ranking-placeholder-line--duration"></span></span>
                    </template>
                  </div>
                </div>
              </div>
            </div>
            <div v-if="trackError && tracks.length" class="ranking-track-notice" role="alert">
              <span>{{ trackError }}</span>
              <button type="button" @click="retryTracks">重试</button>
            </div>
          </section>
        </template>

        <div v-else-if="boardLoading" class="ranking-detail-state" role="status">
          <q-spinner-dots color="primary" size="30px" />
          <span>正在同步平台排行榜…</span>
        </div>
        <div v-else class="ranking-detail-state">
          <DesktopIcon name="ranking" />
          <span>{{ boardError ? "切换平台或重试后查看榜单" : "这个平台暂时没有可展示的榜单" }}</span>
        </div>
      </section>
    </div>
  </main>
</template>

<style scoped>
.rankings-page {
  display: flex;
  flex: 1;
  min-height: 0;
  flex-direction: column;
  padding: 22px clamp(20px, 4vw, 42px) 24px;
}
.rankings-heading {
  display: flex;
  flex-shrink: 0;
  align-items: flex-end;
  justify-content: space-between;
  gap: 24px;
  padding-bottom: 15px;
  border-bottom: 1px solid var(--line);
}
.rankings-heading-copy {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 5px;
}
.rankings-kicker {
  color: #8c8c98;
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 9px;
  letter-spacing: .18em;
}
.rankings-title-line {
  display: flex;
  min-width: 0;
  align-items: baseline;
  flex-wrap: wrap;
  gap: 8px 20px;
}
.rankings-title-line h1 {
  margin: 0;
  font-size: clamp(23px, 3vw, 31px);
  font-weight: 660;
  letter-spacing: -.035em;
  line-height: 1.2;
}
.rankings-title-line p {
  margin: 0;
  color: var(--muted);
  font-size: 12px;
}
.rankings-platforms {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 20px;
  overflow-x: auto;
  scrollbar-width: none;
  white-space: nowrap;
}
.rankings-platforms::-webkit-scrollbar { display: none; }
.rankings-platforms button {
  flex: 0 0 auto;
  padding: 5px 1px 7px;
  border: 0;
  border-bottom: 2px solid transparent;
  background: transparent;
  color: var(--muted);
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
}
.rankings-platforms button:hover,
.rankings-platforms button[aria-pressed="true"] {
  border-bottom-color: var(--red);
  color: var(--text);
}
.rankings-workspace {
  display: grid;
  min-height: 0;
  flex: 1;
  grid-template-columns: minmax(228px, 272px) minmax(0, 1fr);
  gap: clamp(16px, 2.2vw, 26px);
  padding-top: 18px;
}
.ranking-directory {
  display: flex;
  min-height: 0;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: rgba(11, 12, 18, .38);
  box-shadow: 0 18px 48px rgba(0, 0, 0, .12);
}
.ranking-directory-header {
  display: flex;
  min-height: 56px;
  flex: 0 0 auto;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 14px;
  border-bottom: 1px solid var(--line);
}
.ranking-directory-header > div {
  display: grid;
  min-width: 0;
  gap: 3px;
}
.ranking-directory-header strong {
  overflow: hidden;
  font-size: 12px;
  font-weight: 620;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.ranking-directory-header span {
  color: var(--muted);
  font-size: 10px;
}
.ranking-directory-header .desktop-icon {
  width: 17px;
  height: 17px;
  flex: 0 0 auto;
  color: #7e7e8a;
}
.ranking-directory-state {
  display: flex;
  min-height: 180px;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  padding: 20px;
  color: var(--muted);
  font-size: 11px;
  line-height: 1.55;
  text-align: center;
}
.ranking-directory-error button,
.ranking-track-state button,
.ranking-track-notice button {
  padding: 6px 11px;
  border: 1px solid rgba(255, 255, 255, .14);
  border-radius: 6px;
  background: rgba(255, 255, 255, .05);
  color: var(--text);
  font-size: 11px;
  cursor: pointer;
}
.ranking-directory-error button:hover,
.ranking-track-state button:hover,
.ranking-track-notice button:hover {
  background: rgba(255, 255, 255, .11);
}
.ranking-board-scroll {
  min-height: 0;
  flex: 1;
  overflow: auto;
  padding: 7px;
  scrollbar-width: thin;
}
.ranking-board-item {
  display: flex;
  width: 100%;
  min-width: 0;
  align-items: center;
  gap: 10px;
  padding: 8px;
  border: 1px solid transparent;
  border-radius: 8px;
  background: transparent;
  color: inherit;
  text-align: left;
  cursor: pointer;
}
.ranking-board-item:hover {
  background: rgba(255, 255, 255, .045);
}
.ranking-board-item--active,
.ranking-board-item--active:hover {
  border-color: rgba(250, 59, 85, .36);
  background: linear-gradient(90deg, rgba(250, 59, 85, .18), rgba(250, 59, 85, .055));
}
.ranking-board-cover {
  width: 46px;
  height: 46px;
  flex: 0 0 46px;
  overflow: hidden;
  border-radius: 7px;
  background: rgba(255, 255, 255, .06);
}
.ranking-board-cover :deep(.song-cover),
.ranking-hero-art :deep(.song-cover),
.ranking-track-cover :deep(.song-cover) {
  width: 100%;
  height: 100%;
  min-width: 0;
  min-height: 0;
  border-radius: inherit;
}
.ranking-board-copy {
  display: grid;
  min-width: 0;
  align-content: center;
  gap: 4px;
}
.ranking-board-copy strong,
.ranking-board-copy small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.ranking-board-copy strong {
  font-size: 12px;
  font-weight: 580;
}
.ranking-board-copy small {
  color: var(--muted);
  font-size: 10px;
}
.rankings-detail {
  display: flex;
  min-width: 0;
  min-height: 0;
  flex-direction: column;
}
.ranking-hero {
  display: flex;
  flex-shrink: 0;
  gap: clamp(12px, 1.8vw, 20px);
  padding: 10px 14px;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: 12px;
  background:
    radial-gradient(circle at 7% 12%, rgba(250, 59, 85, .16), transparent 34%),
    linear-gradient(135deg, rgba(255, 255, 255, .075), rgba(255, 255, 255, .018));
}
.ranking-hero-art {
  width: clamp(70px, 8vw, 88px);
  aspect-ratio: 1;
  flex: 0 0 auto;
  overflow: hidden;
  border-radius: 8px;
  background: rgba(255, 255, 255, .07);
  box-shadow: 0 8px 20px rgba(0, 0, 0, .22);
}
.ranking-hero-copy {
  display: flex;
  min-width: 0;
  flex-direction: column;
  align-items: flex-start;
  justify-content: center;
}
.ranking-hero-source {
  color: #b4b4be;
  font-size: 9px;
  font-weight: 600;
  letter-spacing: .06em;
}
.ranking-hero-copy h2 {
  max-width: 100%;
  margin: 3px 0 4px;
  overflow: hidden;
  font-size: clamp(18px, 2.1vw, 24px);
  font-weight: 670;
  letter-spacing: -.035em;
  line-height: 1.15;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.ranking-hero-description {
  display: -webkit-box;
  max-width: 720px;
  overflow: hidden;
  margin: 0;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 1;
  color: #c2c2ca;
  font-size: 11px;
  line-height: 1.4;
}
.ranking-hero-meta {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
  margin-top: 6px;
}
.ranking-hero-meta span {
  padding: 2px 6px;
  border: 1px solid rgba(255, 255, 255, .09);
  border-radius: 5px;
  background: rgba(255, 255, 255, .045);
  color: #aeadb7;
  font-size: 9px;
}
.ranking-play-all {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  margin-top: 8px;
  padding: 6px 12px;
  border: 0;
  border-radius: 6px;
  background: var(--red);
  color: #fff;
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
}
.ranking-play-all:disabled {
  cursor: default;
  opacity: .45;
}
.ranking-play-all .desktop-icon {
  width: 13px;
  height: 13px;
}
.ranking-track-panel {
  position: relative;
  display: flex;
  min-height: 220px;
  flex: 1;
  flex-direction: column;
  margin-top: 14px;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: rgba(11, 12, 18, .32);
}
.ranking-columns,
.ranking-track-row {
  display: grid;
  grid-template-columns: 52px minmax(0, 1.7fr) minmax(100px, .72fr) 58px;
  align-items: center;
  gap: 8px;
}
.ranking-columns {
  min-height: 36px;
  flex: 0 0 auto;
  padding: 0 16px;
  border-bottom: 1px solid var(--line);
  color: var(--muted);
  font-size: 10px;
  font-weight: 600;
}
.ranking-columns > span:first-child { text-align: center; }
.ranking-column-duration { text-align: right; }
.ranking-track-scroll {
  min-height: 0;
  flex: 1;
  overflow: auto;
  outline: none;
  overscroll-behavior: contain;
  scrollbar-width: thin;
}
.ranking-track-scroll:focus-visible {
  box-shadow: inset 0 0 0 1px rgba(250, 59, 85, .34);
}
.ranking-track-canvas {
  position: relative;
  width: 100%;
}
.ranking-track-window {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  will-change: transform;
}
.ranking-track-row {
  box-sizing: border-box;
  height: 58px;
  min-height: 58px;
  padding: 7px 16px;
  border-bottom: 1px solid rgba(255, 255, 255, .045);
  cursor: pointer;
  outline: none;
}
.ranking-track-row:hover { background: rgba(255, 255, 255, .035); }
.ranking-track-row:focus-visible {
  box-shadow: inset 0 0 0 1px rgba(250, 59, 85, .45);
}
.ranking-track-row--active,
.ranking-track-row--active:hover {
  background: rgba(250, 59, 85, .09);
}
.ranking-track-row--placeholder:hover { background: transparent; }
.ranking-track-row--placeholder { cursor: default; }
.ranking-position {
  color: #8d8d99;
  font-size: 13px;
  font-variant-numeric: tabular-nums;
  font-weight: 620;
  text-align: center;
}
.ranking-position--podium { color: #ff8e9c; }
.ranking-track-main {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 10px;
}
.ranking-track-cover {
  width: 38px;
  height: 38px;
  flex: 0 0 38px;
  overflow: hidden;
  border-radius: 6px;
  background: rgba(255, 255, 255, .06);
}
.ranking-track-cover :deep(.song-cover) { border-radius: 6px; }
.ranking-track-skeleton,
.ranking-placeholder-line {
  background: rgba(255, 255, 255, .075);
  animation: ranking-placeholder-pulse 1.45s ease-in-out infinite;
}
.ranking-track-skeleton { border-radius: 6px; }
.ranking-placeholder-line {
  display: block;
  height: 8px;
  border-radius: 4px;
}
.ranking-placeholder-line--title {
  width: min(220px, 72%);
  height: 9px;
}
.ranking-placeholder-line--artist { width: 96px; }
.ranking-placeholder-line--album { width: min(180px, 72%); }
.ranking-placeholder-line--duration {
  width: 32px;
  margin-left: auto;
}
.ranking-track-copy {
  display: grid;
  min-width: 0;
  gap: 3px;
}
.ranking-track-copy strong,
.ranking-track-copy small,
.ranking-album {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.ranking-track-copy strong {
  font-size: 12px;
  font-weight: 580;
}
.ranking-track-copy small,
.ranking-album,
.ranking-duration {
  color: var(--muted);
  font-size: 11px;
}
.ranking-duration {
  font-variant-numeric: tabular-nums;
  text-align: right;
}
.ranking-track-state {
  display: flex;
  min-height: 180px;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 11px;
  padding: 24px;
  color: var(--muted);
  font-size: 12px;
  text-align: center;
}
.ranking-track-state .desktop-icon {
  width: 28px;
  height: 28px;
  opacity: .5;
}
.ranking-track-state--error { color: #ff9aa8; }
.ranking-track-notice {
  display: flex;
  min-height: 39px;
  flex: 0 0 auto;
  align-items: center;
  justify-content: center;
  gap: 9px;
  padding: 6px 16px;
  border-top: 1px solid var(--line);
  color: #ff9aa8;
  font-size: 11px;
}
@keyframes ranking-placeholder-pulse {
  0%, 100% { opacity: .42; }
  50% { opacity: .9; }
}
@media (prefers-reduced-motion: reduce) {
  .ranking-track-skeleton,
  .ranking-placeholder-line { animation: none; }
}
.ranking-detail-state {
  display: flex;
  min-height: 240px;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  color: var(--muted);
  font-size: 12px;
}
.ranking-detail-state .desktop-icon {
  width: 32px;
  height: 32px;
  opacity: .42;
}
@media (max-width: 1040px) {
  .rankings-workspace { grid-template-columns: minmax(210px, 246px) minmax(0, 1fr); }
  .ranking-columns,
  .ranking-track-row { grid-template-columns: 46px minmax(0, 1fr) 54px; }
  .ranking-column-album,
  .ranking-album { display: none; }
}
@media (max-width: 760px) {
  .rankings-page {
    overflow: auto;
    padding: 18px 16px 24px;
  }
  .rankings-heading {
    align-items: flex-start;
    flex-direction: column;
    gap: 12px;
  }
  .rankings-title-line { gap: 4px 14px; }
  .rankings-platforms { width: 100%; gap: 17px; }
  .rankings-workspace {
    display: flex;
    min-height: auto;
    flex-direction: column;
    padding-top: 14px;
  }
  .ranking-directory { min-height: auto; flex: none; }
  .ranking-board-scroll {
    display: flex;
    gap: 6px;
    padding: 7px;
    overflow-x: auto;
    overflow-y: hidden;
  }
  .ranking-board-item {
    width: 212px;
    flex: 0 0 212px;
  }
  .rankings-detail { min-height: auto; }
  .ranking-hero { padding: 10px 12px; }
  .ranking-hero-art { width: 72px; }
  .ranking-track-panel {
    min-height: 320px;
    flex: none;
  }
  .ranking-track-scroll { max-height: 52vh; }
}
@media (max-width: 480px) {
  .ranking-hero-copy h2 { white-space: normal; }
  .ranking-hero-art { width: 62px; }
  .ranking-hero-meta span:last-child { display: none; }
  .ranking-columns,
  .ranking-track-row { grid-template-columns: 38px minmax(0, 1fr) 48px; gap: 5px; }
  .ranking-columns,
  .ranking-track-row { padding-inline: 10px; }
  .ranking-track-cover { width: 34px; height: 34px; flex-basis: 34px; }
}
</style>
