<script setup>
import { computed, onMounted, ref } from "vue";
import { openMusicSourceRepository } from "../../../logic/musicSourceService";
import { useMusicSources } from "../../../logic/musicSourceStore";
import SettingsIcon from "./SettingsIcon.vue";

const emit = defineEmits(["open", "notify"]);
const {
  sources, loading, loaded, error, mutating, desktopAvailable,
  loadMusicSources, importSourceFromFile, setSourceEnabled,
} = useMusicSources();
const fileInput = ref(null);
const enabledCount = computed(() => sources.value.filter(source => source.enabled).length);
const empty = computed(() => loaded.value && !error.value && !sources.value.length);
const disabled = computed(() => !desktopAvailable || loading.value || mutating.value || Boolean(error.value));

onMounted(() => {
  if (!loaded.value && !loading.value && !error.value) void loadMusicSources().catch(() => {});
});

function retryLoad() {
  void loadMusicSources({ force: true }).catch(() => {});
}

async function openRepository() {
  try {
    await openMusicSourceRepository();
  } catch (cause) {
    emit("notify", String(cause?.message || cause || "无法打开默认浏览器"), "error");
  }
}

async function importFile(event) {
  const file = event.target.files?.[0];
  event.target.value = "";
  if (!file || disabled.value) return;
  try {
    const saved = await importSourceFromFile(file);
    emit("notify", `已导入「${saved.name}」`);
  } catch (cause) {
    emit("notify", String(cause?.message || cause || "音乐源导入失败"), "error");
  }
}

async function toggle(source) {
  try {
    await setSourceEnabled(source, !source.enabled);
  } catch (cause) {
    emit("notify", String(cause?.message || cause || "音乐源状态更新失败"), "error");
  }
}

function summary(source) {
  const author = source.author || (source.origin === "url" ? "链接导入" : "本地文件");
  return source.version ? `${author} · v${source.version.replace(/^v/i, "")}` : author;
}
</script>

<template>
  <section class="source-panel" :class="{ empty }" aria-label="音乐源管理">
    <div v-if="!loaded && !error" class="source-state" role="status">
      <q-spinner-dots color="primary" size="30px" />正在读取音乐源…
    </div>
    <div v-else-if="error" class="source-state" role="alert">
      <p class="pref-error">{{ error }}</p>
      <button class="pref-action" type="button" :disabled="loading" @click="retryLoad">重新读取</button>
    </div>
    <template v-else>
      <div class="source-import">
        <div v-if="empty" class="welcome">
          <SettingsIcon class="welcome-icon" name="sources" />
          <h2>添加音乐源</h2>
          <p class="pref-note">导入并启用音乐源后，即可获取歌曲播放地址。</p>
        </div>
        <div class="import-buttons">
          <button type="button" class="pref-action primary" :disabled="disabled" @click="emit('open')">
            <SettingsIcon name="link" />链接导入
          </button>
          <button type="button" class="pref-action" :disabled="disabled" @click="fileInput.click()">
            <SettingsIcon name="file" />本地文件
          </button>
          <input ref="fileInput" hidden type="file" accept=".js,application/javascript,text/javascript" @change="importFile" />
        </div>
        <p v-if="!desktopAvailable" class="pref-note">请在 StrMusic 应用中导入音乐源</p>
        <p v-else class="pref-note">仅导入可信的 LX Music 脚本（.js，最大 9 MB）</p>
      </div>
      <div class="source-library">
        <div class="library-heading">
          <span v-if="!empty" aria-live="polite">已启用 {{ enabledCount }} / {{ sources.length }}</span>
          <button type="button" class="repository" title="在浏览器中打开 GitHub 音乐源仓库" @click="openRepository">
            浏览音乐源 <SettingsIcon name="external" />
          </button>
        </div>
        <div v-if="!empty" class="pref-group">
          <article v-for="source in sources" :key="source.id" class="source-row" :class="{ enabled: source.enabled }">
            <button type="button" class="source-name" :disabled="disabled" aria-haspopup="dialog"
              :title="source.name" @click="emit('open', source)">
              <span class="origin"><SettingsIcon :name="source.origin === 'url' ? 'link' : 'file'" /></span>
              <span class="pref-copy">
                <span class="pref-name">{{ source.name }}</span>
                <span class="pref-note">{{ summary(source) }}</span>
              </span>
            </button>
            <span v-if="source.description" class="pref-note description">{{ source.description }}</span>
            <button type="button" class="source-toggle" role="switch" :aria-checked="source.enabled"
              :aria-label="`${source.enabled ? '停用' : '启用'} ${source.name}`" :disabled="disabled" @click="toggle(source)">
              <span class="pref-track" aria-hidden="true"></span>
            </button>
            <button type="button" class="source-more" :aria-label="`管理 ${source.name}`" aria-haspopup="dialog"
              title="管理音乐源" :disabled="disabled" @click="emit('open', source)">
              <SettingsIcon name="more" />
            </button>
          </article>
        </div>
        <p v-if="sources.length && !enabledCount" class="pref-note">开启右侧开关，让音乐源参与播放解析。</p>
        <p v-else-if="enabledCount > 1" class="pref-note">多个音乐源同时解析，优先播放最先返回的可用音频。</p>
      </div>
    </template>
  </section>
</template>

<style scoped>
.source-panel { container-type: inline-size; }
.source-state, .welcome {
  display: grid;
  justify-items: center;
  gap: 8px;
  text-align: center;
}
.source-state { padding: 12vh 0; color: var(--pref-detail); }
.source-import { display: grid; gap: 10px; }
.import-buttons { display: flex; gap: 10px; }
.import-buttons svg { width: 18px; height: 18px; }
.source-import > .pref-note { margin-inline: 3px; }
.empty { padding-top: clamp(32px, 12dvh, 128px); text-align: center; }
.empty .source-import { justify-items: center; }
.welcome { margin-bottom: 15px; }
.welcome-icon {
  width: 68px;
  height: 68px;
  padding: 15px;
  margin-bottom: 8px;
  color: #ff7086;
  background: #ff526b15;
  border-radius: 21px;
  stroke-width: 1.6;
}
.welcome h2 { margin: 0; font-size: 21px; line-height: 1.4; font-weight: 620; letter-spacing: 0; }
.empty .import-buttons { width: min(100%, 306px); }
.empty .pref-action, .is-mobile .import-buttons .pref-action { flex: 1; padding-inline: 5px; }
.library-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  min-height: 44px;
  margin: 14px 4px 2px;
  color: var(--pref-detail);
  font-size: 14px;
  font-variant-numeric: tabular-nums;
}
.empty .library-heading { justify-content: center; }
button.repository {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 0;
  min-height: 44px;
  border: 0;
  background: transparent;
  color: #ff8597;
  font-size: 14px;
}
.repository svg { width: 16px; height: 16px; }
.source-row {
  position: relative;
  display: flex;
  align-items: center;
  padding: 0 6px 0 var(--pref-gutter);
}
.source-row + .source-row::before {
  content: "";
  position: absolute;
  inset: 0 var(--pref-gutter) auto calc(var(--pref-gutter) + 50px);
  height: 1px;
  background: var(--pref-line);
}
.source-row button {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 44px;
  padding: 0;
  border: 0;
  background: transparent;
}
.source-row .source-name {
  flex: 1;
  min-width: 0;
  min-height: 74px;
  gap: 12px;
  padding-right: 8px;
  justify-content: flex-start;
  text-align: left;
}
.origin {
  display: grid;
  flex: none;
  place-items: center;
  width: 38px;
  height: 38px;
  border-radius: 12px;
  color: var(--pref-detail);
  background: var(--pref-fill);
}
.enabled .origin { background: #ff526b16; color: #ff8295; }
.pref-copy > span, .description { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.description { display: none; }
.source-toggle { flex: 0 0 54px; }
.source-row .source-more { flex: 0 0 44px; color: var(--pref-detail); border-radius: 50%; }
.source-more svg { stroke-width: 3.1; }
.source-row .source-more:active { background: var(--pref-fill); }
@media (hover: hover) {
  button.repository:hover, .source-row .source-more:hover { color: white; }
  .source-row .source-more:hover { background: var(--pref-fill); }
  .source-name:hover .pref-name { color: #ff8597; }
}
@container (min-width: 660px) {
  .description { display: block; width: 38%; margin-right: 24px; }
}
@container (max-width: 360px) {
  .source-row { padding-inline: 12px 1px; }
  .source-row .source-name { gap: 9px; }
  .source-row + .source-row::before { left: 55px; }
  .origin { width: 34px; height: 34px; }
  .source-import > .pref-note { margin-inline: 0; font-size: 12px; }
}
@media (orientation: landscape) and (max-height: 540px) {
  .is-mobile .source-panel { display: flex; flex-wrap: wrap; align-items: flex-start; gap: 18px; }
  .is-mobile .source-state { flex: 1; }
  .is-mobile .source-import { flex: 1 0 max(210px, 35%); }
  .is-mobile .source-library { flex: 1 0 280px; min-width: 0; }
  .is-mobile .library-heading { margin-top: -9px; }
  .is-mobile .source-row .source-name { min-height: 63px; }
  .is-mobile .description { display: none; }
  .is-mobile .empty { display: block; padding-top: 0; }
  .is-mobile .empty .source-import { gap: 6px; }
  .is-mobile .empty .library-heading { margin-top: 0; }
  .welcome { gap: 4px; margin-bottom: 5px; }
  .welcome-icon { display: none; }
}
</style>
