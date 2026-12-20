<script setup>
import { nextTick, onDeactivated, onBeforeUnmount, ref } from "vue";
import MobileIcon from "./MobileIcon.vue";

defineProps({
  placeholder: { type: String, default: "搜索歌曲、歌手或歌单" },
});
const emit = defineEmits(["open-menu", "open-profile", "search"]);
const draft = ref("");
const input = ref(null);
const searchFocused = ref(false);
let blurTimer = 0;

function focusSearch() {
  window.clearTimeout(blurTimer);
  searchFocused.value = true;
}

function blurSearch() {
  window.clearTimeout(blurTimer);
  blurTimer = window.setTimeout(() => {
    searchFocused.value = false;
  }, 120);
}

function submit() {
  const query = draft.value.trim();
  if (!query) {
    input.value?.focus();
    return;
  }
  emit("search", query);
}

function clear() {
  draft.value = "";
  void nextTick(() => input.value?.focus());
}

function handleRightAction() {
  if (searchFocused.value) submit();
  else emit("open-profile");
}

onDeactivated(() => {
  window.clearTimeout(blurTimer);
  searchFocused.value = false;
});

onBeforeUnmount(() => {
  window.clearTimeout(blurTimer);
});
</script>

<template>
  <header :class="['m-topbar', 'mobile-app-header', { 'is-searching': searchFocused }]">
    <button type="button" class="mobile-app-header-menu" aria-label="打开菜单" @click="emit('open-menu')">
      <MobileIcon name="menu" />
    </button>
    <form class="mobile-app-header-search" role="search" @submit.prevent="submit">
      <MobileIcon name="search" />
      <input
        ref="input"
        v-model="draft"
        type="search"
        inputmode="search"
        autocomplete="off"
        :placeholder="placeholder"
        aria-label="搜索歌曲、歌手或歌单"
        @focus="focusSearch"
        @blur="blurSearch"
      />
      <button v-if="draft" type="button" class="mobile-app-header-clear" aria-label="清空搜索" @click="clear">
        <MobileIcon name="close" />
      </button>
    </form>
    <button
      type="button"
      :class="['mobile-app-header-profile', { 'is-search-action': searchFocused }]"
      :aria-label="searchFocused ? '搜索' : '我的'"
      @click="handleRightAction"
    >
      <MobileIcon :name="searchFocused ? 'search' : 'user'" />
    </button>
  </header>
</template>

<style scoped>
.mobile-app-header {
  min-height: 62px;
  gap: 10px;
  padding: calc(var(--m-safe-top) + 8px) 14px 8px;
  border-bottom-color: transparent;
  background: rgba(8, 9, 13, .88);
  -webkit-backdrop-filter: blur(24px) saturate(1.2);
  backdrop-filter: blur(24px) saturate(1.2);
}

.mobile-app-header-menu,
.mobile-app-header-profile {
  display: grid;
  width: 42px;
  height: 42px;
  flex: 0 0 42px;
  place-items: center;
  padding: 0;
  border: 1px solid rgba(255, 255, 255, .09);
  border-radius: 50%;
  background: rgba(255, 255, 255, .055);
  color: #f1efec;
  cursor: pointer;
}

.mobile-app-header-menu {
  border-color: transparent;
  background: transparent;
}

.mobile-app-header-menu .mobile-icon {
  width: 22px;
  height: 22px;
  stroke-width: 2;
}

.mobile-app-header-profile .mobile-icon {
  width: 18px;
  height: 18px;
}

.mobile-app-header-profile.is-search-action {
  border-color: transparent;
  background: var(--m-red);
  color: #fff;
  box-shadow: 0 7px 18px rgba(255, 77, 99, .24);
}

.mobile-app-header-search {
  display: flex;
  min-width: 0;
  height: 41px;
  flex: 1;
  align-items: center;
  gap: 9px;
  padding: 0 14px;
  border: 1px solid rgba(255, 255, 255, .075);
  border-radius: 999px;
  background: rgba(35, 36, 41, .94);
  color: #878894;
  font: inherit;
  text-align: left;
  cursor: pointer;
}

.mobile-app-header-search:focus-within {
  border-color: rgba(255, 77, 99, .46);
  background: rgba(31, 32, 37, .98);
  box-shadow: 0 0 0 3px rgba(255, 77, 99, .08);
}

.mobile-app-header-search .mobile-icon {
  width: 18px;
  height: 18px;
  flex: 0 0 18px;
  stroke-width: 2;
}

.mobile-app-header-search input {
  overflow: hidden;
  min-width: 0;
  flex: 1;
  padding: 0;
  border: 0;
  outline: 0;
  background: transparent;
  color: #f4f2ef;
  font: inherit;
  font-size: 14px;
}

.mobile-app-header-search input::placeholder {
  color: #878894;
}

.mobile-app-header-search input::-webkit-search-cancel-button {
  display: none;
}

.mobile-app-header-clear {
  display: grid;
  width: 25px;
  height: 25px;
  flex: 0 0 25px;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: rgba(255, 255, 255, .08);
  color: #a7a8b1;
}

.mobile-app-header-clear .mobile-icon {
  width: 12px;
  height: 12px;
}

.mobile-app-header-menu:active,
.mobile-app-header-profile:active,
.mobile-app-header-search:active {
  transform: scale(.975);
}
</style>
