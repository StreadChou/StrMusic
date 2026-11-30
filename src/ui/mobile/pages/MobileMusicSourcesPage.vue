<script setup>
import { computed, onMounted, reactive, ref } from "vue";
import {
  musicSourceRepositoryUrl,
  openMusicSourceRepository,
} from "../../../logic/musicSourceService";
import { useMusicSources } from "../../../logic/musicSourceStore";
import MobileIcon from "../components/MobileIcon.vue";
import MobileSheet from "../components/MobileSheet.vue";
import MobileSubHeader from "../components/MobileSubHeader.vue";
import MobileSwitch from "../components/MobileSwitch.vue";
import { showMobileToast } from "../useMobileToast";

const emit = defineEmits(["back"]);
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
const importUrl = ref("");
const importError = ref("");
const editOpen = ref(false);
const editTarget = ref(null);
const editError = ref("");
const editForm = reactive({ name: "", author: "", version: "", homepage: "", description: "" });
const deleteTarget = ref(null);
const deleteOpen = ref(false);

const enabledCount = computed(() => sources.value.filter((source) => source.enabled).length);

function messageOf(cause, fallback) {
  return String(cause?.message || cause || fallback);
}

function notify(message, type = "positive") {
  showMobileToast(message, type === "negative" ? "error" : "neutral");
}

onMounted(() => {
  void loadMusicSources().catch(() => {});
});

async function openRepository() {
  try {
    await openMusicSourceRepository();
  } catch (cause) {
    notify(messageOf(cause, "无法打开默认浏览器"), "negative");
  }
}

function openImport() {
  importUrl.value = "";
  importError.value = "";
  importOpen.value = true;
}

function validateUrl(value, label) {
  let parsed;
  try {
    parsed = new URL(value);
  } catch {
    return `请输入有效的${label}`;
  }
  if (!["http:", "https:"].includes(parsed.protocol) || parsed.username || parsed.password) {
    return `${label}仅支持不含账号信息的 HTTP 或 HTTPS 地址`;
  }
  return "";
}

async function submitImport() {
  importError.value = "";
  const url = importUrl.value.trim();
  if (!url) {
    importError.value = "请输入音乐源 URL";
    return;
  }
  if (url.length > 2048) {
    importError.value = "音乐源 URL 不能超过 2048 个字符";
    return;
  }
  const invalid = validateUrl(url, "音乐源 URL");
  if (invalid) {
    importError.value = invalid;
    return;
  }
  try {
    const saved = await importSourceFromUrl(url);
    importOpen.value = false;
    notify(`已导入「${saved.name}」`);
  } catch (cause) {
    importError.value = messageOf(cause, "音乐源导入失败");
  }
}

function chooseFile() {
  if (mutating.value) return;
  fileInput.value?.click();
}

async function handleFile(event) {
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

function openEdit(source) {
  editTarget.value = source;
  editForm.name = source.name || "";
  editForm.author = source.author || "";
  editForm.version = source.version || "";
  editForm.homepage = source.homepage || "";
  editForm.description = source.description || "";
  editError.value = "";
  editOpen.value = true;
}

async function saveEdit() {
  editError.value = "";
  const name = editForm.name.trim();
  if (!name) {
    editError.value = "音乐源名称不能为空";
    return;
  }
  const homepage = editForm.homepage.trim();
  if (homepage) {
    const invalid = validateUrl(homepage, "主页地址");
    if (invalid) {
      editError.value = invalid;
      return;
    }
  }
  try {
    const saved = await updateSource(editTarget.value, {
      name,
      author: editForm.author,
      version: editForm.version,
      homepage,
      description: editForm.description,
    });
    editOpen.value = false;
    notify(`已更新「${saved.name}」`);
  } catch (cause) {
    editError.value = messageOf(cause, "音乐源保存失败");
  }
}

async function toggleEnabled(source, enabled) {
  try {
    const saved = await setSourceEnabled(source, enabled);
    notify(`已${saved.enabled ? "启用" : "停用"}「${saved.name}」`);
  } catch (cause) {
    notify(messageOf(cause, "音乐源状态更新失败"), "negative");
  }
}

async function move(source, direction) {
  try {
    await moveSource(source, direction);
    notify("音乐源顺序已调整");
  } catch (cause) {
    notify(messageOf(cause, "音乐源排序失败"), "negative");
  }
}

function askDelete(source) {
  deleteTarget.value = source;
  deleteOpen.value = true;
}

async function confirmDelete() {
  if (!deleteTarget.value) return;
  try {
    await removeSource(deleteTarget.value);
    notify(`已删除「${deleteTarget.value.name}」`);
    deleteOpen.value = false;
    deleteTarget.value = null;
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
  <main class="mobile-page-scroll sources-page" aria-label="音乐源设置">
    <div class="mobile-page-body sources-body">
      <MobileSubHeader title="音乐源" kicker="CUSTOM SOURCES" @back="emit('back')">
        <template #actions>
          <button type="button" class="m-icon-button m-icon-button--plain" aria-label="导入音乐源" :disabled="!desktopAvailable || mutating" @click="openImport">
            <MobileIcon name="plus" />
          </button>
        </template>
      </MobileSubHeader>

      <section class="sources-intro">
        <p class="m-eyebrow"><span class="m-live-dot"></span>{{ enabledCount }} 个音乐源已启用</p>
        <h1>给播放器，<br /><span>多一种可能。</span></h1>
        <p class="sources-intro-copy">
          导入 LX Music 格式脚本，用自定义规则解析播放地址。脚本在 Rust 侧的 QuickJS 隔离沙箱中执行。
        </p>
        <div class="sources-actions">
          <button type="button" class="m-primary-button" :disabled="!desktopAvailable || mutating" @click="openImport">
            <MobileIcon name="link" />从 URL 导入
          </button>
          <button type="button" class="m-secondary-button" :disabled="!desktopAvailable || mutating" @click="chooseFile">
            <MobileIcon name="file" />本地文件
          </button>
          <input ref="fileInput" class="sources-file-input" type="file" accept=".js,application/javascript,text/javascript" tabindex="-1" aria-hidden="true" @change="handleFile" />
        </div>
      </section>

      <section class="sources-summary">
        <div><strong>{{ sources.length }}</strong><span>全部音乐源</span></div>
        <div><strong>{{ enabledCount }}</strong><span>已启用</span></div>
        <button type="button" @click="openRepository">
          <MobileIcon name="external" />浏览更多
        </button>
      </section>

      <div v-if="!desktopAvailable" class="sources-banner">
        <MobileIcon name="help" />
        <span>浏览器预览模式不连接本地数据库，请在 Tauri 应用中管理音乐源。</span>
      </div>
      <div v-else class="sources-banner sources-banner--muted">
        <MobileIcon name="source" />
        <span>音乐源已参与手机端播放解析；后台播放、通知栏和系统音频焦点将在后续接入。</span>
      </div>

      <div v-if="loading && !loaded" class="sources-loading">
        <span class="m-spinner"></span>
        <span>正在读取音乐源…</span>
      </div>
      <div v-else-if="error" class="m-state">
        <span class="m-state-mark"><MobileIcon name="source" /></span>
        <strong>音乐源暂时打不开</strong>
        <p>{{ error }}</p>
        <button type="button" class="m-secondary-button" @click="loadMusicSources({ force: true })">重新读取</button>
      </div>
      <section v-else-if="sources.length" class="sources-list" aria-label="已导入音乐源">
        <article
          v-for="(source, index) in sources"
          :key="source.id"
          :class="['source-card', { 'is-disabled': !source.enabled }]"
        >
          <header class="source-card-head">
            <span class="source-order-index">{{ String(index + 1).padStart(2, "0") }}</span>
            <div class="source-title-copy">
              <div>
                <h2>{{ source.name }}</h2>
                <span v-if="source.version">v{{ source.version.replace(/^v/i, "") }}</span>
              </div>
              <p>{{ source.description || "暂无描述" }}</p>
            </div>
            <MobileSwitch
              :model-value="source.enabled"
              :disabled="mutating"
              :label="source.enabled ? `停用 ${source.name}` : `启用 ${source.name}`"
              @update:model-value="toggleEnabled(source, $event)"
            />
          </header>
          <div class="source-meta">
            <span>{{ source.author || "未知作者" }}</span>
            <span>·</span>
            <span>{{ formatBytes(source.scriptBytes) }}</span>
            <span>·</span>
            <span>更新于 {{ formatDate(source.updatedAt) }}</span>
          </div>
          <p class="source-origin" :title="source.origin === 'url' ? source.sourceUrl : source.fileName">
            <MobileIcon :name="source.origin === 'url' ? 'link' : 'file'" />
            <span>{{ source.origin === "url" ? source.sourceUrl : source.fileName }}</span>
          </p>
          <footer class="source-card-actions">
            <button type="button" :disabled="mutating || index === 0" @click="move(source, 'up')">
              <MobileIcon name="up" />上移
            </button>
            <button type="button" :disabled="mutating || index === sources.length - 1" @click="move(source, 'down')">
              <MobileIcon name="down" />下移
            </button>
            <button type="button" :disabled="mutating" @click="openEdit(source)">
              <MobileIcon name="edit" />编辑
            </button>
            <button type="button" class="is-danger" :disabled="mutating" @click="askDelete(source)">
              <MobileIcon name="trash" />删除
            </button>
          </footer>
        </article>
      </section>
      <div v-else class="m-state sources-empty">
        <span class="m-state-mark"><MobileIcon name="source" /></span>
        <strong>还没有音乐源</strong>
        <p>从 URL 或本地 .js 文件导入 LX Music 格式的自定义音乐源。</p>
        <button type="button" class="m-primary-button" :disabled="!desktopAvailable || mutating" @click="openImport">
          导入第一个音乐源
        </button>
      </div>

      <p class="sources-footnote">
        启用后的音源按顺序参与播放解析。脚本必须通过 Rust 侧协议、大小与内容校验。
      </p>
    </div>

    <MobileSheet
      :open="importOpen"
      title="从 URL 导入"
      kicker="IMPORT / SOURCE"
      subtitle="Rust 后端会下载并校验脚本，单文件上限 9 MB。"
      @close="importOpen = false"
    >
      <label class="m-field">
        <span>脚本地址</span>
        <input
          v-model="importUrl"
          class="m-input"
          type="url"
          inputmode="url"
          autocomplete="off"
          spellcheck="false"
          placeholder="https://example.com/custom-source.js"
          :disabled="mutating"
        />
      </label>
      <p class="source-sheet-hint">支持 HTTP/HTTPS，最多跟随 3 次重定向；不会执行未通过校验的脚本。</p>
      <p v-if="importError" class="source-sheet-error" role="alert">{{ importError }}</p>
      <template #footer>
        <button type="button" class="m-secondary-button" :disabled="mutating" @click="importOpen = false">取消</button>
        <button type="button" class="m-primary-button" :disabled="mutating" @click="submitImport">
          {{ mutating ? "正在导入…" : "导入音乐源" }}
        </button>
      </template>
    </MobileSheet>

    <MobileSheet
      :open="editOpen"
      title="编辑音乐源"
      kicker="EDIT / METADATA"
      :subtitle="editTarget?.origin === 'url' ? editTarget?.sourceUrl : editTarget?.fileName"
      @close="editOpen = false"
    >
      <div class="source-edit-form">
        <label class="m-field">
          <span>名称</span>
          <input v-model="editForm.name" class="m-input" maxlength="120" :disabled="mutating" />
        </label>
        <div class="source-edit-grid">
          <label class="m-field">
            <span>作者</span>
            <input v-model="editForm.author" class="m-input" maxlength="200" :disabled="mutating" />
          </label>
          <label class="m-field">
            <span>版本</span>
            <input v-model="editForm.version" class="m-input" maxlength="80" :disabled="mutating" placeholder="1.0.0" />
          </label>
        </div>
        <label class="m-field">
          <span>主页</span>
          <input v-model="editForm.homepage" class="m-input" type="url" maxlength="1000" :disabled="mutating" placeholder="https://example.com/source" />
        </label>
        <label class="m-field">
          <span>描述</span>
          <textarea v-model="editForm.description" class="m-input" maxlength="2000" rows="3" :disabled="mutating"></textarea>
        </label>
      </div>
      <p class="source-sheet-hint">脚本内容不可在此修改，如需替换请重新导入。</p>
      <p v-if="editError" class="source-sheet-error" role="alert">{{ editError }}</p>
      <template #footer>
        <button type="button" class="m-secondary-button" :disabled="mutating" @click="editOpen = false">取消</button>
        <button type="button" class="m-primary-button" :disabled="mutating" @click="saveEdit">
          {{ mutating ? "正在保存…" : "保存" }}
        </button>
      </template>
    </MobileSheet>

    <MobileSheet
      :open="deleteOpen"
      title="删除这个音乐源？"
      kicker="DELETE / SOURCE"
      subtitle="移除后，它将不再参与播放地址解析。"
      compact
      @close="deleteOpen = false"
    >
      <div class="source-delete-card">
        <span><MobileIcon name="source" /></span>
        <div>
          <strong>{{ deleteTarget?.name }}</strong>
          <p>{{ deleteTarget?.author || "未知作者" }} · {{ formatBytes(deleteTarget?.scriptBytes) }}</p>
        </div>
      </div>
      <template #footer>
        <button type="button" class="m-secondary-button" :disabled="mutating" @click="deleteOpen = false">保留</button>
        <button type="button" class="source-delete-button" :disabled="mutating" @click="confirmDelete">
          {{ mutating ? "正在删除…" : "确认删除" }}
        </button>
      </template>
    </MobileSheet>
  </main>
</template>

<style scoped>
.sources-page {
  background:
    radial-gradient(circle at 84% 2%, rgba(255, 77, 99, .08), transparent 27%),
    transparent;
}

.sources-body {
  padding-bottom: calc(32px + var(--m-dock-clearance));
}

.sources-intro {
  padding: 22px 20px 17px;
}

.sources-intro h1 {
  margin: 12px 0 10px;
  color: #f8f6f2;
  font-size: clamp(30px, 8.8vw, 41px);
  font-weight: 700;
  letter-spacing: -.07em;
  line-height: 1.07;
}

.sources-intro h1 span {
  color: #aaa8b1;
  font-weight: 510;
}

.sources-intro-copy {
  max-width: 320px;
  margin: 0;
  color: #7e7f8b;
  font-size: 9px;
  line-height: 1.65;
}

.sources-actions {
  display: flex;
  gap: 8px;
  margin-top: 16px;
}

.sources-actions .m-primary-button,
.sources-actions .m-secondary-button {
  min-height: 39px;
  padding-inline: 14px;
  font-size: 10px;
}

.sources-actions .mobile-icon {
  width: 14px;
  height: 14px;
}

.sources-file-input {
  position: fixed;
  width: 1px;
  height: 1px;
  opacity: 0;
  pointer-events: none;
}

.sources-summary {
  display: flex;
  align-items: center;
  gap: 21px;
  margin: 0 16px;
  padding: 12px 14px;
  border: 1px solid rgba(255, 255, 255, .07);
  border-radius: 15px;
  background: rgba(255, 255, 255, .025);
}

.sources-summary > div {
  display: grid;
  gap: 1px;
}

.sources-summary strong {
  color: #ebe8e3;
  font-family: "Iowan Old Style", serif;
  font-size: 21px;
  font-weight: 400;
  line-height: 1;
}

.sources-summary span {
  color: #63646f;
  font-size: 7px;
}

.sources-summary > button {
  display: inline-flex;
  min-height: 29px;
  align-items: center;
  gap: 5px;
  margin-left: auto;
  padding: 0 9px;
  border: 1px solid rgba(255, 255, 255, .08);
  border-radius: 8px;
  background: rgba(255, 255, 255, .03);
  color: #9697a1;
  font: inherit;
  font-size: 8px;
}

.sources-summary > button .mobile-icon {
  width: 12px;
  height: 12px;
}

.sources-banner {
  display: flex;
  gap: 8px;
  margin: 10px 16px 0;
  padding: 9px 11px;
  border: 1px solid rgba(93, 148, 235, .16);
  border-radius: 11px;
  background: rgba(93, 148, 235, .06);
  color: #9fbae8;
  font-size: 8px;
  line-height: 1.55;
}

.sources-banner--muted {
  border-color: rgba(255, 255, 255, .07);
  background: rgba(255, 255, 255, .025);
  color: #81828d;
}

.sources-banner .mobile-icon {
  width: 13px;
  height: 13px;
  flex: 0 0 13px;
  margin-top: 1px;
}

.sources-list {
  display: grid;
  gap: 10px;
  padding: 16px 16px 0;
}

.source-card {
  padding: 14px;
  border: 1px solid rgba(255, 255, 255, .075);
  border-radius: 18px;
  background:
    radial-gradient(circle at 100% 0, rgba(255, 77, 99, .055), transparent 40%),
    linear-gradient(145deg, rgba(255, 255, 255, .04), rgba(255, 255, 255, .012));
}

.source-card.is-disabled {
  opacity: .65;
}

.source-card-head {
  display: flex;
  align-items: flex-start;
  gap: 10px;
}

.source-order-index {
  display: grid;
  width: 29px;
  height: 29px;
  flex: 0 0 29px;
  place-items: center;
  border: 1px solid rgba(255, 255, 255, .08);
  border-radius: 9px;
  background: rgba(255, 255, 255, .03);
  color: #71727d;
  font-family: "SFMono-Regular", monospace;
  font-size: 8px;
}

.source-title-copy {
  display: grid;
  min-width: 0;
  flex: 1;
  gap: 3px;
}

.source-title-copy > div {
  display: flex;
  align-items: center;
  gap: 6px;
}

.source-title-copy h2 {
  overflow: hidden;
  margin: 0;
  color: #e8e5e0;
  font-size: 13px;
  font-weight: 630;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.source-title-copy > div span {
  flex: 0 0 auto;
  color: #72737e;
  font-family: "SFMono-Regular", monospace;
  font-size: 7px;
}

.source-title-copy p {
  display: -webkit-box;
  overflow: hidden;
  margin: 0;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  color: #777884;
  font-size: 8.5px;
  line-height: 1.5;
}

.source-card-head .mobile-switch {
  margin-top: 2px;
}

.source-meta {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  margin: 10px 0 0 39px;
  color: #60616c;
  font-size: 7.5px;
}

.source-origin {
  display: flex;
  align-items: center;
  gap: 5px;
  margin: 7px 0 0 39px;
  color: #666773;
  font-size: 7.5px;
}

.source-origin .mobile-icon {
  width: 11px;
  height: 11px;
  flex: 0 0 11px;
}

.source-origin span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.source-card-actions {
  display: flex;
  gap: 5px;
  margin-top: 12px;
  padding-top: 10px;
  border-top: 1px solid rgba(255, 255, 255, .055);
}

.source-card-actions button {
  display: inline-flex;
  min-height: 29px;
  flex: 1;
  align-items: center;
  justify-content: center;
  gap: 4px;
  padding: 0 6px;
  border: 1px solid rgba(255, 255, 255, .07);
  border-radius: 8px;
  background: rgba(255, 255, 255, .025);
  color: #8a8b96;
  font: inherit;
  font-size: 7.5px;
}

.source-card-actions button:disabled {
  opacity: .27;
}

.source-card-actions button.is-danger {
  color: #b57b83;
}

.source-card-actions .mobile-icon {
  width: 11px;
  height: 11px;
}

.sources-loading {
  display: flex;
  min-height: 300px;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  color: #797a85;
  font-size: 9px;
}

.sources-empty {
  min-height: 300px;
}

.sources-empty .m-primary-button {
  min-height: 36px;
  margin-top: 3px;
  font-size: 9px;
}

.sources-footnote {
  margin: 21px 24px 0;
  color: #4e4f5a;
  font-size: 8px;
  line-height: 1.6;
  text-align: center;
}

.source-sheet-hint {
  margin: 10px 0 0;
  color: #747580;
  font-size: 9px;
  line-height: 1.6;
}

.source-sheet-error {
  margin: 9px 0 0;
  color: #ff9ca8;
  font-size: 9px;
  line-height: 1.5;
}

.source-edit-form {
  display: grid;
  gap: 12px;
}

.source-edit-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
}

.source-delete-card {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 13px;
  border: 1px solid rgba(255, 255, 255, .07);
  border-radius: 15px;
  background: rgba(255, 255, 255, .025);
}

.source-delete-card > span {
  display: grid;
  width: 42px;
  height: 42px;
  flex: 0 0 42px;
  place-items: center;
  border-radius: 12px;
  background: rgba(255, 77, 99, .09);
  color: #ff98a5;
}

.source-delete-card .mobile-icon {
  width: 18px;
  height: 18px;
}

.source-delete-card strong {
  color: #e5e2dd;
  font-size: 11px;
}

.source-delete-card p {
  margin: 3px 0 0;
  color: #6f707b;
  font-size: 8px;
}

.source-delete-button {
  flex: 1;
  min-height: 42px;
  border: 1px solid rgba(255, 77, 99, .28);
  border-radius: 999px;
  background: rgba(255, 77, 99, .14);
  color: #ffc2c9;
  font: inherit;
  font-size: 11px;
  font-weight: 640;
}
</style>
