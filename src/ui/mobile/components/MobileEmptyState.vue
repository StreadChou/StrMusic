<script setup>
import MobileIcon from "./MobileIcon.vue";

defineProps({
  icon: { type: String, default: "music" },
  title: { type: String, default: "这里还是空的" },
  description: { type: String, default: "" },
  action: { type: String, default: "" },
});
const emit = defineEmits(["action"]);
</script>

<template>
  <div class="m-state">
    <span class="m-state-mark"><MobileIcon :name="icon" /></span>
    <strong>{{ title }}</strong>
    <p v-if="description">{{ description }}</p>
    <button v-if="action" type="button" class="m-primary-button" @click="emit('action')">
      {{ action }}
    </button>
  </div>
</template>
