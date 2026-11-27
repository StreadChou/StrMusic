<script setup>
import { computed, nextTick, reactive, ref, watch } from "vue";
import DesktopIcon from "./DesktopIcon.vue";

const props = defineProps({
  open: Boolean,
  playlist: { type: Object, default: null },
  busy: Boolean,
  error: { type: String, default: "" },
});
const emit = defineEmits(["close", "save"]);
const titleInput = ref(null);
const localError = ref("");
const form = reactive({ title: "", description: "" });
const editing = computed(() => Boolean(props.playlist?.id));
const visibleError = computed(() => localError.value || props.error);

watch(
  [() => props.open, () => props.playlist],
  async ([open]) => {
    if (!open) return;
    form.title = props.playlist?.title || "";
    form.description = props.playlist?.description || "";
    localError.value = "";
    await nextTick();
    titleInput.value?.focus();
    titleInput.value?.select();
  },
  { immediate: true },
);

function close() {
  if (!props.busy) emit("close");
}

function submit() {
  localError.value = "";
  const title = form.title.trim();
  if (!title) {
    localError.value = "歌单名称不能为空";
    return;
  }
  if (title.length > 120) {
    localError.value = "歌单名称不能超过 120 个字符";
    return;
  }
  emit("save", {
    title,
    description: form.description.trim(),
  });
}
</script>

<template>
  <Teleport to="body">
    <div v-if="open" class="playlist-editor-backdrop" @click.self="close" @keydown.esc="close">
      <section class="playlist-editor" role="dialog" aria-modal="true" aria-labelledby="playlist-editor-title">
        <header class="playlist-editor-header">
          <div>
            <span class="playlist-editor-kicker">{{ editing ? "EDIT / PLAYLIST" : "CREATE / PLAYLIST" }}</span>
            <h2 id="playlist-editor-title">{{ editing ? "编辑歌单信息" : "创建我的歌单" }}</h2>
          </div>
          <button type="button" class="playlist-editor-close" aria-label="关闭" :disabled="busy" @click="close">
            <DesktopIcon name="clear" />
          </button>
        </header>
        <form class="playlist-editor-body" @submit.prevent="submit">
          <label class="playlist-editor-field">
            <span>歌单名称</span>
            <input ref="titleInput" v-model="form.title" maxlength="120" :disabled="busy" placeholder="给歌单起个名字" />
          </label>
          <label class="playlist-editor-field">
            <span>描述</span>
            <textarea v-model="form.description" maxlength="2000" rows="4" :disabled="busy" placeholder="写下这张歌单的故事或使用场景"></textarea>
          </label>
          <p class="playlist-editor-hint">封面可以在歌单详情中更换，支持自动使用最近加入的歌曲封面、选择歌单内歌曲封面，或上传并裁剪图片。</p>
          <p v-if="visibleError" class="playlist-editor-error" role="alert">{{ visibleError }}</p>
          <footer class="playlist-editor-actions">
            <button type="button" :disabled="busy" @click="close">取消</button>
            <button type="submit" class="primary" :disabled="busy">{{ busy ? "正在保存…" : editing ? "保存" : "创建歌单" }}</button>
          </footer>
        </form>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.playlist-editor-backdrop {
  position: fixed;
  z-index: 5000;
  inset: 0;
  display: grid;
  place-items: center;
  padding: 24px;
  background: rgba(5, 6, 10, .7);
  -webkit-backdrop-filter: blur(10px);
  backdrop-filter: blur(10px);
}
.playlist-editor {
  width: min(510px, 100%);
  max-height: calc(100vh - 48px);
  overflow: auto;
  border: 1px solid rgba(255, 255, 255, .12);
  border-radius: 16px;
  background: #1d1e27;
  box-shadow: 0 28px 80px rgba(0, 0, 0, .52);
}
.playlist-editor-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 18px;
  padding: 22px 24px 18px;
  border-bottom: 1px solid var(--line);
}
.playlist-editor-kicker { color: var(--red); font-family: "SFMono-Regular", monospace; font-size: 9px; letter-spacing: .14em; }
.playlist-editor-header h2 { margin: 6px 0 0; font-size: 20px; font-weight: 650; }
.playlist-editor-close {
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
.playlist-editor-close:hover:not(:disabled) { background: rgba(255, 255, 255, .12); color: var(--text); }
.playlist-editor-close .desktop-icon { width: 15px; height: 15px; }
.playlist-editor-body { display: grid; gap: 15px; padding: 22px 24px 20px; }
.playlist-editor-field { display: grid; gap: 7px; color: #c9c9d1; font-size: 12px; }
.playlist-editor-field input, .playlist-editor-field textarea {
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
.playlist-editor-field input { height: 40px; }
.playlist-editor-field input:focus, .playlist-editor-field textarea:focus { border-color: rgba(250, 59, 85, .75); box-shadow: 0 0 0 3px rgba(250, 59, 85, .12); }
.playlist-editor-hint { margin: 0; color: var(--muted); font-size: 11px; line-height: 1.65; }
.playlist-editor-error { margin: 0; color: #ff9aa8; font-size: 12px; line-height: 1.55; }
.playlist-editor-actions { display: flex; justify-content: flex-end; gap: 10px; padding-top: 4px; }
.playlist-editor-actions button {
  min-width: 78px;
  padding: 8px 14px;
  border: 1px solid rgba(255, 255, 255, .13);
  border-radius: 7px;
  background: rgba(255, 255, 255, .05);
  color: var(--text);
  cursor: pointer;
}
.playlist-editor-actions button:hover:not(:disabled) { background: rgba(255, 255, 255, .1); }
.playlist-editor-actions button.primary { border-color: transparent; background: var(--red); }
.playlist-editor-actions button.primary:hover:not(:disabled) { background: #ff4d65; }
.playlist-editor-actions button:disabled, .playlist-editor-close:disabled { cursor: wait; opacity: .55; }
@media (max-width: 520px) {
  .playlist-editor-backdrop { padding: 14px; }
  .playlist-editor-header, .playlist-editor-body { padding-inline: 18px; }
}
</style>
