<script setup>
import { onBeforeUnmount, onMounted, ref } from "vue";
import SearchField from "./SearchField.vue";
import DesktopIcon from "./DesktopIcon.vue";

const emit = defineEmits(["search", "back", "forward", "window-action"]);
const query = defineModel({ type: String, required: true });
const search = ref(null);
function focusSearch() { search.value?.focus(); }
function handleShortcut(event) {
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k" && !document.querySelector('[role="dialog"]')) {
    event.preventDefault();
    focusSearch();
  }
}
onMounted(() => window.addEventListener("keydown", handleShortcut));
onBeforeUnmount(() => window.removeEventListener("keydown", handleShortcut));
defineExpose({ focusSearch });

defineProps({
  canGoBack: Boolean,
  canGoForward: Boolean,
  native: Boolean,
  maximized: Boolean,
});
</script>

<template>
  <header class="desktop-header" data-tauri-drag-region>
    <nav class="desktop-history-controls" data-tauri-drag-region aria-label="页面历史">
      <button type="button" aria-label="后退" :disabled="!canGoBack" @click="emit('back')">
        <DesktopIcon name="back" />
      </button>
      <button type="button" aria-label="前进" :disabled="!canGoForward" @click="emit('forward')">
        <DesktopIcon name="forward" />
      </button>
    </nav>
    <SearchField ref="search" v-model="query" compact class="desktop-header-search" @search="emit('search', $event)" />
    <div v-if="native" class="window-controls desktop-header-window-controls" aria-label="窗口控制">
      <button class="window-control close" type="button" aria-label="关闭窗口，后台运行" title="关闭窗口，后台运行" @click="emit('window-action', 'close')"></button>
      <button class="window-control minimize" type="button" aria-label="最小化窗口" title="最小化窗口" @click="emit('window-action', 'minimize')"></button>
      <button class="window-control maximize" type="button" :aria-label="maximized ? '还原窗口' : '最大化窗口'" :title="maximized ? '还原窗口' : '最大化窗口'" @click="emit('window-action', 'maximize')"></button>
    </div>
  </header>
</template>
