<script setup>
import { ref } from "vue";
import DesktopIcon from "./DesktopIcon.vue";

defineProps({ autofocus: Boolean, compact: Boolean });
const emit = defineEmits(["search"]);
const draft = defineModel({ type: String, required: true });
const input = ref(null);

defineExpose({
  focus() {
    input.value?.focus();
    input.value?.select();
  },
});

function submit() {
  const query = draft.value.trim();
  if (query) emit("search", query);
}

function clear() {
  draft.value = "";
  input.value?.focus();
}
</script>

<template>
  <form class="search-field" :class="{ 'search-field--compact': compact }" role="search" aria-label="音乐搜索" @submit.prevent="submit">
    <input
      ref="input"
      v-model="draft"
      type="text"
      :autofocus="autofocus"
      placeholder="搜索歌曲、歌手或歌单"
      aria-label="搜索歌曲、歌手或歌单"
    />
    <button v-if="draft" type="button" aria-label="清空搜索" @click="clear">
      <DesktopIcon name="clear" />
    </button>
    <button type="submit" aria-label="开始搜索" :disabled="!draft.trim()">
      <DesktopIcon name="search" />
    </button>
  </form>
</template>

<style scoped>
.search-field { display: flex; width: 100%; min-width: 0; align-items: center; gap: 4px; padding: 3px 7px 3px 13px; border: 1px solid var(--line); border-radius: 9px; background: rgba(255, 255, 255, .035); }
.search-field:focus-within { border-color: var(--q-primary); }
.search-field input { flex: 1; min-width: 0; min-height: 34px; padding: 0 6px; border: 0; outline: 0; background: transparent; color: var(--text); }
.search-field input::placeholder { color: var(--muted); }
.search-field button { display: grid; width: 34px; height: 34px; flex: 0 0 auto; place-items: center; padding: 0; border: 0; border-radius: 6px; background: transparent; color: var(--muted); cursor: pointer; }
.search-field button:hover:not(:disabled) { background: rgba(255, 255, 255, .08); color: var(--text); }
.search-field button:disabled { opacity: .45; cursor: default; }
.search-field--compact { height: 38px; gap: 0; padding: 0 6px 0 12px; border-radius: 20px; background: rgba(255,255,255,.06); }
.search-field--compact input { min-height: 0; padding-inline: 3px; font-size: 13px; }
.search-field--compact button { width: 30px; height: 30px; border-radius: 4px; }
.search-field--compact .desktop-icon { width: 17px; height: 17px; }
</style>
