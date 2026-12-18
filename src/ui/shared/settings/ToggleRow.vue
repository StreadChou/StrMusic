<script setup>
defineProps({ label: { type: String, required: true }, note: String, checked: Boolean, disabled: Boolean });
const emit = defineEmits(["toggle"]);
</script>

<template>
  <button type="button" class="pref-row" role="switch" :aria-checked="checked"
    :aria-label="label" :disabled="disabled" @click="emit('toggle', !checked)">
    <span class="pref-copy">
      <span class="pref-name">{{ label }}</span>
      <span v-if="note" class="pref-note">{{ note }}</span>
    </span>
    <span class="track" aria-hidden="true"></span>
  </button>
</template>

<style scoped>
.track {
  display: flex;
  width: 42px;
  flex: none;
  padding: 3px;
  border-radius: 30px;
  background: #454651;
  transition: background 150ms;
}
.track::after {
  content: "";
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: white;
  box-shadow: 0 1px 4px #0003;
  transition: transform 180ms ease-out;
}
[aria-checked="true"] .track { background: var(--pref-accent); }
[aria-checked="true"] .track::after { transform: translateX(18px); }
button:disabled .track { opacity: .65; }
@media (prefers-reduced-motion: reduce) {
  .track, .track::after { transition: none; }
}
</style>
