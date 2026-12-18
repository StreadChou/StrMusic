<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef } from "vue";
import { exportSyncConfig, exportSyncQr, importSyncConfig, providers, sync } from "../../logic/syncStore";

const props = defineProps({ mode: { type: String, required: true }, compact: Boolean });
const emit = defineEmits(["close"]);
const exporting = computed(() => props.mode === "export");
const back = ref(null);
const preview = shallowRef(null);
const qrButton = ref(null);
const device = ref(props.compact ? "我的手机" : "我的电脑");
const available = sync.sources.filter(source => source.connected);
const selected = ref(available.length === 1 ? [available[0].id] : []);
const ready = computed(() => {
  if (exporting.value) return selected.value.length > 0 && selected.value.length <= 32;
  return Boolean(device.value);
});
const title = computed(() => preview.value ? "二维码导出" : exporting.value ? "导出配置" : "导入配置");
defineExpose({ goBack: close, title });

function focusBack() {
  back.value?.focus({ preventScroll: true });
  back.value?.scrollIntoView({ block: "nearest" });
}

function hideQr() {
  if (document.hidden) preview.value = null;
}

onMounted(() => {
  focusBack();
  document.addEventListener("visibilitychange", hideQr);
});
onBeforeUnmount(() => document.removeEventListener("visibilitychange", hideQr));

async function close() {
  if (sync.busy) return;
  if (!preview.value) return emit("close");
  preview.value = null;
  await nextTick();
  qrButton.value?.focus();
}

async function showQr() {
  if (!ready.value || sync.busy) return;
  const result = await exportSyncQr(selected.value);
  if (!result || document.hidden) return;
  preview.value = result;
  await nextTick();
  focusBack();
}

async function submit(scan = false) {
  if (!ready.value || sync.busy) return;
  const complete = exporting.value
    ? await exportSyncConfig(selected.value)
    : await importSyncConfig({ device: device.value }, scan);
  if (complete) emit("close");
}
</script>

<template>
  <form class="sync-card transfer" @submit.prevent="submit()" @keydown.esc.stop.prevent="close">
    <fieldset :disabled="sync.busy">
      <div v-if="!compact" class="split">
        <strong>{{ title }}</strong>
        <button ref="back" type="button" class="form-back" @click="close"><span aria-hidden="true">‹</span>返回</button>
      </div>
      <template v-if="preview">
        <div v-if="preview.state === 'ready'" class="qr-preview">
          <p>在另一台手机上打开「数据同步 → 导入配置 → 扫码导入」。</p>
          <svg class="sync-qr" :viewBox="`-4 -4 ${preview.size + 8} ${preview.size + 8}`" role="img" aria-label="同步配置二维码" shape-rendering="crispEdges">
            <path :d="preview.path" fill="#000" />
          </svg>
          <div v-if="preview.dense" role="status" class="export-warning">配置内容较长，二维码可能难以识别，建议使用文件导出。</div>
          <p>二维码包含明文凭据，请勿随意分享或发送。</p>
        </div>
        <div v-else role="status" class="export-warning">配置内容过长，无法生成二维码。请使用文件导出，或返回减少所选同步源。</div>
      </template>
      <template v-else-if="exporting">
        <p>选择要导出的同步源。音乐库数据留在原设备。</p>
        <div class="source-options" role="group" aria-label="选择要导出的同步源">
          <label v-for="source in sync.sources" :key="source.id" class="line" :class="{ unavailable: !source.connected }">
            <input v-model="selected" type="checkbox" :value="source.id" :disabled="!source.connected" />
            <span>{{ source.config.label }}</span>
            <small>{{ source.connected ? providers[source.config.kind].name : '请先更新授权' }}</small>
          </label>
        </div>
        <p v-if="!available.length">请先返回并更新同步源授权。</p>
        <p v-else-if="selected.length > 32" class="error">每次最多导出 32 个同步源。</p>
        <div v-if="available.length" class="export-warning" role="note">
          文件和二维码中包含 WebDAV 应用密码或 S3 密钥等明文敏感信息。<b>请勿随意分享或发送。</b>
        </div>
      </template>
      <template v-else>
        <p>{{ sync.canScanQr ? '扫描原设备上的配置二维码或选择 JSON 文件即可导入。' : '选择原设备导出的 JSON 文件即可导入。' }}重复配置会跳过，授权凭据会保存在本机。</p>
        <p v-if="!sync.sources.length">导入后将自动与第一个同步源同步音乐库。请只导入自己的配置。</p>
        <label>本机名称<input v-model.trim="device" maxlength="40" required /></label>
      </template>
      <div class="actions">
        <button v-if="!compact || preview" type="button" @click="close">{{ preview ? '返回选择' : '取消' }}</button>
        <button v-if="exporting && !preview" ref="qrButton" type="button" :disabled="!ready" @click="showQr">二维码导出</button>
        <button v-if="!exporting && sync.canScanQr" type="button" :disabled="!ready" @click="submit(true)">扫码导入</button>
        <button type="submit" class="accent" :disabled="!ready">{{ exporting ? '文件导出' : '选择文件并导入' }}</button>
      </div>
    </fieldset>
  </form>
</template>

<style scoped>
.transfer fieldset { display: grid; gap: 13px; min-width: 0; border: 0; margin: 0; padding: 0; }
.export-warning { padding: 10px 12px; border-radius: 8px; color: #ffd591; background: rgba(255, 182, 65, .1); line-height: 1.6; }
.qr-preview { display: grid; grid-template-columns: minmax(0, 1fr); justify-items: center; text-align: center; gap: 10px; }
.sync-qr { display: block; width: min(100%, 372px); aspect-ratio: 1; background: white; forced-color-adjust: none; }
.source-options { display: grid; gap: 2px; }
.source-options .line { min-height: 38px; padding: 4px 0; }
.source-options span { flex: 1; min-width: 0; }
.source-options small { text-align: right; }
.source-options .unavailable { opacity: .66; cursor: default; }
</style>
