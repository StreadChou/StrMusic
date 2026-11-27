<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  buildLyricDisplayLines,
  findActiveLyricLineIndex,
} from "../../../logic/lyricDisplayService";
import { loadTrackLyrics, normalizeLyricLines } from "../../../logic/lyricsService";
import { loadSearchCover } from "../../../logic/searchService";
import { platformDisplayName, useSettingsStore } from "../../../logic/settingsStore";
import { loadTrackCover } from "../../../logic/trackCoverService";
import DesktopIcon from "./DesktopIcon.vue";
import DesktopPlayerBar from "./DesktopPlayerBar.vue";
import SearchCover from "./SearchCover.vue";

const props = defineProps({
  player: { type: Object, required: true },
  native: Boolean,
  maximized: Boolean,
  ready: Boolean,
});
const emit = defineEmits(["close", "window-action"]);
const settings = useSettingsStore();

const defaultBackdrop = `${import.meta.env.BASE_URL}background.webp`;
const dialogRoot = ref(null);
const footerChrome = ref(null);
const lyricScroll = ref(null);
const coverImage = ref(null);
const backdropImage = ref(null);
const lyricLines = ref([]);
const lyricsSource = ref("");
const lyricsStatus = ref("idle");
const lyricsError = ref("");
const lineElements = ref([]);
const activeLineIndex = ref(-1);
const chromeVisible = ref(true);
const chromeHovered = ref(false);

let chromeTimer = 0;
let coverRequestId = 0;
let lyricRequestId = 0;
let manualScrollTimer = 0;
let manualScrollUntil = 0;

const track = computed(() => props.player.currentTrack || null);
const displayLyricLines = computed(() =>
  buildLyricDisplayLines(lyricLines.value, settings.lyrics),
);
const currentPositionMs = computed(
  () => Math.max(0, Number(props.player.positionSeconds) || 0) * 1000 + 40,
);
const sourceLabel = computed(
  () => platformDisplayName(
    track.value?.source,
    lyricsSource.value || track.value?.source_name || "在线音乐",
  ),
);
const playbackMeta = computed(() => {
  if (props.player.isLoading) return "正在解析播放地址…";
  if (props.player.resolvedQuality) {
    return `${props.player.resolvedSourceName || "自定义音乐源"} · ${props.player.resolvedQuality}`;
  }
  return track.value?.artist || "未知歌手";
});
const trackIdentity = computed(() => {
  if (!track.value) return "";
  return `${track.value.source || ""}:${track.value.id ?? ""}:${track.value.playback?.hash || ""}`;
});
const hasLyrics = computed(() => lyricsStatus.value === "ready" && lyricLines.value.length > 0);

function revealChrome() {
  window.clearTimeout(chromeTimer);
  chromeTimer = 0;
  chromeVisible.value = true;
}

function scheduleChromeHide(delay = 2000) {
  window.clearTimeout(chromeTimer);
  if (chromeHovered.value) return;
  chromeTimer = window.setTimeout(() => {
    chromeVisible.value = false;
    chromeTimer = 0;
  }, delay);
}

function handleChromeEnter() {
  chromeHovered.value = true;
  revealChrome();
}

function handleChromeLeave() {
  chromeHovered.value = false;
  scheduleChromeHide();
}

function handlePointerMove(event) {
  const footerTop = footerChrome.value?.getBoundingClientRect().top ?? window.innerHeight;
  const chromeTarget = event.target instanceof Element
    && event.target.closest(".now-playing-chrome, .now-playing-footer-chrome");
  if (event.clientY <= 82 || event.clientY >= footerTop || chromeTarget) {
    handleChromeEnter();
  } else if (chromeHovered.value) {
    handleChromeLeave();
  }
}

function handleChromeFocusOut() {
  scheduleChromeHide();
}

function handleWindowAction(action) {
  revealChrome();
  scheduleChromeHide();
  emit("window-action", action);
}

function closeDialog() {
  emit("close");
}

async function fetchCoverArt() {
  const requestId = ++coverRequestId;
  const identity = trackIdentity.value;
  const current = track.value;
  coverImage.value = null;
  backdropImage.value = null;
  if (!current) return;
  void loadSearchCover(current.cover).then((preview) => {
    if (
      requestId === coverRequestId
      && identity === trackIdentity.value
      && !backdropImage.value
    ) {
      backdropImage.value = preview;
    }
  });
  const image = await loadTrackCover(current);
  if (requestId !== coverRequestId || identity !== trackIdentity.value) return;
  if (image) {
    coverImage.value = image;
    backdropImage.value = image;
  }
}

async function fetchLyrics() {
  const requestId = ++lyricRequestId;
  const current = track.value;
  lyricLines.value = [];
  lineElements.value = [];
  activeLineIndex.value = -1;
  lyricsSource.value = "";
  lyricsError.value = "";
  manualScrollUntil = 0;
  window.clearTimeout(manualScrollTimer);
  if (!current) {
    lyricsStatus.value = "empty";
    return;
  }
  lyricsStatus.value = "loading";
  try {
    const result = await loadTrackLyrics(current);
    if (requestId !== lyricRequestId) return;
    lyricLines.value = normalizeLyricLines(result.lines);
    lyricsSource.value = result.sourceName || "";
    lyricsStatus.value = lyricLines.value.length ? "ready" : "empty";
    await nextTick();
    updateActiveLine({ scroll: true, instant: true });
  } catch (error) {
    if (requestId !== lyricRequestId) return;
    lyricsStatus.value = "error";
    lyricsError.value = String(error?.message || error || "歌词加载失败");
  }
}

function updateActiveLine({ scroll = false, instant = false } = {}) {
  const nextIndex = findActiveLyricLineIndex(
    displayLyricLines.value,
    currentPositionMs.value,
  );
  const changed = activeLineIndex.value !== nextIndex;
  activeLineIndex.value = nextIndex;
  if (scroll && (changed || instant)) scrollToActiveLine({ instant });
}

function showKaraokeLine(index) {
  return (
    settings.lyrics.karaoke
    && index === activeLineIndex.value
    && displayLyricLines.value[index]?.words.length > 0
  );
}

function wordState(word) {
  if (currentPositionMs.value >= word.timeMs + word.durationMs) return "is-sung";
  if (currentPositionMs.value >= word.timeMs) return "is-singing";
  return "is-pending";
}

function wordStyle(word) {
  if (currentPositionMs.value < word.timeMs || word.durationMs <= 0) return undefined;
  const progress = Math.min(
    1,
    (currentPositionMs.value - word.timeMs) / word.durationMs,
  );
  return { "--word-progress": `${Math.round(progress * 100)}%` };
}

function scrollToActiveLine({ instant = false } = {}) {
  if (Date.now() < manualScrollUntil) return;
  const container = lyricScroll.value;
  const element = lineElements.value[activeLineIndex.value];
  if (!container || !element) return;
  const top = Math.max(0, element.offsetTop - container.clientHeight * 0.38);
  if (instant || window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) {
    container.scrollTop = top;
  } else {
    container.scrollTo({ top, behavior: "smooth" });
  }
}

function pauseAutoScroll() {
  manualScrollUntil = Date.now() + 2800;
  window.clearTimeout(manualScrollTimer);
  manualScrollTimer = window.setTimeout(() => {
    manualScrollUntil = 0;
    scrollToActiveLine();
  }, 2800);
}

function seekToLine(line) {
  if (!line || !props.player.durationSeconds) return;
  props.player.seek(line.timeMs / 1000);
}

function setLineElement(element, index) {
  if (element) lineElements.value[index] = element;
  else delete lineElements.value[index];
}

function handleKeydown(event) {
  if (event.key !== "Escape") return;
  event.preventDefault();
  closeDialog();
}

watch(trackIdentity, () => {
  void fetchCoverArt();
  void fetchLyrics();
}, { immediate: true });

watch(
  () => [props.player.positionSeconds, displayLyricLines.value],
  () => updateActiveLine(),
  { flush: "post" },
);

watch(activeLineIndex, () => scrollToActiveLine());

watch(
  () => props.ready,
  (ready) => {
    if (!ready) return;
    revealChrome();
    scheduleChromeHide();
  },
);

onMounted(() => {
  window.addEventListener("keydown", handleKeydown);
  dialogRoot.value?.focus({ preventScroll: true });
  revealChrome();
  scheduleChromeHide();
});

onBeforeUnmount(() => {
  coverRequestId += 1;
  lyricRequestId += 1;
  window.clearTimeout(chromeTimer);
  window.clearTimeout(manualScrollTimer);
  window.removeEventListener("keydown", handleKeydown);
});
</script>

<template>
  <section
    ref="dialogRoot"
    class="desktop-now-playing"
    role="dialog"
    aria-modal="true"
    aria-labelledby="now-playing-title"
    tabindex="-1"
    @pointermove="handlePointerMove"
    @pointerleave="handleChromeLeave"
    @focusin="revealChrome"
    @focusout="handleChromeFocusOut"
  >
    <div class="now-playing-backdrop" aria-hidden="true">
      <img :src="defaultBackdrop" alt="" />
      <Transition name="now-playing-backdrop-fade">
        <img v-if="backdropImage" :key="backdropImage" :src="backdropImage" alt="" />
      </Transition>
    </div>
    <header
      class="now-playing-chrome"
      :class="{ 'is-hidden': !chromeVisible }"
      data-tauri-drag-region
      @pointerenter="handleChromeEnter"
      @pointerleave="handleChromeLeave"
    >
      <div class="now-playing-window-controls" data-tauri-drag-region>
        <div v-if="native" class="window-controls" data-tauri-drag-region aria-label="窗口控制">
          <button class="window-control close" type="button" aria-label="关闭窗口，后台运行" title="关闭窗口，后台运行" @click="handleWindowAction('close')"></button>
          <button class="window-control minimize" type="button" aria-label="最小化窗口" title="最小化窗口" @click="handleWindowAction('minimize')"></button>
          <button class="window-control maximize" type="button" :aria-label="maximized ? '还原窗口' : '最大化窗口'" :title="maximized ? '还原窗口' : '最大化窗口'" @click="handleWindowAction('maximize')"></button>
        </div>
        <button class="now-playing-collapse" type="button" aria-label="收起播放详情" title="收起播放详情" @click="closeDialog">
          <DesktopIcon name="down" />
        </button>
      </div>
    </header>

    <main v-if="track" class="now-playing-content">
      <section class="now-playing-art-column" aria-label="专辑封面">
        <div class="now-playing-cover-shell">
          <img
            v-if="coverImage"
            class="now-playing-cover-image"
            :src="coverImage"
            alt=""
            decoding="async"
            aria-hidden="true"
            @error="coverImage = null"
          />
          <SearchCover v-else :cover="track.cover" fill />
          <span class="now-playing-cover-gloss" aria-hidden="true"></span>
        </div>
      </section>

      <section class="now-playing-detail-column">
        <header class="now-playing-heading">
          <span class="now-playing-kicker">NOW PLAYING</span>
          <h1 id="now-playing-title" :title="track.title">{{ track.title }}</h1>
          <div class="now-playing-meta">
            <span class="now-playing-source">{{ sourceLabel }}</span>
            <span :title="track.artist">歌手 {{ track.artist || "未知歌手" }}</span>
            <span v-if="track.album" :title="track.album">专辑 {{ track.album }}</span>
            <span>{{ playbackMeta }}</span>
          </div>
        </header>

        <section class="now-playing-lyrics" aria-label="歌词" :aria-busy="lyricsStatus === 'loading'">
          <header class="now-playing-lyrics-header">
            <span>歌词</span>
            <small v-if="hasLyrics">{{ lyricsSource || sourceLabel }} · 同步滚动</small>
          </header>

          <div v-if="lyricsStatus === 'loading'" class="now-playing-lyrics-state" role="status">
            <q-spinner-dots color="primary" size="26px" />
            <span>正在加载歌词…</span>
          </div>
          <div v-else-if="lyricsStatus === 'error'" class="now-playing-lyrics-state now-playing-lyrics-state--error" role="alert">
            <span>{{ lyricsError }}</span>
            <button type="button" @click="fetchLyrics">重试</button>
          </div>
          <div v-else-if="lyricsStatus === 'empty'" class="now-playing-lyrics-state">
            <DesktopIcon name="music" />
            <span>这首歌暂时没有可用的同步歌词</span>
          </div>
          <div
            v-else
            ref="lyricScroll"
            class="now-playing-lyric-scroll"
            tabindex="0"
            aria-label="同步歌词，滚动后会自动恢复跟随"
            @wheel.passive="pauseAutoScroll"
            @pointerdown="pauseAutoScroll"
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
              :title="`跳转到 ${Math.floor(line.timeMs / 60000)}:${String(Math.floor(line.timeMs / 1000) % 60).padStart(2, '0')}`"
              @click="seekToLine(line)"
            >
              <span class="now-playing-lyric-main">
                <template v-if="showKaraokeLine(index)">
                  <span
                    v-for="(word, wordIndex) in line.words"
                    :key="`${word.timeMs}-${wordIndex}`"
                    class="now-playing-lyric-word"
                    :class="wordState(word)"
                    :style="wordStyle(word)"
                  >{{ word.text }}</span>
                </template>
                <template v-else>{{ line.text }}</template>
              </span>
              <span v-if="line.extras.length" class="now-playing-lyric-extras">
                <span
                  v-for="(extra, extraIndex) in line.extras"
                  :key="`${extra.kind}-${extraIndex}`"
                  class="now-playing-lyric-extra"
                  :class="`now-playing-lyric-extra--${extra.kind}`"
                >{{ extra.text }}</span>
              </span>
            </button>
            <div class="now-playing-lyric-spacer" aria-hidden="true"></div>
          </div>
        </section>
      </section>
    </main>

    <main v-else class="now-playing-empty" role="status">
      <DesktopIcon name="music" />
      <p>当前没有正在播放的歌曲</p>
    </main>

    <div
      ref="footerChrome"
      class="now-playing-footer-chrome"
      :class="{ 'is-hidden': !chromeVisible }"
      @pointerenter="handleChromeEnter"
      @pointerleave="handleChromeLeave"
      @focusin="revealChrome"
      @focusout="handleChromeFocusOut"
    >
      <DesktopPlayerBar :player="player" />
    </div>
  </section>
</template>

<style scoped>
.desktop-now-playing {
  position: fixed;
  z-index: 4000;
  inset: 0;
  display: flex;
  min-width: 0;
  min-height: 0;
  flex-direction: column;
  overflow: hidden;
  isolation: isolate;
  background: #101218;
  color: var(--text);
  contain: layout paint;
}
.now-playing-backdrop {
  position: absolute;
  z-index: -1;
  inset: 0;
  overflow: hidden;
  pointer-events: none;
  background: #101218;
}
.now-playing-backdrop img {
  position: absolute;
  inset: -12%;
  width: 124%;
  height: 124%;
  object-fit: cover;
  filter: blur(68px) saturate(1.15);
}
.now-playing-backdrop::after {
  position: absolute;
  inset: 0;
  background: linear-gradient(170deg, rgba(10, 12, 17, 0.43), rgba(14, 15, 22, 0.68) 50%, rgba(14, 15, 22, 0.95));
  content: "";
}
.now-playing-backdrop-fade-enter-active,
.now-playing-backdrop-fade-leave-active {
  transition: opacity 600ms ease;
}
.now-playing-backdrop-fade-enter-from,
.now-playing-backdrop-fade-leave-to {
  opacity: 0;
}
.now-playing-chrome {
  position: absolute;
  z-index: 5;
  top: 0;
  right: 0;
  left: 0;
  display: flex;
  min-height: 62px;
  align-items: flex-start;
  padding: 15px 18px;
  background: linear-gradient(180deg, rgba(10, 12, 17, 0.56), transparent);
  opacity: 1;
  transition: opacity 420ms ease, transform 420ms ease;
}
.now-playing-chrome.is-hidden {
  pointer-events: none;
  opacity: 0;
  transform: translateY(-7px);
}
.now-playing-window-controls {
  display: flex;
  align-items: center;
  gap: 14px;
}
.now-playing-window-controls .window-controls {
  gap: var(--window-controls-gap, 8px);
}
.now-playing-collapse {
  display: grid;
  width: 26px;
  height: 22px;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: rgba(255, 255, 255, 0.86);
  cursor: pointer;
}
.now-playing-collapse:hover {
  background: rgba(255, 255, 255, 0.12);
  color: #fff;
}
.now-playing-collapse .desktop-icon {
  width: 17px;
  height: 17px;
  stroke-width: 2;
}
.now-playing-content {
  position: relative;
  z-index: 1;
  display: grid;
  min-width: 0;
  min-height: 0;
  flex: 1 1 0;
  grid-template-columns: minmax(230px, 0.84fr) minmax(0, 1.16fr);
  gap: clamp(34px, 5vw, 84px);
  align-items: stretch;
  overflow: hidden;
  padding: clamp(76px, 9vh, 104px) clamp(34px, 6vw, 96px) 28px;
}
.now-playing-art-column {
  display: flex;
  min-width: 0;
  min-height: 0;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 15px;
}
.now-playing-cover-shell {
  position: relative;
  width: min(100%, 41vh);
  min-width: 210px;
  max-width: 430px;
  aspect-ratio: 1;
  flex: 0 1 auto;
  overflow: hidden;
  border-radius: 12px;
  background: rgba(255, 255, 255, 0.08);
  box-shadow:
    0 34px 90px rgba(0, 0, 0, 0.48),
    0 5px 20px rgba(0, 0, 0, 0.25);
}
.now-playing-cover-image {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.now-playing-cover-shell :deep(.song-cover) {
  width: 100%;
  height: 100%;
  background: rgba(255, 255, 255, 0.06);
}
.now-playing-cover-shell :deep(.song-cover .desktop-icon) {
  width: 22%;
  height: 22%;
}
.now-playing-cover-gloss {
  position: absolute;
  inset: 0;
  border: 1px solid rgba(255, 255, 255, 0.16);
  border-radius: inherit;
  background: linear-gradient(145deg, rgba(255, 255, 255, 0.15), transparent 28%);
  pointer-events: none;
}
.now-playing-detail-column {
  display: flex;
  min-width: 0;
  min-height: 0;
  flex-direction: column;
  padding-top: clamp(0px, 1vh, 12px);
}
.now-playing-heading {
  flex: 0 0 auto;
  padding-bottom: 20px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.08);
}
.now-playing-kicker {
  display: block;
  margin-bottom: 11px;
  color: rgba(255, 255, 255, 0.36);
  font-family: "SFMono-Regular", "SF Mono", monospace;
  font-size: 9px;
  letter-spacing: 0.18em;
}
.now-playing-heading h1 {
  margin: 0;
  overflow: hidden;
  color: #f7f8fb;
  font-size: clamp(27px, 3.1vw, 44px);
  font-weight: 650;
  letter-spacing: -0.035em;
  line-height: 1.18;
  text-overflow: ellipsis;
  white-space: nowrap;
  text-shadow: 0 2px 20px rgba(0, 0, 0, 0.18);
}
.now-playing-meta {
  display: flex;
  min-width: 0;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 16px;
  margin-top: 12px;
  color: rgba(240, 242, 248, 0.5);
  font-size: 12px;
}
.now-playing-meta span {
  max-width: min(100%, 280px);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.now-playing-source {
  padding: 3px 8px;
  border: 1px solid rgba(255, 255, 255, 0.13);
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.07);
  color: rgba(255, 255, 255, 0.7);
  font-size: 10px;
}
.now-playing-lyrics {
  display: flex;
  min-height: 0;
  flex: 1 1 0;
  flex-direction: column;
}
.now-playing-lyrics-header {
  display: flex;
  flex: 0 0 auto;
  align-items: center;
  justify-content: space-between;
  gap: 18px;
  padding: 16px 0 8px;
  color: rgba(255, 255, 255, 0.78);
  font-size: 12px;
  font-weight: 600;
}
.now-playing-lyrics-header small {
  overflow: hidden;
  color: rgba(255, 255, 255, 0.3);
  font-size: 10px;
  font-weight: 400;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.now-playing-lyric-scroll {
  position: relative;
  min-height: 0;
  flex: 1 1 0;
  overflow-x: hidden;
  overflow-y: auto;
  outline: none;
  overscroll-behavior: contain;
  scrollbar-width: none;
  mask-image: linear-gradient(transparent 0%, #000 13%, #000 82%, transparent 100%);
}
.now-playing-lyric-scroll::-webkit-scrollbar {
  display: none;
}
.now-playing-lyric-spacer {
  height: 21%;
  min-height: 46px;
}
.now-playing-lyric-spacer:last-child {
  height: 58%;
  min-height: 120px;
}
.now-playing-lyric-line {
  display: flex;
  width: 100%;
  flex-direction: column;
  align-items: flex-start;
  margin: 0;
  padding: 9px 0;
  border: 0;
  background: transparent;
  color: rgba(236, 239, 247, 0.42);
  font: inherit;
  font-size: clamp(14px, 1.28vw, 17px);
  font-weight: 520;
  line-height: 1.55;
  text-align: left;
  overflow-wrap: anywhere;
  cursor: pointer;
  transition: color 260ms ease, font-size 260ms ease, opacity 260ms ease, transform 260ms ease;
}
.now-playing-lyric-main {
  display: block;
  width: 100%;
}
.now-playing-lyric-word {
  color: transparent;
  background-color: rgba(255, 255, 255, .34);
  background-image: linear-gradient(90deg, #fff, #fff);
  background-repeat: no-repeat;
  background-size: 0 100%;
  background-clip: text;
  -webkit-background-clip: text;
  -webkit-text-fill-color: transparent;
  transition: background-size 140ms linear;
}
.now-playing-lyric-word.is-sung {
  background-size: 100% 100%;
}
.now-playing-lyric-word.is-singing {
  background-size: var(--word-progress, 0%) 100%;
}
.now-playing-lyric-extras {
  display: flex;
  width: 100%;
  flex-direction: column;
  gap: 2px;
  margin-top: 4px;
  color: rgba(255, 255, 255, .34);
  font-size: clamp(10px, .78vw, 12px);
  font-weight: 450;
  letter-spacing: 0;
  line-height: 1.45;
  transition: color 260ms ease;
}
.now-playing-lyric-extra {
  display: block;
  width: 100%;
}
.now-playing-lyric-extra--romanization {
  font-style: italic;
}
.now-playing-lyric-line.is-active .now-playing-lyric-extras {
  color: rgba(255, 255, 255, .66);
}
.now-playing-lyric-line.is-past .now-playing-lyric-extras {
  color: rgba(255, 255, 255, .18);
}
.now-playing-lyric-line:hover {
  color: rgba(255, 255, 255, 0.78);
}
.now-playing-lyric-line.is-past {
  color: rgba(236, 239, 247, 0.25);
}
.now-playing-lyric-line.is-active {
  color: #fff;
  font-size: clamp(17px, 1.62vw, 22px);
  font-weight: 620;
  transform: translateX(2px);
}
.now-playing-lyrics-state {
  display: flex;
  min-height: 0;
  flex: 1 1 0;
  flex-direction: column;
  align-items: flex-start;
  justify-content: center;
  gap: 13px;
  padding-bottom: 6vh;
  color: rgba(255, 255, 255, 0.38);
  font-size: 12px;
}
.now-playing-lyrics-state .desktop-icon {
  width: 26px;
  height: 26px;
  opacity: 0.5;
}
.now-playing-lyrics-state--error {
  color: rgba(255, 186, 195, 0.75);
}
.now-playing-lyrics-state button {
  padding: 6px 11px;
  border: 1px solid rgba(255, 255, 255, 0.14);
  border-radius: 6px;
  background: rgba(255, 255, 255, 0.06);
  color: #fff;
  font-size: 11px;
  cursor: pointer;
}
.now-playing-lyrics-state button:hover {
  background: rgba(255, 255, 255, 0.12);
}
.now-playing-empty {
  position: relative;
  z-index: 1;
  display: flex;
  min-height: 0;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 14px;
  color: rgba(255, 255, 255, 0.38);
}
.now-playing-empty .desktop-icon {
  width: 34px;
  height: 34px;
}
.now-playing-empty p {
  margin: 0;
  font-size: 13px;
}
.now-playing-footer-chrome {
  position: relative;
  z-index: 3;
  flex: 0 0 auto;
  opacity: 1;
  transition: opacity 420ms ease, transform 420ms ease;
}
.now-playing-footer-chrome.is-hidden {
  pointer-events: none;
  opacity: 0;
  transform: translateY(10px);
}
.desktop-now-playing :deep(.desktop-player-bar) {
  z-index: 2;
  min-height: 90px;
  flex: 0 0 auto;
  border-top: 1px solid rgba(255, 255, 255, 0.075);
  background: rgba(11, 13, 18, 0.82);
  backdrop-filter: blur(22px);
}

.now-playing-dialog-enter-active,
.now-playing-dialog-leave-active {
  transition: transform 420ms cubic-bezier(0.22, 0.78, 0.24, 1), opacity 300ms ease;
}
.now-playing-dialog-enter-from,
.now-playing-dialog-leave-to {
  opacity: 0.72;
  transform: translate3d(0, 100%, 0);
}

@media (max-width: 900px) {
  .now-playing-content {
    grid-template-columns: minmax(180px, 0.72fr) minmax(0, 1.28fr);
    gap: 28px;
    padding-right: 34px;
    padding-left: 34px;
  }
  .now-playing-cover-shell {
    width: min(100%, 34vh);
    min-width: 180px;
  }
  .now-playing-meta span:last-child {
    display: none;
  }
}

@media (max-height: 660px) {
  .now-playing-content {
    gap: 30px;
    padding-top: 68px;
    padding-bottom: 18px;
  }
  .now-playing-cover-shell {
    width: min(100%, 36vh);
    min-width: 170px;
  }
  .now-playing-heading {
    padding-bottom: 12px;
  }
  .now-playing-heading h1 {
    font-size: 28px;
  }
  .now-playing-lyrics-header {
    padding-top: 11px;
  }
}

@media (prefers-reduced-motion: reduce) {
  .now-playing-chrome,
  .now-playing-lyric-line {
    transition: none;
  }
  .now-playing-dialog-enter-active,
  .now-playing-dialog-leave-active {
    transition: none;
  }
}
</style>
