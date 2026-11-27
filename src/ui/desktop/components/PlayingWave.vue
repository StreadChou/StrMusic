<script setup>
defineProps({
  playing: { type: Boolean, default: true },
});
</script>

<template>
  <span
    class="playing-wave"
    :class="{ 'is-paused': !playing }"
    role="img"
    :aria-label="playing ? '正在播放' : '已暂停'"
  >
    <i aria-hidden="true"></i>
    <i aria-hidden="true"></i>
    <i aria-hidden="true"></i>
    <i aria-hidden="true"></i>
  </span>
</template>

<style scoped>
.playing-wave {
  display: inline-flex;
  height: 16px;
  align-items: flex-end;
  justify-content: center;
  gap: 2px;
  vertical-align: middle;
}
.playing-wave i {
  width: 2px;
  height: 16px;
  border-radius: 999px;
  background: var(--red);
  transform-origin: bottom;
  animation: playing-wave .8s ease-in-out infinite alternate;
}
.playing-wave i:nth-child(1) {
  height: 8px;
  animation-delay: -.5s;
}
.playing-wave i:nth-child(2) {
  height: 14px;
  animation-delay: -.15s;
  animation-duration: .62s;
}
.playing-wave i:nth-child(3) {
  height: 11px;
  animation-delay: -.38s;
  animation-duration: .72s;
}
.playing-wave i:nth-child(4) {
  height: 6px;
  animation-delay: -.28s;
  animation-duration: .9s;
}
.playing-wave.is-paused i {
  animation-play-state: paused;
  opacity: .65;
}
@keyframes playing-wave {
  from { transform: scaleY(.35); }
  to { transform: scaleY(1); }
}
@media (prefers-reduced-motion: reduce) {
  .playing-wave i { animation: none; }
}
</style>
