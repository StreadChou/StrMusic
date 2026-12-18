<script setup>
import { computed, onMounted } from "vue";
import SettingsIcon from "./settings/SettingsIcon.vue";
import {
  cancelUpdateDownload,
  checkForUpdates,
  downloadUpdate,
  loadAppVersion,
  openReleasePage,
  update,
} from "../../logic/updateStore";

defineProps({ compact: Boolean });
const appLogo = `${import.meta.env.BASE_URL}logo.png`;

const packages = computed(() => update.release?.packages ?? []);
const android = computed(() => packages.value.some(item => item.name.endsWith(".apk")));
const status = computed(() => {
  if (!update.supported) return "请在 StrMusic 应用内检查更新";
  if (update.checking) return "正在检查 GitHub 最新正式版…";
  if (update.release?.available) return `发现新版本 v${update.release.version}`;
  if (update.release) return "已是最新正式版";
  return "";
});

onMounted(loadAppVersion);
</script>

<template>
  <section class="pref-group update-panel" :class="{ compact }" aria-label="应用更新">
    <div class="update-row">
      <img :src="appLogo" alt="" />
      <div>
        <strong>StrMusic</strong>
        <p v-if="update.current">当前版本 v{{ update.current }}</p>
      </div>
      <button
        v-if="update.supported"
        type="button"
        class="pref-action"
        :disabled="update.checking || Boolean(update.downloading)"
        @click="checkForUpdates"
      >{{ update.checking ? '检查中…' : '检查更新' }}</button>
    </div>
    <p v-if="status" role="status" :class="{ available: update.release?.available }">{{ status }}</p>
    <template v-if="update.release?.available">
      <p v-if="!packages.length">暂时找不到适合此设备且可校验的安装包，请查看 GitHub 发布页。</p>
      <p v-else-if="android">下载后打开 APK，在系统提示中选择「更新」即可保留本机数据。</p>
      <div v-if="update.downloading" class="update-row download-progress">
        <div>
          <p role="status">{{ update.progress === 100 ? '校验通过，请选择保存位置' : `正在下载 ${update.progress}%` }}</p>
          <progress :value="update.progress" max="100" aria-label="安装包下载进度" />
        </div>
        <button v-if="update.progress < 100" class="pref-action" type="button" @click="cancelUpdateDownload">取消下载</button>
      </div>
      <div v-else-if="packages.length" class="downloads">
        <button
          v-for="item in packages"
          :key="item.name"
          type="button"
          class="pref-action primary"
          :title="item.name"
          @click="downloadUpdate(item.name)"
        >下载 {{ item.label }} · {{ (item.size / 1048576).toFixed(1) }} MiB</button>
      </div>
    </template>
    <p v-if="update.message" role="status">{{ update.message }}</p>
    <p v-if="update.error" class="error" role="alert">{{ update.error }}</p>
    <button type="button" class="release-link" @click="openReleasePage">GitHub 发布页<SettingsIcon name="external" /></button>
  </section>
</template>

<style scoped>
.update-panel {
  display: grid;
  gap: 14px;
  padding: var(--pref-gutter) var(--pref-gutter) 5px;
  overflow-wrap: anywhere;
}
.update-row, .downloads { display: flex; align-items: center; gap: 14px; }
.update-row { justify-content: space-between; }
.update-row img { width: 50px; height: 50px; border-radius: 13px; }
.update-row > div { min-width: 0; flex: 1; }
.downloads { flex-wrap: wrap; }
.update-panel strong { font-size: 18px; font-weight: 620; }
.update-panel p { margin: 0; font-size: 13px; color: var(--pref-detail); }
.update-panel .available { color: #8dd9c4; }
.update-panel .error { color: #ff9caa; user-select: text; }
.update-panel .release-link {
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: 48px;
  border: 0;
  padding: 0;
  border-top: 1px solid var(--pref-line);
  background: transparent;
  color: var(--pref-detail);
}
.release-link svg { width: 16px; }
.release-link:hover { color: white; }
.download-progress progress { width: 100%; height: 6px; accent-color: var(--red); }
.compact .update-row:first-child { flex-direction: column; text-align: center; padding-top: 12px; }
.compact .update-row img { width: 72px; height: 72px; border-radius: 18px; }
.compact .update-row:first-child .pref-action, .compact .downloads .pref-action { width: 100%; }
.compact p { text-align: center; }
</style>
