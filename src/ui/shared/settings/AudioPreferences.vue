<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { audioOutputSelectionSupported, listAudioOutputDevices } from "../../../logic/audioOutput";
import { usePlayerStore } from "../../../logic/playerStore";
import { DEFAULT_MEDIA_DEVICE_ID } from "../../../logic/settingsService";
import SettingsIcon from "./SettingsIcon.vue";
import ToggleRow from "./ToggleRow.vue";
import { usePreferences } from "./preferences";

const { settings, disabled, save } = usePreferences();
const player = usePlayerStore();
const supported = !player.nativeAndroid && audioOutputSelectionSupported();
const devices = ref([]);
const loading = ref(false);
const error = ref("");
const selected = computed(() => settings.playback.mediaDeviceId);
const options = computed(() => {
  const outputs = [...devices.value];
  if (!outputs.some(device => device.deviceId === DEFAULT_MEDIA_DEVICE_ID)) {
    outputs.unshift({ deviceId: DEFAULT_MEDIA_DEVICE_ID, label: "系统默认音频输出" });
  }
  if (!outputs.some(device => device.deviceId === selected.value)) {
    outputs.push({ deviceId: selected.value, label: "当前设备暂不可用" });
  }
  return outputs;
});
const status = computed(() => {
  if (player.nativeAndroid) return "在 Android 系统中切换播放设备。";
  if (!supported) return "当前设备跟随系统音频输出。";
  if (player.audioOutputError || error.value) return player.audioOutputError || error.value;
  if (settings.playback.maxOutputChannelCount) return "关闭最大声道数后可切换设备。";
  if (loading.value) return "正在查找设备…";
  if (devices.value.length <= 1) return "未检测到其他输出设备。";
  return "部分设备会从下一首歌开始切换。";
});

let revision = 0;
async function refreshDevices() {
  const request = ++revision;
  loading.value = true;
  try {
    const result = await listAudioOutputDevices();
    if (request !== revision) return;
    devices.value = result;
    error.value = "";
  } catch (cause) {
    if (request === revision) error.value = String(cause?.message || cause || "读取设备失败");
  } finally {
    if (request === revision) loading.value = false;
  }
}

onMounted(() => {
  if (!supported) return;
  void refreshDevices();
  navigator.mediaDevices.addEventListener?.("devicechange", refreshDevices);
});
onBeforeUnmount(() => {
  navigator.mediaDevices?.removeEventListener?.("devicechange", refreshDevices);
});
</script>

<template>
  <div class="pref-stack">
    <section>
      <h2 class="pref-heading">播放行为</h2>
      <div class="pref-group">
        <ToggleRow label="播放时阻止休眠" note="暂停或停止播放后恢复系统休眠。"
          :checked="settings.playback.powerSaveBlocker" :disabled="disabled"
          @toggle="enabled => save(() => settings.setPlaybackToggle('powerSaveBlocker', enabled))" />
        <ToggleRow label="切换输出设备时暂停" note="拔下耳机或断开蓝牙时避免意外外放。"
          :checked="settings.playback.pauseOnDeviceChange" :disabled="disabled"
          @toggle="enabled => save(() => settings.setPlaybackToggle('pauseOnDeviceChange', enabled))" />
      </div>
    </section>
    <section>
      <h2 class="pref-heading">音频输出</h2>
      <div class="pref-group">
        <div class="pref-row output">
          <span class="pref-copy">
            <span class="pref-name">播放设备</span>
            <span class="pref-note" :class="{ 'pref-error': error || player.audioOutputError }" role="status">{{ status }}</span>
          </span>
          <span v-if="supported" class="pref-select">
            <select class="pref-input" :value="selected" :aria-busy="loading" aria-label="音频输出设备"
              :disabled="disabled || settings.playback.maxOutputChannelCount"
              @change="save(() => settings.setMediaDeviceId($event.target.value))">
              <option v-for="device in options" :key="device.deviceId" :value="device.deviceId">{{ device.label }}</option>
            </select>
            <SettingsIcon name="down" />
          </span>
        </div>
        <ToggleRow v-if="!player.nativeAndroid" label="使用设备最大声道数" note="开启后自动切回系统默认输出。"
          :checked="settings.playback.maxOutputChannelCount" :disabled="disabled"
          @toggle="enabled => save(() => settings.setMaxOutputChannelCount(enabled))" />
      </div>
    </section>
  </div>
</template>

<style scoped>
.is-mobile .output { flex-direction: column; align-items: stretch; gap: 10px; }
.is-mobile .output .pref-select { width: 100%; }
</style>
