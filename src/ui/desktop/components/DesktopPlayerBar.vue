<script setup>
import { computed } from "vue";
import DesktopIcon from "./DesktopIcon.vue";
const props = defineProps({ player: { type: Object, required: true } });
const track = computed(() => props.player.currentTrack ?? {});
function togglePlay() {
  if (props.player.isPlaying) props.player.pause();
  else props.player.play(track.value);
}
</script>

<template>
  <q-footer class="desktop-player-bar">
    <div class="now-playing"><div class="now-cover" aria-hidden="true"><DesktopIcon name="music" /></div><div class="now-meta"><strong>{{ track.title }}</strong><span>{{ track.artist }}</span></div></div>
    <div class="transport"><div class="transport-buttons"><button class="transport-button" type="button" aria-label="上一首"><DesktopIcon name="previous" /></button><button class="play-button" type="button" :aria-label="player.isPlaying ? '暂停' : '播放'" @click="togglePlay"><DesktopIcon :name="player.isPlaying ? 'pause' : 'play'" /></button><button class="transport-button" type="button" aria-label="下一首"><DesktopIcon name="next" /></button></div><q-slider class="progress-slider" :model-value="0" :min="0" :max="1" /></div>
    <div class="player-tools"><span class="time-label">00:00 / 00:00</span><DesktopIcon name="volume" /><q-slider class="volume-slider" :model-value="45" :min="0" :max="100" /></div>
  </q-footer>
</template>
