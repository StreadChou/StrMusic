<script setup>
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import WebdavDirectoryPicker from "./WebdavDirectoryPicker.vue";
import SyncConfigTransfer from "./SyncConfigTransfer.vue";
import {
  browseWebdavDirectory, closeHistory, configure, confirmSync, newSyncForm, openSyncGuide,
  providers, restoreBackup, runSync, sync, webdavLocation,
} from "../../logic/syncStore";

const props = defineProps({ compact: Boolean });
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
  const { action, id, config, credentials, password, createFolder } = form.value;
  const request = { action, password };
  if (action === "add") {
    request.config = { ...config };
    if (addingWebdav.value) request.createFolder = createFolder;
  } else request.id = id;
  if (action !== "unlock") request.credentials = { ...credentials };
  if (await configure(request)) {
    sync.configuring = false;
    form.value = null;
  }
}

function summary(item) {
  return `喜欢 ${item.liked} 首 · 自建 ${item.playlists} 个（${item.tracks - item.liked} 首）· 收藏 ${item.favorites} 个`;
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
  <section class="sync-panel" :class="{ compact }" aria-label="数据同步" :aria-busy="sync.busy">
    <header class="sync-head">
      <div>
        <strong>数据同步</strong>
        <p>同步喜欢的歌曲、自建歌单、收藏和自定义封面。</p>
        <button type="button" class="guide" @click="openSyncGuide">配置指南 ↗ GitHub</button>
      </div>
      <div v-if="showTools" class="actions sync-tools">
        <template v-if="!adding">
          <button type="button" :disabled="sync.busy || !sync.available" @click="setTransfer('import')">导入配置</button>
          <button type="button" :disabled="sync.busy || !sync.available || !sync.sources.length" @click="setTransfer('export')">导出配置</button>
        </template>
        <button type="button" class="accent" :disabled="sync.busy" @click="adding = !adding">
          {{ adding ? "取消" : "添加同步源" }}
        </button>
      </div>
    </header>
    <p v-if="!sync.available" class="notice">浏览器仅供预览，请在 StrMusic 应用内连接同步源。</p>
    <p v-if="sync.busy || sync.message" class="notice" role="status">{{ sync.busy ? "正在处理，请稍候…" : sync.message }}</p>
    <p v-if="sync.error" class="notice error" role="alert">{{ sync.error }}</p>

    <fieldset v-if="review" class="sync-card" :disabled="sync.busy">
      <strong>{{ selectedName }} · {{ review.restore ? "恢复云端版本" : "确认同步" }}</strong>
      <p>{{ review.reason }}</p>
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
      <div class="split"><strong>{{ selectedName }} · 云端历史</strong><button @click="closeHistory">返回</button></div>
      <p v-if="sync.history.skipped" class="notice error">已跳过 {{ sync.history.skipped }} 条损坏的版本记录。</p>
      <p v-if="!sync.history.revisions.length">当前没有可恢复的云端版本。</p>
      <div v-for="entry in sync.history.revisions" :key="entry.id" class="split entry">
        <div>{{ entry.device }} · {{ date(entry.createdAt) }}<p>{{ summary(entry.summary) }}</p></div>
        <button @click="runSync(sync.history.id, { restore: entry.id })">恢复</button>
      </div>
    </fieldset>
    <fieldset v-else-if="confirm" class="sync-card" :disabled="sync.busy">
      <strong>{{ confirm.action === 'restore' ? '恢复本地备份？' : `移除「${confirm.label}」？` }}</strong>
      <p v-if="confirm.action === 'restore'">将替换本地音乐库，先备份当前数据并暂停自动同步。</p>
      <p v-else>将删除本机的连接配置、凭据和同步基准。云端存档仍保留。</p>
      <div class="actions"><button @click="confirm = null">取消</button><button class="accent" @click="applyConfirmation">确认</button></div>
    </fieldset>
    <SyncConfigTransfer v-else-if="transfer" :mode="transfer" :compact="compact" @close="setTransfer(null)" />
    <WebdavDirectoryPicker v-else-if="directory" :initial="directory" :connection="form" @close="finishDirectory" />
    <form v-else-if="form" @submit.prevent="save" @keydown.esc.stop.prevent="leaveForm(true)">
      <fieldset class="sync-card" :disabled="sync.busy">
        <div class="split">
          <strong>{{ { add: '添加', unlock: '解锁', renew: '更新授权' }[form.action] }} · {{ form.action === 'add' ? provider.name : form.config.label }}</strong>
          <button ref="backButton" type="button" class="form-back" @click="leaveForm(true)">
            <span aria-hidden="true">‹</span>{{ form.action === 'add' ? '返回选择' : '返回' }}
          </button>
        </div>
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
        <template v-if="form.action !== 'unlock'">
          <label>{{ provider.secret }}<input v-model="form.credentials.secret" type="password" required autocomplete="off" /></label>
          <div v-if="addingWebdav && !needsDirectory" class="split location">
            <div>
              <b>{{ form.createFolder ? '保存时将新建文件夹' : '使用已有目录' }}</b>
              <p>{{ webdavLocation(form.config) }}</p>
            </div>
            <button type="button" @click="chooseDirectory">更改目录</button>
          </div>
          <p>填写本机口令可加密保存凭据，下次启动时用口令解锁。留空时凭据仅在本次运行中可用。</p>
        </template>
        <label>本机口令{{ form.action === 'unlock' ? '' : '（选填）' }}<input v-model="form.password" :required="form.action === 'unlock'" type="password" minlength="8" placeholder="至少 8 个字符" autocomplete="off" /></label>
        <div class="actions">
          <button type="button" @click="leaveForm()">取消</button>
          <button class="accent" :disabled="!sync.available" type="submit">
            {{ form.action === 'unlock' ? '解锁' : needsDirectory ? '连接并选择目录' : '验证并保存' }}
          </button>
        </div>
      </fieldset>
    </form>
    <div v-else-if="adding" class="sync-card">
      <b>通用协议</b>
      <div class="providers">
        <button v-for="item in providers" :key="item.kind" ref="providerButtons" :data-kind="item.kind" :disabled="sync.busy" @click="edit('add', item.kind)">{{ item.name }} <span>›</span></button>
      </div>
    </div>
    <template v-else>
      <fieldset v-for="source in sync.sources" :key="source.id" class="sync-card" :disabled="sync.busy">
        <div class="split">
          <div>
            <strong>{{ source.config.label }}</strong>
            <p v-if="source.config.kind === 'webdav'">{{ webdavLocation(source.config) }}</p>
            <p>{{ providers[source.config.kind].name }} · {{ source.config.device }} · {{ source.syncedAt ? date(source.syncedAt) : '尚未同步' }}</p>
          </div>
          <button v-if="source.unlocked" class="accent" @click="runSync(source.id)">立即同步</button>
          <button v-else-if="source.remembered" class="accent" @click="edit('unlock', source.config.kind, source)">解锁</button>
          <button v-else class="accent" @click="edit('renew', source.config.kind, source)">连接</button>
        </div>
        <label v-if="source.syncedAt" class="line">
          <input type="checkbox" :checked="source.automatic" @change="configure({ action: 'automatic', id: source.id, enabled: $event.target.checked })" />自动同步
          <small>{{ source.automatic && !source.unlocked ? '连接后恢复' : '同一时间使用一个同步源' }}</small>
        </label>
        <div class="actions">
          <button v-if="source.unlocked" @click="runSync(source.id, { history: true })">云端历史</button>
          <button v-if="source.unlocked || source.remembered" @click="edit('renew', source.config.kind, source)">更新授权</button>
          <button @click="confirm = { action: 'remove', id: source.id, label: source.config.label }">移除</button>
        </div>
      </fieldset>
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
.sync-panel { --accent: var(--red, #fa3b55); display: grid; gap: 14px; max-width: 780px; color: #f8f7f6; font-size: 13px; overflow-wrap: anywhere; }
.sync-panel > *, .sync-panel :deep(.split > *), .sync-head > * { min-width: 0; }
.sync-head, .sync-panel :deep(.split), .sync-panel :deep(.actions), .sync-panel :deep(.line) { display: flex; align-items: center; gap: 10px; }
.sync-head, .sync-panel :deep(.split) { justify-content: space-between; }
.sync-head { padding: 10px 0; flex-wrap: wrap; }
.sync-tools { margin-left: auto; }
.sync-panel :deep(strong) { font-size: 15px; font-weight: 650; }
.sync-panel :deep(p), .sync-panel :deep(small) { margin: 4px 0 0; font-size: 12px; color: #adadb8; line-height: 1.6; }
.sync-panel .notice { color: #dadbe3; margin: 0; }
.sync-panel :deep(.error) { color: #ff889a; }
.sync-card { display: grid; min-width: 0; gap: 13px; padding: 17px; border: 1px solid rgba(255,255,255,.1); border-radius: 11px; margin: 0; background: rgba(255,255,255,.035); }
.sync-panel :deep(button) { min-height: 34px; border: 1px solid transparent; border-radius: 7px; padding: 6px 13px; font: inherit; background: rgba(255,255,255,.07); color: inherit; cursor: pointer; flex: none; }
.sync-panel :deep(button:hover) { border-color: rgba(255,255,255,.32); }
.sync-panel :deep(button:disabled) { opacity: .56; cursor: default; }
.sync-panel :deep(.accent) { background: var(--accent); color: #fff; font-weight: 600; }
.sync-panel button.guide { padding: 0; background: transparent; border: none; color: #d5d4de; font-size: 12px; text-decoration: underline; text-underline-offset: 3px; }
.sync-panel :deep(.form-back) { display: inline-flex; align-items: center; gap: 6px; }
.sync-panel :deep(.form-back span) { font-size: 19px; line-height: 1; }
.location { background: rgba(255,255,255,.04); border-radius: 8px; padding: 12px; }
.versions, .providers { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; }
.providers { margin-top: 8px; }
.providers button { display: flex; justify-content: space-between; align-items: center; min-height: 44px; }
.providers span { color: #aba9b4; font-size: 19px; }
.sync-panel :deep(.actions) { flex-wrap: wrap; justify-content: flex-end; gap: 7px; }
.sync-card :deep(label:not(.line)) { display: grid; min-width: 0; gap: 5px; color: #cfcfd7; }
.sync-card :deep(input:not([type=radio],[type=checkbox])) { min-width: 0; width: 100%; color: white; background: rgba(0,0,0,.24); height: 38px; padding: 0 10px; border: 1px solid rgba(255,255,255,.15); border-radius: 7px; user-select: text; }
.sync-card :deep(input:focus-visible) { outline: 1px solid var(--accent); }
.sync-card :deep(input) { accent-color: var(--accent); }
.sync-card :deep(.line) { cursor: pointer; min-height: 28px; }
.sync-card :deep(small) { margin: 0; }
.sync-card summary { cursor: pointer; }
.conflict, .entry { padding-top: 12px; border-top: 1px solid rgba(255,255,255,.09); }
.compact .versions { grid-template-columns: 1fr; }
.compact .sync-card { padding: 13px; }
.compact :deep(button), .compact :deep(.line) { min-height: 42px; }
.compact .sync-head { padding: 0; }
.compact .sync-tools { width: 100%; margin: 0; }
.compact .sync-tools button { flex: 1 0 auto; padding-inline: 8px; }
.compact small { flex: 1; font-size: 10px; }
.compact .actions button { padding-inline: 9px; }
</style>
