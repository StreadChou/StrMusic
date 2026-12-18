<script setup>
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import {
  audioOutputSelectionSupported,
  listAudioOutputDevices,
} from "../../../logic/audioOutput";
import {
  MAX_PLATFORM_NAME_LENGTH,
  normalizePlatformName,
  platformDefinitions,
} from "../../../logic/platformRegistry";
import { usePlayerStore } from "../../../logic/playerStore";
import { DEFAULT_MEDIA_DEVICE_ID } from "../../../logic/settingsService";
import { useSettingsStore } from "../../../logic/settingsStore";
import MobileIcon from "../components/MobileIcon.vue";
import MobileSubHeader from "../components/MobileSubHeader.vue";
import LibrarySyncPanel from "../../shared/LibrarySyncPanel.vue";
import MobileSwitch from "../components/MobileSwitch.vue";
import { showMobileToast } from "../useMobileToast";

const emit = defineEmits(["back", "open-sources"]);
const settings = useSettingsStore();
const player = usePlayerStore();

const platformDrafts = reactive({});
const platformErrors = reactive({});
const audioOutputs = ref([]);
const audioOutputsLoading = ref(false);
const audioOutputsError = ref("");
const audioOutputSupported = !player.nativeAndroid && audioOutputSelectionSupported();
const qualityOrder = ref([...settings.playback.qualityPriority]);

const languageOptions = [
  { value: "zh-CN", lang: "zh-CN", label: "简体中文" },
  { value: "zh-TW", lang: "zh-TW", label: "繁體中文" },
  { value: "en-US", lang: "en", label: "English" },
  { value: "ko-KR", lang: "ko", label: "한국어" },
  { value: "ja-JP", lang: "ja", label: "日本語" },
];
const qualityOptions = [
  { value: "320k", label: "高品质", code: "MP3 · 320 kbps" },
  { value: "128k", label: "标准", code: "MP3 · 128 kbps" },
  { value: "flac", label: "无损", code: "FLAC" },
  { value: "flac24bit", label: "24-bit", code: "Hi-Res FLAC" },
];
const qualityMap = Object.fromEntries(qualityOptions.map((item) => [item.value, item]));
const lyricOptions = [
  {
    key: "showTranslation",
    label: "显示歌词翻译",
    description: "平台提供翻译时，在原文下方同步显示。",
  },
  {
    key: "showRomanization",
    label: "显示罗马音",
    description: "为非中文歌曲显示平台提供的发音歌词。",
  },
  {
    key: "swapTranslationAndRomanization",
    label: "调换翻译与罗马音顺序",
    description: "同时开启两种辅助歌词时，交换上下顺序。",
  },
  {
    key: "karaoke",
    label: "逐字歌词",
    description: "平台支持时，按每个字的时间点亮歌词。",
  },
  {
    key: "playbackTraditional",
    label: "播放歌词转换为繁体",
    description: "同步歌词与播放界面使用繁体中文显示。",
  },
];
const playbackOptions = [
  {
    key: "powerSaveBlocker",
    label: "播放时阻止设备休眠",
    description: "仅在歌曲实际播放时保持唤醒，暂停后自动恢复。",
  },
  {
    key: "maxOutputChannelCount",
    label: "使用设备最大声道数",
    description: "通过 Web Audio 按设备支持的最大声道数输出。",
  },
  {
    key: "pauseOnDeviceChange",
    label: "输出设备变化时暂停",
    description: "耳机拔出或蓝牙断开时暂停，避免声音意外外放。",
  },
].filter(({ key }) => !player.nativeAndroid || key !== "maxOutputChannelCount");
const busy = computed(() => !settings.desktopAvailable || settings.saving);
const orderedQualityOptions = computed(
  () => qualityOrder.value.map((value) => qualityMap[value]).filter(Boolean),
);
const audioOutputOptions = computed(() => {
  const defaultDevice = audioOutputs.value.find(
    (device) => device.deviceId === DEFAULT_MEDIA_DEVICE_ID,
  );
  const options = [{
    deviceId: DEFAULT_MEDIA_DEVICE_ID,
    label: defaultDevice?.label || "系统默认音频输出",
  }];
  for (const device of audioOutputs.value) {
    if (device.deviceId !== DEFAULT_MEDIA_DEVICE_ID) {
      options.push({ deviceId: device.deviceId, label: device.label });
    }
  }
  const current = settings.playback.mediaDeviceId;
  if (
    current !== DEFAULT_MEDIA_DEVICE_ID
    && !options.some((option) => option.deviceId === current)
  ) {
    options.push({ deviceId: current, label: "当前设备（暂不可用）" });
  }
  return options;
});
const audioDeviceDisabled = computed(
  () => busy.value
    || !audioOutputSupported
    || settings.playback.maxOutputChannelCount,
);
const audioOutputStatus = computed(() => {
  if (player.nativeAndroid) return "播放设备由 Android 系统管理。";
  if (!audioOutputSupported) return "当前 WebView 不支持切换音频输出，将跟随系统设备。";
  if (player.audioOutputError) return player.audioOutputError;
  if (settings.playback.maxOutputChannelCount) return "最大声道数模式固定使用系统默认输出。";
  if (audioOutputsError.value) return audioOutputsError.value;
  if (audioOutputsLoading.value) return "正在读取音频输出设备…";
  if (audioOutputs.value.length <= 1) return "未检测到其他输出设备。";
  return "切换后立即生效，部分设备会从下一首开始使用新输出。";
});

function currentPlatformName(platform) {
  return settings.platformNames?.[platform.id] || platform.defaultName;
}

function syncPlatformDrafts(names) {
  for (const platform of platformDefinitions) {
    platformDrafts[platform.id] = names?.[platform.id] || platform.defaultName;
    platformErrors[platform.id] = "";
  }
}

async function changeLanguage(event) {
  if (busy.value) return;
  try {
    await settings.setLocale(event.target.value);
    showMobileToast("界面语言已更新");
  } catch (cause) {
    showMobileToast(String(cause?.message || cause || "语言设置保存失败"), "error");
  }
}

async function savePlatformName(platform) {
  if (busy.value) return;
  const name = normalizePlatformName(platformDrafts[platform.id]);
  if (!name) {
    platformErrors[platform.id] = `显示名称不能为空，且最多 ${MAX_PLATFORM_NAME_LENGTH} 个字符`;
    return;
  }
  platformDrafts[platform.id] = name;
  platformErrors[platform.id] = "";
  if (name === currentPlatformName(platform)) return;
  try {
    await settings.setPlatformName(platform.id, name);
    showMobileToast(`「${name}」已保存`);
  } catch (cause) {
    platformErrors[platform.id] = String(cause?.message || cause || "显示名称保存失败");
  }
}

async function resetPlatformNames(kind) {
  if (busy.value) return;
  try {
    await settings.resetPlatformNames(kind);
    syncPlatformDrafts(settings.platformNames);
    showMobileToast(kind === "original" ? "已恢复平台原名" : "已恢复默认显示名");
  } catch (cause) {
    showMobileToast(String(cause?.message || cause || "重置平台名称失败"), "error");
  }
}

async function toggleLyricOption(option, enabled) {
  if (busy.value) return;
  try {
    await settings.setLyricSetting(option.key, enabled);
  } catch (cause) {
    showMobileToast(String(cause?.message || cause || "歌词设置保存失败"), "error");
  }
}

async function togglePlaybackOption(option, enabled) {
  if (busy.value) return;
  try {
    if (option.key === "maxOutputChannelCount") {
      await settings.setMaxOutputChannelCount(enabled);
      if (enabled && settings.playback.mediaDeviceId !== DEFAULT_MEDIA_DEVICE_ID) {
        showMobileToast("已为最大声道数模式切回系统默认设备");
      }
    } else {
      await settings.setPlaybackToggle(option.key, enabled);
    }
  } catch (cause) {
    showMobileToast(String(cause?.message || cause || "播放设置保存失败"), "error");
  }
}

async function refreshAudioOutputs() {
  if (!audioOutputSupported) return;
  audioOutputsLoading.value = true;
  try {
    audioOutputs.value = await listAudioOutputDevices();
    audioOutputsError.value = "";
  } catch (cause) {
    audioOutputsError.value = String(cause?.message || cause || "读取音频输出设备失败");
  } finally {
    audioOutputsLoading.value = false;
  }
}

async function changeAudioOutput(event) {
  if (audioDeviceDisabled.value) return;
  const deviceId = event.target.value;
  if (deviceId === settings.playback.mediaDeviceId) return;
  try {
    await settings.setMediaDeviceId(deviceId);
    const selected = audioOutputOptions.value.find((option) => option.deviceId === deviceId);
    showMobileToast(`已切换至「${selected?.label || "系统默认音频输出"}」`);
  } catch (cause) {
    showMobileToast(String(cause?.message || cause || "音频输出设备保存失败"), "error");
  }
}

async function moveQuality(index, offset) {
  if (busy.value) return;
  const target = index + offset;
  if (target < 0 || target >= qualityOrder.value.length) return;
  const next = [...qualityOrder.value];
  [next[index], next[target]] = [next[target], next[index]];
  qualityOrder.value = next;
  try {
    await settings.setQualityPriority(next);
  } catch (cause) {
    qualityOrder.value = [...settings.playback.qualityPriority];
    showMobileToast(String(cause?.message || cause || "音质优先级保存失败"), "error");
  }
}

watch(() => settings.platformNames, syncPlatformDrafts, { immediate: true });
watch(() => settings.playback.qualityPriority, (priority) => {
  qualityOrder.value = [...priority];
}, { deep: true });

onMounted(() => {
  void refreshAudioOutputs();
  navigator.mediaDevices?.addEventListener?.("devicechange", refreshAudioOutputs);
});

onBeforeUnmount(() => {
  navigator.mediaDevices?.removeEventListener?.("devicechange", refreshAudioOutputs);
});
</script>

<template>
  <main class="mobile-page-scroll settings-page" aria-label="系统设置">
    <div class="mobile-page-body settings-body">
      <MobileSubHeader title="系统设置" kicker="PREFERENCES" @back="emit('back')" />

      <section class="settings-intro">
        <p class="m-eyebrow">MAKE IT FEEL LIKE YOURS</p>
        <h1>按你的方式，<br /><span>听完这一首。</span></h1>
        <div v-if="!settings.desktopAvailable" class="settings-banner">
          <MobileIcon name="help" />
          <span>浏览器预览模式不会保存设置；使用 Tauri 运行时可正常持久化。</span>
        </div>
        <p v-else-if="settings.saving" class="settings-save-state">正在保存设置…</p>
        <p v-else-if="settings.error" class="settings-save-state is-error">{{ settings.error }}</p>
      </section>

      <section class="settings-section">
        <header class="settings-section-head">
          <span>基本设置</span>
          <small>GENERAL</small>
        </header>
        <article class="settings-card">
          <div class="settings-row">
            <div class="settings-row-copy">
              <strong>界面语言</strong>
              <p>选择应用界面和提示信息使用的语言。</p>
            </div>
            <label class="settings-select">
              <select :value="settings.locale" :disabled="busy" aria-label="界面语言" @change="changeLanguage">
                <option v-for="option in languageOptions" :key="option.value" :value="option.value" :lang="option.lang">
                  {{ option.label }}
                </option>
              </select>
              <MobileIcon name="down" />
            </label>
          </div>
        </article>
      </section>

      <section class="settings-section">
        <LibrarySyncPanel compact />
      </section>

      <section class="settings-section">
        <header class="settings-section-head">
          <span>平台显示名称</span>
          <small>SOURCES</small>
        </header>
        <article class="settings-card settings-platform-card">
          <div class="settings-platform-head">
            <p>自定义名称会应用到搜索、歌单、榜单与播放界面。</p>
            <div>
              <button type="button" :disabled="busy" @click="resetPlatformNames('default')">恢复默认</button>
              <button type="button" :disabled="busy" @click="resetPlatformNames('original')">恢复原名</button>
            </div>
          </div>
          <label v-for="platform in platformDefinitions" :key="platform.id" class="settings-platform-row">
            <span class="settings-platform-mark"><MobileIcon name="source" /></span>
            <span class="settings-platform-copy">
              <strong>{{ currentPlatformName(platform) }}</strong>
              <small>{{ platform.originalName }}</small>
            </span>
            <input
              v-model="platformDrafts[platform.id]"
              type="text"
              :maxlength="MAX_PLATFORM_NAME_LENGTH"
              :disabled="busy"
              :aria-label="`修改 ${currentPlatformName(platform)} 的显示名称`"
              autocomplete="off"
              spellcheck="false"
              @input="platformErrors[platform.id] = ''"
              @blur="savePlatformName(platform)"
              @keydown.enter.prevent="savePlatformName(platform)"
            />
            <small v-if="platformErrors[platform.id]" class="settings-platform-error" role="alert">
              {{ platformErrors[platform.id] }}
            </small>
          </label>
        </article>
      </section>

      <section class="settings-section">
        <header class="settings-section-head">
          <span>歌词</span>
          <small>LYRICS</small>
        </header>
        <article class="settings-card">
          <div v-for="option in lyricOptions" :key="option.key" class="settings-row">
            <div class="settings-row-copy">
              <strong>{{ option.label }}</strong>
              <p>{{ option.description }}</p>
            </div>
            <MobileSwitch
              :model-value="settings.lyrics[option.key]"
              :disabled="busy"
              :label="option.label"
              @update:model-value="toggleLyricOption(option, $event)"
            />
          </div>
        </article>
      </section>

      <section class="settings-section">
        <header class="settings-section-head">
          <span>播放与音频</span>
          <small>PLAYBACK</small>
        </header>
        <article class="settings-card">
          <div v-for="option in playbackOptions" :key="option.key" class="settings-row">
            <div class="settings-row-copy">
              <strong>{{ option.label }}</strong>
              <p>{{ option.description }}</p>
            </div>
            <MobileSwitch
              :model-value="settings.playback[option.key]"
              :disabled="busy"
              :label="option.label"
              @update:model-value="togglePlaybackOption(option, $event)"
            />
          </div>
        </article>

        <article class="settings-card settings-quality-card">
          <div class="settings-row settings-row--stack">
            <div class="settings-row-copy">
              <strong>音质优先级</strong>
              <p>从上到下选择可用音质，当前项不可用时自动降级。</p>
            </div>
          </div>
          <div class="settings-quality-list" role="list" aria-label="播放音质优先级">
            <div
              v-for="(option, index) in orderedQualityOptions"
              :key="option.value"
              class="settings-quality-item"
              role="listitem"
            >
              <span class="settings-quality-index">{{ index + 1 }}</span>
              <span class="settings-quality-copy">
                <strong>{{ option.label }}</strong>
                <small>{{ option.code }}</small>
              </span>
              <span class="settings-quality-actions">
                <button type="button" :disabled="busy || index === 0" aria-label="提高音质优先级" @click="moveQuality(index, -1)">
                  <MobileIcon name="up" />
                </button>
                <button type="button" :disabled="busy || index === orderedQualityOptions.length - 1" aria-label="降低音质优先级" @click="moveQuality(index, 1)">
                  <MobileIcon name="down" />
                </button>
              </span>
            </div>
          </div>
        </article>

        <article class="settings-card">
          <div class="settings-row settings-row--stack">
            <div class="settings-row-copy">
              <strong>音频输出</strong>
              <p>选择声音输出的媒体设备，默认跟随系统。</p>
            </div>
            <label class="settings-select settings-select--wide">
              <select
                :value="settings.playback.mediaDeviceId"
                :disabled="audioDeviceDisabled"
                :aria-busy="audioOutputsLoading"
                aria-label="音频输出设备"
                @change="changeAudioOutput"
              >
                <option v-for="option in audioOutputOptions" :key="option.deviceId" :value="option.deviceId">
                  {{ option.label }}
                </option>
              </select>
              <MobileIcon name="down" />
            </label>
            <p class="settings-output-status">{{ audioOutputStatus }}</p>
          </div>
        </article>
      </section>

      <section class="settings-section">
        <header class="settings-section-head">
          <span>扩展</span>
          <small>EXTENSIONS</small>
        </header>
        <button type="button" class="settings-link-card" @click="emit('open-sources')">
          <span class="settings-link-icon"><MobileIcon name="source" /></span>
          <span>
            <strong>自定义音乐源</strong>
            <small>导入 URL 或本地 LX Music 脚本</small>
          </span>
          <MobileIcon name="forward" />
        </button>
      </section>

      <footer class="settings-footer">
        <span>STRMUSIC / LOCAL-FIRST</span>
        <p>所有偏好保存在本机应用数据目录，不随账号同步。</p>
      </footer>
    </div>
  </main>
</template>

<style scoped>
.settings-page {
  background:
    radial-gradient(circle at 87% 2%, rgba(255, 77, 99, .07), transparent 26%),
    transparent;
}

.settings-body {
  padding-bottom: calc(32px + var(--m-dock-clearance));
}

.settings-intro {
  padding: 22px 20px 20px;
}

.settings-intro h1 {
  margin: 12px 0 17px;
  color: #f8f6f2;
  font-size: clamp(30px, 8.8vw, 41px);
  font-weight: 700;
  letter-spacing: -.07em;
  line-height: 1.07;
}

.settings-intro h1 span {
  color: #aaa8b1;
  font-weight: 510;
}

.settings-banner,
.settings-save-state {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
  padding: 9px 11px;
  border: 1px solid rgba(255, 255, 255, .075);
  border-radius: 12px;
  background: rgba(255, 255, 255, .03);
  color: #888995;
  font-size: 9px;
  line-height: 1.5;
}

.settings-banner .mobile-icon {
  width: 14px;
  height: 14px;
  flex: 0 0 14px;
  color: #92939e;
}

.settings-save-state {
  display: block;
  color: #8fb5ef;
}

.settings-save-state.is-error {
  color: #ff9ba7;
}

.settings-section {
  margin-top: 23px;
}

.settings-section-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 14px;
  padding: 0 20px 9px;
}

.settings-section-head > span {
  color: #e4e2de;
  font-size: 14px;
  font-weight: 630;
}

.settings-section-head small {
  color: #565762;
  font-family: "SFMono-Regular", monospace;
  font-size: 7px;
  letter-spacing: .12em;
}

.settings-card {
  margin: 0 16px;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, .075);
  border-radius: 18px;
  background:
    linear-gradient(145deg, rgba(255, 255, 255, .035), rgba(255, 255, 255, .012));
}

.settings-row {
  display: flex;
  min-height: 68px;
  align-items: center;
  justify-content: space-between;
  gap: 15px;
  padding: 13px 14px;
}

.settings-row + .settings-row {
  border-top: 1px solid rgba(255, 255, 255, .06);
}

.settings-row--stack {
  align-items: flex-start;
  flex-direction: column;
}

.settings-row-copy {
  min-width: 0;
}

.settings-row-copy strong {
  display: block;
  color: #dfddd8;
  font-size: 11.5px;
  font-weight: 590;
}

.settings-row-copy p {
  max-width: 260px;
  margin: 4px 0 0;
  color: #747580;
  font-size: 8.5px;
  line-height: 1.55;
}

.settings-select {
  position: relative;
  display: inline-flex;
  min-width: 112px;
  flex: 0 0 auto;
  align-items: center;
}

.settings-select--wide {
  width: 100%;
}

.settings-select select {
  width: 100%;
  height: 35px;
  padding: 0 31px 0 10px;
  border: 1px solid rgba(255, 255, 255, .1);
  border-radius: 10px;
  outline: 0;
  appearance: none;
  background: rgba(255, 255, 255, .045);
  color: #dedcd8;
  font: inherit;
  font-size: 9px;
}

.settings-select select:disabled {
  opacity: .45;
}

.settings-select select option {
  background: #1b1d24;
  color: #f2f0eb;
}

.settings-select .mobile-icon {
  position: absolute;
  right: 10px;
  width: 12px;
  height: 12px;
  color: #777884;
  pointer-events: none;
}

.settings-platform-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 13px 14px;
  border-bottom: 1px solid rgba(255, 255, 255, .06);
}

.settings-platform-head p {
  margin: 0;
  color: #747580;
  font-size: 8px;
  line-height: 1.55;
}

.settings-platform-head > div {
  display: flex;
  flex: 0 0 auto;
  gap: 5px;
}

.settings-platform-head button {
  min-height: 27px;
  padding: 0 8px;
  border: 1px solid rgba(255, 255, 255, .085);
  border-radius: 8px;
  background: rgba(255, 255, 255, .035);
  color: #9a9ba6;
  font: inherit;
  font-size: 7px;
}

.settings-platform-row {
  display: grid;
  grid-template-columns: 32px minmax(0, 1fr) 112px;
  align-items: center;
  gap: 9px;
  padding: 10px 13px;
}

.settings-platform-row + .settings-platform-row {
  border-top: 1px solid rgba(255, 255, 255, .055);
}

.settings-platform-mark {
  display: grid;
  width: 31px;
  height: 31px;
  place-items: center;
  border: 1px solid rgba(255, 255, 255, .07);
  border-radius: 9px;
  background: rgba(255, 255, 255, .03);
  color: #8e8f9a;
}

.settings-platform-mark .mobile-icon {
  width: 14px;
  height: 14px;
}

.settings-platform-copy {
  display: grid;
  min-width: 0;
  gap: 2px;
}

.settings-platform-copy strong {
  overflow: hidden;
  color: #dbd9d5;
  font-size: 10px;
  font-weight: 570;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.settings-platform-copy small {
  color: #5f606b;
  font-size: 7px;
}

.settings-platform-row input {
  width: 100%;
  height: 32px;
  min-width: 0;
  padding: 0 9px;
  border: 1px solid rgba(255, 255, 255, .09);
  border-radius: 9px;
  outline: 0;
  background: rgba(255, 255, 255, .04);
  color: #e8e6e2;
  font: inherit;
  font-size: 9px;
}

.settings-platform-row input:focus {
  border-color: rgba(255, 77, 99, .5);
}

.settings-platform-row input:disabled {
  opacity: .45;
}

.settings-platform-error {
  grid-column: 2 / -1;
  color: #ff9ba7;
  font-size: 8px;
  line-height: 1.4;
}

.settings-quality-card .settings-row {
  min-height: 60px;
  border-bottom: 1px solid rgba(255, 255, 255, .055);
}

.settings-quality-list {
  padding: 5px;
}

.settings-quality-item {
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 8px;
  border-radius: 11px;
}

.settings-quality-item + .settings-quality-item {
  margin-top: 2px;
}

.settings-quality-index {
  display: grid;
  width: 23px;
  height: 23px;
  flex: 0 0 23px;
  place-items: center;
  border-radius: 7px;
  background: rgba(255, 255, 255, .055);
  color: #898a95;
  font-family: "SFMono-Regular", monospace;
  font-size: 8px;
}

.settings-quality-copy {
  display: grid;
  min-width: 0;
  flex: 1;
  gap: 1px;
}

.settings-quality-copy strong {
  color: #dddcd7;
  font-size: 10px;
  font-weight: 560;
}

.settings-quality-copy small {
  color: #656671;
  font-family: "SFMono-Regular", monospace;
  font-size: 7px;
}

.settings-quality-actions {
  display: flex;
  gap: 4px;
}

.settings-quality-actions button {
  display: grid;
  width: 27px;
  height: 27px;
  place-items: center;
  padding: 0;
  border: 1px solid rgba(255, 255, 255, .08);
  border-radius: 8px;
  background: rgba(255, 255, 255, .03);
  color: #8d8e99;
}

.settings-quality-actions button:disabled {
  opacity: .22;
}

.settings-quality-actions .mobile-icon {
  width: 13px;
  height: 13px;
}

.settings-output-status {
  margin: 2px 0 0;
  color: #7c8eb0;
  font-size: 8px;
  line-height: 1.55;
}

.settings-link-card {
  display: flex;
  width: calc(100% - 32px);
  min-height: 62px;
  align-items: center;
  gap: 11px;
  margin: 0 16px;
  padding: 11px 13px;
  border: 1px solid rgba(255, 255, 255, .075);
  border-radius: 17px;
  background: rgba(255, 255, 255, .026);
  color: inherit;
  text-align: left;
}

.settings-link-icon {
  display: grid;
  width: 35px;
  height: 35px;
  flex: 0 0 35px;
  place-items: center;
  border-radius: 10px;
  background: rgba(255, 77, 99, .1);
  color: #ff98a5;
}

.settings-link-icon .mobile-icon {
  width: 16px;
  height: 16px;
}

.settings-link-card > span:nth-child(2) {
  display: grid;
  min-width: 0;
  flex: 1;
  gap: 3px;
}

.settings-link-card strong {
  color: #dedcd8;
  font-size: 11px;
  font-weight: 580;
}

.settings-link-card small {
  color: #6e6f7a;
  font-size: 8px;
}

.settings-link-card > .mobile-icon {
  width: 13px;
  height: 13px;
  color: #5b5c67;
}

.settings-footer {
  margin: 34px 20px 5px;
  padding-top: 21px;
  border-top: 1px solid rgba(255, 255, 255, .05);
  text-align: center;
}

.settings-footer span {
  color: #545560;
  font-family: "SFMono-Regular", monospace;
  font-size: 7px;
  letter-spacing: .12em;
}

.settings-footer p {
  margin: 6px 0 0;
  color: #484954;
  font-size: 8px;
}
</style>
