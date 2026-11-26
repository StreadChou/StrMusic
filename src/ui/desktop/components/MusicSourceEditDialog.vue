<script setup>
import { computed, nextTick, reactive, ref, watch } from "vue";
import DesktopIcon from "./DesktopIcon.vue";

const props = defineProps({
  open: Boolean,
  source: { type: Object, default: null },
  busy: Boolean,
  error: { type: String, default: "" },
});
const emit = defineEmits(["close", "save"]);
const nameInput = ref(null);
const localError = ref("");
const form = reactive({ name: "", description: "", author: "", version: "", homepage: "" });
const visibleError = computed(() => localError.value || props.error);

watch(
  [() => props.open, () => props.source],
  async ([open, source]) => {
    if (!open || !source) return;
    form.name = source.name || "";
    form.description = source.description || "";
    form.author = source.author || "";
    form.version = source.version || "";
    form.homepage = source.homepage || "";
    localError.value = "";
    await nextTick();
    nameInput.value?.focus();
    nameInput.value?.select();
  },
  { immediate: true },
);

function close() {
  if (!props.busy) emit("close");
}

function submit() {
  localError.value = "";
  const name = form.name.trim();
  if (!name) {
    localError.value = "音乐源名称不能为空";
    return;
  }
  const homepage = form.homepage.trim();
  if (homepage) {
    let parsed;
    try {
      parsed = new URL(homepage);
    } catch {
      localError.value = "主页地址格式无效";
      return;
    }
    if (!["http:", "https:"].includes(parsed.protocol) || parsed.username || parsed.password) {
      localError.value = "主页仅支持不含账号信息的 HTTP 或 HTTPS 地址";
      return;
    }
  }
  emit("save", {
    name,
    description: form.description,
    author: form.author,
    version: form.version,
    homepage,
  });
}
</script>

<template>
  <Teleport to=".desktop-shell">
    <div v-if="open && source" class="source-dialog-backdrop" @click.self="close" @keydown.esc="close">
      <section class="source-dialog" role="dialog" aria-modal="true" aria-labelledby="source-edit-dialog-title">
        <header class="source-dialog-header">
          <div>
            <span class="source-dialog-kicker">EDIT / METADATA</span>
            <h2 id="source-edit-dialog-title">编辑音乐源信息</h2>
          </div>
          <button type="button" class="source-dialog-close" aria-label="关闭" :disabled="busy" @click="close">
            <DesktopIcon name="clear" />
          </button>
        </header>
        <form class="source-dialog-body" @submit.prevent="submit">
          <div class="source-dialog-grid">
            <label class="source-dialog-field full">
              <span>名称</span>
              <input ref="nameInput" v-model="form.name" maxlength="120" :disabled="busy" />
            </label>
            <label class="source-dialog-field">
              <span>作者</span>
              <input v-model="form.author" maxlength="200" :disabled="busy" />
            </label>
            <label class="source-dialog-field">
              <span>版本</span>
              <input v-model="form.version" maxlength="80" placeholder="例如 1.0.0" :disabled="busy" />
            </label>
            <label class="source-dialog-field full">
              <span>主页</span>
              <input v-model="form.homepage" type="url" maxlength="1000" placeholder="https://example.com/source" :disabled="busy" />
            </label>
            <label class="source-dialog-field full">
              <span>描述</span>
              <textarea v-model="form.description" maxlength="2000" rows="3" :disabled="busy"></textarea>
            </label>
          </div>
          <p class="source-dialog-hint">
            当前来源：{{ source.origin === "url" ? source.sourceUrl : source.fileName }}。脚本内容不可在此修改，如需替换请重新导入。
          </p>
          <p v-if="visibleError" class="source-dialog-error" role="alert">{{ visibleError }}</p>
          <footer class="source-dialog-actions">
            <button type="button" :disabled="busy" @click="close">取消</button>
            <button type="submit" class="primary" :disabled="busy">{{ busy ? "正在保存…" : "保存" }}</button>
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
  width: min(560px, 100%);
  max-height: calc(100vh - 48px);
  overflow: auto;
  border: 1px solid rgba(255, 255, 255, .12);
  border-radius: 16px;
  background: #1d1e27;
  box-shadow: 0 28px 80px rgba(0, 0, 0, .52);
}
.source-dialog-header {
  position: sticky;
  z-index: 1;
  top: 0;
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 18px;
  padding: 22px 24px 18px;
  border-bottom: 1px solid var(--line);
  background: #1d1e27;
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
.source-dialog-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 13px; }
.source-dialog-field { display: grid; gap: 7px; color: #c9c9d1; font-size: 12px; }
.source-dialog-field.full { grid-column: 1 / -1; }
.source-dialog-field input, .source-dialog-field textarea {
  width: 100%;
  padding: 9px 12px;
  border: 1px solid rgba(255, 255, 255, .12);
  border-radius: 8px;
  outline: 0;
  background: rgba(255, 255, 255, .05);
  color: var(--text);
  font: inherit;
  resize: vertical;
}
.source-dialog-field input { height: 40px; }
.source-dialog-field input:focus, .source-dialog-field textarea:focus { border-color: rgba(250, 59, 85, .75); box-shadow: 0 0 0 3px rgba(250, 59, 85, .12); }
.source-dialog-hint { margin: 0; color: var(--muted); font-size: 11px; line-height: 1.65; overflow-wrap: anywhere; }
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
  .source-dialog-grid { grid-template-columns: 1fr; }
  .source-dialog-field.full { grid-column: auto; }
}
</style>
