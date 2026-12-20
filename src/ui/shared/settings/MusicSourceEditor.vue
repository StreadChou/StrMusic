<script setup>
import { computed, nextTick, reactive, ref, watch } from "vue";
import { useMusicSources } from "../../../logic/musicSourceStore";
import { platformDefinitions } from "../../../logic/platformRegistry";
import { platformDisplayName } from "../../../logic/settingsStore";
import SettingsIcon from "./SettingsIcon.vue";
import ToggleRow from "./ToggleRow.vue";

defineProps({ dialog: { type: Object, required: true }, mobile: Boolean });
const emit = defineEmits(["notify"]);
const {
  sources, mutating, importSourceFromUrl, updateSource, removeSource, moveSource,
  updateStatus, checkSourceUpdate, saveSourceOptions,
} = useMusicSources();
const step = ref("");
const selectedId = ref(null);
const index = computed(() => sources.value.findIndex(item => item.id === selectedId.value));
const source = computed(() => sources.value[index.value]);
const status = computed(() => updateStatus.value.get(selectedId.value));
const fileInput = ref(null);
const platforms = ref([]);
const autoUpdate = ref(false);
const stale = ref(false);
const error = ref("");
const errorMessage = ref(null);
const url = ref("");
const form = reactive({ name: "", author: "", version: "", homepage: "", description: "" });
const titles = { import: "链接导入", details: "音乐源详情", advanced: "高级设置", edit: "编辑音乐源", delete: "删除音乐源？" };
const submitLabels = { import: "导入", edit: "保存", advanced: "保存", delete: "确认删除" };
const busyLabels = { import: "正在导入…", edit: "正在保存…", advanced: "正在保存…", delete: "正在删除…" };

function open(item) {
  selectedId.value = item?.id ?? null;
  step.value = item ? "details" : "import";
}

function close() {
  if (!mutating.value) step.value = "";
}

function goBack() {
  if (!step.value) return false;
  if (!mutating.value) {
    step.value = ["edit", "delete", "advanced"].includes(step.value) ? "details" : "";
  }
  return true;
}

defineExpose({ open, goBack });

watch(step, () => {
  error.value = "";
  stale.value = false;
  url.value = "";
  if (step.value === "edit") {
    for (const field of Object.keys(form)) form[field] = source.value[field];
  } else if (step.value === "advanced") {
    platforms.value = [...source.value.allowedPlatforms];
    autoUpdate.value = source.value.autoUpdate;
  }
});

watch(source, (current, previous) => {
  if (mutating.value || !step.value || step.value === "import" || !previous) return;
  if (!current) {
    close();
    emit("notify", "该音乐源已在其他设备上删除");
    return;
  }
  const changed = step.value === "advanced"
    ? current.allowedPlatforms.join() !== previous.allowedPlatforms.join() || current.autoUpdate !== previous.autoUpdate
    : Object.keys(form).some(key => current[key] !== previous[key]);
  if (step.value === "details" || !changed) return;
  stale.value = true;
  error.value = "音乐源已更新，请返回详情查看最新内容。";
});

watch(error, async message => {
  if (!message) return;
  await nextTick();
  errorMessage.value?.scrollIntoView({ block: "nearest" });
});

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

function validate() {
  if (step.value === "advanced" && !platforms.value.length) return "请至少选择一个平台";
  if (step.value === "import") {
    const address = url.value.trim();
    if (!address) return "请输入脚本地址";
    if (address.length > 2048) return "脚本地址不能超过 2048 个字符";
    return validateUrl(address, "脚本地址");
  }
  if (step.value === "edit") {
    if (!form.name.trim()) return "音乐源名称不能为空";
    if (form.homepage.trim()) return validateUrl(form.homepage.trim(), "主页地址");
  }
  return "";
}

async function submit() {
  if (mutating.value || stale.value) return;
  error.value = validate();
  if (error.value) return;
  const item = source.value;
  try {
    if (step.value === "import") {
      const saved = await importSourceFromUrl(url.value.trim());
      emit("notify", `已导入「${saved.name}」`);
    } else if (step.value === "advanced") {
      await saveSourceOptions(item, platforms.value, autoUpdate.value);
      step.value = "details";
      return;
    } else if (step.value === "edit") {
      const saved = await updateSource(item, { ...form, name: form.name.trim(), homepage: form.homepage.trim() });
      emit("notify", `已更新「${saved.name}」`);
    } else if (step.value === "delete") {
      await removeSource(item);
      emit("notify", `已删除「${item.name}」`);
    }
    close();
  } catch (cause) {
    error.value = String(cause?.message || cause || "音乐源操作失败，请重试");
  }
}

function updateFromFile(event) {
  const file = event.target.files?.[0];
  event.target.value = "";
  if (file && source.value) void checkSourceUpdate(source.value, { file });
}

async function move(direction) {
  if (mutating.value) return;
  error.value = "";
  try {
    await moveSource(source.value, direction);
  } catch (cause) {
    error.value = String(cause?.message || cause || "音乐源排序失败");
  }
}

function formatBytes(bytes) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}
</script>

<template>
  <component :is="dialog" :open="Boolean(step)" :title="titles[step]" :pinned-actions="mobile || undefined" @close="close">
    <div class="preferences editor" :class="{ 'is-mobile': mobile }">
      <form v-if="step === 'import'" id="source-form" novalidate @submit.prevent="submit">
        <label class="field">
          脚本地址
          <input v-model="url" class="pref-input" type="url" inputmode="url" autocomplete="off" spellcheck="false"
            autocapitalize="off" placeholder="https://example.com/source.js" :disabled="mutating" />
        </label>
        <p class="pref-note">请输入可信的 LX Music 脚本链接，文件最大 9 MB。</p>
      </form>
      <form v-else-if="step === 'edit'" id="source-form" novalidate @submit.prevent="submit">
        <label class="field">
          名称
          <input v-model="form.name" class="pref-input" maxlength="120" :disabled="mutating" />
        </label>
        <div class="pair">
          <label class="field">
            作者
            <input v-model="form.author" class="pref-input" maxlength="200" :disabled="mutating" />
          </label>
          <label class="field">
            版本
            <input v-model="form.version" class="pref-input" maxlength="80" :disabled="mutating" placeholder="1.0.0" />
          </label>
        </div>
        <label class="field">
          主页
          <input v-model="form.homepage" class="pref-input" type="url" maxlength="1000" :disabled="mutating"
            autocapitalize="off" spellcheck="false" placeholder="https://example.com" />
        </label>
        <label class="field">
          描述
          <textarea v-model="form.description" class="pref-input" maxlength="2000" rows="3" :disabled="mutating"></textarea>
        </label>
        <p class="pref-note">这里的版本仅用于显示，检查更新会读取脚本中的版本。</p>
      </form>
      <form v-else-if="step === 'advanced' && source" id="source-form" novalidate @submit.prevent="submit">
        <div class="pref-group">
          <ToggleRow label="自动更新" :checked="autoUpdate" :disabled="mutating || source.origin !== 'url'"
            :note="source.origin === 'url' ? '启动时和每天从导入链接检查，发现更新后自动安装。' : '本地音乐源可在详情中选择新文件更新。'"
            @toggle="autoUpdate = $event" />
        </div>
        <fieldset class="platforms" :disabled="mutating">
          <legend>允许解析的平台</legend>
          <p class="pref-note">仅在勾选且脚本支持的平台使用此音乐源。</p>
          <div class="choices">
            <label v-for="platform in platformDefinitions" :key="platform.id">
              <input v-model="platforms" type="checkbox" :value="platform.id" />
              <span><SettingsIcon name="check" /></span>{{ platformDisplayName(platform.id) }}
            </label>
          </div>
        </fieldset>
      </form>
      <div v-else-if="step === 'details' && source" class="details">
        <strong>{{ source.name }}</strong>
        <p class="pref-note">
          {{ source.author || '未知作者' }}<template v-if="source.version"> · v{{ source.version.replace(/^v/i, '') }}</template>
        </p>
        <p v-if="source.description" class="description">{{ source.description }}</p>
        <div class="pref-group management">
          <button type="button" class="pref-row" :disabled="mutating" @click="step = 'advanced'">
            <span class="pref-name">高级设置</span>
            <span class="pref-note">{{ source.allowedPlatforms.length === platformDefinitions.length ? '全部平台' : `${source.allowedPlatforms.length} 个平台` }}<template v-if="source.autoUpdate"> · 自动更新</template></span>
            <SettingsIcon class="chevron" name="up" />
          </button>
          <button type="button" class="pref-row" :disabled="mutating || status?.checking"
            @click="source.origin === 'url' ? checkSourceUpdate(source) : fileInput.click()">
            <span class="pref-name">{{ status?.checking ? '正在检查…' : source.origin === 'url' ? '检查并更新' : '选择文件更新' }}</span>
            <span class="pref-note" role="status">{{ status?.message }}</span>
            <SettingsIcon v-if="!status?.checking" name="update" />
            <q-spinner-dots v-else color="primary" size="20px" />
          </button>
        </div>
        <input v-if="source.origin === 'file'" ref="fileInput" hidden type="file" accept=".js,application/javascript,text/javascript" @change="updateFromFile" />
        <p v-if="status?.error" class="pref-error" role="alert">{{ status.error }}</p>
        <dl>
          <dt>{{ source.origin === 'url' ? '脚本地址' : '本地文件' }}</dt>
          <dd>{{ source.origin === 'url' ? source.sourceUrl : source.fileName }}</dd>
          <dt>脚本大小</dt><dd>{{ formatBytes(source.scriptBytes) }}</dd>
          <template v-if="source.updatedAt">
            <dt>更新时间</dt><dd>{{ new Date(source.updatedAt * 1000).toLocaleDateString('zh-CN') }}</dd>
          </template>
          <dt>列表位置</dt><dd aria-live="polite">{{ index + 1 }} / {{ sources.length }}</dd>
        </dl>
      </div>
      <p v-else-if="step === 'delete' && source" class="confirmation">删除后，「{{ source.name }}」将不再参与播放解析。</p>
      <p v-if="error" ref="errorMessage" class="pref-error" role="alert">{{ error }}</p>
    </div>
    <template #footer>
      <div v-if="step === 'details'" class="preferences tools" :class="{ 'is-mobile': mobile }">
        <button type="button" :disabled="mutating" @click="step = 'edit'"><SettingsIcon name="edit" />编辑</button>
        <button type="button" :disabled="mutating || index <= 0" @click="move('up')"><SettingsIcon name="up" />上移</button>
        <button type="button" :disabled="mutating || index >= sources.length - 1" @click="move('down')"><SettingsIcon name="down" />下移</button>
        <button type="button" class="danger" :disabled="mutating" @click="step = 'delete'"><SettingsIcon name="trash" />删除</button>
      </div>
      <div v-else class="preferences actions" :class="{ 'is-mobile': mobile }">
        <button type="button" class="pref-action" :disabled="mutating" @click="goBack">取消</button>
        <button v-if="step === 'delete'" type="button" class="pref-action primary" :disabled="mutating || stale" @click="submit">
          {{ mutating ? busyLabels.delete : submitLabels.delete }}
        </button>
        <button v-else type="submit" form="source-form" class="pref-action primary" :disabled="mutating || stale">
          {{ mutating ? busyLabels[step] : submitLabels[step] }}
        </button>
      </div>
    </template>
  </component>
</template>

<style scoped>
.editor { min-width: 0; overflow-wrap: anywhere; }
form, .pair { display: grid; grid-template-columns: minmax(0, 1fr); gap: 14px; }
.pair { grid-template-columns: minmax(0, 3fr) minmax(0, 2fr); }
.field { display: grid; gap: 6px; min-width: 0; font-size: 13px; color: var(--pref-detail); }
.field .pref-input { color: var(--pref-label); font: inherit; font-size: var(--pref-font); resize: vertical; }
.is-mobile .field .pref-input { font-size: 16px; }
.pref-error { margin: 12px 0 0; font-size: 14px; }
.details { user-select: text; }
.details strong { display: block; font-size: 17px; font-weight: 600; margin-bottom: 3px; }
.description { margin: 12px 0 0; white-space: pre-line; }
.details .management { margin-top: 16px; user-select: none; }
.management .pref-row { min-height: 52px; gap: 8px; padding: 10px 14px; }
.management .pref-note { flex: 1; text-align: right; }
.management svg { flex: none; color: var(--pref-detail); }
.chevron { transform: rotate(90deg); }
.platforms { border: 0; margin: 4px 0 0; padding: 0; min-width: 0; }
.platforms legend { padding: 0; font-size: 15px; font-weight: 600; margin-bottom: 3px; }
.choices { margin-top: 10px; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
.choices label {
  position: relative; display: flex; align-items: center; gap: 9px; min-height: 46px;
  padding: 9px 12px; background: var(--pref-fill); border-radius: 10px; cursor: pointer;
}
.choices input { position: absolute; width: 1px; height: 1px; opacity: 0; }
.choices span { display: grid; place-items: center; flex: none; width: 18px; height: 18px; border: 1px solid #838390; border-radius: 5px; }
.choices svg { opacity: 0; width: 15px; height: 15px; stroke-width: 3; }
.choices input:checked + span { background: var(--pref-accent); border-color: transparent; }
.choices input:checked + span svg { opacity: 1; }
.choices input:focus-visible + span { outline: 2px solid #ff879b; outline-offset: 3px; }
.confirmation { margin: 0; }
dl {
  display: grid;
  grid-template-columns: max-content minmax(0, 1fr);
  gap: 10px 16px;
  margin: 16px 0 0;
  padding-top: 16px;
  border-top: 1px solid var(--pref-line);
  font-size: 14px;
}
dt { color: var(--pref-detail); }
dd { margin: 0; text-align: right; }
.tools, .actions { display: flex; width: 100%; justify-content: flex-end; gap: 10px; }
.tools button {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 42px;
  padding: 6px 0;
  border-radius: 10px;
  border: 0;
  background: var(--pref-fill);
}
.tools button.danger { color: #ff8597; }
.tools button:disabled { opacity: .35; }
.tools button:enabled:active { background: #ffffff20; }
.actions .pref-action { min-width: 94px; }
.is-mobile.actions button { flex: 1; }
.is-mobile.tools button { flex-direction: column; gap: 4px; padding-block: 10px; font-size: 13px; }
@media (hover: hover) {
  .tools button:enabled:hover { background: #ffffff20; }
}
@media (orientation: landscape) and (max-height: 540px) {
  .is-mobile .choices { grid-template-columns: repeat(auto-fit, minmax(138px, 1fr)); }
  .is-mobile .platforms { margin-top: 0; }
  .is-mobile .pref-row { min-height: 44px; padding-block: 8px; }
  .is-mobile.tools button { flex-direction: row; min-height: 44px; }
  .is-mobile dl { margin-top: 10px; padding-top: 10px; gap: 5px 14px; }
}
</style>
