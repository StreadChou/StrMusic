<script setup>
import { computed, ref } from "vue";
import SleepTimerButton from "../../shared/SleepTimerButton.vue";
import DesktopIcon from "./DesktopIcon.vue";
import SearchCover from "./SearchCover.vue";
const props = defineProps({ player: { type: Object, required: true } });
const emit = defineEmits(["open-details"]);
const track = computed(() => props.player.currentTrack ?? {});
const queue = computed(() => props.player.queue);
const queueOpen = ref(false);
const hoveringProgress = ref(false);
const seeking = ref(false);
const previewSeconds = ref(0);
const durationSeconds = computed(() => Math.max(0, Number(props.player.durationSeconds) || 0));
const positionSeconds = computed(() => Math.min(Math.max(Number(props.player.positionSeconds) || 0, 0), durationSeconds.value || 0));
const progressPercent = computed(() => durationSeconds.value ? (positionSeconds.value / durationSeconds.value) * 100 : 0);
const previewPercent = computed(() => durationSeconds.value ? (previewSeconds.value / durationSeconds.value) * 100 : 0);
const progressActive = computed(() => hoveringProgress.value || seeking.value);
const displayedSeconds = computed(() => progressActive.value ? previewSeconds.value : positionSeconds.value);
const repeatLabel = computed(() => ({ all: "列表循环", one: "单曲循环", off: "不循环" })[props.player.repeatMode]);
const progressStyle = computed(() => ({ "--progress": `${progressPercent.value}%`, "--progress-preview": `${previewPercent.value}%` }));
const buffering = computed(() => props.player.isLoading && props.player.isPlaying);
const playbackMeta = computed(() => {
  if (props.player.isLoading) return "正在解析播放地址…";
  if (props.player.resolvedQuality) return `${props.player.resolvedSourceName || "自定义音乐源"} · ${props.player.resolvedQuality}`;
  return track.value.artist || "未知歌手";
});
const formatTime = (seconds) => {
  const value = Math.max(0, Math.round(Number(seconds) || 0));
  return value ? `${String(Math.floor(value / 60)).padStart(2, "0")}:${String(value % 60).padStart(2, "0")}` : "00:00";
};
function secondsAt(event) {
  const rect = event.currentTarget.getBoundingClientRect();
  return rect.width && durationSeconds.value ? Math.min(durationSeconds.value, Math.max(0, ((event.clientX - rect.left) / rect.width) * durationSeconds.value)) : 0;
}
function updatePreview(event) {
  if (durationSeconds.value) previewSeconds.value = secondsAt(event);
}
function beginSeek(event) {
  if (!durationSeconds.value) return;
  seeking.value = true;
  updatePreview(event);
  props.player.seek(previewSeconds.value);
  event.currentTarget.setPointerCapture?.(event.pointerId);
}
function moveProgress(event) {
  updatePreview(event);
  if (seeking.value) props.player.seek(previewSeconds.value);
}
function endSeek(event) {
  if (!seeking.value) return;
  updatePreview(event);
  props.player.seek(previewSeconds.value);
  seeking.value = false;
  if (event.currentTarget.hasPointerCapture?.(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
}
function enterProgress(event) {
  hoveringProgress.value = true;
  updatePreview(event);
}
function leaveProgress() {
  hoveringProgress.value = false;
  previewSeconds.value = positionSeconds.value;
}
function seekWithKeyboard(event) {
  if (!durationSeconds.value) return;
  const step = event.shiftKey ? 15 : 5;
  const targets = {
    ArrowLeft: positionSeconds.value - step,
    ArrowDown: positionSeconds.value - step,
    ArrowRight: positionSeconds.value + step,
    ArrowUp: positionSeconds.value + step,
    Home: 0,
    End: durationSeconds.value,
  };
  if (!(event.key in targets)) return;
  event.preventDefault();
  props.player.seek(targets[event.key]);
  previewSeconds.value = Math.min(Math.max(targets[event.key], 0), durationSeconds.value);
}
function togglePlay() { props.player.togglePlay(); }
function toggleQueue() { queueOpen.value = !queueOpen.value; }
function removeTrack(index) { props.player.removeFromQueue(index); }
function moveTrack(index, direction) { props.player.moveInQueue(index, index + direction); }
function handleFooterClick(event) {
  const target = event.target;
  if (!(target instanceof Element)) return;
  if (target.closest("button, input, select, textarea, a, [role='slider'], .player-queue-panel, .player-error")) return;
  emit("open-details");
}
</script>

<template>
  <footer class="desktop-player-bar" @click="handleFooterClick">
    <div
      class="player-progress"
      :class="{ 'is-active': progressActive, 'is-disabled': !durationSeconds }"
      :style="progressStyle"
      role="slider"
      aria-label="播放进度"
      :aria-valuemin="0"
      :aria-valuemax="durationSeconds"
      :aria-valuenow="Math.round(positionSeconds)"
      :aria-valuetext="`${formatTime(positionSeconds)} / ${formatTime(durationSeconds)}`"
      :tabindex="durationSeconds ? 0 : -1"
      @pointerdown="beginSeek"
      @pointermove="moveProgress"
      @pointerup="endSeek"
      @pointercancel="endSeek"
      @pointerenter="enterProgress"
      @pointerleave="leaveProgress"
      @keydown="seekWithKeyboard"
    >
      <div class="player-progress-track"><div class="player-progress-fill"></div><span class="player-progress-thumb"></span></div>
      <span v-if="durationSeconds && progressActive" class="player-progress-time">{{ formatTime(displayedSeconds) }}</span>
    </div>
    <div v-if="player.error" class="player-error" role="alert">
      <span :title="player.error">{{ player.error }}</span>
      <button type="button" @click="player.retry">重试</button>
    </div>
    <div v-if="queueOpen" class="player-queue-panel" aria-label="播放列表">
      <header class="player-queue-header"><div><strong>播放列表</strong><span>{{ queue.length }} 首歌曲</span></div><button type="button" aria-label="关闭播放列表" @click="queueOpen = false"><DesktopIcon name="close" /><q-tooltip :delay="350" anchor="top middle" self="bottom middle">关闭播放列表</q-tooltip></button></header>
      <div v-if="queue.length" class="player-queue-list">
        <div v-for="(item, index) in queue" :key="item.queueId" :class="['player-queue-item', { active: index === player.currentIndex }]" role="button" tabindex="0" @click="player.selectQueueTrack(index)" @keydown.enter="player.selectQueueTrack(index)">
          <span class="player-queue-index">{{ index + 1 }}</span><SearchCover :cover="item.cover" /><span class="player-queue-text"><strong>{{ item.title }}</strong><small>{{ item.artist || '未知歌手' }}</small></span>
          <span class="player-queue-actions"><button type="button" aria-label="上移" :disabled="index === 0" @click.stop="moveTrack(index, -1)">↑<q-tooltip :delay="350" anchor="top middle" self="bottom middle">上移</q-tooltip></button><button type="button" aria-label="下移" :disabled="index === queue.length - 1" @click.stop="moveTrack(index, 1)">↓<q-tooltip :delay="350" anchor="top middle" self="bottom middle">下移</q-tooltip></button><button type="button" aria-label="移除" @click.stop="removeTrack(index)">×<q-tooltip :delay="350" anchor="top middle" self="bottom middle">从播放列表移除</q-tooltip></button></span>
        </div>
      </div>
      <p v-else class="player-queue-empty">播放列表还是空的，点击歌曲即可加入。</p>
      <footer class="player-queue-footer"><button type="button" :disabled="!queue.length" @click="player.clearQueue">清空列表<q-tooltip :delay="350" anchor="top middle" self="bottom middle">清空播放列表</q-tooltip></button><span>{{ player.resolvedSourceName ? `${player.resolvedSourceName} · ${player.resolvedQuality || "自动音质"}` : "点击歌曲开始播放" }}</span></footer>
    </div>
    <button class="now-playing" type="button" aria-label="打开全屏播放器" @click="emit('open-details')">
      <span class="now-cover"><SearchCover :cover="track.cover" /></span>
      <span class="now-meta"><strong>{{ track.title }}</strong><span>{{ playbackMeta }}</span></span>
    </button>
    <div class="transport"><div class="transport-buttons"><button class="transport-button" type="button" aria-label="上一首" :disabled="!player.hasPrevious" @click="player.previous"><DesktopIcon name="previous" /><q-tooltip :delay="350" anchor="top middle" self="bottom middle">上一首</q-tooltip></button><button class="play-button" type="button" :aria-label="buffering ? '正在加载音频' : player.isPlaying ? '暂停' : '播放'" :aria-busy="buffering" @click="togglePlay"><q-spinner v-if="buffering" size="17px" color="white" /><DesktopIcon v-else :name="player.isPlaying ? 'pause' : 'play'" /><q-tooltip :delay="350" anchor="top middle" self="bottom middle">{{ buffering ? '正在加载' : player.isPlaying ? '暂停' : '播放' }}</q-tooltip></button><button class="transport-button" type="button" aria-label="下一首" :disabled="!player.hasNext" @click="player.next"><DesktopIcon name="next" /><q-tooltip :delay="350" anchor="top middle" self="bottom middle">下一首</q-tooltip></button></div></div>
    <div class="player-tools">
      <span class="time-label">{{ formatTime(positionSeconds) }} / {{ formatTime(durationSeconds) }}</span>
      <SleepTimerButton @open="queueOpen = false" />
      <button type="button" class="player-tool-button" :class="{ active: player.shuffle }" :aria-label="`随机播放：${player.shuffle ? '已开启' : '已关闭'}`" @click="player.toggleShuffle"><DesktopIcon name="shuffle" /><q-tooltip :delay="350" anchor="top middle" self="bottom middle">随机播放：{{ player.shuffle ? '已开启' : '已关闭' }}</q-tooltip></button>
      <button type="button" class="player-tool-button" :class="{ active: player.repeatMode !== 'off' }" :aria-label="`循环模式：${repeatLabel}`" @click="player.toggleRepeat"><DesktopIcon name="repeat" /><span v-if="player.repeatMode === 'one'" class="repeat-one">1</span><q-tooltip :delay="350" anchor="top middle" self="bottom middle">循环模式：{{ repeatLabel }}</q-tooltip></button>
      <button type="button" class="player-tool-button queue-button" :class="{ active: queueOpen }" aria-label="播放列表" @click="toggleQueue"><DesktopIcon name="queue" /><q-tooltip :delay="350" anchor="top middle" self="bottom middle">播放列表</q-tooltip></button>
      <span class="volume-icon" aria-label="音量"><DesktopIcon name="volume" /><q-tooltip :delay="350" anchor="top middle" self="bottom middle">音量</q-tooltip></span>
      <q-slider class="volume-slider" :model-value="Math.round(player.volume * 100)" :min="0" :max="100" @update:model-value="player.setVolume" />
    </div>
  </footer>
</template>
