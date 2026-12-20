<script setup>
import { vRevealSelection } from "../../shared/usePageScroll";
import { computed, ref, watch } from "vue";
import { useNavigation } from "../../../logic/navigation";
import { discoveryPlatforms } from "../../../logic/platformOptions";
import { platformDisplayName } from "../../../logic/settingsStore";
import { useRankings } from "../../../logic/useRankings";
import MobileAppHeader from "../components/MobileAppHeader.vue";
import MobileCover from "../components/MobileCover.vue";
import MobileIcon from "../components/MobileIcon.vue";
import MobileTrackRow from "../components/MobileTrackRow.vue";

const emit = defineEmits(["search", "open-menu", "open-profile"]);
const props = defineProps({ route: { type: Object, required: true } });
const { updateRoute } = useNavigation();
const scroll = ref(null);
const source = computed(() => props.route.source);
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
  displayTotal,
  virtualTotal,
  rowsForRange,
  requestAllTracks,
  retryBoards,
  retryTracks,
} = useRankings(() => source.value, () => props.route.board);

const currentSource = computed(() => platformDisplayName(source.value, source.value));

watch([source, selectedBoardId], () => {
  if (scroll.value) scroll.value.scrollTop = 0;
});

function chooseSource(id) {
  if (source.value !== id) updateRoute({ source: id, board: "" });
}

function handleScroll(event) {
  if (event.currentTarget.scrollTop > 0) requestAllTracks();
}
</script>

<template>
  <main ref="scroll" class="mobile-page-scroll rankings-page" aria-label="排行榜" @scroll.passive="handleScroll">
    <div class="mobile-page-body">
      <MobileAppHeader
        @open-menu="emit('open-menu')"
        @search="emit('search', $event)"
        @open-profile="emit('open-profile')"
      />

      <div v-reveal-selection="source" class="m-pill-row ranking-sources" aria-label="榜单平台">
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
          <strong>榜单加载失败</strong>
          <p>{{ boardError }}</p>
          <button type="button" class="m-secondary-button" @click="retryBoards">重新加载</button>
        </div>
        <div v-else v-reveal-selection="selectedBoardId" data-page-scroll class="ranking-board-row">
          <button
            v-for="board in boards"
            :key="board.id"
            type="button"
            :class="['ranking-board-card', { 'is-active': selectedBoardId === board.id }]"
            :aria-pressed="selectedBoardId === board.id"
            @click="updateRoute({ board: board.id })"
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
              <h2>{{ selectedBoard.name }}</h2>
              <p>{{ displayTotal ? `共 ${displayTotal} 首` : "平台实时榜单" }}</p>
            </div>
            <span v-if="loadingAll" class="ranking-live-state">载入中…</span>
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
            <strong>曲目加载失败</strong>
            <p>{{ trackError }}</p>
            <button type="button" class="m-secondary-button" @click="retryTracks">重新加载</button>
          </div>
          <div v-else-if="!virtualTotal" class="m-state" role="status">这个榜单暂时没有公开曲目</div>
          <q-virtual-scroll
            v-else
            :key="selectedBoardId"
            class="ranking-track-list"
            :items-size="trackError ? tracks.length : virtualTotal"
            :items-fn="rowsForRange"
            :scroll-target="scroll"
            :virtual-scroll-item-size="68"
          >
            <template #default="{ item: track, index }">
              <MobileTrackRow
                v-if="track"
                :key="`${track.id}:${index}`"
                :track="track"
                :index="index"
                :source="source"
                :source-name="currentSource"
                :rank="Number(track.rank) || index + 1"
                :emphasize-top="3"
                :queue="tracks"
              />
              <div v-else :key="index" class="ranking-placeholder" aria-hidden="true"><span class="m-skeleton"></span></div>
            </template>
          </q-virtual-scroll>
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

.ranking-sources { padding-top: 10px; }

.ranking-board-section {
  margin-top: 16px;
}

.ranking-board-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 20px 10px;
  color: var(--m-muted);
  font-family: "SFMono-Regular", monospace;
  font-size: 12px;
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
  font-size: 11px;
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
  font-size: 12px;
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
  font-size: 11px;
  letter-spacing: .1em;
}

.ranking-track-list {
  padding: 0 10px;
}

.ranking-track-list :deep(.m-track-row), .ranking-placeholder { height: 68px; }
.ranking-placeholder { display: flex; align-items: center; padding: 0 14px; }
.ranking-placeholder span { width: 65%; height: 14px; }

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
  font-size: 12px;
}

.ranking-inline-error button {
  border: 0;
  background: transparent;
  color: #fff;
  font-size: 12px;
}
</style>
