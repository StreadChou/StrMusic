<script setup>
import { nextTick, onBeforeUnmount, ref, watch } from "vue";
import MobileIcon from "./MobileIcon.vue";

const props = defineProps({
  open: Boolean,
  title: { type: String, default: "" },
  kicker: { type: String, default: "" },
  subtitle: { type: String, default: "" },
  compact: Boolean,
});
const emit = defineEmits(["close"]);
const panel = ref(null);

function close() {
  emit("close");
}

function handleKeydown(event) {
  if (event.key === "Escape" && props.open) {
    event.preventDefault();
    close();
  }
}

watch(() => props.open, async (open) => {
  window.removeEventListener("keydown", handleKeydown);
  if (!open) return;
  window.addEventListener("keydown", handleKeydown);
  await nextTick();
  panel.value?.focus({ preventScroll: true });
}, { immediate: true });

onBeforeUnmount(() => {
  window.removeEventListener("keydown", handleKeydown);
});
</script>

<template>
  <Teleport to="body">
    <Transition name="m-sheet-fade">
      <div v-if="open" class="m-sheet-backdrop" @click.self="close">
        <Transition name="m-sheet-slide" appear>
          <section
            ref="panel"
            :class="['m-sheet', { 'm-sheet--compact': compact }]"
            role="dialog"
            aria-modal="true"
            tabindex="-1"
          >
            <span class="m-sheet-handle" aria-hidden="true"></span>
            <header class="m-sheet-header">
              <div>
                <span v-if="kicker" class="m-sheet-kicker">{{ kicker }}</span>
                <h2>{{ title }}</h2>
                <p v-if="subtitle">{{ subtitle }}</p>
              </div>
              <button type="button" class="m-icon-button m-icon-button--plain m-sheet-close" aria-label="关闭" @click="close">
                <MobileIcon name="close" />
              </button>
            </header>
            <div class="m-sheet-body">
              <slot />
            </div>
            <footer v-if="$slots.footer" class="m-sheet-footer">
              <slot name="footer" />
            </footer>
          </section>
        </Transition>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.m-sheet-backdrop {
  position: fixed;
  z-index: 7000;
  inset: 0;
  display: flex;
  align-items: flex-end;
  justify-content: center;
  background: rgba(3, 4, 8, .68);
  -webkit-backdrop-filter: blur(10px);
  backdrop-filter: blur(10px);
}

.m-sheet {
  width: min(100%, 520px);
  max-height: min(88dvh, 780px);
  overflow: hidden auto;
  padding: 9px 18px calc(18px + env(safe-area-inset-bottom, 0px));
  border: 1px solid rgba(255, 255, 255, .11);
  border-bottom: 0;
  border-radius: 28px 28px 0 0;
  outline: 0;
  background:
    radial-gradient(circle at 85% 0, rgba(255, 77, 99, .1), transparent 34%),
    #14161d;
  color: #f7f6f3;
  box-shadow: 0 -24px 70px rgba(0, 0, 0, .45);
  scrollbar-width: none;
}

.m-sheet--compact {
  max-height: 72dvh;
}

.m-sheet::-webkit-scrollbar {
  display: none;
}

.m-sheet-handle {
  display: block;
  width: 38px;
  height: 4px;
  margin: 0 auto 12px;
  border-radius: 999px;
  background: rgba(255, 255, 255, .18);
}

.m-sheet-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 18px;
  padding: 6px 2px 16px;
  border-bottom: 1px solid rgba(255, 255, 255, .075);
}

.m-sheet-header > div {
  min-width: 0;
}

.m-sheet-kicker {
  display: block;
  margin-bottom: 6px;
  color: var(--m-red);
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 8px;
  letter-spacing: .17em;
}

.m-sheet-header h2 {
  margin: 0;
  color: var(--m-text);
  font-size: 21px;
  font-weight: 680;
  letter-spacing: -.035em;
}

.m-sheet-header p {
  margin: 6px 0 0;
  color: var(--m-muted);
  font-size: 11px;
  line-height: 1.55;
}

.m-sheet-close {
  width: 32px;
  height: 32px;
  flex-basis: 32px;
  background: rgba(255, 255, 255, .06);
}

.m-sheet-close .mobile-icon {
  width: 16px;
  height: 16px;
}

.m-sheet-body {
  padding-top: 17px;
}

.m-sheet-footer {
  display: flex;
  gap: 10px;
  padding-top: 18px;
}

.m-sheet-footer :deep(button) {
  flex: 1;
}
</style>
