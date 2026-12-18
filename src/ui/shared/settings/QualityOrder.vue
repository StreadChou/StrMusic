<script setup>
import { computed, ref } from "vue";
import SettingsIcon from "./SettingsIcon.vue";
import { qualities, usePreferences } from "./preferences";

defineProps({ compact: Boolean });
const { settings, disabled, save } = usePreferences();
const order = computed(() => settings.playback.qualityPriority);
const list = ref(null);
const dragging = ref(null);

function move(index, to) {
  if (index === to || to < 0 || to >= order.value.length) return;
  const next = [...order.value];
  const [item] = next.splice(index, 1);
  next.splice(to, 0, item);
  void save(() => settings.setQualityPriority(next));
}

function start(event, index) {
  if (disabled.value || event.button !== 0 || !event.isPrimary) return;
  event.currentTarget.setPointerCapture(event.pointerId);
  dragging.value = { id: event.pointerId, index, to: index };
}

function drag(event) {
  if (dragging.value?.id !== event.pointerId) return;
  const bounds = list.value.getBoundingClientRect();
  const row = Math.floor((event.clientY - bounds.top) / (bounds.height / order.value.length));
  dragging.value.to = event.clientX < bounds.left || event.clientX > bounds.right ? -1 : row;
}

function drop(event) {
  if (dragging.value?.id !== event.pointerId) return;
  const { index, to } = dragging.value;
  dragging.value = null;
  move(index, to);
}
</script>

<template>
  <section>
    <h2 v-if="!compact" class="pref-heading">音质优先级</h2>
    <ol ref="list" class="pref-group quality-list" aria-label="音质优先级">
      <li v-for="(id, index) in order" :key="id" class="pref-row quality"
        :class="{ moving: dragging?.index === index, target: dragging?.to === index }">
        <button type="button" class="handle" :disabled="disabled"
          :aria-label="`拖动调整${qualities[id].label}，当前排第 ${index + 1}`"
          @pointerdown="start($event, index)" @pointermove="drag" @pointerup="drop"
          @lostpointercapture="dragging = null" @pointercancel="dragging = null"
          @keydown.up.left.prevent="move(index, index - 1)" @keydown.down.right.prevent="move(index, index + 1)">
          <SettingsIcon name="grip" />
        </button>
        <span class="rank">{{ index + 1 }}</span>
        <span class="pref-copy">
          <span class="pref-name">{{ qualities[id].label }}</span>
          <span class="pref-note">{{ qualities[id].format }}</span>
        </span>
        <button type="button" class="move" :disabled="disabled || index === 0"
          :aria-label="`上移${qualities[id].label}`" @click="move(index, index - 1)">
          <SettingsIcon name="up" />
        </button>
        <button type="button" class="move" :disabled="disabled || index === order.length - 1"
          :aria-label="`下移${qualities[id].label}`" @click="move(index, index + 1)">
          <SettingsIcon name="down" />
        </button>
      </li>
    </ol>
    <p class="pref-note">从上到下尝试可用音质，拖动手柄或点击箭头排序。</p>
  </section>
</template>

<style scoped>
.quality-list { padding: 0; list-style: none; overflow: hidden; }
.pref-row.quality { gap: 0; min-height: 74px; padding: 10px 8px 10px 0; }
.quality:first-child { background: rgba(255, 82, 107, .065); }
.quality .pref-copy { flex: 1; gap: 1px; }
.quality .pref-note { font-size: 12px; white-space: nowrap; }
.quality button {
  width: 44px;
  height: 44px;
  display: grid;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 10px;
  background: transparent;
  color: var(--pref-detail);
}
.quality .handle { cursor: grab; height: 54px; touch-action: none; color: #9193a2; }
.quality .handle:active { cursor: grabbing; }
.quality .move:disabled { opacity: .24; }
.quality .move:enabled:hover, .quality.target { background: var(--pref-fill); }
.quality.moving { opacity: .6; }
.rank { margin-right: 15px; color: var(--pref-detail); font-size: 17px; font-weight: 600; }
.quality:first-child .rank, .quality:first-child .pref-name { color: #ff8b9d; }
@media (max-width: 354px) {
  .rank { margin-right: 9px; }
  .quality .pref-note { font-size: 11px; }
}
</style>
