<script setup>
import { primaryNavigation as items } from "../../../logic/routes";
import MobileIcon from "./MobileIcon.vue";

defineProps({
  active: { type: String, default: "home" },
});
const emit = defineEmits(["select"]);

</script>

<template>
  <nav class="mobile-tabbar" aria-label="主导航">
    <button
      v-for="item in items"
      :key="item.id"
      type="button"
      :class="['mobile-tabbar-item', { 'is-active': active === item.id }]"
      :aria-current="active === item.id ? 'page' : undefined"
      @click="emit('select', item.id)"
    >
      <span class="mobile-tabbar-icon"><MobileIcon :name="item.icon" /></span>
      <span class="mobile-tabbar-label">{{ item.compactLabel || item.label }}</span>
    </button>
  </nav>
</template>

<style scoped>
.mobile-tabbar {
  position: absolute;
  z-index: 50;
  right: 0;
  bottom: 0;
  left: 0;
  display: grid;
  height: calc(var(--m-tab-height) + var(--m-safe-bottom));
  grid-template-columns: repeat(4, minmax(0, 1fr));
  align-items: start;
  padding: 7px calc(10px + var(--m-safe-right)) calc(6px + var(--m-safe-bottom)) calc(10px + var(--m-safe-left));
  border-top: 1px solid rgba(255, 255, 255, .075);
  background: rgba(9, 10, 15, .88);
  -webkit-backdrop-filter: blur(26px) saturate(1.3);
  backdrop-filter: blur(26px) saturate(1.3);
}

.mobile-tabbar-item {
  position: relative;
  display: flex;
  min-width: 0;
  height: 49px;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 3px;
  padding: 0;
  border: 0;
  border-radius: 16px;
  background: transparent;
  color: var(--m-muted);
  font: inherit;
  cursor: pointer;
  transition: color 180ms ease, transform 180ms ease;
}

.mobile-tabbar-item:active {
  transform: scale(.94);
}

.mobile-tabbar-item.is-active {
  color: var(--m-red);
}

.mobile-tabbar-icon {
  position: relative;
  display: grid;
  width: 27px;
  height: 27px;
  place-items: center;
  border-radius: 10px;
  transition: background 180ms ease;
}

.mobile-tabbar-item.is-active .mobile-tabbar-icon {
  color: var(--m-red);
}

.mobile-tabbar-icon .mobile-icon {
  width: 20px;
  height: 20px;
  stroke-width: 1.9;
}

.mobile-tabbar-item.is-active .mobile-tabbar-icon .mobile-icon {
  stroke-width: 2.1;
}

.mobile-tabbar-label {
  overflow: hidden;
  max-width: 100%;
  font-size: 11px;
  font-weight: 570;
  text-overflow: ellipsis;
  white-space: nowrap;
}

@media (max-width: 360px) {
  .mobile-tabbar {
    padding-right: 5px;
    padding-left: 5px;
  }
}

@media (orientation: landscape) and (max-height: 540px) {
  .mobile-tabbar { padding-block: 1px calc(1px + var(--m-safe-bottom)); }
  .mobile-tabbar-item { flex-direction: row; gap: 5px; height: 44px; }
  .mobile-tabbar-label { font-size: 13px; }
}
</style>
