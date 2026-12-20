<script setup>
import { mobileToast } from "../useMobileToast";
import MobileIcon from "./MobileIcon.vue";
</script>

<template>
  <Teleport to="body">
    <Transition name="m-toast">
      <div
        v-if="mobileToast.visible"
        :class="['m-toast', `m-toast--${mobileToast.tone}`]"
        role="status"
      >
        <MobileIcon :name="mobileToast.tone === 'error' ? 'close' : 'check'" />
        <span>{{ mobileToast.message }}</span>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.m-toast {
  position: fixed;
  z-index: 9000;
  right: 18px;
  bottom: calc(env(safe-area-inset-bottom, 0px) + 92px);
  left: 18px;
  display: flex;
  width: fit-content;
  max-width: min(420px, calc(100vw - 36px));
  min-height: 42px;
  pointer-events: none;
  overflow-wrap: anywhere;
  align-items: center;
  justify-content: center;
  gap: 8px;
  margin: 0 auto;
  padding: 10px 15px;
  border: 1px solid rgba(255, 255, 255, .13);
  border-radius: 999px;
  background: rgba(27, 29, 37, .9);
  color: #f7f6f3;
  font-size: 11px;
  line-height: 1.4;
  box-shadow: 0 16px 38px rgba(0, 0, 0, .34);
  -webkit-backdrop-filter: blur(20px);
  backdrop-filter: blur(20px);
}

.m-toast .mobile-icon {
  width: 15px;
  height: 15px;
  flex: 0 0 15px;
  color: var(--m-green);
  stroke-width: 2.2;
}

.m-toast--error {
  border-color: rgba(255, 77, 99, .3);
  color: #ffdce0;
}

.m-toast--error .mobile-icon {
  color: #ff7a8a;
}

.m-toast-enter-active,
.m-toast-leave-active {
  transition: opacity 180ms ease, transform 220ms ease;
}

.m-toast-enter-from,
.m-toast-leave-to {
  opacity: 0;
  transform: translateY(8px);
}
</style>
