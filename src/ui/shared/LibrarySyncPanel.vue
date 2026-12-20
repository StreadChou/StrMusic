<script setup>
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import WebdavDirectoryPicker from "./WebdavDirectoryPicker.vue";
import SyncConfigTransfer from "./SyncConfigTransfer.vue";
import SettingsIcon from "./settings/SettingsIcon.vue";
import {
  browseWebdavDirectory, closeHistory, configure, confirmSync, newSyncForm, openSyncGuide,
  providers, restoreBackup, runSync, sync, webdavLocation,
} from "../../logic/syncStore";

const props = defineProps({ compact: Boolean });
const emit = defineEmits(["step"]);
const subpage = ref(null);
const adding = ref(false);
const transfer = ref(null);
const form = ref(null);
const backButton = ref(null);
const providerButtons = ref([]);
const provider = computed(() => providers[form.value?.config.kind]);
const directory = ref(null);
const addingWebdav = computed(() => form.value?.action === "add" && provider.value.kind === "webdav");
const needsDirectory = computed(() => addingWebdav.value && !form.value.config.folder);
watch(() => [form.value?.config.endpoint, form.value?.config.account, form.value?.credentials.secret], () => {
  if (addingWebdav.value) {
    form.value.config.folder = "";
    form.value.createFolder = false;
  }
});
const confirm = ref(null);
const review = computed(() => sync.review);
const showTools = computed(() => !review.value && !form.value && !sync.history && !confirm.value && !transfer.value);
const selectedName = computed(() => sync.sources.find(source => source.id === (review.value?.id || sync.history?.id))?.config.label);
const stepTitle = computed(() => {
  if (review.value) return review.value.restore ? "恢复云端版本" : "确认同步";
  if (sync.history) return "云端历史";
  if (confirm.value) return confirm.value.action === "restore" ? "恢复本地备份" : "移除同步源";
  if (transfer.value || directory.value) return subpage.value?.title;
  if (form.value) return form.value.action === "add" ? `添加 ${provider.value.name}` : "更新授权";
  if (adding.value) return "添加同步源";
  return "";
});
watch(stepTitle, () => emit("step"), { flush: "post" });
watch(() => sync.error, error => {
  if (error) emit("step");
}, { flush: "post" });

function goBack() {
  if (sync.busy || review.value) return false;
  if (sync.history) closeHistory();
  else if (confirm.value) confirm.value = null;
  else if (subpage.value) subpage.value.goBack();
  else if (form.value) void leaveForm(true);
  else if (adding.value) adding.value = false;
  else return false;
  return true;
}

defineExpose({ stepTitle, goBack });
onBeforeUnmount(() => {
  closeHistory();
  sync.transferring = false;
  sync.configuring = false;
});

function setTransfer(mode) {
  transfer.value = mode;
  sync.transferring = Boolean(mode);
  sync.error = "";
  if (mode) sync.message = "";
}

async function edit(action, kind, source) {
  const entry = newSyncForm(kind, props.compact ? "我的手机" : "我的电脑");
  if (source) {
    Object.assign(entry, { action, id: source.id, config: source.config });
  }
  sync.configuring = true;
  form.value = entry;
  adding.value = false;
  sync.error = "";
  sync.message = "";
  await nextTick();
  backButton.value?.focus({ preventScroll: true });
  backButton.value?.scrollIntoView({ block: "nearest" });
}

async function leaveForm(reselect = false) {
  if (sync.busy || !form.value) return;
  const { action, config: { kind } } = form.value;
  adding.value = reselect && action === "add";
  form.value = null;
  sync.configuring = false;
  sync.error = "";
  if (adding.value) {
    await nextTick();
    providerButtons.value.find(button => button.dataset.kind === kind)?.focus();
  }
}

async function chooseDirectory() {
  if (sync.busy) return;
  const current = form.value;
  let path = current.config.folder || "/";
  if (current.createFolder) path = path.slice(0, path.lastIndexOf("/")) || "/";
  const listing = await browseWebdavDirectory(current, path);
  if (listing && current === form.value) directory.value = listing;
}

async function finishDirectory(selection) {
  if (selection) {
    form.value.config.folder = selection.folder;
    form.value.createFolder = selection.createFolder;
  }
  directory.value = null;
  sync.error = "";
  await nextTick();
  backButton.value?.focus({ preventScroll: true });
  backButton.value?.scrollIntoView({ block: "nearest" });
}

async function save() {
  if (sync.busy) return;
  if (needsDirectory.value) return chooseDirectory();
  const { action, id, config, credentials, createFolder } = form.value;
  const request = { action, credentials: { ...credentials } };
  if (action === "add") {
    request.config = { ...config };
    if (addingWebdav.value) request.createFolder = createFolder;
  } else request.id = id;
  if (await configure(request)) {
    sync.configuring = false;
    form.value = null;
  }
}

function summary(item) {
  const parts = [
    `喜欢 ${item.liked} 首`, `自建 ${item.playlists} 个（${item.tracks - item.liked} 首）`,
    `收藏 ${item.favorites} 个`, `音乐源 ${item.musicSources || 0} 个`,
  ];
  if (item.mobileSettings) parts.push("手机设置");
  if (item.desktopSettings) parts.push("桌面设置");
  return parts.join(" · ");
}
function date(seconds) {
  return new Date(seconds * 1000).toLocaleString("zh-CN", { hour12: false });
}
async function applyConfirmation() {
  const { action, id } = confirm.value;
  if (action === "restore") await restoreBackup(id);
  else await configure({ action, id });
  confirm.value = null;
}
</script>

<template>
  <section class="sync-panel" :class="{ compact }" aria-label="数据同步" :aria-busy="sync.busy" @keydown.esc="goBack">
    <header v-if="showTools && !adding" class="sync-head">
      <h2 class="pref-heading">同步源</h2>
      <button type="button" class="guide" @click="openSyncGuide">配置指南 <SettingsIcon name="external" /></button>
    </header>
    <p v-if="!sync.available" class="notice">浏览器仅供预览，请在 StrMusic 应用内连接同步源。</p>
    <p v-if="sync.busy || sync.message" class="notice" role="status">{{ sync.busy ? "正在处理，请稍候…" : sync.message }}</p>
    <p v-if="sync.error" class="notice error" role="alert">{{ sync.error }}</p>

    <fieldset v-if="review" class="sync-card" :disabled="sync.busy">
      <strong>{{ selectedName }} · {{ review.restore ? "恢复云端版本" : "确认同步" }}</strong>
      <p>{{ review.reason }}</p>
      <div v-if="review.scripts?.length" class="notice">
        <strong>请确认这些音乐源的来源</strong>
        <p v-for="script in review.scripts" :key="script">{{ script }}</p>
        <p>采用云端音乐源后，播放器会运行已启用的脚本，并从开启自动更新的链接下载新版。</p>
      </div>
      <div class="versions">
        <div><b>本机</b><p>{{ summary(review.local) }}</p></div>
        <div><b>云端 · {{ review.remote.device }}</b><p>{{ summary(review.remote.summary) }}</p><p>{{ date(review.remote.createdAt) }}</p></div>
      </div>
      <template v-if="review.mergeable">
        <label class="line"><input v-model="review.mode" type="radio" value="merge" />合并两端数据</label>
        <label class="line"><input v-model="review.mode" type="radio" value="local" />以本地为准，更新云端</label>
        <label class="line"><input v-model="review.mode" type="radio" value="remote" />以云端为准，替换本地</label>
        <template v-if="review.mode === 'merge'">
          <div v-for="(item, index) in review.conflicts" :key="index" class="conflict">
            <b>{{ item.label }}</b>
            <label class="line"><input v-model="review.answers[index]" type="radio" value="local" />本地 · {{ item.local || '空' }}</label>
            <label class="line"><input v-model="review.answers[index]" type="radio" value="remote" />云端 · {{ item.remote || '空' }}</label>
          </div>
        </template>
      </template>
      <div class="actions">
        <button @click="sync.review = null">稍后处理</button>
        <button class="accent" :disabled="review.mode === 'merge' && review.answers.includes('')" @click="confirmSync">
          {{ review.restore ? "确认恢复" : "确认同步" }}
        </button>
      </div>
    </fieldset>
    <fieldset v-else-if="sync.history" class="sync-card" :disabled="sync.busy">
      <div class="split"><strong>{{ selectedName }} · 云端历史</strong><button v-if="!compact" @click="closeHistory">返回</button></div>
      <p v-if="sync.history.skipped" class="notice error">已跳过 {{ sync.history.skipped }} 条损坏的版本记录。</p>
      <p v-if="!sync.history.revisions.length">当前没有可恢复的云端版本。</p>
      <div v-for="entry in sync.history.revisions" :key="entry.id" class="split entry">
        <div>{{ entry.device }} · {{ date(entry.createdAt) }}<p>{{ summary(entry.summary) }}</p></div>
        <button @click="runSync(sync.history.id, { restore: entry.id })">恢复</button>
      </div>
    </fieldset>
    <fieldset v-else-if="confirm" class="sync-card" :disabled="sync.busy">
      <strong>{{ confirm.action === 'restore' ? '恢复本地备份？' : `移除「${confirm.label}」？` }}</strong>
      <p v-if="confirm.action === 'restore'">将恢复备份中的音乐库、音乐源及参与同步的本机设置。恢复前会备份当前数据并暂停自动同步。</p>
      <p v-else>将删除本机的连接配置、凭据和同步基准。云端存档仍保留。</p>
      <div class="actions"><button @click="confirm = null">取消</button><button class="accent" @click="applyConfirmation">确认</button></div>
    </fieldset>
    <SyncConfigTransfer v-else-if="transfer" ref="subpage" :mode="transfer" :compact="compact" @close="setTransfer(null)" />
    <WebdavDirectoryPicker v-else-if="directory" ref="subpage" :compact="compact" :initial="directory" :connection="form" @close="finishDirectory" />
    <form v-else-if="form" @submit.prevent="save" @keydown.esc.stop.prevent="leaveForm(true)">
      <fieldset class="sync-card" :disabled="sync.busy">
        <div v-if="!compact" class="split">
          <strong>{{ form.action === 'add' ? `添加 · ${provider.name}` : `更新授权 · ${form.config.label}` }}</strong>
          <button ref="backButton" type="button" class="form-back" @click="leaveForm(true)">
            <span aria-hidden="true">‹</span>{{ form.action === 'add' ? '返回选择' : '返回' }}
          </button>
        </div>
        <strong v-else-if="form.action !== 'add'">{{ form.config.label }}</strong>
        <template v-if="form.action === 'add'">
          <div class="versions">
            <label>同步源名称<input v-model.trim="form.config.label" required maxlength="40" /></label>
            <label>本机名称<input v-model.trim="form.config.device" required maxlength="40" /></label>
          </div>
          <p>{{ provider.hint }}</p>
          <label>{{ addingWebdav ? 'WebDAV 地址' : 'Endpoint' }}
            <input v-model.trim="form.config.endpoint" required type="url" placeholder="https://" autocapitalize="off" />
          </label>
          <template v-if="provider.kind === 's3'">
            <div class="versions">
              <label>存储桶<input v-model.trim="form.config.bucket" required /></label>
              <label>区域<input v-model.trim="form.config.region" required /></label>
            </div>
            <label class="line"><input v-model="form.config.pathStyle" type="checkbox" />路径式访问（适用于 MinIO 等服务）</label>
            <label>对象前缀<input v-model.trim="form.config.folder" autocapitalize="off" /></label>
          </template>
          <label>{{ provider.account }}<input v-model.trim="form.config.account" required maxlength="256" autocomplete="off" autocapitalize="off" /></label>
        </template>
        <label>{{ provider.secret }}<input v-model="form.credentials.secret" type="password" required autocomplete="off" /></label>
        <div v-if="addingWebdav && !needsDirectory" class="split location">
          <div>
            <b>{{ form.createFolder ? '保存时将新建文件夹' : '使用已有目录' }}</b>
            <p>{{ webdavLocation(form.config) }}</p>
          </div>
          <button type="button" @click="chooseDirectory">更改目录</button>
        </div>
        <p>授权凭据会保存在本机。首个同步源保存后会自动同步。</p>
        <div class="actions">
          <button type="button" @click="leaveForm()">取消</button>
          <button class="accent" :disabled="!sync.available" type="submit">
            {{ needsDirectory ? '连接并选择目录' : '保存' }}
          </button>
        </div>
      </fieldset>
    </form>
    <div v-else-if="adding" class="sync-card">
      <div class="split">
        <strong>选择协议</strong>
        <button v-if="!compact" type="button" @click="goBack">返回</button>
      </div>
      <div class="providers">
        <button v-for="item in providers" :key="item.kind" type="button" ref="providerButtons" :data-kind="item.kind" :disabled="sync.busy" @click="edit('add', item.kind)">
          <span>{{ item.name }}<small>{{ item.kind === 'webdav' ? 'OpenList 等 WebDAV 服务' : 'S3、OSS 等兼容存储' }}</small></span>
          <span aria-hidden="true">›</span>
        </button>
      </div>
    </div>
    <template v-else>
      <div v-if="!sync.sources.length" class="sync-card empty">
        <SettingsIcon name="sync" />
        <strong>在多台设备上同步音乐库</strong>
        <p>使用 WebDAV 或 S3 同步音乐库、音乐源和同类设备的设置。</p>
        <button type="button" class="accent add" :disabled="sync.busy" @click="adding = true"><SettingsIcon name="plus" />添加同步源</button>
      </div>
      <fieldset v-for="source in sync.sources" :key="source.id" class="sync-card source" :disabled="sync.busy">
        <div class="split">
          <div>
            <strong>{{ source.config.label }}</strong>
            <p>{{ providers[source.config.kind].name }} · {{ source.config.device }}</p>
          </div>
          <button v-if="source.connected" class="accent" @click="runSync(source.id)">立即同步</button>
          <button v-else class="accent" @click="edit('renew', source.config.kind, source)">更新授权</button>
        </div>
        <div class="source-info">
          <p v-if="source.config.kind === 'webdav'">{{ webdavLocation(source.config) }}</p>
          <p v-else>{{ source.config.bucket }}/{{ source.config.folder }}</p>
          <p>{{ source.syncedAt ? `上次同步 ${date(source.syncedAt)}` : '尚未同步' }}</p>
        </div>
        <p v-if="!source.connected">请补填一次{{ providers[source.config.kind].secret }}，之后会自动连接。</p>
        <label v-else class="line automatic">
          <span>自动同步<small>{{ source.automatic ? '启动时同步，每分钟检查一次' : '同一时间使用一个同步源' }}</small></span>
          <input type="checkbox" role="switch" :checked="source.automatic" @change="configure({ action: 'automatic', id: source.id, enabled: $event.target.checked })" />
        </label>
        <div class="actions">
          <button v-if="source.connected" @click="runSync(source.id, { history: true })">云端历史</button>
          <button v-if="source.connected" @click="edit('renew', source.config.kind, source)">更新授权</button>
          <button class="remove" @click="confirm = { action: 'remove', id: source.id, label: source.config.label }">移除</button>
        </div>
      </fieldset>
      <button v-if="sync.sources.length" type="button" class="add" :disabled="sync.busy" @click="adding = true"><SettingsIcon name="plus" />添加同步源</button>
      <p class="pref-note">音乐源脚本和导入链接会保存到云端，请使用自己的私有目录。</p>
      <div class="config-tools">
        <h2 class="pref-heading">迁移配置</h2>
        <div class="pref-group">
          <button type="button" class="pref-row" :disabled="sync.busy || !sync.available" @click="setTransfer('import')">
            <span>导入配置<small>{{ sync.canScanQr ? '扫描二维码或选择配置文件' : '选择配置文件' }}</small></span><span aria-hidden="true">›</span>
          </button>
          <button v-if="sync.sources.length" type="button" class="pref-row" :disabled="sync.busy || !sync.available" @click="setTransfer('export')">
            <span>导出配置<small>生成二维码或保存配置文件</small></span><span aria-hidden="true">›</span>
          </button>
        </div>
      </div>
      <details v-if="sync.backups.length" class="sync-card">
        <summary>本地恢复记录（{{ sync.backups.length }}）</summary>
        <div v-for="entry in sync.backups" :key="entry.id" class="split entry">
          <div>{{ date(entry.savedAt) }}<p>{{ summary(entry.summary) }}</p></div>
          <button :disabled="sync.busy" @click="confirm = { action: 'restore', id: entry.id }">恢复</button>
        </div>
      </details>
    </template>
  </section>
</template>

<style scoped>
.sync-panel {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 14px;
  overflow-wrap: anywhere;
}
.sync-panel > *, .sync-panel :deep(.split > *) { min-width: 0; }
.sync-head, .sync-panel :deep(.split), .sync-panel :deep(.actions), .sync-panel :deep(.line) {
  display: flex;
  align-items: center;
  gap: 10px;
}
.sync-head, .sync-panel :deep(.split) { justify-content: space-between; }
.sync-panel .sync-head .pref-heading { margin-bottom: 0; }
.sync-panel :deep(strong) { font-size: 16px; font-weight: 610; }
.sync-panel :deep(p), .sync-panel :deep(small) {
  display: block;
  margin: 4px 0 0;
  font-size: 13px;
  color: var(--pref-detail);
  line-height: 1.55;
}
.sync-panel .notice { color: #dadbe3; margin: 0; }
.sync-panel :deep(.error), .sync-card button.remove { color: #ff96a5; user-select: text; }
.sync-card {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  min-width: 0;
  gap: 16px;
  padding: var(--pref-gutter);
  border: 1px solid var(--pref-line);
  border-radius: var(--pref-radius);
  margin: 0;
  background: var(--pref-panel);
}
.sync-panel :deep(button:not(.pref-row)) {
  min-height: 38px;
  flex: none;
  border: 1px solid transparent;
  border-radius: 10px;
  padding: 7px 14px;
  font: inherit;
  background-color: var(--pref-fill);
}
.sync-panel :deep(button:hover:enabled) { border-color: #ffffff35; }
.sync-panel :deep(button:disabled) { opacity: .52; cursor: default; }
.sync-panel :deep(button.accent) { background: var(--red); color: white; font-weight: 550; }
.sync-panel button.guide {
  display: flex;
  align-items: center;
  gap: 5px;
  padding: 0 5px;
  background: transparent;
  color: var(--pref-detail);
  font-size: 13px;
}
.guide svg { width: 15px; }
.sync-panel :deep(.form-back), .sync-panel .add { display: inline-flex; align-items: center; justify-content: center; gap: 6px; }
.sync-panel :deep(.form-back span) { font-size: 20px; line-height: 1; }
.location { background: var(--pref-fill); border-radius: 10px; padding: 12px; }
.versions, .providers { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
.providers button { display: flex; align-items: center; justify-content: space-between; gap: 10px; text-align: left; }
.providers button span:last-child, .config-tools button span:last-child { color: var(--pref-detail); font-size: 22px; }
.sync-panel :deep(.actions) { flex-wrap: wrap; justify-content: flex-end; gap: 8px; }
.sync-card :deep(label:not(.line)) { display: grid; min-width: 0; gap: 6px; color: #d8d8e1; }
.sync-card :deep(input:not([type=radio],[type=checkbox])) {
  min-width: 0;
  width: 100%;
  color: white;
  background: #0a0b105c;
  height: 42px;
  padding: 0 12px;
  border: 1px solid #ffffff26;
  border-radius: 10px;
  user-select: text;
}
.sync-card :deep(input:focus-visible) { outline: 1px solid var(--pref-accent); }
.sync-card :deep(input) { accent-color: var(--pref-accent); }
.sync-card :deep(.line) { cursor: pointer; min-height: 36px; }
.sync-card summary { cursor: pointer; }
.sync-card.empty { place-items: center; text-align: center; padding-block: 30px; gap: 10px; }
.empty > svg { width: 40px; height: 40px; margin-bottom: 5px; color: #ff8da1; }
.empty p { max-width: 360px; margin: 0; }
.empty .add { margin-top: 10px; }
.source-info { user-select: text; }
.source-info p:first-child { margin-top: 0; }
.source-info p:last-child { font-variant-numeric: tabular-nums; }
.config-tools { margin-top: 8px; }
.automatic { justify-content: space-between; }
.automatic input {
  appearance: none;
  flex: none;
  width: 42px;
  margin: 0;
  padding: 3px;
  border-radius: 20px;
  background: #454651;
  cursor: pointer;
}
.automatic input::before { content: ""; display: block; width: 18px; height: 18px; border-radius: 50%; background: white; }
.automatic input:checked { background: var(--pref-accent); }
.automatic input:checked::before { transform: translateX(18px); }
.conflict, .entry, .automatic { padding-top: 14px; border-top: 1px solid var(--pref-line); }
.compact .versions, .compact .providers { grid-template-columns: 1fr; }
.compact :deep(button:not(.pref-row)), .compact :deep(.line) { min-height: 44px; }
.compact :deep(input:not([type=radio],[type=checkbox])) { height: 46px; font-size: 16px; }
.compact :deep(.actions button) { flex: 1 0 auto; padding-inline: 10px; }
.compact .providers button { padding-block: 14px; }
.compact .sync-head { margin-block: -6px; }
.compact .empty .add { width: 100%; }
.compact .actions button, .compact .split button { font-size: 14px; }
</style>
