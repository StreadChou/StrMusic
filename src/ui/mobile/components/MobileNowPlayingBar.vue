<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import MobileCover from "./MobileCover.vue";
import MobileIcon from "./MobileIcon.vue";

const props = defineProps({
  track: { type: Object, required: true },
  playing: { type: Boolean, default: false },
  loading: { type: Boolean, default: false },
  error: { type: String, default: "" },
  positionSeconds: { type: Number, default: 0 },
  durationSeconds: { type: Number, default: 0 },
  hasPrevious: { type: Boolean, default: false },
  hasNext: { type: Boolean, default: false },
});
const emit = defineEmits(["open", "toggle-play", "previous", "next", "queue"]);
const barElement = ref(null);
const barWidth = ref(0);
const barHeight = ref(0);
let resizeObserver;

function updateBarSize() {
  if (!barElement.value) return;
  barWidth.value = barElement.value.clientWidth;
  barHeight.value = barElement.value.clientHeight;
}

onMounted(() => {
  updateBarSize();
  if (typeof ResizeObserver === "undefined") {
    window.addEventListener("resize", updateBarSize);
    return;
  }
  resizeObserver = new ResizeObserver(updateBarSize);
  resizeObserver.observe(barElement.value);
});

onBeforeUnmount(() => {
  resizeObserver?.disconnect();
  window.removeEventListener("resize", updateBarSize);
});

function roundPath(value) {
  return Number(value.toFixed(2));
}

const borderPath = computed(() => {
  const width = barWidth.value;
  const height = barHeight.value;
  if (!width || !height) return "";

  const inset = 0.75;
  const left = inset;
  const top = inset;
  const right = width - inset;
  const bottom = height - inset;
  const radius = Math.min(14.25, (right - left) / 2, (bottom - top) / 2);
  const cornerX = left + radius;
  const startY = top + radius + 4;

  return [
    `M ${left} ${roundPath(startY)}`,
    `L ${left} ${top + radius}`,
    `A ${radius} ${radius} 0 0 1 ${cornerX} ${top}`,
    `L ${right - radius} ${top}`,
    `A ${radius} ${radius} 0 0 1 ${right} ${top + radius}`,
    `L ${right} ${bottom - radius}`,
    `A ${radius} ${radius} 0 0 1 ${right - radius} ${bottom}`,
    `L ${left + radius} ${bottom}`,
    `A ${radius} ${radius} 0 0 1 ${left} ${bottom - radius}`,
    `L ${left} ${roundPath(startY)}`,
    "Z",
  ].join(" ");
});

const statusLabel = computed(() => {
  if (props.error) return "播放失败 · 点击查看";
  if (props.loading && props.playing) return "正在缓冲";
  return props.playing ? "正在播放" : "已暂停";
});
const progressPercent = computed(() => {
  const duration = Number(props.durationSeconds) || 0;
  if (!duration) return 0;
  return Math.min(100, Math.max(0, (Number(props.positionSeconds) / duration) * 100));
});
</script>

<template>
  <section ref="barElement" :class="['mobile-now-bar', { 'is-playing': playing }]" aria-label="正在播放">
    <svg class="mobile-now-bar-border-progress" aria-hidden="true">
      <path class="mobile-now-bar-border-track" :d="borderPath" />
      <path
        class="mobile-now-bar-border-value"
        :d="borderPath"
        pathLength="100"
        :style="{ strokeDasharray: `${progressPercent} ${100 - progressPercent}` }"
      />
    </svg>
    <button type="button" class="mobile-now-bar-main" aria-label="打开全屏播放器" @click="emit('open')">
      <span class="mobile-now-bar-cover">
        <MobileCover :cover="track.cover" fill />
        <span class="mobile-now-bar-cover-pin" aria-hidden="true"></span>
      </span>
      <span class="mobile-now-bar-copy">
        <span class="mobile-now-bar-title-row">
          <strong :title="track.title">{{ track.title }}</strong>
          <small :title="track.artist || '未知歌手'">{{ track.artist || "未知歌手" }}</small>
        </span>
        <span class="mobile-now-bar-status" :title="error" aria-live="polite"><i aria-hidden="true"></i>{{ statusLabel }}</span>
      </span>
    </button>
    <div class="mobile-now-bar-controls">
      <button
        type="button"
        class="mobile-now-bar-action"
        aria-label="上一首"
        :disabled="!hasPrevious"
        @click="emit('previous')"
      >
        <MobileIcon name="previous" />
      </button>
      <button
        type="button"
        class="mobile-now-bar-action mobile-now-bar-play"
        :aria-label="error ? '重试播放' : playing ? '暂停' : '继续播放'"
        :aria-busy="loading && playing"
        @click="emit('toggle-play')"
      >
        <span v-if="loading && playing" class="m-spinner"></span>
        <MobileIcon v-else :name="playing ? 'pause' : 'play'" />
      </button>
      <button
        type="button"
        class="mobile-now-bar-action"
        aria-label="下一首"
        :disabled="!hasNext"
        @click="emit('next')"
      >
        <MobileIcon name="next" />
      </button>
      <button
        type="button"
        class="mobile-now-bar-action mobile-now-bar-queue"
        aria-label="播放列表"
        @click="emit('queue')"
      >
        <MobileIcon name="queue" />
      </button>
    </div>
  </section>
</template>

<style scoped>
.mobile-now-bar {
  position: absolute;
  z-index: 49;
  right: 10px;
  bottom: calc(var(--m-tab-height) + var(--m-safe-bottom) + 8px);
  left: 10px;
  display: flex;
  height: 56px;
  align-items: center;
  gap: 5px;
  padding: 6px;
  overflow: hidden;
  border: 1px solid transparent;
  border-radius: 15px;
  background:
    linear-gradient(120deg, rgba(37, 38, 46, .96), rgba(19, 20, 26, .96));
  box-shadow:
    0 14px 32px rgba(0, 0, 0, .3),
    0 1px 0 rgba(255, 255, 255, .045) inset;
  -webkit-backdrop-filter: blur(26px) saturate(1.3);
  backdrop-filter: blur(26px) saturate(1.3);
}

.mobile-now-bar::before {
  position: absolute;
  inset: 0;
  background: radial-gradient(circle at 12% 0%, rgba(255, 77, 99, .13), transparent 38%);
  content: "";
  pointer-events: none;
}

.mobile-now-bar-border-progress {
  position: absolute;
  z-index: 2;
  inset: 0;
  width: 100%;
  height: 100%;
  overflow: visible;
  pointer-events: none;
}

.mobile-now-bar-border-track,
.mobile-now-bar-border-value {
  fill: none;
  stroke-width: 1.5;
}

.mobile-now-bar-border-track {
  stroke: rgba(255, 255, 255, .065);
}

.mobile-now-bar-border-value {
  stroke: #ff7d8b;
  stroke-linecap: round;
  filter: drop-shadow(0 0 3px rgba(255, 77, 99, .45));
}

.mobile-now-bar-main {
  position: relative;
  z-index: 1;
  display: flex;
  min-width: 0;
  flex: 1;
  align-items: center;
  gap: 9px;
  padding: 0;
  border: 0;
  background: transparent;
  color: inherit;
  text-align: left;
  cursor: pointer;
}

.mobile-now-bar-cover {
  position: relative;
  display: block;
  width: 42px;
  height: 42px;
  flex: 0 0 42px;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, .11);
  border-radius: 50%;
  background: #282a33;
  box-shadow: 0 7px 18px rgba(0, 0, 0, .25);
}

.mobile-now-bar-cover :deep(.m-cover) {
  width: 100%;
  height: 100%;
  border-radius: 50%;
}

.mobile-now-bar.is-playing .mobile-now-bar-cover {
  animation: mobile-now-bar-spin 16s linear infinite;
}

.mobile-now-bar-cover-pin {
  position: absolute;
  top: 50%;
  left: 50%;
  width: 7px;
  height: 7px;
  border: 1px solid rgba(255, 255, 255, .6);
  border-radius: 50%;
  background: #16171e;
  transform: translate(-50%, -50%);
}

.mobile-now-bar-copy {
  display: grid;
  min-width: 0;
  flex: 1;
  gap: 3px;
}

.mobile-now-bar-title-row {
  display: flex;
  min-width: 0;
  align-items: baseline;
  gap: 5px;
  overflow: hidden;
}

.mobile-now-bar-status {
  display: flex;
  align-items: center;
  gap: 4px;
  color: #8d8d98;
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 6px;
  letter-spacing: .08em;
  line-height: 1;
}

.mobile-now-bar-status i {
  width: 4px;
  height: 4px;
  flex: 0 0 4px;
  border-radius: 50%;
  background: #73747f;
}

.mobile-now-bar.is-playing .mobile-now-bar-status i {
  background: var(--m-red);
  box-shadow: 0 0 0 3px rgba(255, 77, 99, .1), 0 0 9px rgba(255, 77, 99, .44);
}

.mobile-now-bar-title-row strong,
.mobile-now-bar-title-row small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mobile-now-bar-title-row strong {
  max-width: 62%;
  flex: 0 1 auto;
  color: #f5f3ef;
  font-size: 12px;
  font-weight: 610;
  line-height: 1.25;
}

.mobile-now-bar-title-row small {
  min-width: 0;
  flex: 1 1 auto;
  color: #777986;
  font-size: 8px;
  font-weight: 500;
  line-height: 1.25;
}

.mobile-now-bar-controls {
  position: relative;
  z-index: 1;
  display: flex;
  flex: 0 0 auto;
  align-items: center;
  gap: 1px;
}

.mobile-now-bar-action {
  display: grid;
  width: 30px;
  height: 30px;
  flex: 0 0 30px;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: #a6a6b0;
  cursor: pointer;
}

.mobile-now-bar-action:active {
  transform: scale(.92);
}

.mobile-now-bar-action:disabled {
  cursor: default;
  opacity: .3;
}

.mobile-now-bar-action .mobile-icon {
  width: 14px;
  height: 14px;
}

.mobile-now-bar-play {
  width: 34px;
  height: 34px;
  flex-basis: 34px;
  border: 1px solid rgba(255, 255, 255, .15);
  background: rgba(255, 255, 255, .055);
  color: #fff;
}

.mobile-now-bar-play .mobile-icon {
  width: 15px;
  height: 15px;
  fill: currentColor;
  stroke-width: 1.6;
}

.mobile-now-bar-play .m-spinner {
  width: 14px;
  height: 14px;
}

.mobile-now-bar-queue .mobile-icon {
  width: 15px;
  height: 15px;
  stroke-width: 1.9;
}

@keyframes mobile-now-bar-spin {
  to { transform: rotate(360deg); }
}

@media (prefers-reduced-motion: reduce) {
  .mobile-now-bar.is-playing .mobile-now-bar-cover {
    animation: none;
  }
}

@media (max-width: 360px) {
  .mobile-now-bar {
    right: 7px;
    left: 7px;
  }

  .mobile-now-bar-main {
    gap: 8px;
  }

  .mobile-now-bar-cover {
    width: 38px;
    height: 38px;
    flex-basis: 38px;
  }

  .mobile-now-bar-action {
    width: 28px;
    height: 28px;
    flex-basis: 28px;
  }

  .mobile-now-bar-play {
    width: 32px;
    height: 32px;
    flex-basis: 32px;
  }

  .mobile-now-bar-title-row strong {
    font-size: 11.5px;
  }

  .mobile-now-bar-title-row small {
    font-size: 7.5px;
  }
}
</style>
