<script setup>
import MobileIcon from "./MobileIcon.vue";

defineProps({
  title: { type: String, default: "" },
  kicker: { type: String, default: "" },
});
const emit = defineEmits(["back"]);
</script>

<template>
  <header class="m-topbar">
    <button type="button" class="m-icon-button m-icon-button--plain" aria-label="返回" @click="emit('back')">
      <MobileIcon name="back" />
    </button>
    <div class="m-topbar-title">
      <span v-if="kicker">{{ kicker }}</span>
      <strong>{{ title }}</strong>
    </div>
    <div class="m-top-actions">
      <slot name="actions" />
    </div>
  </header>
</template>
