<script setup>
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import {
  buildLyricDisplayLines,
  findActiveLyricLineIndex,
} from "../../../logic/lyricDisplayService";
import { loadTrackLyrics, normalizeLyricLines } from "../../../logic/lyricsService";
import { useSettingsStore } from "../../../logic/settingsStore";
import { loadSearchCover } from "../../../logic/searchService";
import { loadTrackCover } from "../../../logic/trackCoverService";
import { useUserLibrary } from "../../../logic/userLibraryStore";
import { coverSeed, coverTone, formatPlaybackTime } from "../utils";
import { showMobileToast } from "../useMobileToast";
import MobileCover from "./MobileCover.vue";
import MobileIcon from "./MobileIcon.vue";
import MobileSheet from "./MobileSheet.vue";
import SleepTimerButton from "../../shared/SleepTimerButton.vue";

const props = defineProps({
  player: { type: Object, required: true },
  startWithQueue: { type: Boolean, default: false },
});
const emit = defineEmits(["close"]);

const settings = useSettingsStore();
const library = useUserLibrary();
const mode = ref("cover");
const queueOpen = ref(props.startWithQueue);
const coverImage = ref(null);
const lyricScroll = ref(null);
const previewLyricScroll = ref(null);
const lyricLines = ref([]);
const lyricsStatus = ref("idle");
const lyricsError = ref("");
const lineElements = ref([]);
const likeBusy = ref(false);
const seeking = ref(false);
const previewSeconds = ref(0);
let lyricRequestId = 0;
let coverRequestId = 0;
let manualScrollUntil = 0;

const track = computed(() => props.player.currentTrack || null);
const identity = computed(() => {
  if (!track.value) return "";
  return `${track.value.source || ""}:${track.value.id ?? ""}:${track.value.playback?.hash || ""}`;
});
const tone = computed(() => coverTone(coverSeed(track.value)));
const duration = computed(() => Math.max(0, Number(props.player.durationSeconds) || 0));
const position = computed(
  () => Math.min(Math.max(Number(props.player.positionSeconds) || 0, 0), duration.value || 0),
);
const progressPercent = computed(() => duration.value ? (position.value / duration.value) * 100 : 0);
const displayPosition = computed(() => (seeking.value ? previewSeconds.value : position.value));
const displayLyricLines = computed(
  () => buildLyricDisplayLines(lyricLines.value, settings.lyrics),
);
const activeLineIndex = computed(() => findActiveLyricLineIndex(
  displayLyricLines.value,
  displayPosition.value * 1000 + 40,
));
const playbackMeta = computed(() => {
  const source = props.player.resolvedSourceName
    || (props.player.isLoading ? "正在解析音源" : "在线音源");
  const quality = props.player.resolvedQuality
    || (props.player.isLoading ? "" : "自动音质");
  return quality ? `${source} · ${quality}` : source;
});
const buffering = computed(() => props.player.isLoading && props.player.isPlaying);
const liked = computed(() => Boolean(track.value && library.isTrackLiked(track.value)));
const likePending = computed(
  () => likeBusy.value || Boolean(track.value && library.isLikePending(track.value)),
);
const repeatLabel = computed(() => ({
  all: "列表循环",
  one: "单曲循环",
  off: "不循环",
})[props.player.repeatMode]);
const progressStyle = computed(() => ({ "--progress": `${progressPercent.value}%` }));

async function fetchCover() {
  const requestId = ++coverRequestId;
  const current = track.value;
  coverImage.value = null;
  if (!current) return;
  void loadSearchCover(current.cover)
    .then((image) => {
      if (requestId === coverRequestId && image && !coverImage.value) {
        coverImage.value = image;
      }
    })
    .catch(() => {});
  const image = await loadTrackCover(current).catch(() => null);
  if (requestId === coverRequestId) {
    coverImage.value = image || coverImage.value;
  }
}

async function fetchLyrics() {
  const requestId = ++lyricRequestId;
  lyricLines.value = [];
  lineElements.value = [];
  lyricsError.value = "";
  if (!track.value) {
    lyricsStatus.value = "idle";
    return;
  }
  lyricsStatus.value = "loading";
  try {
    const result = await loadTrackLyrics(track.value);
    if (requestId !== lyricRequestId) return;
    lyricLines.value = normalizeLyricLines(result.lines);
    lyricsStatus.value = lyricLines.value.length ? "ready" : "empty";
    await nextTick();
    scrollToActiveLine(true);
  } catch (cause) {
    if (requestId !== lyricRequestId) return;
    lyricsStatus.value = "error";
    lyricsError.value = String(cause?.message || cause || "歌词加载失败");
  }
}

function scrollToActiveLine(instant = false) {
  if (Date.now() < manualScrollUntil) return;
  const container = lyricScroll.value;
  const element = lineElements.value[activeLineIndex.value];
  if (!container || !element) return;
  const top = Math.max(0, element.offsetTop - container.clientHeight * .38);
  container.scrollTo({
    top,
    behavior: instant || window.matchMedia?.("(prefers-reduced-motion: reduce)").matches
      ? "auto"
      : "smooth",
  });
}

function scrollPreviewToActive(instant = false) {
  const container = previewLyricScroll.value;
  if (!container) return;
  const element = container.querySelectorAll(".now-playing-lyric-preview-line")[
    Math.max(activeLineIndex.value, 0)
  ];
  if (!element) return;
  const containerRect = container.getBoundingClientRect();
  const elementRect = element.getBoundingClientRect();
  const top = container.scrollTop
    + elementRect.top
    - containerRect.top
    - (container.clientHeight - elementRect.height) / 2;
  container.scrollTo({
    top: Math.max(0, top),
    behavior: instant || window.matchMedia?.("(prefers-reduced-motion: reduce)").matches
      ? "auto"
      : "smooth",
  });
}

function pauseAutoScroll() {
  manualScrollUntil = Date.now() + 3000;
}

function setLineElement(element, index) {
  if (element) lineElements.value[index] = element;
  else delete lineElements.value[index];
}

function seekToLine(line) {
  if (!line || !duration.value) return;
  props.player.seek(line.timeMs / 1000);
}

function secondsAt(event) {
  const rect = event.currentTarget.getBoundingClientRect();
  return rect.width && duration.value
    ? Math.min(duration.value, Math.max(0, ((event.clientX - rect.left) / rect.width) * duration.value))
    : 0;
}

function updatePreview(event) {
  if (duration.value) previewSeconds.value = secondsAt(event);
}

function beginSeek(event) {
  if (!duration.value) return;
  seeking.value = true;
  updatePreview(event);
  event.currentTarget.setPointerCapture?.(event.pointerId);
}

function moveSeek(event) {
  if (!seeking.value) return;
  updatePreview(event);
  props.player.seek(previewSeconds.value);
}

function endSeek(event) {
  if (!seeking.value) return;
  updatePreview(event);
  props.player.seek(previewSeconds.value);
  seeking.value = false;
  if (event.currentTarget.hasPointerCapture?.(event.pointerId)) {
    event.currentTarget.releasePointerCapture(event.pointerId);
  }
}

function seekWithKeyboard(event) {
  if (!duration.value) return;
  const step = event.shiftKey ? 15 : 5;
  const targets = {
    ArrowLeft: position.value - step,
    ArrowDown: position.value - step,
    ArrowRight: position.value + step,
    ArrowUp: position.value + step,
    Home: 0,
    End: duration.value,
  };
  if (!(event.key in targets)) return;
  event.preventDefault();
  props.player.seek(targets[event.key]);
}

async function toggleLike() {
  if (!track.value || likePending.value) return;
  likeBusy.value = true;
  try {
    const nextLiked = await library.toggleTrackLike(track.value);
    showMobileToast(nextLiked ? "已加入我喜欢的音乐" : "已从我喜欢的音乐移除");
  } catch (cause) {
    showMobileToast(String(cause?.message || cause || "喜欢操作失败"), "error");
  } finally {
    likeBusy.value = false;
  }
}

function removeQueueItem(index) {
  props.player.removeFromQueue(index);
}

watch(identity, () => {
  void fetchCover();
  void fetchLyrics();
}, { immediate: true });

watch(activeLineIndex, () => {
  if (mode.value === "lyrics") scrollToActiveLine();
});

watch([activeLineIndex, mode, () => displayLyricLines.value.length], async () => {
  if (mode.value !== "cover") return;
  await nextTick();
  scrollPreviewToActive();
});

watch(mode, async (nextMode) => {
  if (nextMode !== "lyrics") return;
  await nextTick();
  scrollToActiveLine(true);
});

// A rotation can move the active line even when playback is paused.
watch([lyricScroll, previewLyricScroll], ([lyrics, preview], _, onCleanup) => {
  const container = lyrics || preview;
  if (!container) return;
  const observer = new ResizeObserver(() => {
    if (lyrics) scrollToActiveLine(true);
    else scrollPreviewToActive(true);
  });
  observer.observe(container);
  onCleanup(() => observer.disconnect());
}, { flush: "post" });

watch(() => track.value?.title, () => {
  if (!track.value) emit("close");
});

onBeforeUnmount(() => {
  coverRequestId += 1;
  lyricRequestId += 1;
});
</script>

<template>
  <section v-if="track" class="mobile-now-playing" :style="tone" role="dialog" aria-modal="true" aria-label="正在播放">
    <div class="now-playing-atmosphere" aria-hidden="true">
      <img v-if="coverImage" :src="coverImage" alt="" />
      <span class="now-playing-veil"></span>
    </div>

    <header class="now-playing-head">
      <button type="button" class="now-playing-icon-button" aria-label="收起播放页" @click="emit('close')">
        <MobileIcon name="down" />
      </button>
      <span class="now-playing-resolution" :title="playbackMeta">{{ playbackMeta }}</span>
    </header>

    <main :class="['now-playing-main', `is-${mode}`]">
      <section v-if="mode === 'cover'" class="now-playing-cover-view">
        <div class="now-playing-meta">
          <div class="now-playing-title-copy">
            <h1 :title="track.title">{{ track.title }}</h1>
            <p :title="track.artist">{{ track.artist || "未知歌手" }}<span v-if="track.album"> · {{ track.album }}</span></p>
          </div>
        </div>

        <div class="now-playing-art-stage">
          <span class="now-playing-vinyl" :class="{ 'is-playing': player.isPlaying }" aria-hidden="true">
            <i></i>
          </span>
          <div class="now-playing-art">
            <img v-if="coverImage" :src="coverImage" alt="" />
            <MobileCover v-else :cover="track.cover" fill />
          </div>
          <span class="now-playing-art-line" aria-hidden="true"></span>
        </div>

        <button
          ref="previewLyricScroll"
          type="button"
          class="now-playing-lyric-preview"
          aria-label="打开歌词界面"
          @click="mode = 'lyrics'"
        >
          <span v-if="displayLyricLines.length" class="now-playing-lyric-preview-track">
            <span
              v-for="(line, index) in displayLyricLines"
              :key="`${line.timeMs}-${index}`"
              :class="['now-playing-lyric-preview-line', { 'is-active': index === activeLineIndex }]"
            >{{ line.text }}</span>
          </span>
          <span v-else class="now-playing-lyric-preview-placeholder">
            {{ lyricsStatus === "loading" ? "正在加载歌词…" : lyricsStatus === "error" ? "歌词加载失败" : "暂无歌词" }}
          </span>
        </button>
      </section>

      <section v-else class="now-playing-lyrics-view">
        <header class="now-playing-lyrics-head">
          <span class="now-playing-lyrics-cover">
            <img v-if="coverImage" :src="coverImage" alt="" />
            <MobileCover v-else :cover="track.cover" fill />
          </span>
          <div>
            <strong>{{ track.title }}</strong>
            <span>{{ track.artist || "未知歌手" }}<template v-if="track.album"> · {{ track.album }}</template></span>
          </div>
        </header>

        <div v-if="lyricsStatus === 'loading'" class="now-playing-lyric-state">
          <span class="m-spinner"></span>
          <span>正在加载歌词…</span>
        </div>
        <div v-else-if="lyricsStatus === 'error'" class="now-playing-lyric-state is-error">
          <span>{{ lyricsError }}</span>
          <button type="button" @click="fetchLyrics">重试</button>
        </div>
        <div v-else-if="lyricsStatus === 'empty'" class="now-playing-lyric-state">
          <MobileIcon name="music" />
          <span>这首歌暂时没有可用的同步歌词</span>
        </div>
        <div
          v-else
          ref="lyricScroll"
          class="now-playing-lyric-scroll"
          @pointerdown="pauseAutoScroll"
          @wheel.passive="pauseAutoScroll"
          @touchstart.passive="pauseAutoScroll"
        >
          <div class="now-playing-lyric-spacer" aria-hidden="true"></div>
          <button
            v-for="(line, index) in displayLyricLines"
            :key="`${line.timeMs}-${index}`"
            :ref="(element) => setLineElement(element, index)"
            type="button"
            :class="[
              'now-playing-lyric-line',
              {
                'is-active': index === activeLineIndex,
                'is-past': index < activeLineIndex,
              },
            ]"
            :aria-current="index === activeLineIndex ? 'true' : undefined"
            @click="seekToLine(line)"
          >
            <span>{{ line.text }}</span>
            <small v-for="(extra, extraIndex) in line.extras" :key="extraIndex">{{ extra.text }}</small>
          </button>
          <div class="now-playing-lyric-spacer now-playing-lyric-spacer--end" aria-hidden="true"></div>
        </div>
      </section>
    </main>

    <div v-if="player.error" class="now-playing-error" role="alert">
      <span :title="player.error">{{ player.error }}</span>
      <button type="button" @click="player.retry">重试</button>
    </div>

    <footer class="now-playing-bottom">
      <div class="now-playing-quick-actions">
        <div class="now-playing-quick-group">
          <button type="button" class="now-playing-quick-button" aria-label="打开播放队列" @click="queueOpen = true">
            <MobileIcon name="queue" />
            <span class="now-playing-quick-count">{{ player.queueLength }}</span>
          </button>
          <SleepTimerButton mobile />
        </div>
        <div class="now-playing-quick-group">
          <button
            type="button"
            class="now-playing-quick-button"
            :class="{ 'is-liked': liked }"
            :aria-label="liked ? '取消喜欢' : '喜欢'"
            :aria-pressed="liked"
            :disabled="likePending"
            @click="toggleLike"
          >
            <span v-if="likePending" class="m-spinner"></span>
            <MobileIcon v-else name="heart" />
          </button>
          <button
            type="button"
            class="now-playing-quick-button now-playing-mode-switch"
            :aria-label="mode === 'cover' ? '显示歌词' : '显示封面'"
            :aria-pressed="mode === 'lyrics'"
            @click="mode = mode === 'cover' ? 'lyrics' : 'cover'"
          >
            <MobileIcon :name="mode === 'cover' ? 'music' : 'disc'" />
            <span>{{ mode === "cover" ? "歌词" : "封面" }}</span>
          </button>
        </div>
      </div>

      <div
        class="now-playing-progress"
        :class="{ 'is-seeking': seeking, 'is-disabled': !duration }"
        :style="progressStyle"
        role="slider"
        aria-label="播放进度"
        :aria-valuemin="0"
        :aria-valuemax="duration"
        :aria-valuenow="Math.round(displayPosition)"
        :tabindex="duration ? 0 : -1"
        @pointerdown="beginSeek"
        @pointermove="moveSeek"
        @pointerup="endSeek"
        @pointercancel="seeking = false"
        @keydown="seekWithKeyboard"
      >
        <span class="now-playing-progress-track"><i></i></span>
        <span class="now-playing-progress-time">{{ formatPlaybackTime(displayPosition) }}</span>
        <span class="now-playing-progress-duration">{{ formatPlaybackTime(duration) }}</span>
      </div>

      <div class="now-playing-controls">
        <button
          type="button"
          class="now-playing-small-control"
          :class="{ 'is-active': player.shuffle }"
          :aria-label="`随机播放：${player.shuffle ? '已开启' : '已关闭'}`"
          @click="player.toggleShuffle"
        >
          <MobileIcon name="shuffle" />
        </button>
        <button type="button" class="now-playing-skip" aria-label="上一首" :disabled="!player.hasPrevious" @click="player.previous">
          <MobileIcon name="previous" />
        </button>
        <button
          type="button"
          class="now-playing-play"
          :aria-label="buffering ? '正在加载音频' : player.isPlaying ? '暂停' : '播放'"
          :aria-busy="buffering"
          @click="player.togglePlay"
        >
          <span v-if="buffering" class="m-spinner"></span>
          <MobileIcon v-else :name="player.isPlaying ? 'pause' : 'play'" />
        </button>
        <button type="button" class="now-playing-skip" aria-label="下一首" :disabled="!player.hasNext" @click="player.next">
          <MobileIcon name="next" />
        </button>
        <button
          type="button"
          class="now-playing-small-control now-playing-repeat"
          :class="{ 'is-active': player.repeatMode !== 'off' }"
          :aria-label="`循环模式：${repeatLabel}`"
          @click="player.toggleRepeat"
        >
          <MobileIcon name="repeat" />
          <span v-if="player.repeatMode === 'one'">1</span>
        </button>
      </div>

    </footer>

    <MobileSheet
      :open="queueOpen"
      title="播放队列"
      kicker="QUEUE"
      :subtitle="`${player.queueLength} 首歌曲 · ${repeatLabel}${player.shuffle ? ' · 随机开启' : ''}`"
      @close="queueOpen = false"
    >
      <div v-if="player.queueLength" class="now-playing-queue">
        <div
          v-for="(item, index) in player.queue"
          :key="item.queueId"
          :class="['now-playing-queue-item', { 'is-current': index === player.currentIndex }]"
          role="button"
          tabindex="0"
          @click="player.selectQueueTrack(index)"
          @keydown.enter="player.selectQueueTrack(index)"
        >
          <span class="now-playing-queue-index">
            <span v-if="index === player.currentIndex" class="m-playing-wave" :class="{ 'is-paused': !player.isPlaying }">
              <i></i><i></i><i></i><i></i>
            </span>
            <template v-else>{{ String(index + 1).padStart(2, "0") }}</template>
          </span>
          <span class="now-playing-queue-cover">
            <MobileCover :cover="item.cover" fill />
          </span>
          <span class="now-playing-queue-copy">
            <strong>{{ item.title }}</strong>
            <small>{{ item.artist || "未知歌手" }}</small>
          </span>
          <span class="now-playing-queue-actions">
            <button type="button" aria-label="上移" :disabled="index === 0" @click.stop="player.moveInQueue(index, index - 1)">↑</button>
            <button type="button" aria-label="下移" :disabled="index === player.queueLength - 1" @click.stop="player.moveInQueue(index, index + 1)">↓</button>
            <button type="button" aria-label="移除" @click.stop="removeQueueItem(index)">×</button>
          </span>
        </div>
      </div>
      <div v-else class="m-state">
        <span class="m-state-mark"><MobileIcon name="queue" /></span>
        <strong>播放队列是空的</strong>
        <p>在任意歌曲或歌单点击播放，歌曲会出现在这里。</p>
      </div>
      <template #footer>
        <button type="button" class="m-secondary-button" :disabled="!player.queueLength" @click="player.clearQueue">清空队列</button>
        <button type="button" class="m-primary-button" @click="queueOpen = false">继续播放</button>
      </template>
    </MobileSheet>
  </section>
</template>

<style scoped>
.mobile-now-playing {
  position: absolute;
  z-index: 6000;
  inset: 0;
  display: flex;
  min-width: 320px;
  min-height: 0;
  flex-direction: column;
  overflow: hidden;
  background:
    radial-gradient(circle at 24% 8%, hsla(var(--cover-hue-alt), 68%, 34%, .42), transparent 38%),
    radial-gradient(circle at 80% 72%, hsla(var(--cover-hue), 65%, 24%, .34), transparent 42%),
    #0a0c12;
  color: #f8f7f4;
}

.now-playing-atmosphere {
  position: absolute;
  z-index: 0;
  inset: 0;
  overflow: hidden;
}

.now-playing-atmosphere img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  transform: scale(1.08);
  opacity: .26;
}

.now-playing-veil {
  position: absolute;
  inset: 0;
  background:
    linear-gradient(180deg, rgba(6, 7, 11, .36), rgba(6, 7, 11, .66) 54%, rgba(6, 7, 11, .96)),
    radial-gradient(circle at 50% 18%, transparent, rgba(5, 6, 10, .45) 72%);
}

.now-playing-head {
  position: relative;
  z-index: 1;
  display: flex;
  flex: 0 0 auto;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: calc(var(--m-safe-top) + 8px) 18px 0;
}

.now-playing-icon-button {
  display: grid;
  width: 36px;
  height: 36px;
  flex: 0 0 36px;
  place-items: center;
  padding: 0;
  border: 1px solid rgba(255, 255, 255, .1);
  border-radius: 50%;
  background: rgba(255, 255, 255, .055);
  color: rgba(255, 255, 255, .82);
  cursor: pointer;
  -webkit-backdrop-filter: blur(16px);
  backdrop-filter: blur(16px);
}

.now-playing-icon-button .mobile-icon {
  width: 17px;
  height: 17px;
}

.now-playing-resolution {
  min-width: 0;
  max-width: 68%;
  overflow: hidden;
  padding: 5px 9px;
  border: 1px solid rgba(255, 255, 255, .07);
  border-radius: 999px;
  background: rgba(255, 255, 255, .035);
  color: rgba(255, 255, 255, .46);
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 8px;
  letter-spacing: .02em;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.now-playing-main {
  position: relative;
  z-index: 1;
  display: flex;
  min-height: 0;
  flex: 1 1 auto;
  flex-direction: column;
  overflow: hidden;
  padding: 4px 22px 0;
}

.now-playing-cover-view {
  display: flex;
  min-height: 0;
  flex: 1;
  flex-direction: column;
  justify-content: flex-start;
  gap: clamp(8px, 1.5dvh, 14px);
}

.now-playing-art-stage {
  position: relative;
  display: grid;
  width: min(78vw, 340px);
  max-width: 100%;
  aspect-ratio: 1;
  flex: 0 0 auto;
  place-items: center;
  align-self: center;
}

.now-playing-art {
  position: relative;
  z-index: 2;
  width: 90%;
  aspect-ratio: 1;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, .17);
  border-radius: 27px;
  background: rgba(255, 255, 255, .06);
  box-shadow:
    0 34px 72px rgba(0, 0, 0, .45),
    0 8px 30px rgba(0, 0, 0, .25);
}

.now-playing-art img {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.now-playing-art :deep(.m-cover) {
  width: 100%;
  height: 100%;
  border-radius: 0;
}

.now-playing-vinyl {
  position: absolute;
  z-index: 1;
  top: 4%;
  right: -8%;
  width: 82%;
  aspect-ratio: 1;
  border-radius: 50%;
  background:
    radial-gradient(circle, #25242a 0 17%, #111216 18% 20%, transparent 21%),
    repeating-radial-gradient(circle, #1c1c22 0 2px, #0d0e12 3px 7px);
  box-shadow: 0 20px 50px rgba(0, 0, 0, .4);
  opacity: .88;
  transform: translateX(5%) rotate(10deg);
  animation: now-vinyl-spin 20s linear infinite;
}

.now-playing-vinyl.is-playing {
  animation-play-state: running;
}

.now-playing-vinyl:not(.is-playing) {
  animation-play-state: paused;
}

.now-playing-vinyl i {
  position: absolute;
  top: 50%;
  left: 50%;
  width: 21%;
  height: 21%;
  border: 1px solid rgba(255, 255, 255, .13);
  border-radius: 50%;
  background: rgba(255, 255, 255, .05);
  transform: translate(-50%, -50%);
}

@keyframes now-vinyl-spin {
  to { transform: translateX(5%) rotate(370deg); }
}

.now-playing-art-line {
  position: absolute;
  right: 4%;
  bottom: -0.5px;
  left: 4%;
  height: 1px;
  background: linear-gradient(90deg, transparent, rgba(255, 255, 255, .26), transparent);
}

.now-playing-lyric-preview {
  position: relative;
  z-index: 1;
  display: block;
  width: min(100%, 540px);
  min-height: 44px;
  flex: 1 1 auto;
  align-self: center;
  overflow: hidden;
  padding: 0 6px;
  border: 0;
  border-radius: 12px;
  background: transparent;
  color: inherit;
  font: inherit;
  appearance: none;
  mask-image: linear-gradient(transparent 0, #000 12%, #000 88%, transparent 100%);
  overscroll-behavior: contain;
  text-align: center;
  cursor: pointer;
  -webkit-tap-highlight-color: transparent;
}

.now-playing-lyric-preview:focus-visible {
  outline: 1px solid rgba(255, 255, 255, .2);
  outline-offset: 4px;
}

.now-playing-lyric-preview-track {
  display: flex;
  width: 100%;
  min-height: 100%;
  flex-direction: column;
  justify-content: center;
  padding: 12px 0;
}

.now-playing-lyric-preview-line {
  display: block;
  flex: 0 0 auto;
  overflow: hidden;
  padding: 3px 0;
  color: rgba(255, 255, 255, .3);
  font-size: 12px;
  font-weight: 500;
  line-height: 1.5;
  text-overflow: ellipsis;
  white-space: nowrap;
  transition: color 220ms ease, font-size 220ms ease;
}

.now-playing-lyric-preview-line.is-active {
  color: rgba(255, 255, 255, .92);
  font-size: 14px;
  font-weight: 650;
  text-shadow: 0 0 24px rgba(255, 77, 99, .18);
}

.now-playing-lyric-preview-placeholder {
  display: grid;
  height: 100%;
  place-items: center;
  color: rgba(255, 255, 255, .24);
  font-size: 10px;
}

.now-playing-meta {
  display: flex;
  flex: 0 0 auto;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 0 2px;
}

.now-playing-title-copy {
  min-width: 0;
}

.now-playing-title-copy h1 {
  display: -webkit-box;
  overflow: hidden;
  margin: 0;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  color: #fff;
  font-size: clamp(26px, 8vw, 36px);
  font-weight: 680;
  letter-spacing: -.05em;
  line-height: 1.08;
  overflow-wrap: anywhere;
}

.now-playing-title-copy p {
  overflow: hidden;
  margin: 8px 0 0;
  color: rgba(255, 255, 255, .48);
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.now-playing-lyrics-view {
  display: flex;
  min-height: 0;
  flex: 1;
  flex-direction: column;
  padding-top: 8px;
}

.now-playing-lyrics-head {
  display: flex;
  flex: 0 0 auto;
  align-items: center;
  gap: 10px;
  padding: 0 0 14px;
  border-bottom: 1px solid rgba(255, 255, 255, .07);
}

.now-playing-lyrics-cover {
  width: 43px;
  height: 43px;
  flex: 0 0 43px;
  overflow: hidden;
  border-radius: 11px;
}

.now-playing-lyrics-cover img,
.now-playing-lyrics-cover :deep(.m-cover) {
  width: 100%;
  height: 100%;
  border-radius: inherit;
}

.now-playing-lyrics-head > div {
  display: grid;
  min-width: 0;
  flex: 1;
  gap: 3px;
}

.now-playing-lyrics-head strong,
.now-playing-lyrics-head span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.now-playing-lyrics-head strong {
  color: rgba(255, 255, 255, .9);
  font-size: 12px;
  font-weight: 600;
}

.now-playing-lyrics-head span {
  color: rgba(255, 255, 255, .35);
  font-size: 9px;
}

.now-playing-lyric-scroll {
  position: relative;
  min-height: 0;
  flex: 1;
  overflow-x: hidden;
  overflow-y: auto;
  overscroll-behavior: contain;
  scrollbar-width: none;
  mask-image: linear-gradient(transparent 0, #000 12%, #000 86%, transparent 100%);
}

.now-playing-lyric-scroll::-webkit-scrollbar {
  display: none;
}

.now-playing-lyric-spacer {
  height: 24%;
  min-height: 48px;
}

.now-playing-lyric-spacer--end {
  height: 72%;
}

.now-playing-lyric-line {
  display: flex;
  width: 100%;
  flex-direction: column;
  align-items: flex-start;
  gap: 4px;
  margin: 0;
  padding: 8px 2px;
  border: 0;
  background: transparent;
  color: rgba(255, 255, 255, .35);
  font: inherit;
  text-align: left;
  cursor: pointer;
  transition: color 260ms ease, transform 260ms ease;
}

.now-playing-lyric-line > span {
  font-size: clamp(16px, 4.7vw, 21px);
  font-weight: 560;
  letter-spacing: -.025em;
  line-height: 1.45;
  overflow-wrap: anywhere;
}

.now-playing-lyric-line small {
  color: rgba(255, 255, 255, .25);
  font-size: 10px;
  line-height: 1.5;
}

.now-playing-lyric-line.is-past {
  color: rgba(255, 255, 255, .28);
}

.now-playing-lyric-line.is-active {
  color: #fff;
  transform: translateX(3px);
}

.now-playing-lyric-line.is-active > span {
  font-size: clamp(19px, 5.4vw, 24px);
  font-weight: 680;
  text-shadow: 0 0 30px rgba(255, 77, 99, .18);
}

.now-playing-lyric-line.is-active small {
  color: rgba(255, 255, 255, .58);
}

.now-playing-lyric-state {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  color: rgba(255, 255, 255, .4);
  font-size: 11px;
  text-align: center;
}

.now-playing-lyric-state .mobile-icon {
  width: 28px;
  height: 28px;
}

.now-playing-lyric-state button {
  padding: 6px 12px;
  border: 1px solid rgba(255, 255, 255, .13);
  border-radius: 999px;
  background: rgba(255, 255, 255, .06);
  color: #fff;
}

.now-playing-lyric-state.is-error {
  color: #ff9ba7;
}

.now-playing-error {
  position: relative;
  z-index: 1;
  display: flex;
  flex: 0 0 auto;
  align-items: center;
  justify-content: center;
  gap: 8px;
  margin: 0 22px 4px;
  padding: 7px 11px;
  border: 1px solid rgba(255, 77, 99, .22);
  border-radius: 10px;
  background: rgba(255, 77, 99, .09);
  color: #ffc2c9;
  font-size: 9px;
}

.now-playing-error span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.now-playing-error button {
  flex: 0 0 auto;
  padding: 2px 7px;
  border: 1px solid rgba(255, 255, 255, .12);
  border-radius: 999px;
  background: rgba(255, 255, 255, .06);
  color: #fff;
}

.now-playing-bottom {
  position: relative;
  z-index: 1;
  flex: 0 0 auto;
  padding: 4px 22px calc(18px + var(--m-safe-bottom));
}

.now-playing-quick-actions {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 2px;
}

.now-playing-quick-group {
  display: flex;
  align-items: center;
  gap: 5px;
}

.now-playing-quick-button {
  position: relative;
  display: grid;
  width: 40px;
  height: 40px;
  place-items: center;
  padding: 0;
  border: 1px solid rgba(255, 255, 255, .08);
  border-radius: 50%;
  background: rgba(255, 255, 255, .04);
  color: rgba(255, 255, 255, .54);
  cursor: pointer;
}

.now-playing-quick-button:hover {
  background: rgba(255, 255, 255, .075);
  color: rgba(255, 255, 255, .9);
}

.now-playing-quick-button.is-liked {
  color: var(--m-red);
}

.now-playing-quick-button.is-liked .mobile-icon {
  fill: currentColor;
}

.now-playing-quick-button:disabled {
  cursor: default;
  opacity: .45;
}

.now-playing-quick-button .mobile-icon {
  width: 16px;
  height: 16px;
}

.now-playing-quick-button .m-spinner {
  width: 13px;
  height: 13px;
}

.now-playing-mode-switch {
  width: auto;
  min-width: 62px;
  grid-auto-flow: column;
  gap: 5px;
  padding: 0 12px;
  border-radius: 999px;
  color: rgba(255, 255, 255, .64);
  font: inherit;
  font-size: 9px;
}

.now-playing-quick-count {
  position: absolute;
  top: -3px;
  right: -3px;
  min-width: 13px;
  padding: 1px 3px;
  border: 1px solid rgba(10, 11, 16, .8);
  border-radius: 999px;
  background: rgba(255, 255, 255, .16);
  color: rgba(255, 255, 255, .7);
  font-family: "SFMono-Regular", monospace;
  font-size: 6px;
  line-height: 1.2;
  text-align: center;
}

.now-playing-progress {
  position: relative;
  display: flex;
  height: 32px;
  align-items: flex-start;
  outline: 0;
  cursor: pointer;
  touch-action: none;
}

.now-playing-progress-track {
  position: absolute;
  top: 7px;
  right: 0;
  left: 0;
  height: 3px;
  overflow: hidden;
  border-radius: 99px;
  background: rgba(255, 255, 255, .12);
}

.now-playing-progress-track i {
  display: block;
  width: var(--progress);
  height: 100%;
  border-radius: inherit;
  background: linear-gradient(90deg, #ff7586, var(--m-red));
  box-shadow: 0 0 12px rgba(255, 77, 99, .35);
}

.now-playing-progress-time,
.now-playing-progress-duration {
  position: absolute;
  top: 15px;
  color: rgba(255, 255, 255, .42);
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 8px;
  font-variant-numeric: tabular-nums;
}

.now-playing-progress-time {
  left: 0;
}

.now-playing-progress-duration {
  right: 0;
}

.now-playing-progress.is-disabled {
  cursor: default;
  opacity: .45;
}

.now-playing-controls {
  display: grid;
  grid-template-columns: 1fr 1fr 74px 1fr 1fr;
  align-items: center;
  gap: 6px;
  margin-top: 5px;
}

.now-playing-controls button {
  display: grid;
  place-items: center;
  padding: 0;
  border: 0;
  background: transparent;
  color: rgba(255, 255, 255, .72);
  cursor: pointer;
}

.now-playing-controls button:disabled {
  opacity: .25;
}

.now-playing-small-control {
  width: 38px;
  height: 38px;
  justify-self: center;
  border-radius: 50% !important;
}

.now-playing-small-control:hover {
  background: rgba(255, 255, 255, .06) !important;
}

.now-playing-small-control.is-active {
  color: var(--m-red);
}

.now-playing-small-control .mobile-icon {
  width: 18px;
  height: 18px;
}

.now-playing-repeat {
  position: relative;
}

.now-playing-repeat > span {
  position: absolute;
  right: 7px;
  bottom: 7px;
  display: grid;
  width: 11px;
  height: 11px;
  place-items: center;
  border-radius: 50%;
  background: var(--m-red);
  color: #fff;
  font-family: "SFMono-Regular", monospace;
  font-size: 6px;
}

.now-playing-skip {
  width: 50px;
  height: 50px;
  justify-self: center;
}

.now-playing-skip .mobile-icon {
  width: 25px;
  height: 25px;
  fill: currentColor;
  stroke-width: 1.4;
}

.now-playing-play {
  width: 66px;
  height: 66px;
  justify-self: center;
  border-radius: 50%;
  background: #f6f3ed !important;
  color: #111218 !important;
  box-shadow: 0 14px 32px rgba(0, 0, 0, .28);
}

.now-playing-play .mobile-icon {
  width: 27px;
  height: 27px;
  fill: currentColor;
  stroke-width: 1.5;
}

.now-playing-play .m-spinner {
  border-color: rgba(18, 19, 26, .16);
  border-top-color: #12131a;
}

.now-playing-queue {
  display: grid;
  gap: 2px;
  max-height: 52dvh;
  overflow-y: auto;
}

.now-playing-queue-item {
  display: flex;
  min-width: 0;
  min-height: 58px;
  align-items: center;
  gap: 9px;
  padding: 6px;
  border-radius: 12px;
  cursor: pointer;
}

.now-playing-queue-item:hover {
  background: rgba(255, 255, 255, .04);
}

.now-playing-queue-item.is-current {
  background: rgba(255, 77, 99, .08);
}

.now-playing-queue-index {
  width: 24px;
  flex: 0 0 24px;
  color: #6e6f7a;
  font-family: "SFMono-Regular", monospace;
  font-size: 8px;
  text-align: center;
}

.now-playing-queue-cover {
  width: 40px;
  height: 40px;
  flex: 0 0 40px;
  overflow: hidden;
  border-radius: 10px;
}

.now-playing-queue-cover :deep(.m-cover) {
  width: 100%;
  height: 100%;
  border-radius: inherit;
}

.now-playing-queue-copy {
  display: grid;
  min-width: 0;
  flex: 1;
  gap: 2px;
}

.now-playing-queue-copy strong,
.now-playing-queue-copy small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.now-playing-queue-copy strong {
  color: #e9e8ec;
  font-size: 11px;
  font-weight: 590;
}

.now-playing-queue-copy small {
  color: #7f7f8b;
  font-size: 8px;
}

.now-playing-queue-actions {
  display: flex;
  flex: 0 0 auto;
  gap: 2px;
}

.now-playing-queue-actions button {
  display: grid;
  width: 26px;
  height: 26px;
  place-items: center;
  padding: 0;
  border: 1px solid rgba(255, 255, 255, .07);
  border-radius: 7px;
  background: rgba(255, 255, 255, .03);
  color: #8b8b97;
  font-size: 10px;
}

.now-playing-queue-actions button:disabled {
  opacity: .24;
}

.m-playing-wave {
  display: inline-flex;
  height: 12px;
  align-items: flex-end;
  gap: 2px;
}

.m-playing-wave i {
  width: 2px;
  height: 50%;
  border-radius: 99px;
  background: var(--m-red);
  animation: m-wave .75s ease-in-out infinite alternate;
}

.m-playing-wave i:nth-child(2) { height: 100%; animation-delay: -.3s; }
.m-playing-wave i:nth-child(3) { height: 72%; animation-delay: -.5s; }
.m-playing-wave i:nth-child(4) { height: 42%; animation-delay: -.2s; }
.m-playing-wave.is-paused i { animation-play-state: paused; opacity: .5; }

@keyframes m-wave {
  from { transform: scaleY(.35); }
  to { transform: scaleY(1); }
}

@media (max-height: 720px) {
  .now-playing-main {
    padding-top: 1px;
  }

  .now-playing-cover-view {
    gap: 9px;
  }

  .now-playing-art-stage {
    width: min(64vw, 270px);
  }

  .now-playing-lyric-preview {
    min-height: 38px;
  }

  .now-playing-lyric-preview-line {
    font-size: 11px;
  }

  .now-playing-lyric-preview-line.is-active {
    font-size: 13px;
  }

  .now-playing-title-copy h1 {
    font-size: 24px;
  }

  .now-playing-play {
    width: 58px;
    height: 58px;
  }

}

@media (orientation: landscape) {
  .mobile-now-playing {
    display: grid;
    grid-template-columns: minmax(0, 9fr) minmax(246px, 11fr);
    grid-template-rows: auto auto minmax(32px, 1fr) auto auto;
    column-gap: clamp(12px, 4vw, 44px);
    padding: 0 calc(20px + var(--m-safe-right)) calc(10px + var(--m-safe-bottom)) calc(20px + var(--m-safe-left));
    overflow-y: auto;
  }

  .now-playing-head {
    grid-column: 1 / -1;
    padding: calc(6px + var(--m-safe-top)) 0 4px;
  }
  .now-playing-resolution { font-size: 11px; }

  .now-playing-main,
  .now-playing-cover-view,
  .now-playing-lyrics-view { display: contents; }

  .now-playing-art-stage,
  .now-playing-lyric-scroll,
  .now-playing-lyric-state {
    position: relative;
    grid-column: 1;
    grid-row: 2 / -1;
    min-width: 0;
    min-height: 0;
  }
  .now-playing-art-stage {
    width: min(87%, calc(100dvh - 64px - var(--m-safe-top) - var(--m-safe-bottom)), 380px);
    justify-self: center;
  }
  .now-playing-art { border-radius: 18px; }
  .now-playing-lyric-scroll { padding-inline: 8px; }
  .now-playing-lyric-line > span { font-size: 16px; }
  .now-playing-lyric-line.is-active > span { font-size: 19px; }
  .now-playing-lyric-state { overflow-y: auto; }

  .now-playing-meta,
  .now-playing-lyrics-head,
  .now-playing-lyric-preview,
  .now-playing-error,
  .now-playing-bottom {
    position: relative;
    grid-column: 2;
    min-width: 0;
  }
  .now-playing-meta { grid-row: 2; }
  .now-playing-title-copy h1 {
    -webkit-line-clamp: 1;
    font-size: clamp(20px, 6dvh, 30px);
  }
  .now-playing-title-copy p { margin-top: 5px; font-size: 13px; }
  .now-playing-lyrics-head {
    grid-row: 2 / 4;
    padding: 0;
    align-self: center;
    border-bottom: 0;
  }
  .now-playing-lyrics-head strong { font-size: 18px; }
  .now-playing-lyrics-head span { font-size: 12px; }
  .now-playing-lyric-preview {
    grid-row: 3;
    min-height: 0;
    align-self: stretch;
    text-align: left;
    padding: 0 2px;
  }
  .now-playing-lyric-preview-line { font-size: 13px; }
  .now-playing-lyric-preview-line.is-active { font-size: 16px; }
  .now-playing-lyric-preview-placeholder { justify-items: start; font-size: 12px; }
  .now-playing-error { grid-row: 4; margin: 0; padding: 4px 8px; font-size: 11px; }
  .now-playing-bottom { grid-row: 5; padding: 4px 0 0; }
  .now-playing-controls { grid-template-columns: 1fr 1fr 60px 1fr 1fr; gap: 2px; }
  .now-playing-mode-switch, .now-playing-progress-time, .now-playing-progress-duration { font-size: 11px; }
  .now-playing-quick-count { font-size: 9px; }
}

@media (orientation: landscape) and (max-height: 540px) {
  .now-playing-queue { max-height: none; overflow: visible; }
}

@media (orientation: landscape) and (max-height: 359px) {
  .mobile-now-playing { padding-bottom: calc(4px + var(--m-safe-bottom)); }
  .now-playing-head { padding-block: calc(2px + var(--m-safe-top)) 2px; }
  .now-playing-title-copy p { margin-top: 2px; font-size: 12px; }
  .now-playing-play { width: 48px; height: 48px; }
  .now-playing-controls { margin-top: 0; }
}

@media (prefers-reduced-motion: reduce) {
  .now-playing-vinyl,
  .m-playing-wave i {
    animation: none;
  }
}
</style>
