<script setup>
import { computed, onBeforeUnmount, ref, watch } from "vue";
import MobileSheet from "./MobileSheet.vue";
import MobileCover from "./MobileCover.vue";
import MobileIcon from "./MobileIcon.vue";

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
const cropElement = ref(null);
const cropUrl = ref("");
const mode = ref("auto");
const selectedTrackId = ref(null);
const customData = ref("");
const zoom = ref(1);
const panX = ref(0);
const panY = ref(0);
const localError = ref("");
const dragState = ref(null);
const viewportWidth = ref(300);
let cropGeneration = 0;
const outputSize = 512;

const visibleError = computed(() => localError.value || props.error);
const scale = computed(() => {
  const image = cropElement.value;
  return image ? viewportWidth.value * zoom.value / Math.min(image.naturalWidth, image.naturalHeight) : 0;
});
const displayWidth = computed(() => (cropElement.value?.naturalWidth || 0) * scale.value);
const displayHeight = computed(() => (cropElement.value?.naturalHeight || 0) * scale.value);
const cropStyle = computed(() => ({
  width: `${displayWidth.value}px`,
  height: `${displayHeight.value}px`,
  transform: `translate(calc(-50% + ${panX.value}px), calc(-50% + ${panY.value}px))`,
}));

watch([() => props.open, () => props.playlist], ([open]) => {
  if (!open || !props.playlist) return;
  mode.value = props.playlist.coverMode || "auto";
  selectedTrackId.value = props.playlist.coverTrackId ?? null;
  customData.value = props.playlist.customCoverData || "";
  localError.value = "";
  zoom.value = 1;
  panX.value = 0;
  panY.value = 0;
  releaseCropImage();
}, { immediate: true });

watch(cropViewport, (element, _, onCleanup) => {
  if (!element) return;
  function resizeCrop() {
    const width = element.clientWidth;
    if (!width || width === viewportWidth.value) return;
    // Keep the same part of the source image inside the square after rotation.
    const ratio = width / viewportWidth.value;
    dragState.value = null;
    panX.value *= ratio;
    panY.value *= ratio;
    viewportWidth.value = width;
    clampPan();
  }
  resizeCrop();
  const observer = new ResizeObserver(resizeCrop);
  observer.observe(element);
  onCleanup(() => observer.disconnect());
}, { flush: "post" });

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

function readAsDataUrl(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result || ""));
    reader.onerror = () => reject(reader.error || new Error("读取图片失败"));
    reader.readAsDataURL(file);
  });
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
  if (generation !== cropGeneration) return;
  releaseCropImage();
  cropUrl.value = url;
  cropElement.value = image;
  zoom.value = 1;
  panX.value = 0;
  panY.value = 0;
}

function releaseCropImage() {
  cropGeneration += 1;
  cropUrl.value = "";
  dragState.value = null;
  cropElement.value = null;
}

function clampPan() {
  const maxX = Math.max(0, (displayWidth.value - viewportWidth.value) / 2);
  const maxY = Math.max(0, (displayHeight.value - viewportWidth.value) / 2);
  panX.value = Math.min(maxX, Math.max(-maxX, panX.value));
  panY.value = Math.min(maxY, Math.max(-maxY, panY.value));
}

function updateZoom(event) {
  zoom.value = Number(event.target.value);
  clampPan();
}

function startDrag(event) {
  if (!cropElement.value || event.pointerType === "mouse" && event.button !== 0) return;
  event.currentTarget.setPointerCapture?.(event.pointerId);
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
  const imageElement = cropElement.value;
  if (!imageElement) return null;
  const viewport = viewportWidth.value;
  if (!viewport) return null;
  const ratio = outputSize / viewport;
  const canvas = document.createElement("canvas");
  canvas.width = outputSize;
  canvas.height = outputSize;
  const context = canvas.getContext("2d");
  if (!context) return null;
  context.fillStyle = "#15171e";
  context.fillRect(0, 0, outputSize, outputSize);
  const left = (viewport - displayWidth.value) / 2 + panX.value;
  const top = (viewport - displayHeight.value) / 2 + panY.value;
  context.drawImage(
    imageElement,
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
    if (cropElement.value) {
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
  <MobileSheet
    :open="open"
    title="更换歌单封面"
    kicker="EDIT / COVER"
    :subtitle="playlist?.title || ''"
    @close="close"
  >
    <div class="cover-sheet">
      <nav class="cover-mode-tabs" aria-label="封面来源">
        <button type="button" :aria-pressed="mode === 'auto'" @click="chooseMode('auto')">自动</button>
        <button type="button" :aria-pressed="mode === 'track'" :disabled="!tracks.length" @click="chooseMode('track')">歌曲封面</button>
        <button type="button" :aria-pressed="mode === 'custom'" @click="chooseMode('custom')">上传图片</button>
      </nav>

      <div v-if="mode === 'auto'" class="cover-auto">
        <span class="cover-auto-mark"><MobileIcon :name="playlist?.kind === 'liked' ? 'heart' : 'playlist'" /></span>
        <div>
          <strong>自动使用最近加入歌曲的封面</strong>
          <p>没有歌曲时显示 StrMusic 标志；加入新歌后封面会自然更新。</p>
        </div>
      </div>

      <div v-else-if="mode === 'track'" class="cover-track-panel">
        <p>选择歌单中的一首歌曲作为固定封面。</p>
        <div v-if="tracks.length" class="cover-track-grid">
          <button
            v-for="track in tracks"
            :key="track.rowId"
            type="button"
            :class="['cover-track-option', { selected: Number(selectedTrackId) === Number(track.rowId) }]"
            :title="track.title"
            @click="selectedTrackId = track.rowId"
          >
            <MobileCover :cover="track.cover" fill />
            <span>{{ track.title }}</span>
          </button>
        </div>
        <p v-else class="cover-help">歌单里还没有歌曲，暂时不能选择歌曲封面。</p>
      </div>

      <div v-else class="cover-custom">
        <div class="cover-custom-head">
          <div>
            <strong>{{ customData ? "当前自定义封面" : "上传一张方形封面" }}</strong>
            <p>支持 JPEG、PNG、WebP，裁剪后保存为 512 × 512。</p>
          </div>
          <button type="button" class="m-secondary-button" :disabled="busy" @click="chooseFile">
            <MobileIcon name="file" />选择
          </button>
        </div>
        <input ref="fileInput" class="cover-file-input" type="file" accept="image/jpeg,image/png,image/webp" tabindex="-1" aria-hidden="true" @change="handleFile" />
        <div v-if="cropUrl" class="cover-cropper">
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
          <label class="cover-zoom">
            <span>缩放</span>
            <input type="range" min="1" max="3" step="0.01" :value="zoom" aria-label="封面缩放" @input="updateZoom" />
          </label>
          <button type="button" class="cover-crop-apply" :disabled="busy" @click="applyCrop">应用裁剪</button>
        </div>
        <div v-else-if="customData" class="cover-custom-preview">
          <img :src="customData" alt="当前自定义封面" />
        </div>
        <p v-else class="cover-help">选择一张图片后，可用手指拖动并缩放画面。</p>
      </div>

      <p v-if="visibleError" class="cover-error" role="alert">{{ visibleError }}</p>
    </div>
    <template #footer>
      <button type="button" class="m-secondary-button" :disabled="busy" @click="close">取消</button>
      <button type="button" class="m-primary-button" :disabled="busy" @click="submit">
        {{ busy ? "正在保存…" : "保存封面" }}
      </button>
    </template>
  </MobileSheet>
</template>

<style scoped>
.cover-sheet {
  display: grid;
  gap: 16px;
}

.cover-mode-tabs {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 4px;
  padding: 4px;
  border: 1px solid rgba(255, 255, 255, .075);
  border-radius: 13px;
  background: rgba(255, 255, 255, .035);
}

.cover-mode-tabs button {
  min-height: 34px;
  border: 0;
  border-radius: 9px;
  background: transparent;
  color: #8e8e9b;
  font: inherit;
  font-size: 10px;
  cursor: pointer;
}

.cover-mode-tabs button[aria-pressed="true"] {
  background: rgba(255, 255, 255, .1);
  color: #fff;
  box-shadow: 0 6px 16px rgba(0, 0, 0, .14);
}

.cover-mode-tabs button:disabled {
  opacity: .35;
}

.cover-auto {
  display: flex;
  gap: 14px;
  align-items: center;
  padding: 16px;
  border: 1px solid rgba(255, 255, 255, .075);
  border-radius: 16px;
  background: rgba(255, 255, 255, .03);
}

.cover-auto-mark {
  display: grid;
  width: 50px;
  height: 50px;
  flex: 0 0 50px;
  place-items: center;
  border-radius: 16px;
  background: linear-gradient(145deg, rgba(255, 77, 99, .25), rgba(255, 255, 255, .045));
  color: #ff95a3;
}

.cover-auto-mark .mobile-icon {
  width: 21px;
  height: 21px;
}

.cover-auto strong,
.cover-custom-head strong {
  color: #eeeef1;
  font-size: 13px;
  font-weight: 620;
}

.cover-auto p,
.cover-custom-head p,
.cover-help,
.cover-track-panel > p {
  margin: 5px 0 0;
  color: #8d8d99;
  font-size: 10px;
  line-height: 1.6;
}

.cover-track-panel > p {
  margin: 0 0 12px;
}

.cover-track-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
  max-height: 38dvh;
  overflow-y: auto;
}

.cover-track-option {
  display: grid;
  min-width: 0;
  gap: 6px;
  padding: 5px;
  border: 1px solid transparent;
  border-radius: 13px;
  background: transparent;
  color: #8e8e9a;
  cursor: pointer;
}

.cover-track-option :deep(.m-cover) {
  width: 100%;
  aspect-ratio: 1;
  border-radius: 10px;
}

.cover-track-option span {
  overflow: hidden;
  font-size: 9px;
  text-align: left;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.cover-track-option.selected {
  border-color: rgba(255, 77, 99, .55);
  background: rgba(255, 77, 99, .1);
  color: #ffd4da;
}

.cover-custom {
  display: grid;
  gap: 14px;
}

.cover-custom-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
}

.cover-custom-head .m-secondary-button {
  min-height: 34px;
  flex: 0 0 auto;
  padding-inline: 12px;
  font-size: 10px;
}

.cover-custom-head .mobile-icon {
  width: 14px;
  height: 14px;
}

.cover-file-input {
  position: fixed;
  width: 1px;
  height: 1px;
  opacity: 0;
  pointer-events: none;
}

.cover-cropper {
  display: grid;
  gap: 12px;
}

.cover-crop-viewport {
  position: relative;
  width: min(100%, 320px, 48dvh);
  aspect-ratio: 1;
  overflow: hidden;
  justify-self: center;
  border: 1px solid rgba(255, 255, 255, .12);
  border-radius: 18px;
  background: #11131a;
  touch-action: none;
}

.cover-crop-viewport img {
  position: absolute;
  top: 50%;
  left: 50%;
  max-width: none;
  user-select: none;
  -webkit-user-select: none;
  will-change: transform;
}

.cover-crop-grid {
  position: absolute;
  inset: 0;
  border: 1px solid rgba(255, 255, 255, .22);
  border-radius: inherit;
  background:
    linear-gradient(90deg, transparent 33.2%, rgba(255, 255, 255, .16) 33.3% 33.6%, transparent 33.7% 66.2%, rgba(255, 255, 255, .16) 66.3% 66.6%, transparent 66.7%),
    linear-gradient(180deg, transparent 33.2%, rgba(255, 255, 255, .16) 33.3% 33.6%, transparent 33.7% 66.2%, rgba(255, 255, 255, .16) 66.3% 66.6%, transparent 66.7%);
  pointer-events: none;
}

.cover-zoom {
  display: flex;
  align-items: center;
  gap: 10px;
  color: #8d8d99;
  font-size: 9px;
}

.cover-zoom input {
  flex: 1;
  accent-color: var(--m-red);
}

.cover-crop-apply {
  min-height: 36px;
  border: 1px solid rgba(255, 77, 99, .28);
  border-radius: 10px;
  background: rgba(255, 77, 99, .11);
  color: #ffd5db;
  font: inherit;
  font-size: 10px;
  cursor: pointer;
}

.cover-custom-preview {
  width: min(100%, 220px);
  aspect-ratio: 1;
  overflow: hidden;
  justify-self: center;
  border: 1px solid rgba(255, 255, 255, .11);
  border-radius: 18px;
}

.cover-custom-preview img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.cover-error {
  margin: 0;
  color: #ff9ca8;
  font-size: 10px;
  line-height: 1.6;
}
</style>
