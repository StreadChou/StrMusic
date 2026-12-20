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
    <span class="pref-track" aria-hidden="true"></span>
  </button>
</template>
