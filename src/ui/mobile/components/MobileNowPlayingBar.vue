<script setup>
import { computed } from "vue";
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
  <section :class="['mobile-now-bar', { 'is-playing': playing }]" aria-label="正在播放">
    <span class="progress" aria-hidden="true" :style="{ width: progressPercent + '%' }"></span>
    <button type="button" class="mobile-now-bar-main" aria-label="打开全屏播放器" @click="emit('open')">
      <span class="mobile-now-bar-cover">
        <MobileCover :cover="track.cover" fill />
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
  right: calc(10px + var(--m-safe-right));
  bottom: calc(var(--m-tab-height) + var(--m-safe-bottom) + 8px);
  left: calc(10px + var(--m-safe-left));
  display: flex;
  height: var(--m-now-playing-height);
  align-items: center;
  gap: 5px;
  padding: 6px;
  overflow: hidden;
  border: 1px solid var(--m-line);
  border-radius: 14px;
  background: #1b1c23;
  box-shadow: 0 6px 20px #0004;
}

.progress {
  position: absolute;
  bottom: 0;
  left: 0;
  height: 2px;
  background: var(--m-red);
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
  border-radius: 9px;
  background: #282a33;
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
  font-size: 10px;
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
  font-size: 14px;
  font-weight: 610;
  line-height: 1.25;
}

.mobile-now-bar-title-row small {
  min-width: 0;
  flex: 1 1 auto;
  color: var(--m-muted);
  font-size: 11px;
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
  width: 36px;
  height: 42px;
  flex: 0 0 36px;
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
  width: 19px;
  height: 19px;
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
    height: 40px;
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
    font-size: 10px;
  }
}
</style>
