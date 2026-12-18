<script setup>
import { computed, onMounted, ref } from "vue";
import {
  musicSourceRepositoryUrl,
  openMusicSourceRepository,
} from "../../../logic/musicSourceService";
import { useMusicSources } from "../../../logic/musicSourceStore";
import DesktopIcon from "../components/DesktopIcon.vue";
import MusicSourceEditDialog from "../components/MusicSourceEditDialog.vue";
import MusicSourceImportDialog from "../components/MusicSourceImportDialog.vue";

const {
  sources,
  loading,
  loaded,
  error,
  mutating,
  desktopAvailable,
  loadMusicSources,
  importSourceFromFile,
  importSourceFromUrl,
  updateSource,
  setSourceEnabled,
  removeSource,
  moveSource,
} = useMusicSources();

const fileInput = ref(null);
const importOpen = ref(false);
const importError = ref("");
const editTarget = ref(null);
const editError = ref("");
const pendingDeleteId = ref(null);
const enabledCount = computed(() => sources.value.filter((source) => source.enabled).length);

function messageOf(cause, fallback) {
  return String(cause?.message || cause || fallback);
}

function notify(message, type = "positive") {
  window.Quasar.Notify.create({
    message,
    type,
    icon: false,
    position: "top-right",
    timeout: type === "negative" ? 4200 : 2500,
    progress: true,
  });
}

onMounted(() => {
  void loadMusicSources().catch(() => {});
});

function retryLoad() {
  void loadMusicSources({ force: true }).catch(() => {});
}

async function openRepository(event) {
  event.preventDefault();
  try {
    await openMusicSourceRepository();
  } catch (cause) {
    notify(messageOf(cause, "无法打开默认浏览器"), "negative");
  }
}

function openImportDialog() {
  importError.value = "";
  importOpen.value = true;
}

function closeImportDialog() {
  importOpen.value = false;
  importError.value = "";
}

async function submitUrlImport(url) {
  importError.value = "";
  try {
    const saved = await importSourceFromUrl(url);
    notify(`已导入「${saved.name}」`);
    importOpen.value = false;
  } catch (cause) {
    importError.value = messageOf(cause, "音乐源导入失败");
  }
}

function chooseLocalFile() {
  if (mutating.value) return;
  fileInput.value?.click();
}

async function handleLocalFile(event) {
  const file = event.target.files?.[0];
  event.target.value = "";
  if (!file) return;
  try {
    const saved = await importSourceFromFile(file);
    notify(`已导入「${saved.name}」`);
  } catch (cause) {
    notify(messageOf(cause, "音乐源导入失败"), "negative");
  }
}

function openEditDialog(source) {
  editError.value = "";
  pendingDeleteId.value = null;
  editTarget.value = source;
}

function closeEditDialog() {
  editTarget.value = null;
  editError.value = "";
}

async function saveEdit(values) {
  editError.value = "";
  try {
    const saved = await updateSource(editTarget.value, values);
    notify(`已更新「${saved.name}」`);
    closeEditDialog();
  } catch (cause) {
    editError.value = messageOf(cause, "音乐源保存失败");
  }
}

async function toggleEnabled(source) {
  pendingDeleteId.value = null;
  try {
    const saved = await setSourceEnabled(source, !source.enabled);
    notify(`已${saved.enabled ? "启用" : "停用"}「${saved.name}」`);
  } catch (cause) {
    notify(messageOf(cause, "音乐源状态更新失败"), "negative");
  }
}

async function move(source, direction) {
  pendingDeleteId.value = null;
  try {
    await moveSource(source, direction);
    notify("音乐源顺序已调整");
  } catch (cause) {
    notify(messageOf(cause, "音乐源排序失败"), "negative");
  }
}

async function requestDelete(source) {
  if (pendingDeleteId.value !== source.id) {
    pendingDeleteId.value = source.id;
    return;
  }
  pendingDeleteId.value = null;
  try {
    await removeSource(source);
    notify(`已删除「${source.name}」`);
  } catch (cause) {
    notify(messageOf(cause, "删除音乐源失败"), "negative");
  }
}

function formatBytes(value) {
  const bytes = Number(value || 0);
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

function formatDate(seconds) {
  if (!seconds) return "—";
  return new Intl.DateTimeFormat("zh-CN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
  }).format(new Date(seconds * 1000));
}
</script>

<template>
  <main class="music-sources-page" aria-label="音乐源设置">
    <header class="sources-heading">
      <div class="sources-heading-copy">
        <span class="sources-kicker">SETTINGS / SOURCES</span>
        <div class="sources-title-line">
          <h1>音乐源设置</h1>
          <p class="sources-discovery-copy">
            找不到音乐源？去
            <a
              :href="musicSourceRepositoryUrl"
              rel="noreferrer"
              title="在默认浏览器中打开"
              @click="openRepository"
            >GitHub</a>
            上看看。
          </p>
        </div>
      </div>
      <div class="sources-heading-actions">
        <button type="button" class="primary" :disabled="!desktopAvailable || mutating" @click="openImportDialog">
          <DesktopIcon name="link" />从 URL 导入
        </button>
        <button type="button" :disabled="!desktopAvailable || mutating" @click="chooseLocalFile">
          <DesktopIcon name="file" />导入本地文件
        </button>
        <input ref="fileInput" class="sources-file-input" type="file" accept=".js,application/javascript,text/javascript" tabindex="-1" aria-hidden="true" @change="handleLocalFile" />
      </div>
    </header>

    <section class="sources-summary" aria-label="音乐源概览">
      <span><strong>{{ sources.length }}</strong> 个音乐源</span>
      <span><i class="sources-status-dot"></i><strong>{{ enabledCount }}</strong> 个已启用</span>
      <span class="sources-order-tip">多个音乐源同时解析，优先播放最先返回的可用音源。</span>
    </section>

    <p v-if="!desktopAvailable" class="sources-banner sources-banner-info">
      浏览器调试模式不连接本地数据库，请在 Tauri 桌面应用中管理音乐源。
    </p>

    <div v-if="loading && !loaded" class="sources-state" role="status">
      <q-spinner-dots color="primary" size="30px" />
      <span>正在读取音乐源…</span>
    </div>
    <div v-else-if="error" class="sources-state sources-state-error" role="alert">
      <span>{{ error }}</span>
      <button type="button" @click="retryLoad">重试</button>
    </div>
    <section v-else-if="sources.length" class="sources-list" aria-label="已导入的音乐源">
      <article v-for="(source, index) in sources" :key="source.id" class="source-card" :class="{ 'source-card--disabled': !source.enabled }">
        <div class="source-order">
          <span>{{ String(index + 1).padStart(2, "0") }}</span>
          <div>
            <button
              type="button"
              aria-label="上移音乐源"
              title="上移"
              :disabled="mutating || index === 0"
              @click="move(source, 'up')"
            ><DesktopIcon name="up" /></button>
            <button
              type="button"
              aria-label="下移音乐源"
              title="下移"
              :disabled="mutating || index === sources.length - 1"
              @click="move(source, 'down')"
            ><DesktopIcon name="down" /></button>
          </div>
        </div>

        <div class="source-main">
          <div class="source-title-row">
            <h2>{{ source.name }}</h2>
            <span v-if="source.version" class="source-version">v{{ source.version.replace(/^v/i, "") }}</span>
            <span class="source-state" :class="{ enabled: source.enabled }">{{ source.enabled ? "已启用" : "已停用" }}</span>
          </div>
          <p class="source-description">{{ source.description || "暂无描述" }}</p>
          <div class="source-meta">
            <span>{{ source.author || "未知作者" }}</span>
            <span class="source-origin" :title="source.origin === 'url' ? source.sourceUrl : source.fileName">
              <DesktopIcon :name="source.origin === 'url' ? 'link' : 'file'" />
              {{ source.origin === "url" ? source.sourceUrl : source.fileName }}
            </span>
            <span>{{ formatBytes(source.scriptBytes) }}</span>
            <span>更新于 {{ formatDate(source.updatedAt) }}</span>
          </div>
        </div>

        <div class="source-actions">
          <button
            type="button"
            class="source-switch"
            role="switch"
            :aria-checked="source.enabled"
            :aria-label="source.enabled ? `停用 ${source.name}` : `启用 ${source.name}`"
            :disabled="mutating"
            @click="toggleEnabled(source)"
          ><span></span><em>{{ source.enabled ? "启用" : "停用" }}</em></button>
          <button type="button" class="source-action" :disabled="mutating" @click="openEditDialog(source)">
            <DesktopIcon name="edit" />编辑
          </button>
          <button
            type="button"
            class="source-action delete"
            :class="{ confirming: pendingDeleteId === source.id }"
            :disabled="mutating"
            @click="requestDelete(source)"
          >{{ pendingDeleteId === source.id ? "确认删除" : "删除" }}</button>
        </div>
      </article>
    </section>
    <div v-else class="sources-state sources-empty">
      <div class="sources-empty-mark"><DesktopIcon name="source" /></div>
      <strong>还没有音乐源</strong>
      <span>从 URL 或本地 .js 文件导入 LX Music 格式的自定义源脚本。</span>
    </div>

    <MusicSourceImportDialog
      :open="importOpen"
      :busy="mutating"
      :error="importError"
      @close="closeImportDialog"
      @submit="submitUrlImport"
    />
    <MusicSourceEditDialog
      :open="Boolean(editTarget)"
      :source="editTarget"
      :busy="mutating"
      :error="editError"
      @close="closeEditDialog"
      @save="saveEdit"
    />
  </main>
</template>

<style scoped>
.music-sources-page {
  display: flex;
  min-height: 0;
  flex: 1;
  flex-direction: column;
  overflow: auto;
  padding: 28px clamp(20px, 4vw, 46px) 32px;
}
.sources-heading {
  display: flex;
  flex-shrink: 0;
  align-items: flex-end;
  justify-content: space-between;
  gap: 26px;
  margin-bottom: 18px;
  padding-bottom: 15px;
  border-bottom: 1px solid var(--line);
}
.sources-heading-copy {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 5px;
}
.sources-kicker {
  color: #8c8c98;
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 9px;
  letter-spacing: .18em;
}
.sources-title-line {
  display: flex;
  min-width: 0;
  align-items: baseline;
  flex-wrap: wrap;
  gap: 8px 20px;
}
.sources-title-line h1 {
  margin: 0;
  font-size: clamp(23px, 3vw, 31px);
  font-weight: 660;
  letter-spacing: -.035em;
  line-height: 1.2;
}
.sources-discovery-copy {
  display: block;
  min-width: 0;
  max-width: 660px;
  margin: 0;
  color: var(--muted);
  font-size: 12px;
  line-height: 1.65;
}
.sources-discovery-copy a {
  color: #ff9aaa;
  text-decoration: underline;
  text-decoration-color: rgba(255, 154, 170, .45);
  text-underline-offset: 3px;
  cursor: pointer;
}
.sources-discovery-copy a:hover { color: #ffc0c8; text-decoration-color: currentColor; }
.sources-heading-actions { display: flex; flex: 0 0 auto; gap: 9px; }
.sources-heading-actions button {
  display: inline-flex;
  min-height: 34px;
  align-items: center;
  gap: 7px;
  padding: 0 13px;
  border: 1px solid rgba(255, 255, 255, .13);
  border-radius: 8px;
  background: rgba(255, 255, 255, .055);
  color: var(--text);
  font-size: 12px;
  cursor: pointer;
}
.sources-heading-actions button:hover:not(:disabled) { background: rgba(255, 255, 255, .1); }
.sources-heading-actions button.primary { border-color: transparent; background: var(--red); }
.sources-heading-actions button.primary:hover:not(:disabled) { background: #ff4d65; }
.sources-heading-actions button:disabled { cursor: not-allowed; opacity: .45; }
.sources-heading-actions .desktop-icon { width: 15px; height: 15px; }
.sources-file-input { position: fixed; width: 1px; height: 1px; opacity: 0; pointer-events: none; }
.sources-summary {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  gap: 20px;
  margin-bottom: 15px;
  padding: 11px 14px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: rgba(255, 255, 255, .025);
  color: var(--muted);
  font-size: 11px;
}
.sources-summary strong { color: var(--text); font-size: 12px; }
.sources-status-dot { display: inline-block; width: 6px; height: 6px; margin-right: 7px; border-radius: 50%; background: #47ce7a; box-shadow: 0 0 8px rgba(71, 206, 122, .55); }
.sources-order-tip { margin-left: auto; }
.sources-banner {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  margin-bottom: 12px;
  padding: 10px 13px;
  border: 1px solid var(--line);
  border-radius: 8px;
  font-size: 12px;
}
.sources-banner-info { background: rgba(90, 150, 255, .08); border-color: rgba(90, 150, 255, .22); color: #b8d1ff; }
.sources-list { display: grid; flex-shrink: 0; gap: 10px; }
.source-card {
  display: grid;
  grid-template-columns: 54px minmax(0, 1fr) auto;
  gap: 16px;
  align-items: center;
  padding: 15px 16px;
  border: 1px solid var(--line);
  border-radius: 11px;
  background: rgba(255, 255, 255, .035);
  box-shadow: 0 8px 24px rgba(0, 0, 0, .09);
  transition: border-color .18s ease, background .18s ease;
}
.source-card:hover { border-color: rgba(255, 255, 255, .14); background: rgba(255, 255, 255, .05); }
.source-card--disabled { opacity: .68; }
.source-order { display: grid; align-self: stretch; justify-items: center; gap: 7px; padding-right: 12px; border-right: 1px solid var(--line); }
.source-order > span { color: #777783; font-family: "SFMono-Regular", monospace; font-size: 11px; }
.source-order > div { display: grid; gap: 4px; }
.source-order button {
  display: grid;
  width: 24px;
  height: 22px;
  place-items: center;
  padding: 0;
  border: 1px solid rgba(255, 255, 255, .09);
  border-radius: 5px;
  background: rgba(255, 255, 255, .035);
  color: var(--muted);
  cursor: pointer;
}
.source-order button:hover:not(:disabled) { border-color: rgba(250, 59, 85, .5); color: var(--text); }
.source-order button:disabled { cursor: default; opacity: .25; }
.source-order .desktop-icon { width: 14px; height: 14px; }
.source-main { min-width: 0; }
.source-title-row { display: flex; min-width: 0; align-items: center; gap: 8px; }
.source-title-row h2 { min-width: 0; margin: 0; overflow: hidden; color: var(--text); font-size: 15px; font-weight: 650; text-overflow: ellipsis; white-space: nowrap; }
.source-version { flex: 0 0 auto; color: #9b9ba6; font-family: "SFMono-Regular", monospace; font-size: 10px; }
.source-state { flex: 0 0 auto; padding: 2px 7px; border-radius: 999px; background: rgba(255, 255, 255, .07); color: #94949f; font-size: 9px; }
.source-state.enabled { background: rgba(71, 206, 122, .12); color: #8fe1ad; }
.source-description { margin: 6px 0 7px; overflow: hidden; color: #b2b2bc; font-size: 12px; line-height: 1.45; text-overflow: ellipsis; white-space: nowrap; }
.source-meta { display: flex; min-width: 0; align-items: center; gap: 13px; color: #7f7f8b; font-size: 10px; }
.source-meta > span { flex: 0 0 auto; }
.source-meta .source-origin { display: flex; min-width: 0; align-items: center; gap: 4px; overflow: hidden; flex: 1 1 auto; text-overflow: ellipsis; white-space: nowrap; }
.source-origin .desktop-icon { width: 11px; height: 11px; flex: 0 0 auto; }
.source-actions { display: flex; align-items: center; gap: 7px; }
.source-switch {
  display: inline-flex;
  height: 30px;
  align-items: center;
  gap: 6px;
  padding: 0 9px 0 5px;
  border: 1px solid rgba(255, 255, 255, .1);
  border-radius: 999px;
  background: rgba(255, 255, 255, .04);
  color: #9898a3;
  cursor: pointer;
}
.source-switch span { position: relative; width: 26px; height: 16px; border-radius: 999px; background: #50515d; transition: background .18s ease; }
.source-switch span::after { position: absolute; top: 2px; left: 2px; width: 12px; height: 12px; border-radius: 50%; background: #d9d9df; content: ""; transition: transform .18s ease; }
.source-switch[aria-checked="true"] { border-color: rgba(71, 206, 122, .3); color: #a8e8c0; }
.source-switch[aria-checked="true"] span { background: #35b96a; }
.source-switch[aria-checked="true"] span::after { transform: translateX(10px); background: #fff; }
.source-switch em { font-size: 10px; font-style: normal; white-space: nowrap; }
.source-switch:disabled, .source-action:disabled { cursor: not-allowed; opacity: .5; }
.source-action {
  display: inline-flex;
  height: 30px;
  align-items: center;
  gap: 5px;
  padding: 0 9px;
  border: 1px solid rgba(255, 255, 255, .1);
  border-radius: 6px;
  background: rgba(255, 255, 255, .04);
  color: #aaaab4;
  font-size: 10px;
  cursor: pointer;
}
.source-action:hover:not(:disabled) { background: rgba(255, 255, 255, .08); color: var(--text); }
.source-action .desktop-icon { width: 13px; height: 13px; }
.source-action.delete { color: #b9848b; }
.source-action.delete:hover:not(:disabled), .source-action.delete.confirming { border-color: rgba(250, 59, 85, .35); background: rgba(250, 59, 85, .12); color: #ffafb9; }
.sources-state { display: flex; flex: 1; min-height: 260px; flex-direction: column; align-items: center; justify-content: center; gap: 12px; color: var(--muted); font-size: 12px; text-align: center; }
.sources-state-error button { padding: 6px 12px; border: 1px solid rgba(255, 255, 255, .14); border-radius: 6px; background: rgba(255, 255, 255, .05); color: var(--text); cursor: pointer; }
.sources-empty-mark { display: grid; width: 54px; height: 54px; place-items: center; border: 1px solid var(--line); border-radius: 50%; color: #777783; }
.sources-empty-mark .desktop-icon { width: 23px; height: 23px; }
.sources-empty strong { color: var(--text); font-size: 14px; font-weight: 560; }
.sources-empty span { max-width: 440px; line-height: 1.6; }
@media (max-width: 900px) {
  .sources-heading { align-items: flex-start; flex-direction: column; gap: 12px; }
  .sources-title-line { gap: 4px 14px; }
  .source-card { grid-template-columns: 46px minmax(0, 1fr); }
  .source-actions { grid-column: 2; justify-content: flex-start; flex-wrap: wrap; }
  .source-order { grid-row: 1 / span 2; }
  .sources-order-tip { display: none; }
}
@media (max-width: 620px) {
  .music-sources-page { padding: 22px 16px 26px; }
  .sources-heading-actions { width: 100%; }
  .sources-heading-actions button { flex: 1; justify-content: center; }
  .sources-summary { flex-wrap: wrap; gap: 9px 16px; }
  .source-card { grid-template-columns: minmax(0, 1fr); gap: 11px; padding: 14px; }
  .source-order { display: flex; grid-row: auto; align-items: center; justify-content: space-between; padding: 0 0 9px; border-right: 0; border-bottom: 1px solid var(--line); }
  .source-order > div { display: flex; }
  .source-actions { grid-column: auto; }
  .source-meta { flex-wrap: wrap; gap: 6px 12px; }
  .source-meta .source-origin { order: 5; flex-basis: 100%; }
}
</style>
