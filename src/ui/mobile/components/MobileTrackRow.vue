<script setup>
import { computed, ref } from "vue";
import { platformDisplayName } from "../../../logic/settingsStore";
import { usePlayerStore } from "../../../logic/playerStore";
import { useUserLibrary } from "../../../logic/userLibraryStore";
import { formatDuration } from "../utils";
import MobileCover from "./MobileCover.vue";
import MobileIcon from "./MobileIcon.vue";
import { showMobileToast } from "../useMobileToast";

const props = defineProps({
  track: { type: Object, required: true },
  index: { type: Number, default: 0 },
  source: { type: String, default: "" },
  sourceName: { type: String, default: "" },
  rank: { type: Number, default: 0 },
  emphasizeTop: { type: Number, default: 0 },
  showCover: { type: Boolean, default: true },
  queue: { type: Array, default: () => [] },
});

const player = usePlayerStore();
const library = useUserLibrary();
const likeBusy = ref(false);

const resolvedSource = computed(() => props.track.source || props.source || "");
const playableTrack = computed(() => ({
  ...props.track,
  ...(resolvedSource.value ? { source: resolvedSource.value } : {}),
  source_name: platformDisplayName(
    resolvedSource.value,
    props.track.source_name || props.sourceName,
  ),
}));
const playableQueue = computed(() => props.queue.map((track) => {
  const trackSource = track.source || resolvedSource.value;
  return {
    ...track,
    ...(trackSource ? { source: trackSource } : {}),
    source_name: platformDisplayName(
      trackSource,
      track.source_name || props.sourceName,
    ),
  };
}));
const isCurrent = computed(() => {
  const current = player.currentTrack;
  return Boolean(
    current
    && resolvedSource.value
    && current.source === resolvedSource.value
    && String(current.id) === String(props.track.id),
  );
});
const liked = computed(() => library.isTrackLiked(playableTrack.value));
const likePending = computed(() => likeBusy.value || library.isLikePending(playableTrack.value));
const rankLabel = computed(() => String(props.rank || props.track.rank || props.index + 1).padStart(2, "0"));
const isTop = computed(
  () => props.emphasizeTop > 0
    && Number(props.rank || props.track.rank) > 0
    && Number(props.rank || props.track.rank) <= props.emphasizeTop,
);
const subtitle = computed(() => {
  const artist = props.track.artist || "未知歌手";
  return props.track.album ? `${artist} · ${props.track.album}` : artist;
});

function play() {
  if (playableQueue.value.length > 1) {
    player.setQueue(playableQueue.value, { index: props.index, autoplay: true });
    return;
  }
  player.play(playableTrack.value);
}

async function toggleLike() {
  if (likePending.value) return;
  likeBusy.value = true;
  try {
    const nextLiked = await library.toggleTrackLike(playableTrack.value);
    showMobileToast(nextLiked ? "已加入我喜欢的音乐" : "已从我喜欢的音乐移除");
  } catch (cause) {
    showMobileToast(String(cause?.message || cause || "喜欢操作失败"), "error");
  } finally {
    likeBusy.value = false;
  }
}
</script>

<template>
  <div
    :class="['m-track-row', { 'is-current': isCurrent }]"
    role="button"
    tabindex="0"
    :aria-label="`播放 ${track.title}，${track.artist || '未知歌手'}`"
    @click="play"
    @keydown.enter="play"
  >
    <span v-if="rank" :class="['m-track-rank', { 'm-track-rank--top': isTop }]">
      <span v-if="isCurrent" class="m-playing-wave" :class="{ 'is-paused': !player.isPlaying }" aria-hidden="true">
        <i></i><i></i><i></i><i></i>
      </span>
      <template v-else>{{ rankLabel }}</template>
    </span>
    <span v-if="showCover" class="m-track-cover">
      <MobileCover :cover="track.cover" fill />
      <span v-if="isCurrent" class="m-track-now">
        <MobileIcon :name="player.isPlaying ? 'pause' : 'play'" />
      </span>
    </span>
    <span class="m-track-copy">
      <strong :title="track.title">{{ track.title }}</strong>
      <small :title="subtitle">{{ subtitle }}</small>
    </span>
    <span class="m-track-duration">{{ formatDuration(track.duration_seconds) }}</span>
    <button
      type="button"
      :class="['m-track-like', { 'is-liked': liked }]"
      :aria-label="liked ? '取消喜欢' : '喜欢'"
      :aria-pressed="liked"
      :disabled="likePending"
      @click.stop="toggleLike"
    >
      <span v-if="likePending" class="m-spinner"></span>
      <MobileIcon v-else name="heart" />
    </button>
  </div>
</template>

<style scoped>
.m-track-row {
  display: flex;
  min-width: 0;
  min-height: 68px;
  align-items: center;
  gap: 11px;
  padding: 8px 4px;
  border-radius: 14px;
  outline: 0;
  cursor: pointer;
  content-visibility: auto;
  contain-intrinsic-size: 68px;
  transition: background 150ms ease;
}

.m-track-row:hover,
.m-track-row:focus-visible {
  background: rgba(255, 255, 255, .035);
}

.m-track-row.is-current {
  background: rgba(255, 77, 99, .075);
}

.m-track-cover {
  position: relative;
  width: 50px;
  height: 50px;
  flex: 0 0 50px;
  overflow: hidden;
  border-radius: 12px;
  background: rgba(255, 255, 255, .05);
}

.m-track-cover :deep(.m-cover) {
  width: 100%;
  height: 100%;
  border-radius: inherit;
}

.m-track-now {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  background: rgba(5, 6, 9, .45);
  color: #fff;
}

.m-track-now .mobile-icon {
  width: 17px;
  height: 17px;
  fill: currentColor;
}

.m-track-copy {
  display: grid;
  min-width: 0;
  flex: 1;
  gap: 3px;
}

.m-track-copy strong,
.m-track-copy small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.m-track-copy strong {
  color: #eeedf0;
  font-size: 12.5px;
  font-weight: 590;
}

.m-track-row.is-current .m-track-copy strong {
  color: #ffd5da;
}

.m-track-copy small {
  color: #848490;
  font-size: 9.5px;
}

.m-track-duration {
  flex: 0 0 auto;
  color: #6f707c;
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 8px;
  font-variant-numeric: tabular-nums;
}

.m-track-like {
  display: grid;
  width: 32px;
  height: 32px;
  flex: 0 0 32px;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: #777783;
  cursor: pointer;
}

.m-track-like:hover {
  background: rgba(255, 255, 255, .06);
  color: #d7d6db;
}

.m-track-like.is-liked {
  color: var(--m-red);
}

.m-track-like.is-liked .mobile-icon {
  fill: currentColor;
}

.m-track-like .mobile-icon {
  width: 17px;
  height: 17px;
}

.m-track-like .m-spinner {
  width: 14px;
  height: 14px;
}

.m-track-rank {
  width: 26px;
  flex: 0 0 26px;
  color: #6e6f7b;
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 10px;
  font-variant-numeric: tabular-nums;
  text-align: center;
}

.m-track-rank--top {
  color: var(--m-red);
  font-size: 12px;
  font-weight: 620;
}

.m-playing-wave {
  display: inline-flex;
  height: 14px;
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
.m-playing-wave.is-paused i { animation-play-state: paused; opacity: .55; }

@keyframes m-wave {
  from { transform: scaleY(.35); }
  to { transform: scaleY(1); }
}

@media (prefers-reduced-motion: reduce) {
  .m-playing-wave i { animation: none; }
}
</style>
