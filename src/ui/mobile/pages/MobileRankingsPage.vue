<script setup>
import { computed, ref } from "vue";
import { defaultDiscoverySource, discoveryPlatforms } from "../../../logic/platformOptions";
import { platformDisplayName } from "../../../logic/settingsStore";
import { useRankings } from "../../../logic/useRankings";
import MobileAppHeader from "../components/MobileAppHeader.vue";
import MobileCover from "../components/MobileCover.vue";
import MobileIcon from "../components/MobileIcon.vue";
import MobileTrackRow from "../components/MobileTrackRow.vue";

const emit = defineEmits(["search", "open-menu", "open-profile"]);
const source = ref(defaultDiscoverySource);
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

const currentSource = computed(() => platformDisplayName(source.value, source.value));
const displayTotal = computed(() => total.value || selectedBoard.value?.track_count || 0);

function chooseSource(id) {
  if (source.value !== id) source.value = id;
}

function handleScroll(event) {
  if (event.currentTarget.scrollTop > 220 && tracks.value.length) {
    requestAllTracks();
  }
}

function retryAll() {
  if (boardError.value) retryBoards();
  else retryTracks();
}
</script>

<template>
  <main class="mobile-page-scroll rankings-page" aria-label="排行榜" @scroll.passive="handleScroll">
    <div class="mobile-page-body">
      <MobileAppHeader
        @open-menu="emit('open-menu')"
        @search="emit('search', $event)"
        @open-profile="emit('open-profile')"
      />

      <div class="m-pill-row ranking-sources" aria-label="榜单平台">
        <button
          v-for="platform in discoveryPlatforms"
          :key="platform.id"
          type="button"
          class="m-pill"
          :aria-pressed="source === platform.id"
          @click="chooseSource(platform.id)"
        >{{ platform.label }}</button>
      </div>

      <section class="ranking-board-section" aria-label="榜单目录">
        <header class="ranking-board-head">
          <span>{{ currentSource }}</span>
          <span>{{ boardLoading ? "同步中…" : `${boards.length} 个榜单` }}</span>
        </header>
        <div v-if="boardLoading" class="ranking-board-loading" aria-busy="true">
          <div v-for="index in 3" :key="index">
            <span class="m-skeleton"></span>
            <span class="m-skeleton"></span>
          </div>
        </div>
        <div v-else-if="boardError" class="m-state ranking-board-error">
          <span class="m-state-mark"><MobileIcon name="ranking" /></span>
          <strong>榜单暂时没有送达</strong>
          <p>{{ boardError }}</p>
          <button type="button" class="m-secondary-button" @click="retryBoards">重新加载</button>
        </div>
        <div v-else class="ranking-board-row">
          <button
            v-for="board in boards"
            :key="board.id"
            type="button"
            :class="['ranking-board-card', { 'is-active': selectedBoardId === board.id }]"
            @click="selectBoard(board.id)"
          >
            <span class="ranking-board-art">
              <MobileCover :cover="board.cover" fill />
              <span>{{ String(board.track_count || 0).padStart(2, "0") }}</span>
            </span>
            <strong>{{ board.name }}</strong>
            <small>{{ board.update_note || "实时更新" }}</small>
          </button>
        </div>
      </section>

      <template v-if="selectedBoard">
        <section class="ranking-tracks" aria-label="榜单曲目">
          <header class="m-section-head ranking-track-head">
            <div class="m-section-title">
              <h2>实时曲目</h2>
              <p>{{ displayTotal ? `共 ${displayTotal} 首` : "平台实时榜单" }}</p>
            </div>
            <span :class="['ranking-live-state', { 'is-loading': loadingAll }]">
              <i></i>{{ loadingAll ? "载入中" : "LIVE" }}
            </span>
          </header>

          <div v-if="trackLoading && !tracks.length" class="ranking-tracks-loading">
            <div v-for="index in 6" :key="index">
              <span class="m-skeleton"></span>
              <span class="m-skeleton"></span>
              <span class="m-skeleton"></span>
            </div>
          </div>
          <div v-else-if="trackError && !tracks.length" class="m-state">
            <span class="m-state-mark"><MobileIcon name="music" /></span>
            <strong>曲目暂时没有送达</strong>
            <p>{{ trackError }}</p>
            <button type="button" class="m-secondary-button" @click="retryAll">重新加载</button>
          </div>
          <div v-else class="ranking-track-list">
            <MobileTrackRow
              v-for="(track, index) in tracks"
              :key="`${track.id || index}:${index}`"
              :track="track"
              :index="index"
              :source="source"
              :source-name="currentSource"
              :rank="Number(track.rank) || index + 1"
              :emphasize-top="3"
              :queue="tracks"
            />
          </div>
          <div v-if="trackError && tracks.length" class="ranking-inline-error" role="alert">
            <span>{{ trackError }}</span>
            <button type="button" @click="retryTracks">重试</button>
          </div>
        </section>
      </template>
    </div>
  </main>
</template>

<style scoped>
.rankings-page {
  background:
    radial-gradient(circle at 85% 2%, rgba(255, 77, 99, .08), transparent 27%),
    transparent;
}

.ranking-board-section {
  margin-top: 16px;
}

.ranking-board-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 20px 10px;
  color: #6d6e7a;
  font-family: "SFMono-Regular", monospace;
  font-size: 8px;
  letter-spacing: .08em;
}

.ranking-board-row {
  display: grid;
  grid-auto-columns: 142px;
  grid-auto-flow: column;
  gap: 11px;
  overflow-x: auto;
  padding: 1px 20px 8px;
  scrollbar-width: none;
}

.ranking-board-row::-webkit-scrollbar {
  display: none;
}

.ranking-board-card {
  display: grid;
  min-width: 0;
  gap: 4px;
  padding: 7px 7px 9px;
  border: 1px solid rgba(255, 255, 255, .07);
  border-radius: 17px;
  background: rgba(255, 255, 255, .025);
  color: inherit;
  text-align: left;
  cursor: pointer;
}

.ranking-board-card.is-active {
  border-color: rgba(255, 77, 99, .36);
  background: linear-gradient(145deg, rgba(255, 77, 99, .15), rgba(255, 255, 255, .025));
}

.ranking-board-art {
  position: relative;
  display: block;
  width: 100%;
  aspect-ratio: 1.4;
  overflow: hidden;
  margin-bottom: 4px;
  border-radius: 11px;
}

.ranking-board-art :deep(.m-cover) {
  width: 100%;
  height: 100%;
  border-radius: inherit;
}

.ranking-board-art > span {
  position: absolute;
  right: 7px;
  bottom: 6px;
  color: rgba(255, 255, 255, .66);
  font-family: "SFMono-Regular", monospace;
  font-size: 7px;
}

.ranking-board-card strong {
  overflow: hidden;
  color: #ecebe8;
  font-size: 11px;
  font-weight: 610;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ranking-board-card small {
  overflow: hidden;
  color: #747581;
  font-size: 8px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ranking-board-loading {
  display: grid;
  grid-auto-columns: 142px;
  grid-auto-flow: column;
  gap: 11px;
  overflow: hidden;
  padding: 1px 20px;
}

.ranking-board-loading > div {
  display: grid;
  gap: 7px;
}

.ranking-board-loading span:first-child {
  aspect-ratio: 1.4;
  border-radius: 15px;
}

.ranking-board-loading span:last-child {
  width: 70%;
  height: 10px;
}

.ranking-board-error {
  min-height: 170px;
}

.ranking-tracks {
  margin-top: 18px;
}

.ranking-track-head {
  align-items: center;
}

.ranking-track-head .m-section-title h2 {
  font-size: 20px;
}

.ranking-live-state {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: #81818d;
  font-family: "SFMono-Regular", monospace;
  font-size: 7px;
  letter-spacing: .1em;
}

.ranking-live-state i {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--m-red);
  box-shadow: 0 0 8px rgba(255, 77, 99, .5);
}

.ranking-live-state.is-loading i {
  animation: ranking-pulse 1s ease-in-out infinite alternate;
}

@keyframes ranking-pulse {
  from { opacity: .28; }
  to { opacity: 1; }
}

.ranking-track-list {
  padding: 0 10px;
}

.ranking-tracks-loading {
  display: grid;
  gap: 5px;
  padding: 0 14px;
}

.ranking-tracks-loading > div {
  display: flex;
  align-items: center;
  gap: 11px;
  padding: 8px 4px;
}

.ranking-tracks-loading span:first-child {
  width: 50px;
  height: 50px;
  flex: 0 0 50px;
  border-radius: 12px;
}

.ranking-tracks-loading span:nth-child(2) {
  width: 48%;
  height: 25px;
}

.ranking-tracks-loading span:last-child {
  width: 16%;
  height: 10px;
  margin-left: auto;
}

.ranking-inline-error {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  margin: 8px 18px 0;
  color: #ff9ba7;
  font-size: 9px;
}

.ranking-inline-error button {
  border: 0;
  background: transparent;
  color: #fff;
  font-size: 9px;
}
</style>
