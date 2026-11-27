<script setup>
import { computed, ref } from "vue";
import { useSettingsStore } from "../../../logic/settingsStore";
import DesktopIcon from "../components/DesktopIcon.vue";

const activeTab = ref("basic");
const settings = useSettingsStore();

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

const currentTab = computed(() => tabs.find((tab) => tab.id === activeTab.value) || tabs[0]);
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
          </div>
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
  max-width: 780px;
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
}
@media (max-width: 540px) {
  .settings-row { align-items: flex-start; flex-direction: column; gap: 13px; }
  .settings-select { width: 100%; }
}
</style>
