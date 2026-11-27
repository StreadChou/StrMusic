<script setup>
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import DesktopIcon from "./DesktopIcon.vue";
import SearchCover from "./SearchCover.vue";

const props = defineProps({
  open: Boolean,
  playlist: { type: Object, default: null },
  tracks: { type: Array, default: () => [] },
  busy: Boolean,
  error: { type: String, default: "" },
});
const emit = defineEmits(["close", "save"]);
const fileInput = ref(null);
const cropViewport = ref(null);
const cropImage = ref(null);
const cropUrl = ref("");
const mode = ref("auto");
const selectedTrackId = ref(null);
const customData = ref("");
const zoom = ref(1);
const panX = ref(0);
const panY = ref(0);
const localError = ref("");
const dragState = ref(null);
let cropElement = null;
let cropGeneration = 0;
const outputSize = 512;

const visibleError = computed(() => localError.value || props.error);
const viewportSize = () => cropViewport.value?.clientWidth || 300;
const baseScale = computed(() => {
  if (!cropImage.value) return 1;
  return viewportSize() / Math.min(cropImage.value.naturalWidth, cropImage.value.naturalHeight);
});
const displayWidth = computed(
  () => (cropImage.value?.naturalWidth || 0) * baseScale.value * zoom.value,
);
const displayHeight = computed(
  () => (cropImage.value?.naturalHeight || 0) * baseScale.value * zoom.value,
);
const cropStyle = computed(() => ({
  width: `${displayWidth.value}px`,
  height: `${displayHeight.value}px`,
  transform: `translate(calc(-50% + ${panX.value}px), calc(-50% + ${panY.value}px))`,
}));

watch(
  [() => props.open, () => props.playlist],
  async ([open]) => {
    if (!open || !props.playlist) return;
    mode.value = props.playlist.coverMode || "auto";
    selectedTrackId.value = props.playlist.coverTrackId ?? null;
    customData.value = props.playlist.customCoverData || "";
    localError.value = "";
    zoom.value = 1;
    panX.value = 0;
    panY.value = 0;
    releaseCropImage();
    await nextTick();
  },
  { immediate: true },
);

function close() {
  if (!props.busy) emit("close");
}

function chooseMode(nextMode) {
  mode.value = nextMode;
  localError.value = "";
}

function chooseFile() {
  if (props.busy) return;
  fileInput.value?.click();
}

async function handleFile(event) {
  const file = event.target.files?.[0];
  event.target.value = "";
  if (!file) return;
  if (!["image/jpeg", "image/png", "image/webp"].includes(file.type)) {
    localError.value = "请选择 JPEG、PNG 或 WebP 图片";
    return;
  }
  if (file.size > 16 * 1024 * 1024) {
    localError.value = "原始图片不能超过 16 MB";
    return;
  }
  localError.value = "";
  try {
    const url = await readAsDataUrl(file);
    await loadCropImage(url);
  } catch {
    localError.value = "无法读取这张图片，请更换文件";
  }
}

function readAsDataUrl(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result || ""));
    reader.onerror = () => reject(reader.error || new Error("读取图片失败"));
    reader.readAsDataURL(file);
  });
}

async function loadCropImage(url) {
  const generation = ++cropGeneration;
  const image = new Image();
  image.src = url;
  try {
    await image.decode();
  } catch {
    localError.value = "无法读取这张图片，请更换文件";
    return;
  }
  if (generation !== cropGeneration) {
    return;
  }
  releaseCropImage();
  cropUrl.value = url;
  cropElement = image;
  cropImage.value = image;
  zoom.value = 1;
  panX.value = 0;
  panY.value = 0;
  await nextTick();
  clampPan();
}

function releaseCropImage() {
  cropGeneration += 1;
  cropUrl.value = "";
  cropElement = null;
  cropImage.value = null;
}

function clampPan() {
  const maxX = Math.max(0, (displayWidth.value - viewportSize()) / 2);
  const maxY = Math.max(0, (displayHeight.value - viewportSize()) / 2);
  panX.value = Math.min(maxX, Math.max(-maxX, panX.value));
  panY.value = Math.min(maxY, Math.max(-maxY, panY.value));
}

function updateZoom(event) {
  zoom.value = Number(event.target.value);
  clampPan();
}

function startDrag(event) {
  if (!cropImage.value || event.button !== 0) return;
  event.currentTarget.setPointerCapture(event.pointerId);
  dragState.value = {
    pointerId: event.pointerId,
    x: event.clientX,
    y: event.clientY,
    panX: panX.value,
    panY: panY.value,
  };
}

function drag(event) {
  const state = dragState.value;
  if (!state || state.pointerId !== event.pointerId) return;
  panX.value = state.panX + event.clientX - state.x;
  panY.value = state.panY + event.clientY - state.y;
  clampPan();
}

function endDrag(event) {
  if (dragState.value?.pointerId !== event.pointerId) return;
  dragState.value = null;
}

function cropToDataUrl() {
  if (!cropElement) return null;
  const viewport = viewportSize();
  if (!viewport) return null;
  const ratio = outputSize / viewport;
  const canvas = document.createElement("canvas");
  canvas.width = outputSize;
  canvas.height = outputSize;
  const context = canvas.getContext("2d");
  if (!context) return null;
  context.fillStyle = "#171820";
  context.fillRect(0, 0, outputSize, outputSize);
  const left = (viewport - displayWidth.value) / 2 + panX.value;
  const top = (viewport - displayHeight.value) / 2 + panY.value;
  context.drawImage(
    cropElement,
    left * ratio,
    top * ratio,
    displayWidth.value * ratio,
    displayHeight.value * ratio,
  );
  return canvas.toDataURL("image/jpeg", 0.9);
}

function applyCrop() {
  const result = cropToDataUrl();
  if (!result) {
    localError.value = "裁剪失败，请重新选择图片";
    return;
  }
  customData.value = result;
  releaseCropImage();
  localError.value = "";
}

function submit() {
  localError.value = "";
  if (mode.value === "track") {
    if (!selectedTrackId.value) {
      localError.value = "请选择一首歌曲的封面";
      return;
    }
    emit("save", {
      coverMode: "track",
      coverTrackId: selectedTrackId.value,
      customCoverData: null,
    });
    return;
  }
  if (mode.value === "custom") {
    if (cropElement) {
      const cropped = cropToDataUrl();
      if (cropped) customData.value = cropped;
    }
    if (!customData.value) {
      localError.value = "请上传并裁剪一张封面图片";
      return;
    }
    emit("save", {
      coverMode: "custom",
      coverTrackId: null,
      customCoverData: customData.value,
    });
    return;
  }
  emit("save", {
    coverMode: "auto",
    coverTrackId: null,
    customCoverData: null,
  });
}

onBeforeUnmount(releaseCropImage);
</script>

<template>
  <Teleport to="body">
    <div v-if="open && playlist" class="cover-dialog-backdrop" @click.self="close" @keydown.esc="close">
      <section class="cover-dialog" role="dialog" aria-modal="true" aria-labelledby="cover-dialog-title">
        <header class="cover-dialog-header">
          <div>
            <span class="cover-dialog-kicker">EDIT / COVER</span>
            <h2 id="cover-dialog-title">更换「{{ playlist.title }}」的封面</h2>
          </div>
          <button type="button" class="cover-dialog-close" aria-label="关闭" :disabled="busy" @click="close">
            <DesktopIcon name="clear" />
          </button>
        </header>
        <div class="cover-dialog-body">
          <nav class="cover-mode-tabs" aria-label="封面来源">
            <button type="button" :aria-pressed="mode === 'auto'" @click="chooseMode('auto')">自动</button>
            <button type="button" :aria-pressed="mode === 'track'" :disabled="!tracks.length" @click="chooseMode('track')">选择歌曲封面</button>
            <button type="button" :aria-pressed="mode === 'custom'" @click="chooseMode('custom')">上传图片</button>
          </nav>

          <div v-if="mode === 'auto'" class="cover-mode-panel cover-auto-panel">
            <div class="cover-mode-mark"><DesktopIcon :name="playlist.kind === 'liked' ? 'heart' : 'playlist'" /></div>
            <div>
              <strong>自动使用最近加入的歌曲封面</strong>
              <p>没有歌曲时显示 StrMusic 项目 Logo；加入新歌曲后封面会自动更新。</p>
            </div>
          </div>

          <div v-else-if="mode === 'track'" class="cover-mode-panel">
            <p class="cover-mode-help">选择歌单内的一首歌曲，作为固定封面。</p>
            <div v-if="tracks.length" class="cover-track-grid">
              <button
                v-for="track in tracks"
                :key="track.rowId"
                type="button"
                class="cover-track-option"
                :class="{ selected: Number(selectedTrackId) === Number(track.rowId) }"
                :title="`${track.title} · ${track.artist || '未知歌手'}`"
                @click="selectedTrackId = track.rowId"
              >
                <SearchCover :cover="track.cover" fill />
                <span>{{ track.title }}</span>
              </button>
            </div>
            <p v-else class="cover-mode-empty">歌单里还没有歌曲，暂时不能选择歌曲封面。</p>
          </div>

          <div v-else class="cover-mode-panel cover-upload-panel">
            <div class="cover-upload-copy">
              <strong>{{ customData ? "当前封面" : "上传一张方形封面" }}</strong>
              <p>图片会裁剪为 512 × 512，并以 Base64 保存到本地数据库。支持 JPEG、PNG、WebP。</p>
              <button type="button" class="cover-upload-button" :disabled="busy" @click="chooseFile">
                <DesktopIcon name="file" />{{ customData ? "重新选择图片" : "选择图片" }}
              </button>
              <input ref="fileInput" class="cover-file-input" type="file" accept="image/jpeg,image/png,image/webp" tabindex="-1" aria-hidden="true" @change="handleFile" />
            </div>
            <div v-if="cropImage" class="cover-cropper">
              <div
                ref="cropViewport"
                class="cover-crop-viewport"
                @pointerdown="startDrag"
                @pointermove="drag"
                @pointerup="endDrag"
                @pointercancel="endDrag"
              >
                <img :src="cropUrl" alt="待裁剪封面" :style="cropStyle" draggable="false" />
                <span class="cover-crop-grid" aria-hidden="true"></span>
              </div>
              <div class="cover-crop-controls">
                <DesktopIcon name="search" />
                <input type="range" min="1" max="3" step="0.01" :value="zoom" aria-label="封面缩放" @input="updateZoom" />
              </div>
              <button type="button" class="cover-crop-apply" :disabled="busy" @click="applyCrop">应用裁剪</button>
            </div>
            <div v-else-if="customData" class="cover-custom-preview">
              <img :src="customData" alt="当前自定义封面" />
            </div>
          </div>
          <p v-if="visibleError" class="cover-dialog-error" role="alert">{{ visibleError }}</p>
        </div>
        <footer class="cover-dialog-actions">
          <button type="button" :disabled="busy" @click="close">取消</button>
          <button type="button" class="primary" :disabled="busy" @click="submit">{{ busy ? "正在保存…" : "保存封面" }}</button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.cover-dialog-backdrop {
  position: fixed;
  z-index: 5100;
  inset: 0;
  display: grid;
  place-items: center;
  padding: 22px;
  background: rgba(5, 6, 10, .74);
  -webkit-backdrop-filter: blur(11px);
  backdrop-filter: blur(11px);
}
.cover-dialog {
  display: flex;
  width: min(680px, 100%);
  max-height: calc(100vh - 44px);
  flex-direction: column;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, .12);
  border-radius: 16px;
  background: #1d1e27;
  box-shadow: 0 28px 80px rgba(0, 0, 0, .55);
}
.cover-dialog-header {
  display: flex;
  flex: 0 0 auto;
  align-items: flex-start;
  justify-content: space-between;
  gap: 18px;
  padding: 21px 24px 17px;
  border-bottom: 1px solid var(--line);
}
.cover-dialog-kicker { color: var(--red); font-family: "SFMono-Regular", monospace; font-size: 9px; letter-spacing: .14em; }
.cover-dialog-header h2 { margin: 6px 0 0; overflow-wrap: anywhere; font-size: 19px; font-weight: 650; }
.cover-dialog-close {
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
.cover-dialog-close:hover:not(:disabled) { background: rgba(255, 255, 255, .12); color: var(--text); }
.cover-dialog-close .desktop-icon { width: 15px; height: 15px; }
.cover-dialog-body { min-height: 0; overflow: auto; padding: 18px 24px; }
.cover-mode-tabs { display: flex; gap: 6px; margin-bottom: 15px; padding: 4px; border: 1px solid var(--line); border-radius: 9px; background: rgba(255, 255, 255, .025); }
.cover-mode-tabs button { flex: 1; min-height: 33px; padding: 0 9px; border: 0; border-radius: 6px; background: transparent; color: var(--muted); font-size: 11px; cursor: pointer; }
.cover-mode-tabs button:hover:not(:disabled) { color: var(--text); }
.cover-mode-tabs button[aria-pressed="true"] { background: rgba(250, 59, 85, .16); color: #ffdce2; }
.cover-mode-tabs button:disabled { cursor: not-allowed; opacity: .35; }
.cover-mode-panel { min-height: 120px; }
.cover-auto-panel { display: flex; align-items: center; gap: 16px; padding: 18px; border: 1px solid var(--line); border-radius: 10px; background: rgba(255, 255, 255, .03); }
.cover-mode-mark { display: grid; width: 52px; height: 52px; flex: 0 0 52px; place-items: center; border-radius: 12px; background: rgba(250, 59, 85, .13); color: #ff9aa8; }
.cover-mode-mark .desktop-icon { width: 23px; height: 23px; }
.cover-auto-panel strong, .cover-upload-copy strong { color: var(--text); font-size: 13px; font-weight: 600; }
.cover-auto-panel p, .cover-upload-copy p, .cover-mode-help { margin: 6px 0 0; color: var(--muted); font-size: 11px; line-height: 1.6; }
.cover-mode-help { margin: 0 0 10px; }
.cover-track-grid { display: grid; max-height: 278px; grid-template-columns: repeat(auto-fill, minmax(84px, 1fr)); gap: 9px; overflow: auto; padding: 2px; }
.cover-track-option { display: grid; min-width: 0; gap: 6px; padding: 6px; border: 1px solid var(--line); border-radius: 8px; background: rgba(255, 255, 255, .025); color: var(--muted); text-align: left; cursor: pointer; }
.cover-track-option:hover { background: rgba(255, 255, 255, .06); }
.cover-track-option.selected { border-color: rgba(250, 59, 85, .72); background: rgba(250, 59, 85, .12); color: #ffdce2; }
.cover-track-option :deep(.song-cover) { width: 100%; aspect-ratio: 1; height: auto; border-radius: 5px; }
.cover-track-option span { overflow: hidden; font-size: 10px; text-overflow: ellipsis; white-space: nowrap; }
.cover-mode-empty { margin: 28px 0; color: var(--muted); font-size: 12px; text-align: center; }
.cover-upload-panel { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 18px; align-items: start; }
.cover-upload-copy { padding-top: 4px; }
.cover-upload-button { display: inline-flex; min-height: 34px; align-items: center; gap: 6px; margin-top: 14px; padding: 0 11px; border: 1px solid rgba(255, 255, 255, .13); border-radius: 7px; background: rgba(255, 255, 255, .05); color: var(--text); font-size: 11px; cursor: pointer; }
.cover-upload-button:hover:not(:disabled) { background: rgba(255, 255, 255, .1); }
.cover-upload-button .desktop-icon { width: 14px; height: 14px; }
.cover-file-input { position: fixed; width: 1px; height: 1px; opacity: 0; pointer-events: none; }
.cover-cropper { display: grid; width: min(300px, 72vw); justify-items: center; gap: 10px; }
.cover-crop-viewport { position: relative; width: 100%; aspect-ratio: 1; overflow: hidden; border-radius: 12px; background: #11121a; cursor: grab; touch-action: none; box-shadow: 0 0 0 1px rgba(255, 255, 255, .14), 0 12px 30px rgba(0, 0, 0, .28); }
.cover-crop-viewport:active { cursor: grabbing; }
.cover-crop-viewport > img { position: absolute; top: 50%; left: 50%; max-width: none; user-select: none; pointer-events: none; will-change: width, height, transform; }
.cover-crop-grid { position: absolute; inset: 0; border-radius: inherit; background: linear-gradient(90deg, transparent 33%, rgba(255,255,255,.17) 33%, rgba(255,255,255,.17) 33.5%, transparent 33.5%, transparent 66%, rgba(255,255,255,.17) 66%, rgba(255,255,255,.17) 66.5%, transparent 66.5%), linear-gradient(0deg, transparent 33%, rgba(255,255,255,.17) 33%, rgba(255,255,255,.17) 33.5%, transparent 33.5%, transparent 66%, rgba(255,255,255,.17) 66%, rgba(255,255,255,.17) 66.5%, transparent 66.5%); pointer-events: none; }
.cover-crop-controls { display: flex; width: 100%; align-items: center; gap: 8px; color: var(--muted); }
.cover-crop-controls .desktop-icon { width: 14px; height: 14px; flex: 0 0 auto; }
.cover-crop-controls input { width: 100%; accent-color: var(--red); }
.cover-crop-apply { min-height: 31px; padding: 0 11px; border: 1px solid rgba(255, 255, 255, .12); border-radius: 6px; background: rgba(255, 255, 255, .06); color: var(--text); font-size: 11px; cursor: pointer; }
.cover-crop-apply:hover:not(:disabled) { background: rgba(255, 255, 255, .11); }
.cover-custom-preview { width: min(190px, 38vw); aspect-ratio: 1; overflow: hidden; border-radius: 10px; background: #11121a; box-shadow: 0 0 0 1px var(--line); }
.cover-custom-preview img { width: 100%; height: 100%; object-fit: cover; }
.cover-dialog-error { margin: 14px 0 0; color: #ff9aa8; font-size: 12px; line-height: 1.55; }
.cover-dialog-actions { display: flex; flex: 0 0 auto; justify-content: flex-end; gap: 10px; padding: 15px 24px; border-top: 1px solid var(--line); }
.cover-dialog-actions button { min-width: 78px; padding: 8px 14px; border: 1px solid rgba(255, 255, 255, .13); border-radius: 7px; background: rgba(255, 255, 255, .05); color: var(--text); cursor: pointer; }
.cover-dialog-actions button:hover:not(:disabled) { background: rgba(255, 255, 255, .1); }
.cover-dialog-actions button.primary { border-color: transparent; background: var(--red); }
.cover-dialog-actions button.primary:hover:not(:disabled) { background: #ff4d65; }
.cover-dialog-actions button:disabled, .cover-dialog-close:disabled, .cover-upload-button:disabled, .cover-crop-apply:disabled { cursor: wait; opacity: .55; }
@media (max-width: 620px) {
  .cover-dialog-backdrop { padding: 12px; }
  .cover-dialog-header, .cover-dialog-body, .cover-dialog-actions { padding-inline: 17px; }
  .cover-mode-tabs { flex-direction: column; }
  .cover-upload-panel { grid-template-columns: 1fr; justify-items: center; }
  .cover-upload-copy { justify-self: stretch; }
}
</style>
