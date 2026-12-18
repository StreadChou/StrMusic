<script setup>
import { computed, nextTick, onMounted, ref } from "vue";
import { browseWebdavDirectory, sync, webdavLocation } from "../../logic/syncStore";

const props = defineProps({ initial: { type: Object, required: true }, connection: { type: Object, required: true }, compact: Boolean });
const emit = defineEmits(["close"]);
const current = ref(props.initial);
const creating = ref(false);
const title = computed(() => creating.value ? "新建文件夹" : "选择同步目录");
defineExpose({ goBack: cancel, title });
const name = ref("");
const back = ref(null);
const input = ref(null);
const list = ref(null);
const parent = computed(() => current.value.folder.slice(0, current.value.folder.lastIndexOf("/")) || "/");
const childPath = child => `${current.value.folder === "/" ? "" : current.value.folder}/${child}`;
const target = computed(() => creating.value ? childPath(name.value.trim()) : current.value.folder);
const location = computed(() => webdavLocation({ endpoint: props.connection.config.endpoint, folder: target.value }));
const duplicate = computed(() => current.value.folders.includes(name.value.trim()));
const invalid = computed(() => [".", ".."].includes(name.value.trim()) || /[\\/\x00-\x1f\x7f]/.test(name.value));

onMounted(() => {
  back.value?.focus({ preventScroll: true });
  back.value?.scrollIntoView({ block: "nearest" });
});

async function navigate(folder) {
  if (sync.busy) return;
  const result = await browseWebdavDirectory(props.connection, folder);
  if (!result) return;
  current.value = result;
  creating.value = false;
  await nextTick();
  if (list.value) list.value.scrollTop = 0;
  back.value?.focus({ preventScroll: true });
}

async function newFolder() {
  sync.error = "";
  creating.value = true;
  const { config, createFolder } = props.connection;
  const previousParent = config.folder.slice(0, config.folder.lastIndexOf("/")) || "/";
  name.value = createFolder && previousParent === current.value.folder
    ? config.folder.split("/").at(-1) : "StrMusic-v1";
  await nextTick();
  input.value?.focus();
  input.value?.select();
}

function cancel() {
  if (sync.busy) return;
  if (creating.value) creating.value = false;
  else emit("close");
}

function choose() {
  if (sync.busy || (creating.value && (invalid.value || !name.value.trim() || duplicate.value))) return;
  emit("close", { folder: target.value, createFolder: creating.value });
}
</script>

<template>
  <form class="sync-card" @submit.prevent="choose" @keydown.esc.stop.prevent="cancel">
    <fieldset class="picker" :disabled="sync.busy">
      <div v-if="!compact" class="split">
        <strong>{{ title }}</strong>
        <button type="button" ref="back" class="form-back" @click="cancel"><span aria-hidden="true">‹</span>返回</button>
      </div>
      <div class="path" aria-live="polite">
        <small>{{ creating ? '保存时将创建' : '当前目录' }}</small>
        <div>{{ location }}</div>
      </div>
      <template v-if="creating">
        <label>文件夹名称<input ref="input" v-model="name" maxlength="120" required autocomplete="off" autocapitalize="off" /></label>
        <p v-if="invalid" role="alert" class="error">请输入单个文件夹名称，避开斜杠、反斜杠和单独的 . 或 ..。</p>
        <p v-else-if="duplicate">已有同名文件夹。可进入该目录，或改用其他名称。</p>
        <p v-else>点击「保存」时，StrMusic 会创建这个文件夹。首次同步时，存档将直接写入其中。</p>
        <div class="actions">
          <button type="button" @click="cancel">取消</button>
          <button v-if="duplicate" type="button" class="accent" @click="navigate(target)">进入已有目录</button>
          <button v-else type="submit" class="accent" :disabled="!name.trim() || invalid">使用此名称</button>
        </div>
      </template>
      <template v-else>
        <div class="split">
          <button type="button" :disabled="current.folder === '/'" @click="navigate(parent)">上一级</button>
          <button type="button" @click="newFolder">新建文件夹</button>
        </div>
        <div ref="list" class="folders" aria-label="子目录">
          <button v-for="folder in current.folders" :key="folder" type="button" @click="navigate(childPath(folder))">
            <svg viewBox="0 0 24 24" width="19" height="19" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M2 6a2 2 0 0 1 2-2h5l3 3h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2Z" /></svg>
            <span>{{ folder }}</span><span aria-hidden="true">›</span>
          </button>
          <p v-if="!current.folders.length">当前目录下没有子文件夹</p>
        </div>
        <p v-if="current.hasLibrary" role="status">已找到 StrMusic 同步存档。选择当前目录即可接入。</p>
        <p v-else-if="current.folder === '/'">请选择可写的私有目录。使用 OpenList 时，请先进入具体的存储挂载目录。</p>
        <p v-else>存档将直接写入当前目录。也可以新建文件夹，自定义名称。</p>
        <div class="actions"><button type="submit" class="accent">使用当前目录</button></div>
      </template>
    </fieldset>
  </form>
</template>

<style scoped>
.picker { grid-template-columns: minmax(0, 1fr); display: grid; min-width: 0; margin: 0; padding: 0; gap: 13px; border: 0; }
.path { display: grid; gap: 4px; padding: 10px 12px; border-radius: 8px; background: rgba(0,0,0,.2); overflow-wrap: anywhere; user-select: text; }
.folders { display: grid; grid-template-columns: minmax(0, 1fr); max-height: min(34vh, 320px); overflow-y: auto; overscroll-behavior: contain; }
.folders button { display: grid; grid-template-columns: auto 1fr auto; gap: 10px; align-items: center; text-align: left; min-height: 44px; padding: 8px; background: transparent; border-bottom-color: rgba(255,255,255,.08); border-radius: 0; }
.folders button:hover { background: rgba(255,255,255,.05); }
.folders button span:last-child { font-size: 20px; color: #adadb8; }
.folders p { text-align: center; padding: 18px 0; }
</style>
