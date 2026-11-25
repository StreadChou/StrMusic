<script setup>
import SearchField from "./SearchField.vue";
import DesktopIcon from "./DesktopIcon.vue";

const emit = defineEmits(["search", "back", "forward"]);
const query = defineModel({ type: String, required: true });
defineProps({ canGoBack: Boolean, canGoForward: Boolean });
</script>

<template>
  <header class="desktop-header">
    <nav class="desktop-history-controls" aria-label="页面历史">
      <button type="button" aria-label="后退" :disabled="!canGoBack" @click="emit('back')">
        <DesktopIcon name="back" />
      </button>
      <button type="button" aria-label="前进" :disabled="!canGoForward" @click="emit('forward')">
        <DesktopIcon name="forward" />
      </button>
    </nav>
    <SearchField v-model="query" compact class="desktop-header-search" @search="emit('search', $event)" />
    <span class="desktop-header-drag-region" data-tauri-drag-region aria-hidden="true"></span>
  </header>
</template>
