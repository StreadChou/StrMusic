<script setup>
import { computed, nextTick, onMounted, ref, watch } from "vue";
import { useMusicSources } from "../../../logic/musicSourceStore";
import { platformDefinitions } from "../../../logic/platformRegistry";
import { DEFAULT_MEDIA_DEVICE_ID } from "../../../logic/settingsService";
import { settingsSections } from "../../../logic/routes";
import { sync } from "../../../logic/syncStore";
import { loadAppVersion, update } from "../../../logic/updateStore";
import AppUpdatePanel from "../../shared/AppUpdatePanel.vue";
import LibrarySyncPanel from "../../shared/LibrarySyncPanel.vue";
import AudioPreferences from "../../shared/settings/AudioPreferences.vue";
import LyricPreferences from "../../shared/settings/LyricPreferences.vue";
import LocalPreferences from "../../shared/settings/LocalPreferences.vue";
import PlatformNames from "../../shared/settings/PlatformNames.vue";
import QualityOrder from "../../shared/settings/QualityOrder.vue";
import SettingsIcon from "../../shared/settings/SettingsIcon.vue";
import { languages, qualities, usePreferences } from "../../shared/settings/preferences";
import "../../shared/settings/preferences.css";
import MobileIcon from "../components/MobileIcon.vue";
import MobileMusicSourcesPanel from "../components/MobileMusicSourcesPanel.vue";

const props = defineProps({ section: { type: String, default: "" } });
const emit = defineEmits(["back", "open-section"]);
const { settings, disabled, failure, save } = usePreferences();
const { sources, loadMusicSources } = useMusicSources();
const scroll = ref(null);
const syncPanel = ref(null);
const sourcesPanel = ref(null);
const heading = ref(null);
let menuScroll = 0;
const quality = computed(() => qualities[settings.playback.qualityPriority[0]]);
const waveform = [9, 17, 29, 15, 22, 38, 25, 16, 37, 56, 32, 20, 29, 52, 73, 46, 28, 41, 67, 52, 35, 18, 30, 51, 36, 22, 31, 17, 10];
const groups = [
  { title: "听歌偏好", items: ["playback", "lyrics"] },
  { title: "音乐库", items: ["sources", "platforms", "sync"] },
  { title: "通用", items: ["language", "update"] },
];
const titles = Object.fromEntries(settingsSections.map(item => [item.id, item.label]));
const syncState = computed(() => {
  if (sync.review) return "待确认";
  if (sync.busy) return "处理中…";
  if (sync.error) return "需要处理";
  if (!sync.sources.length) return "未配置";
  if (sync.sources.some(source => source.automatic && source.connected)) return "自动同步";
  return sync.sources.some(source => source.connected) ? "手动同步" : "待授权";
});
const summaries = computed(() => {
  const lyrics = settings.lyrics;
  const lyricModes = [lyrics.showTranslation && "翻译", lyrics.showRomanization && "罗马音", lyrics.karaoke && "逐字"].filter(Boolean);
  const custom = platformDefinitions.some(item => settings.platformNames[item.id] !== item.defaultName);
  const enabled = sources.value.filter(item => item.enabled).length;
  return {
    playback: settings.playback.mediaDeviceId === DEFAULT_MEDIA_DEVICE_ID ? "系统默认输出" : "指定设备",
    lyrics: lyricModes.join(" · ") || "原文",
    sources: enabled ? `已启用 ${enabled} 个` : sources.value.length ? "未启用" : "未添加",
    platforms: custom ? "已修改" : "默认",
    sync: syncState.value,
    language: languages.find(item => item.value === settings.locale)?.label,
    update: update.release?.available ? "有新版本" : update.current && `v${update.current}`,
  };
});

function backWithinSection() {
  return sourcesPanel.value?.goBack() ?? syncPanel.value?.goBack() ?? false;
}
defineExpose({ backWithinSection });

watch(() => props.section, async (section, previous) => {
  if (!previous) menuScroll = scroll.value.scrollTop;
  await nextTick();
  scroll.value.scrollTop = section ? 0 : menuScroll;
  const target = section ? heading.value : scroll.value.querySelector(`[data-item="${previous}"]`);
  target?.focus({ preventScroll: true });
});

onMounted(() => {
  void loadAppVersion();
  void loadMusicSources().catch(() => {});
});
</script>

<template>
  <main ref="scroll" class="mobile-page-scroll preferences is-mobile" data-rapid-taps aria-label="系统设置">
    <div class="mobile-page-body">
      <header class="m-topbar pref-header">
        <button type="button" class="back" aria-label="返回" @click="backWithinSection() || emit('back')"><MobileIcon name="back" /></button>
        <h1 ref="heading" tabindex="-1">{{ syncPanel?.stepTitle || titles[section] || '系统设置' }}</h1>
        <span v-if="settings.saving" class="pref-note" role="status">正在保存…</span>
      </header>
      <div :key="section" class="pref-body">
        <p v-if="failure" class="pref-error" role="alert">{{ failure }}</p>
        <div v-if="!section" class="pref-stack menu">
          <button class="quality" data-item="quality" type="button" @click="emit('open-section', 'quality')">
            <span class="quality-copy">
              <span>音质优先级</span>
              <strong>{{ quality.label }}</strong>
              <small>{{ quality.format }}</small>
            </span>
            <span class="waveform" aria-hidden="true">
              <i v-for="(height, i) in waveform" :key="i" :style="{ height: `${height}px` }"></i>
            </span>
            <MobileIcon name="forward" />
          </button>
          <section v-for="group in groups" :key="group.title">
            <h2 class="pref-heading">{{ group.title }}</h2>
            <div class="pref-group">
              <button v-for="id in group.items" :key="id" :data-item="id" type="button" class="pref-row menu-item" @click="emit('open-section', id)">
                <span class="glyph"><SettingsIcon :name="id" /></span>
                <span class="pref-name">{{ titles[id] }}</span>
                <span class="summary" :class="{ attention: (id === 'sync' && (sync.review || sync.error)) || (id === 'update' && update.release?.available) }">{{ summaries[id] }}</span>
                <MobileIcon name="forward" />
              </button>
            </div>
          </section>
          <LocalPreferences />
        </div>
        <QualityOrder v-else-if="section === 'quality'" compact />
        <AudioPreferences v-else-if="section === 'playback'" />
        <LyricPreferences v-else-if="section === 'lyrics'" compact />
        <MobileMusicSourcesPanel v-else-if="section === 'sources'" ref="sourcesPanel" />
        <PlatformNames v-else-if="section === 'platforms'" />
        <LibrarySyncPanel v-else-if="section === 'sync'" ref="syncPanel" compact @step="scroll.scrollTop = 0" />
        <AppUpdatePanel v-else-if="section === 'update'" compact />
        <div v-else-if="section === 'language'" class="pref-group" role="group" aria-label="界面语言">
          <button v-for="item in languages" :key="item.value" :lang="item.value" type="button" class="pref-row language"
            :disabled="disabled" :aria-pressed="settings.locale === item.value" @click="save(() => settings.setLocale(item.value))">
            {{ item.label }}<SettingsIcon v-if="settings.locale === item.value" name="check" />
          </button>
        </div>
        <p v-if="!settings.desktopAvailable && !['sources', 'sync', 'update'].includes(section)" class="pref-note preview-note">浏览器预览模式，请在应用中修改设置</p>
      </div>
    </div>
  </main>
</template>

<style scoped>
.preferences {
  touch-action: pan-x pan-y;
  background: linear-gradient(180deg, #130f16, #0b0c11 300px);
  scroll-padding: calc(var(--m-safe-top) + 68px) 0 calc(var(--m-dock-clearance) + 12px);
}
.pref-header {
  min-height: calc(var(--m-safe-top) + 62px);
  padding: calc(var(--m-safe-top) + 9px) 19px 9px 7px;
  gap: 6px;
  background: #130f16;
}
.back {
  display: grid;
  place-items: center;
  width: 44px;
  height: 44px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
}
.back:active { background: var(--pref-fill); }
.back .mobile-icon { width: 24px; height: 24px; }
.pref-header h1 {
  flex: 1;
  margin: 0;
  outline: none;
  font-size: 20px;
  font-weight: 650;
  line-height: 1.3;
  letter-spacing: 0;
}
.pref-body { padding: 12px 16px 0; }
.pref-stack.menu { gap: 21px; }
.quality {
  display: flex;
  width: 100%;
  min-height: 106px;
  padding: 15px 15px 15px 20px;
  justify-content: space-between;
  align-items: center;
  gap: 13px;
  border-radius: 18px;
  border: 1px solid rgba(255, 133, 154, .17);
  background: radial-gradient(ellipse at 70% 45%, #9032455c, transparent 57%), linear-gradient(112deg, #421c2b, #2a1723 65%, #251b2b);
  text-align: left;
}
.quality:active { filter: brightness(1.14); }
.quality-copy { display: grid; gap: 2px; flex: none; }
.quality-copy > span { color: #ffb0be; font-size: 13px; font-weight: 520; }
.quality-copy strong { font-size: 23px; font-weight: 650; letter-spacing: 0; line-height: 1.4; }
.quality-copy small { font-size: 13px; color: #dfc3cf; }
.waveform {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex: 0 1 45%;
  mask-image: linear-gradient(to right, transparent, black 30% 72%, transparent);
}
.waveform i {
  width: 2.1%;
  border-radius: 6px;
  background: linear-gradient(to bottom, #ff91a6, #ff5172 57%, #b8416a);
}
.quality .mobile-icon { flex: none; width: 17px; color: #ecadbb; }
.menu-item.pref-row { min-height: 60px; gap: 12px; padding: 10px 14px; }
.menu-item.pref-row + .pref-row::before { left: 58px; }
.menu-item .pref-name { flex: none; }
.menu-item .mobile-icon { flex: none; margin-left: -5px; width: 16px; color: #82838f; }
.glyph {
  display: grid;
  place-items: center;
  flex: none;
  width: 32px;
  height: 32px;
  border-radius: 10px;
  color: var(--glyph-color, #ff8597);
  background: color-mix(in srgb, currentColor 12%, transparent);
}
[data-item="lyrics"] { --glyph-color: #bc9afc; }
[data-item="sources"] { --glyph-color: #7bafff; }
[data-item="platforms"] { --glyph-color: #f8be78; }
[data-item="sync"] { --glyph-color: #70d5c4; }
[data-item="language"] { --glyph-color: #8dacf7; }
[data-item="update"] { --glyph-color: #a2c9dd; }
.summary {
  margin-left: auto;
  white-space: nowrap;
  text-overflow: ellipsis;
  overflow: hidden;
  font-size: 13px;
  color: #a5a6b3;
}
.summary.attention, .language[aria-pressed="true"] { color: #ff8196; }
.language.pref-row { min-height: 58px; }
.pref-note.preview-note { margin-top: 22px; text-align: center; font-size: 12px; color: var(--m-muted); }
@media (max-width: 359px) {
  .pref-body { padding-inline: 12px; }
  .menu-item.pref-row { gap: 9px; padding-inline: 11px; }
  .menu-item.pref-row + .pref-row::before { left: 52px; }
}
@media (prefers-reduced-motion: no-preference) {
  .pref-body { animation: preferences-in 160ms ease-out; }
  @keyframes preferences-in {
    from { opacity: .35; transform: translateY(4px); }
  }
}
</style>
