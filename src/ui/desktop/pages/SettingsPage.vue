<script setup>
import { computed, nextTick, ref, watch } from "vue";
import { settingsSections } from "../../../logic/routes";
import { sync } from "../../../logic/syncStore";
import MusicSourcesPanel from "../components/MusicSourcesPanel.vue";
import AppUpdatePanel from "../../shared/AppUpdatePanel.vue";
import LibrarySyncPanel from "../../shared/LibrarySyncPanel.vue";
import AudioPreferences from "../../shared/settings/AudioPreferences.vue";
import LyricPreferences from "../../shared/settings/LyricPreferences.vue";
import LocalPreferences from "../../shared/settings/LocalPreferences.vue";
import PlatformNames from "../../shared/settings/PlatformNames.vue";
import QualityOrder from "../../shared/settings/QualityOrder.vue";
import SettingsIcon from "../../shared/settings/SettingsIcon.vue";
import { languages, usePreferences } from "../../shared/settings/preferences";
import "../../shared/settings/preferences.css";

const { settings, disabled, failure, save } = usePreferences();
const props = defineProps({ section: { type: String, default: "" } });
const emit = defineEmits(["open-section"]);
const tabs = [{ id: "", label: "基本设置" }, ...settingsSections];
const active = computed(() => props.section);
const panel = ref(null);
const buttons = ref([]);

watch(active, () => {
  panel.value.scrollTop = 0;
}, { flush: "post" });

function switchTab(event, index) {
  let target;
  switch (event.key) {
    case "ArrowLeft": target = (index + tabs.length - 1) % tabs.length; break;
    case "ArrowRight": target = (index + 1) % tabs.length; break;
    case "Home": target = 0; break;
    case "End": target = tabs.length - 1; break;
    default: return;
  }
  event.preventDefault();
  emit("open-section", tabs[target].id);
  nextTick(() => buttons.value[target]?.focus());
}
</script>

<template>
  <main class="preferences desktop-settings" aria-label="系统设置">
    <div class="settings-header">
      <header>
        <h1>系统设置</h1>
        <span v-if="!settings.desktopAvailable" class="pref-note">浏览器预览模式，请在应用中修改设置</span>
        <span v-else-if="settings.saving" class="pref-note" role="status">正在保存…</span>
      </header>
      <nav class="tabs" role="tablist" aria-label="设置分类">
        <button v-for="(tab, index) in tabs" :id="`settings-tab-${tab.id}`" :key="tab.id" ref="buttons"
          role="tab" type="button" :aria-selected="active === tab.id" :tabindex="active === tab.id ? 0 : -1"
          aria-controls="settings-panel" @keydown="switchTab($event, index)" @click="emit('open-section', tab.id)">
          {{ tab.label }}
          <span v-if="tab.id === 'sync' && (sync.review || sync.error)" class="attention" aria-label="需要处理"></span>
        </button>
      </nav>
    </div>
    <div id="settings-panel" ref="panel" class="panel" role="tabpanel" tabindex="0" :aria-labelledby="`settings-tab-${active}`">
      <div class="panel-content">
        <p v-if="failure" class="pref-error" role="alert">{{ failure }}</p>
        <div v-if="!active || active === 'language'" class="pref-stack">
          <section>
            <h2 class="pref-heading">界面</h2>
            <div class="pref-group">
              <label class="pref-row">
                <span class="pref-name">界面语言</span>
                <span class="pref-select">
                  <select class="pref-input" aria-label="界面语言" :value="settings.locale" :disabled="disabled"
                    @change="save(() => settings.setLocale($event.target.value))">
                    <option v-for="language in languages" :key="language.value" :value="language.value" :lang="language.value">{{ language.label }}</option>
                  </select>
                  <SettingsIcon name="down" />
                </span>
              </label>
              <div v-if="!active" class="pref-row window-row">
                <div class="pref-copy">
                  <span class="pref-name">窗口按钮样式</span>
                  <span v-if="settings.windowControlStyleIsDefault" class="pref-note">当前跟随系统</span>
                </div>
                <div class="style-options" role="group" aria-label="窗口按钮样式">
                  <button v-for="style in ['macos', 'windows']" :key="style" type="button" :disabled="disabled"
                    :aria-pressed="settings.windowControlStyle === style" @click="save(() => settings.setWindowControlStyle(style))">
                    <span class="window-demo" :class="style" aria-hidden="true"><i></i><i></i><i></i></span>
                    <span>{{ style === 'macos' ? 'macOS' : 'Windows' }}</span>
                    <SettingsIcon v-if="settings.windowControlStyle === style" name="check" />
                  </button>
                </div>
              </div>
            </div>
          </section>
          <LocalPreferences v-if="!active" />
          <section v-if="!active">
            <h2 class="pref-heading">应用更新</h2>
            <AppUpdatePanel />
          </section>
        </div>
        <AppUpdatePanel v-else-if="active === 'update'" />
        <QualityOrder v-else-if="active === 'quality'" />
        <AudioPreferences v-else-if="active === 'playback'" />
        <LyricPreferences v-else-if="active === 'lyrics'" />
        <MusicSourcesPanel v-else-if="active === 'sources'" />
        <PlatformNames v-else-if="active === 'platforms'" />
        <LibrarySyncPanel v-else-if="active === 'sync'" @step="panel.scrollTop = 0" />
      </div>
    </div>
  </main>
</template>

<style scoped>
.desktop-settings {
  --edge: var(--page-edge);
  display: flex;
  min-height: 0;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  background: linear-gradient(180deg, #0e10172b, #1010166b);
  container-type: inline-size;
}
.settings-header, .panel-content {
  max-width: 960px;
  width: calc(100% - 2 * var(--edge));
  margin: 0 auto;
}
.settings-header header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 8px;
  padding: 24px 0 12px;
}
h1 {
  margin: 0;
  font-size: 28px;
  font-weight: 650;
  line-height: 1.35;
  letter-spacing: -.025em;
}
.tabs {
  display: flex;
  justify-content: space-between;
  border-bottom: 1px solid var(--pref-line);
}
.tabs button {
  position: relative;
  min-height: 48px;
  border: 0;
  padding: 0;
  background: transparent;
  color: var(--pref-detail);
  font-size: 15px;
  font-weight: 520;
  white-space: nowrap;
}
.tabs button:hover, .tabs button[aria-selected="true"] { color: white; }
.tabs button[aria-selected="true"]::after {
  content: "";
  position: absolute;
  inset: auto 0 0;
  height: 3px;
  border-radius: 3px;
  background: var(--pref-accent);
}
.attention { position: absolute; top: 11px; right: -8px; width: 6px; height: 6px; border-radius: 50%; background: var(--pref-accent); }
.panel { min-height: 0; flex: 1; overflow-y: auto; scrollbar-width: thin; }
.panel-content { padding: 26px 0 40px; }
.window-row { flex-wrap: wrap; }
.style-options { display: flex; gap: 12px; }
.style-options button {
  position: relative;
  display: grid;
  align-items: center;
  grid-template-columns: 1fr auto;
  gap: 9px;
  min-width: 135px;
  padding: 9px 10px;
  text-align: left;
  font-size: 13px;
  border: 1px solid var(--pref-line);
  border-radius: 11px;
  color: #d3d2db;
  background-color: rgba(255, 255, 255, .03);
}
.style-options button:enabled:hover { background: var(--pref-fill); }
.style-options button[aria-pressed="true"] { border-color: var(--pref-accent); background-color: #ff526b10; color: white; }
.style-options svg { width: 17px; height: 17px; color: #ff8597; }
.window-demo {
  grid-column: 1/-1;
  display: flex;
  height: 44px;
  width: 100%;
  padding: 8px;
  gap: 5px;
  border-radius: 6px;
  background: linear-gradient(180deg, #555461 22px, #373743 22px);
}
.macos i { width: 7px; height: 7px; border-radius: 50%; background-color: #ff6059; }
.macos i:nth-child(2) { background-color: #ffbd44; }
.macos i:last-child { background-color: #31c74b; }
.windows { justify-content: flex-end; gap: 11px; }
.windows i { width: 7px; height: 7px; }
.windows i:first-child { border-bottom: 1px solid #eee; }
.windows i:nth-child(2) { border: 1px solid #eee; }
.windows i:last-child { background: linear-gradient(45deg, transparent 43%, #eee 43% 55%, transparent 55%), linear-gradient(-45deg, transparent 43%, #eee 43% 55%, transparent 55%); }
@container (max-width: 798px) {
  .tabs { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); column-gap: 8px; }
  .tabs button { min-height: 38px; font-size: 14px; }
  .style-options button { min-width: 112px; }
}
</style>
