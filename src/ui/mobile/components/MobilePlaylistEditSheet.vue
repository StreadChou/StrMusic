<script setup>
import { computed, reactive, ref, watch } from "vue";
import MobileSheet from "./MobileSheet.vue";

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

watch([() => props.open, () => props.playlist], ([open]) => {
  if (!open) return;
  form.title = props.playlist?.title || "";
  form.description = props.playlist?.description || "";
  localError.value = "";
  window.setTimeout(() => titleInput.value?.focus(), 260);
}, { immediate: true });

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
  <MobileSheet
    :open="open"
    :title="editing ? '编辑歌单' : '创建一首歌单'"
    :kicker="editing ? 'EDIT / PLAYLIST' : 'CREATE / PLAYLIST'"
    subtitle="封面可稍后在歌单详情中选择或上传。"
    compact
    @close="close"
  >
    <form class="playlist-form" @submit.prevent="submit">
      <label class="m-field">
        <span>歌单名称</span>
        <input
          ref="titleInput"
          v-model="form.title"
          class="m-input"
          maxlength="120"
          :disabled="busy"
          placeholder="为这段心情起个名字"
        />
      </label>
      <label class="m-field">
        <span>描述</span>
        <textarea
          v-model="form.description"
          class="m-input"
          maxlength="2000"
          rows="3"
          :disabled="busy"
          placeholder="写下这张歌单的故事或使用场景"
        ></textarea>
      </label>
      <p v-if="visibleError" class="playlist-form-error" role="alert">{{ visibleError }}</p>
    </form>
    <template #footer>
      <button type="button" class="m-secondary-button" :disabled="busy" @click="close">取消</button>
      <button type="button" class="m-primary-button" :disabled="busy" @click="submit">
        {{ busy ? "正在保存…" : editing ? "保存修改" : "创建歌单" }}
      </button>
    </template>
  </MobileSheet>
</template>

<style scoped>
.playlist-form {
  display: grid;
  gap: 14px;
}

.playlist-form-error {
  margin: 0;
  color: #ff9ba7;
  font-size: 11px;
  line-height: 1.55;
}
</style>
