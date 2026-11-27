<script setup>
import { computed, reactive, ref, watch } from "vue";
import {
  MAX_PLATFORM_NAME_LENGTH,
  normalizePlatformName,
  platformDefinitions,
} from "../../../logic/platformRegistry";
import { useSettingsStore } from "../../../logic/settingsStore";
import DesktopIcon from "../components/DesktopIcon.vue";

const activeTab = ref("basic");
const settings = useSettingsStore();
const platformDrafts = reactive({});
const platformErrors = reactive({});

const tabs = [
  {
    id: "basic",
    label: "基本设置",
    icon: "settings",
  },
  {
    id: "platforms",
    label: "平台设置",
    icon: "source",
  },
  {
    id: "lyrics",
    label: "歌词设置",
    icon: "music",
  },
  {
    id: "playback",
    label: "播放设置",
    icon: "play",
  },
];

// 语言名称始终使用该语言自身书写，避免用户看不懂当前界面的语言。
const languageOptions = [
  { value: "zh-CN", lang: "zh-CN", label: "简体中文" },
  { value: "zh-TW", lang: "zh-TW", label: "繁體中文" },
  { value: "en-US", lang: "en", label: "English" },
  { value: "ko-KR", lang: "ko", label: "한국어" },
  { value: "ja-JP", lang: "ja", label: "日本語" },
];
const windowControlStyleOptions = [
  { value: "windows", label: "Windows 样式" },
  { value: "macos", label: "macOS 样式" },
];
const lyricOptions = [
  {
    key: "showTranslation",
    label: "显示歌词翻译",
    description: "当音乐平台提供翻译时，在原始歌词下方显示翻译歌词。",
  },
  {
    key: "showRomanization",
    label: "显示歌词罗马音",
    description: "当音乐平台提供罗马音时，在原始歌词下方显示发音歌词。",
  },
  {
    key: "swapTranslationAndRomanization",
    label: "调换歌词翻译与歌词罗马音位置",
    description: "同时显示翻译和罗马音时，交换二者在歌词下方的上下顺序。",
  },
  {
    key: "karaoke",
    label: "逐字歌词（如果可用）",
    description: "使用平台提供的逐字时间轴，以卡拉 OK 样式点亮当前歌词。",
    help: "需要平台提供逐字时间轴。关闭或数据不可用时会自动使用普通逐行同步歌词。",
  },
  {
    key: "playbackTraditional",
    label: "将播放的中文歌词转换为繁体",
    description: "播放详情和菜单栏中的中文歌词会以繁体中文显示。",
  },
  {
    key: "downloadTraditional",
    label: "将下载的中文歌词转换为繁体",
    description: "下载功能尚未实现；此设置会保留，并在接入歌词下载后生效。",
  },
  {
    key: "statusBar",
    label: "在菜单栏的状态栏显示歌词",
    description: "应用在后台运行时，在 macOS 菜单栏或 Linux 状态栏显示当前歌词。",
    note: "Windows 系统托盘不支持显示文字标题。",
    help: "歌词会跟随当前播放行更新；关闭此开关或停止播放后会清空状态栏文字。",
  },
];
const lyricOptionByKey = Object.fromEntries(
  lyricOptions.map((option) => [option.key, option]),
);
const standaloneLyricOptions = lyricOptions.filter(
  (option) => !["showTranslation", "showRomanization", "swapTranslationAndRomanization"].includes(option.key),
);

const currentTab = computed(() => tabs.find((tab) => tab.id === activeTab.value) || tabs[0]);
const platformBusy = computed(() => !settings.desktopAvailable || settings.saving);
const lyricBusy = computed(() => !settings.desktopAvailable || settings.saving);
const lyricSettingCards = computed(() => {
  const translationOptions = [
    lyricOptionByKey.showTranslation,
    lyricOptionByKey.showRomanization,
  ];
  if (settings.lyrics.showTranslation && settings.lyrics.showRomanization) {
    translationOptions.push(lyricOptionByKey.swapTranslationAndRomanization);
  }
  return [
    {
      key: "translation",
      heading: "翻译与罗马音",
      description: "控制歌词下方辅助文本的显示；两项同时开启后可调整上下顺序。",
      options: translationOptions,
    },
    ...standaloneLyricOptions.map((option) => ({
      key: option.key,
      options: [option],
    })),
  ];
});
const language = computed({
  get: () => settings.locale,
  set: (locale) => {
    void settings.setLocale(locale).catch((cause) => {
      window.Quasar?.Notify?.create({
        message: String(cause?.message || cause || "语言设置保存失败"),
        type: "negative",
        position: "top-right",
        timeout: 3200,
      });
    });
  },
});
const windowControlStyle = computed({
  get: () => settings.windowControlStyle,
  set: (style) => {
    void settings.setWindowControlStyle(style).catch((cause) => {
      window.Quasar?.Notify?.create({
        message: String(cause?.message || cause || "窗口按钮样式保存失败"),
        type: "negative",
        position: "top-right",
        timeout: 3200,
      });
    });
  },
});

function syncPlatformDrafts(names) {
  for (const platform of platformDefinitions) {
    platformDrafts[platform.id] = names?.[platform.id] || platform.defaultName;
    platformErrors[platform.id] = "";
  }
}

function currentPlatformName(platform) {
  return settings.platformNames?.[platform.id] || platform.defaultName;
}

function notify(message, type = "positive") {
  window.Quasar?.Notify?.create({
    message,
    type,
    icon: false,
    position: "top-right",
    timeout: type === "negative" ? 4200 : 2400,
    progress: true,
  });
}

async function savePlatformName(platform) {
  if (platformBusy.value) return;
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
  } catch (cause) {
    platformErrors[platform.id] = String(cause?.message || cause || "显示名称保存失败");
  }
}

async function resetPlatformNames(kind) {
  if (platformBusy.value) return;
  const message = kind === "original" ? "已恢复平台原名" : "已恢复默认显示名";
  try {
    await settings.resetPlatformNames(kind);
    syncPlatformDrafts(settings.platformNames);
    notify(message);
  } catch (cause) {
    notify(String(cause?.message || cause || "平台显示名称重置失败"), "negative");
  }
}

async function toggleLyricSetting(option) {
  if (lyricBusy.value) return;
  try {
    await settings.setLyricSetting(option.key, !settings.lyrics[option.key]);
  } catch (cause) {
    notify(String(cause?.message || cause || "歌词设置保存失败"), "negative");
  }
}

watch(() => settings.platformNames, syncPlatformDrafts, { immediate: true });
</script>

<template>
  <main class="settings-page" aria-label="系统设置">
    <div class="settings-layout">
      <nav class="settings-tabs" role="tablist" aria-label="设置分类">
        <span class="settings-tabs-label">设置</span>
        <button
          v-for="tab in tabs"
          :id="`settings-tab-${tab.id}`"
          :key="tab.id"
          type="button"
          role="tab"
          class="settings-tab"
          :class="{ 'settings-tab--active': activeTab === tab.id }"
          :aria-selected="activeTab === tab.id"
          aria-controls="settings-panel"
          @click="activeTab = tab.id"
        >
          <span class="settings-tab-icon"><DesktopIcon :name="tab.icon" /></span>
          <span>{{ tab.label }}</span>
        </button>
      </nav>

      <section
        id="settings-panel"
        class="settings-panel"
        role="tabpanel"
        :aria-labelledby="`settings-tab-${activeTab}`"
        tabindex="0"
      >
        <div v-if="activeTab === 'basic'" class="settings-panel-body">
          <div class="settings-group">
            <div class="settings-row">
              <div class="settings-row-copy">
                <strong>语言</strong>
                <p>选择应用界面和提示信息使用的语言。</p>
                <p v-if="!settings.desktopAvailable" class="settings-row-status">
                  浏览器调试模式不会保存设置。
                </p>
                <p v-else-if="settings.saving" class="settings-row-status">正在保存…</p>
                <p v-else-if="settings.error" class="settings-row-status settings-row-status--error">
                  {{ settings.error }}
                </p>
              </div>
              <label class="settings-select">
                <select
                  v-model="language"
                  aria-label="界面语言"
                  :disabled="!settings.desktopAvailable || settings.saving"
                  :aria-busy="settings.saving"
                >
                  <option v-for="option in languageOptions" :key="option.value" :value="option.value" :lang="option.lang">
                    {{ option.label }}
                  </option>
                </select>
                <DesktopIcon name="down" />
              </label>
            </div>
            <div class="settings-row">
              <div class="settings-row-copy">
                <strong>窗口按钮样式</strong>
                <p>设置关闭、最小化和最大化按钮的外观；缺省时按当前操作系统自动选择。</p>
                <p v-if="!settings.desktopAvailable" class="settings-row-status">
                  浏览器调试模式不会保存设置。
                </p>
                <p v-else-if="settings.saving" class="settings-row-status">正在保存…</p>
                <p v-else-if="settings.error" class="settings-row-status settings-row-status--error">
                  {{ settings.error }}
                </p>
                <p v-else-if="settings.windowControlStyleIsDefault" class="settings-row-status">
                  当前跟随系统样式。
                </p>
              </div>
              <label class="settings-select">
                <select
                  v-model="windowControlStyle"
                  aria-label="窗口按钮样式"
                  :disabled="!settings.desktopAvailable || settings.saving"
                  :aria-busy="settings.saving"
                >
                  <option
                    v-for="option in windowControlStyleOptions"
                    :key="option.value"
                    :value="option.value"
                  >
                    {{ option.label }}
                  </option>
                </select>
                <DesktopIcon name="down" />
              </label>
            </div>
          </div>
        </div>

        <div v-else-if="activeTab === 'platforms'" class="settings-panel-body">
          <section class="platform-settings" aria-label="平台显示名称" :aria-busy="settings.saving">
            <header class="platform-settings-heading">
              <div class="settings-row-copy platform-settings-copy">
                <strong>平台显示名称</strong>
                <p>自定义每个音乐来源在搜索、歌单、排行榜和播放界面中的名称。</p>
                <p v-if="!settings.desktopAvailable" class="settings-row-status">
                  浏览器调试模式不会保存设置。
                </p>
                <p v-else-if="settings.saving" class="settings-row-status" role="status">
                  正在保存平台显示名称…
                </p>
                <p v-else-if="settings.error" class="settings-row-status settings-row-status--error" role="alert">
                  {{ settings.error }}
                </p>
                <p v-else class="settings-row-status">
                  保存后会立即应用到整个应用。
                </p>
              </div>
              <div class="platform-settings-actions">
                <button
                  type="button"
                  class="platform-reset-button platform-reset-button--default"
                  :disabled="platformBusy"
                  @mousedown.prevent
                  @click="resetPlatformNames('default')"
                >一键默认</button>
                <button
                  type="button"
                  class="platform-reset-button"
                  :disabled="platformBusy"
                  @mousedown.prevent
                  @click="resetPlatformNames('original')"
                >一键原名</button>
              </div>
            </header>

            <div class="platform-name-list">
              <article
                v-for="platform in platformDefinitions"
                :key="platform.id"
                class="platform-name-row"
                :class="{ 'platform-name-row--error': platformErrors[platform.id] }"
              >
                <div class="platform-name-copy">
                  <span class="platform-name-mark" aria-hidden="true"><DesktopIcon name="source" /></span>
                  <div>
                    <strong>{{ currentPlatformName(platform) }}</strong>
                    <p>当前对外显示名称</p>
                  </div>
                </div>
                <label class="platform-name-editor">
                  <span>改为</span>
                  <input
                    v-model="platformDrafts[platform.id]"
                    type="text"
                    :maxlength="MAX_PLATFORM_NAME_LENGTH"
                    :disabled="platformBusy"
                    :aria-label="`修改${currentPlatformName(platform)}的显示名称`"
                    autocomplete="off"
                    spellcheck="false"
                    placeholder="输入显示名称"
                    @input="platformErrors[platform.id] = ''"
                    @blur="savePlatformName(platform)"
                    @keydown.enter.prevent="savePlatformName(platform)"
                  />
                </label>
                <p v-if="platformErrors[platform.id]" class="platform-name-error" role="alert">
                  {{ platformErrors[platform.id] }}
                </p>
              </article>
            </div>

            <p class="platform-settings-footnote">
              按 Enter 或移开输入框后自动保存；一键默认恢复预设别名，一键原名恢复各平台原始名称。
            </p>
          </section>
        </div>

        <div v-else-if="activeTab === 'lyrics'" class="settings-panel-body">
          <section class="lyrics-settings" aria-label="歌词设置" :aria-busy="settings.saving">
            <header class="lyrics-settings-heading">
              <div class="settings-row-copy">
                <strong>歌词显示与转换</strong>
                <p>控制播放详情和后台状态栏中的歌词显示方式，设置会立即应用。</p>
                <p v-if="!settings.desktopAvailable" class="settings-row-status">
                  浏览器调试模式不会保存设置。
                </p>
                <p v-else-if="settings.saving" class="settings-row-status" role="status">
                  正在保存歌词设置…
                </p>
                <p v-else-if="settings.error" class="settings-row-status settings-row-status--error" role="alert">
                  {{ settings.error }}
                </p>
              </div>
            </header>

            <div class="lyrics-setting-cards">
              <article
                v-for="card in lyricSettingCards"
                :key="card.key"
                class="lyrics-setting-card"
                :class="{ 'lyrics-setting-card--group': card.options.length > 1 }"
              >
                <header v-if="card.heading" class="lyrics-setting-group-heading">
                  <strong>{{ card.heading }}</strong>
                  <p>{{ card.description }}</p>
                </header>
                <div
                  v-for="option in card.options"
                  :key="option.key"
                  class="lyrics-setting-item"
                >
                  <div class="lyrics-setting-copy">
                    <div class="lyrics-setting-label">
                      <strong>{{ option.label }}</strong>
                      <button
                        v-if="option.help"
                        type="button"
                        class="lyrics-setting-help"
                        :aria-label="`${option.label}的说明`"
                        @mousedown.prevent
                      >
                        <DesktopIcon name="help" />
                        <q-tooltip :delay="250" anchor="top middle" self="bottom middle" class="lyrics-setting-tooltip">
                          {{ option.help }}
                        </q-tooltip>
                      </button>
                    </div>
                    <p>{{ option.description }}</p>
                    <p v-if="option.note" class="lyrics-setting-note">{{ option.note }}</p>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    class="settings-switch"
                    :class="{ 'settings-switch--active': settings.lyrics[option.key] }"
                    :aria-checked="settings.lyrics[option.key]"
                    :aria-label="option.label"
                    :disabled="lyricBusy"
                    @mousedown.prevent
                    @click="toggleLyricSetting(option)"
                  >
                    <span class="settings-switch-thumb" aria-hidden="true"></span>
                  </button>
                </div>
              </article>
            </div>
          </section>
        </div>

        <div v-else class="settings-placeholder">
          <span class="settings-placeholder-mark"><DesktopIcon :name="currentTab.icon" /></span>
          <strong>{{ currentTab.label }}</strong>
          <p>此分类的界面将在这里展开。</p>
        </div>
      </section>
    </div>
  </main>
</template>

<style scoped>
.settings-page {
  display: flex;
  min-height: 0;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  overflow: hidden;
  padding: 24px;
}
.settings-layout {
  display: grid;
  min-height: 0;
  flex: 1;
  grid-template-columns: 208px minmax(0, 1fr);
  gap: 16px;
  align-items: stretch;
}
.settings-tabs {
  min-height: 0;
  height: 100%;
  overflow-y: auto;
  padding: 11px;
  border: 1px solid var(--line);
  border-radius: 11px;
  background: rgba(255, 255, 255, .03);
  box-shadow: 0 8px 24px rgba(0, 0, 0, .09);
  scrollbar-width: thin;
}
.settings-tabs-label {
  display: block;
  padding: 5px 11px 10px;
  color: #777783;
  font-size: 10px;
  letter-spacing: .08em;
}
.settings-tab {
  display: flex;
  width: 100%;
  min-height: 42px;
  align-items: center;
  gap: 9px;
  padding: 0 11px;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: #a9a9b3;
  font-size: 12px;
  text-align: left;
  cursor: pointer;
}
.settings-tab + .settings-tab { margin-top: 3px; }
.settings-tab:hover { background: rgba(255, 255, 255, .055); color: var(--text); }
.settings-tab--active,
.settings-tab--active:hover {
  background: rgba(250, 59, 85, .15);
  color: #fff;
  box-shadow: inset 2px 0 var(--red);
}
.settings-tab-icon {
  display: grid;
  width: 20px;
  place-items: center;
  color: currentColor;
}
.settings-tab-icon .desktop-icon { width: 16px; height: 16px; }
.settings-panel {
  display: flex;
  min-width: 0;
  min-height: 0;
  flex-direction: column;
  overflow-y: auto;
  padding: 0 4px;
  outline: 0;
  scrollbar-width: thin;
}
.settings-panel-body { padding: 0 1px 26px; }
.settings-group {
  display: grid;
  max-width: 780px;
  gap: 12px;
}
.settings-row {
  display: flex;
  min-height: 78px;
  align-items: center;
  justify-content: space-between;
  gap: 28px;
  padding: 15px 17px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: rgba(255, 255, 255, .025);
}
.settings-group > .settings-row { max-width: 780px; }
.settings-row-copy { min-width: 0; }
.settings-row-copy strong {
  display: block;
  color: var(--text);
  font-size: 13px;
  font-weight: 580;
}
.settings-row-copy p {
  margin: 5px 0 0;
  color: var(--muted);
  font-size: 11px;
  line-height: 1.5;
}
.settings-row-copy .settings-row-status {
  color: #8eb7f0;
  font-size: 10px;
}
.settings-row-copy .settings-row-status--error {
  color: #ff9caa;
}
.settings-select {
  position: relative;
  display: inline-flex;
  min-width: 168px;
  flex: 0 0 auto;
  align-items: center;
}
.settings-select select {
  width: 100%;
  height: 36px;
  padding: 0 36px 0 12px;
  border: 1px solid rgba(255, 255, 255, .12);
  border-radius: 7px;
  outline: 0;
  appearance: none;
  background: rgba(255, 255, 255, .055);
  color: var(--text);
  font-size: 12px;
  cursor: pointer;
}
.settings-select select:hover { border-color: rgba(255, 255, 255, .2); background: rgba(255, 255, 255, .08); }
.settings-select select:focus-visible { border-color: rgba(250, 59, 85, .65); box-shadow: 0 0 0 2px rgba(250, 59, 85, .12); }
.settings-select select:disabled { cursor: not-allowed; opacity: .55; }
.settings-select option { background: #22232b; color: var(--text); }
.settings-select .desktop-icon {
  position: absolute;
  right: 11px;
  width: 14px;
  height: 14px;
  color: var(--muted);
  pointer-events: none;
}
.platform-settings {
  max-width: 780px;
  padding: 17px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: rgba(255, 255, 255, .025);
}
.platform-settings-heading {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 28px;
}
.platform-settings-copy { min-width: 0; flex: 1; }
.platform-settings-copy strong { font-size: 14px; }
.platform-settings-actions {
  display: flex;
  flex: 0 0 auto;
  flex-wrap: wrap;
  gap: 8px;
}
.platform-reset-button {
  min-height: 34px;
  padding: 0 13px;
  border: 1px solid rgba(255, 255, 255, .13);
  border-radius: 7px;
  background: rgba(255, 255, 255, .045);
  color: #d4d4dc;
  font-size: 11px;
  cursor: pointer;
}
.platform-reset-button:hover:not(:disabled) {
  border-color: rgba(255, 255, 255, .23);
  background: rgba(255, 255, 255, .08);
  color: var(--text);
}
.platform-reset-button--default {
  border-color: rgba(250, 59, 85, .3);
  background: rgba(250, 59, 85, .11);
  color: #ffc3cb;
}
.platform-reset-button--default:hover:not(:disabled) {
  border-color: rgba(250, 59, 85, .48);
  background: rgba(250, 59, 85, .17);
}
.platform-reset-button:disabled { cursor: not-allowed; opacity: .5; }
.platform-name-list {
  margin-top: 14px;
  border-top: 1px solid var(--line);
}
.platform-name-row {
  display: grid;
  min-height: 68px;
  grid-template-columns: minmax(0, 1fr) minmax(240px, 320px);
  align-items: center;
  gap: 16px;
  padding: 13px 0;
}
.platform-name-row + .platform-name-row {
  border-top: 1px solid var(--line);
}
.platform-name-row--error {
  background: rgba(250, 59, 85, .035);
}
.platform-name-copy {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 11px;
}
.platform-name-copy > div { min-width: 0; }
.platform-name-mark {
  display: grid;
  width: 34px;
  height: 34px;
  flex: 0 0 34px;
  place-items: center;
  border: 1px solid rgba(255, 255, 255, .09);
  border-radius: 9px;
  background: rgba(255, 255, 255, .035);
  color: #a3a3ae;
}
.platform-name-mark .desktop-icon { width: 16px; height: 16px; }
.platform-name-copy strong {
  display: block;
  overflow: hidden;
  color: var(--text);
  font-size: 13px;
  font-weight: 590;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.platform-name-copy p {
  margin: 3px 0 0;
  color: var(--muted);
  font-size: 10px;
}
.platform-name-editor {
  display: grid;
  min-width: 0;
  grid-template-columns: auto minmax(0, 1fr);
  align-items: center;
  gap: 9px;
}
.platform-name-editor > span {
  color: #7f7f8a;
  font-size: 10px;
  white-space: nowrap;
}
.platform-name-editor input {
  width: 100%;
  height: 36px;
  min-width: 0;
  padding: 0 11px;
  border: 1px solid rgba(255, 255, 255, .12);
  border-radius: 7px;
  outline: 0;
  background: rgba(255, 255, 255, .055);
  color: var(--text);
  font: inherit;
  font-size: 12px;
}
.platform-name-editor input::placeholder { color: #686874; }
.platform-name-editor input:hover:not(:disabled) {
  border-color: rgba(255, 255, 255, .2);
  background: rgba(255, 255, 255, .075);
}
.platform-name-editor input:focus-visible {
  border-color: rgba(250, 59, 85, .65);
  box-shadow: 0 0 0 2px rgba(250, 59, 85, .12);
}
.platform-name-editor input:disabled { cursor: not-allowed; opacity: .55; }
.platform-name-error {
  grid-column: 1 / -1;
  margin: -5px 0 0;
  color: #ff9caa;
  font-size: 10px;
  line-height: 1.45;
}
.platform-settings-footnote {
  margin: 12px 0 0;
  color: #777783;
  font-size: 10px;
  line-height: 1.55;
}
.lyrics-settings {
  max-width: 780px;
}
.lyrics-settings-heading {
  padding: 0 2px 13px;
}
.lyrics-settings-heading strong { font-size: 14px; }
.lyrics-setting-cards {
  display: grid;
  gap: 10px;
}
.lyrics-setting-card {
  padding: 15px 17px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: rgba(255, 255, 255, .025);
}
.lyrics-setting-group-heading {
  padding-bottom: 11px;
  border-bottom: 1px solid var(--line);
}
.lyrics-setting-group-heading strong {
  display: block;
  color: var(--text);
  font-size: 13px;
  font-weight: 580;
}
.lyrics-setting-group-heading p {
  margin: 4px 0 0;
  color: var(--muted);
  font-size: 11px;
  line-height: 1.5;
}
.lyrics-setting-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 28px;
}
.lyrics-setting-group-heading + .lyrics-setting-item {
  padding-top: 13px;
}
.lyrics-setting-item + .lyrics-setting-item {
  border-top: 1px solid var(--line);
  padding-top: 13px;
}
.lyrics-setting-copy {
  min-width: 0;
}
.lyrics-setting-copy strong {
  display: block;
  color: var(--text);
  font-size: 13px;
  font-weight: 580;
}
.lyrics-setting-label {
  display: flex;
  align-items: center;
  gap: 6px;
}
.lyrics-setting-help {
  display: grid;
  width: 18px;
  height: 18px;
  flex: 0 0 18px;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: #777783;
  cursor: help;
}
.lyrics-setting-help:hover,
.lyrics-setting-help:focus-visible {
  background: rgba(255, 255, 255, .08);
  color: #c9c9d2;
  outline: none;
}
.lyrics-setting-help .desktop-icon {
  width: 14px;
  height: 14px;
  stroke-width: 1.8;
}
:global(.lyrics-setting-tooltip) {
  max-width: 260px;
  font-size: 11px;
  line-height: 1.5;
}
.lyrics-setting-copy p {
  margin: 4px 0 0;
  color: var(--muted);
  font-size: 11px;
  line-height: 1.5;
}
.lyrics-setting-copy .lyrics-setting-note {
  color: #777783;
  font-size: 10px;
}
.settings-switch {
  position: relative;
  width: 40px;
  height: 23px;
  flex: 0 0 40px;
  padding: 0;
  border: 1px solid rgba(255, 255, 255, .14);
  border-radius: 999px;
  background: rgba(255, 255, 255, .08);
  cursor: pointer;
  transition: border-color 160ms ease, background 160ms ease;
}
.settings-switch:hover:not(:disabled) {
  border-color: rgba(255, 255, 255, .26);
  background: rgba(255, 255, 255, .13);
}
.settings-switch:focus-visible {
  outline: 2px solid rgba(250, 59, 85, .55);
  outline-offset: 2px;
}
.settings-switch--active {
  border-color: rgba(250, 59, 85, .7);
  background: var(--red);
}
.settings-switch--active:hover:not(:disabled) {
  border-color: rgba(255, 110, 128, .9);
  background: #ff4b62;
}
.settings-switch:disabled {
  cursor: not-allowed;
  opacity: .5;
}
.settings-switch-thumb {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 17px;
  height: 17px;
  border-radius: 50%;
  background: #f3f3f6;
  box-shadow: 0 1px 3px rgba(0, 0, 0, .35);
  transition: transform 160ms ease;
}
.settings-switch--active .settings-switch-thumb {
  transform: translateX(17px);
}
.settings-placeholder {
  display: flex;
  min-height: 280px;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  padding: 30px;
  color: var(--muted);
  text-align: center;
}
.settings-placeholder-mark {
  display: grid;
  width: 52px;
  height: 52px;
  place-items: center;
  margin-bottom: 2px;
  border: 1px solid var(--line);
  border-radius: 50%;
  color: #777783;
}
.settings-placeholder-mark .desktop-icon { width: 22px; height: 22px; }
.settings-placeholder strong {
  color: #d5d5dc;
  font-size: 14px;
  font-weight: 580;
}
.settings-placeholder p {
  margin: 0;
  color: #777783;
  font-size: 11px;
}
@media (max-width: 760px) {
  .settings-page { padding: 22px 16px 26px; }
  .settings-page { overflow: auto; }
  .settings-layout { display: flex; min-height: auto; flex-direction: column; }
  .settings-tabs {
    display: flex;
    width: 100%;
    height: auto;
    flex: 0 0 auto;
    overflow-x: auto;
    overflow-y: hidden;
    padding: 7px;
  }
  .settings-tabs-label { display: none; }
  .settings-tab {
    width: auto;
    min-width: max-content;
    min-height: 36px;
    padding: 0 12px;
  }
  .settings-tab + .settings-tab { margin-top: 0; margin-left: 3px; }
  .settings-tab--active,
  .settings-tab--active:hover { box-shadow: inset 0 -2px var(--red); }
  .settings-panel { overflow: visible; padding: 0; }
  .settings-panel-body { padding: 0 0 18px; }
  .platform-settings-heading { flex-direction: column; gap: 13px; }
  .platform-settings-actions { width: 100%; }
  .platform-reset-button { flex: 1; }
  .lyrics-setting-card { padding: 14px 15px; }
}
@media (max-width: 540px) {
  .settings-row { align-items: flex-start; flex-direction: column; gap: 13px; }
  .settings-select { width: 100%; }
  .platform-name-row {
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
  }
  .platform-name-error { grid-column: 1; margin-top: -2px; }
  .lyrics-setting-item { align-items: flex-start; }
}
</style>
