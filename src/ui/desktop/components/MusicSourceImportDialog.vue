<script setup>
import { computed, nextTick, ref, watch } from "vue";
import DesktopIcon from "./DesktopIcon.vue";

const props = defineProps({
  open: Boolean,
  busy: Boolean,
  error: { type: String, default: "" },
});
const emit = defineEmits(["close", "submit"]);
const url = ref("");
const input = ref(null);
const localError = ref("");

const visibleError = computed(() => localError.value || props.error);

watch(() => props.open, async (open) => {
  if (!open) return;
  url.value = "";
  localError.value = "";
  await nextTick();
  input.value?.focus();
});

function close() {
  if (!props.busy) emit("close");
}

function submit() {
  localError.value = "";
  const value = url.value.trim();
  if (!value) {
    localError.value = "请输入音乐源 URL";
    return;
  }
  if (value.length > 2048) {
    localError.value = "音乐源 URL 不能超过 2048 个字符";
    return;
  }
  let parsed;
  try {
    parsed = new URL(value);
  } catch {
    localError.value = "请输入有效的 HTTP 或 HTTPS 地址";
    return;
  }
  if (!["http:", "https:"].includes(parsed.protocol) || parsed.username || parsed.password) {
    localError.value = "仅支持不含账号信息的 HTTP 或 HTTPS 地址";
    return;
  }
  emit("submit", value);
}
</script>

<template>
  <Teleport to=".desktop-shell">
    <div v-if="open" class="source-dialog-backdrop" @click.self="close" @keydown.esc="close">
      <section class="source-dialog" role="dialog" aria-modal="true" aria-labelledby="source-url-dialog-title">
        <header class="source-dialog-header">
          <div>
            <span class="source-dialog-kicker">IMPORT / URL</span>
            <h2 id="source-url-dialog-title">从 URL 导入音乐源</h2>
          </div>
          <button type="button" class="source-dialog-close" aria-label="关闭" :disabled="busy" @click="close">
            <DesktopIcon name="clear" />
          </button>
        </header>
        <form class="source-dialog-body" @submit.prevent="submit">
          <label class="source-dialog-field">
            <span>脚本地址</span>
            <input
              ref="input"
              v-model="url"
              type="url"
              inputmode="url"
              autocomplete="off"
              spellcheck="false"
              placeholder="https://example.com/custom-source.js"
              :disabled="busy"
            />
          </label>
          <p class="source-dialog-hint">Rust 后端会下载并校验脚本；启用后脚本会在 QuickJS 隔离沙箱中执行，用于解析播放地址。单文件上限 9 MB，最多跟随 3 次重定向。</p>
          <p v-if="visibleError" class="source-dialog-error" role="alert">{{ visibleError }}</p>
          <footer class="source-dialog-actions">
            <button type="button" :disabled="busy" @click="close">取消</button>
            <button type="submit" class="primary" :disabled="busy">
              {{ busy ? "正在导入…" : "导入" }}
            </button>
          </footer>
        </form>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.source-dialog-backdrop {
  position: fixed;
  z-index: 5000;
  inset: 0;
  display: grid;
  place-items: center;
  padding: 24px;
  background: rgba(5, 6, 10, .68);
  -webkit-backdrop-filter: blur(10px);
  backdrop-filter: blur(10px);
}
.source-dialog {
  width: min(520px, 100%);
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, .12);
  border-radius: 16px;
  background: #1d1e27;
  box-shadow: 0 28px 80px rgba(0, 0, 0, .52);
}
.source-dialog-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 18px;
  padding: 22px 24px 18px;
  border-bottom: 1px solid var(--line);
}
.source-dialog-kicker { color: var(--red); font-family: "SFMono-Regular", monospace; font-size: 9px; letter-spacing: .14em; }
.source-dialog-header h2 { margin: 6px 0 0; font-size: 20px; font-weight: 650; }
.source-dialog-close {
  display: grid;
  width: 28px;
  height: 28px;
  flex: 0 0 auto;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: rgba(255, 255, 255, .06);
  color: var(--muted);
  cursor: pointer;
}
.source-dialog-close:hover:not(:disabled) { background: rgba(255, 255, 255, .12); color: var(--text); }
.source-dialog-close .desktop-icon { width: 15px; height: 15px; }
.source-dialog-body { display: grid; gap: 14px; padding: 22px 24px 20px; }
.source-dialog-field { display: grid; gap: 7px; color: #c9c9d1; font-size: 12px; }
.source-dialog-field input {
  width: 100%;
  height: 40px;
  padding: 0 12px;
  border: 1px solid rgba(255, 255, 255, .12);
  border-radius: 8px;
  outline: 0;
  background: rgba(255, 255, 255, .05);
  color: var(--text);
}
.source-dialog-field input:focus { border-color: rgba(250, 59, 85, .75); box-shadow: 0 0 0 3px rgba(250, 59, 85, .12); }
.source-dialog-hint { margin: 0; color: var(--muted); font-size: 11px; line-height: 1.65; }
.source-dialog-error { margin: 0; color: #ff9aa8; font-size: 12px; line-height: 1.55; }
.source-dialog-actions { display: flex; justify-content: flex-end; gap: 10px; padding-top: 4px; }
.source-dialog-actions button {
  min-width: 78px;
  padding: 8px 14px;
  border: 1px solid rgba(255, 255, 255, .13);
  border-radius: 7px;
  background: rgba(255, 255, 255, .05);
  color: var(--text);
  cursor: pointer;
}
.source-dialog-actions button:hover:not(:disabled) { background: rgba(255, 255, 255, .1); }
.source-dialog-actions button.primary { border-color: transparent; background: var(--red); }
.source-dialog-actions button.primary:hover:not(:disabled) { background: #ff4d65; }
.source-dialog-actions button:disabled, .source-dialog-close:disabled { cursor: wait; opacity: .55; }
@media (max-width: 520px) {
  .source-dialog-backdrop { padding: 14px; }
  .source-dialog-header, .source-dialog-body { padding-inline: 18px; }
}
</style>
