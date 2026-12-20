<script setup>
import { ref, watch } from "vue";
import DesktopIcon from "./DesktopIcon.vue";

const props = defineProps({ open: Boolean, title: String });
const emit = defineEmits(["close"]);
const dialog = ref(null);
const content = ref(null);

watch(() => props.title, () => {
  if (!props.open) {
    dialog.value.close();
    return;
  }
  if (!dialog.value.open) dialog.value.showModal();
  content.value.scrollTop = 0;
  const input = content.value.querySelector("input:not([hidden], [type=checkbox])");
  (input || content.value).focus();
  input?.select();
}, { flush: "post" });
</script>

<template>
  <dialog ref="dialog" aria-labelledby="source-dialog-title" @cancel.prevent="emit('close')" @click.self="emit('close')">
    <section>
      <header>
        <h2 id="source-dialog-title">{{ title }}</h2>
        <button type="button" aria-label="关闭" @click="emit('close')"><DesktopIcon name="clear" /></button>
      </header>
      <div ref="content" class="content" tabindex="-1"><slot /></div>
      <footer><slot name="footer" /></footer>
    </section>
  </dialog>
</template>

<style scoped>
dialog {
  width: min(490px, 100% - 48px);
  max-height: none;
  padding: 0;
  border: 1px solid var(--line);
  border-radius: 18px;
  background: #1d1e27;
  color: var(--text);
  box-shadow: 0 24px 68px #0007;
}
dialog::backdrop { background: #05060bad; backdrop-filter: blur(8px); }
section { max-height: calc(100dvh - 48px); display: flex; flex-direction: column; }
header, footer { flex: none; padding: 16px 22px; }
header { display: flex; align-items: center; justify-content: space-between; border-bottom: 1px solid var(--line); }
h2 { margin: 0; font-size: 19px; font-weight: 620; line-height: 1.4; }
header button {
  display: grid;
  width: 32px;
  height: 32px;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: var(--line);
  color: var(--muted);
  cursor: pointer;
}
header button:hover { color: var(--text); background: #ffffff20; }
.desktop-icon { width: 16px; height: 16px; }
.content { overflow-y: auto; padding: 18px 22px 4px; outline: none; }
footer { padding-bottom: 22px; }
</style>
