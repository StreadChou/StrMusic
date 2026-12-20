<script setup>
import { reactive, ref, watch } from "vue";
import { MAX_PLATFORM_NAME_LENGTH, normalizePlatformName, platformDefinitions } from "../../../logic/platformRegistry";
import { usePreferences } from "./preferences";

const { settings, disabled, save } = usePreferences();
const names = reactive({ ...settings.platformNames });
const errors = reactive({});
const reset = ref("");

watch(() => settings.platformNames, (current, previous) => {
  for (const { id } of platformDefinitions) {
    if (names[id] === previous[id]) names[id] = current[id];
  }
});

async function commit(id) {
  if (disabled.value) return;
  const name = normalizePlatformName(names[id]);
  if (!name) {
    errors[id] = `请输入 1 到 ${MAX_PLATFORM_NAME_LENGTH} 个有效字符`;
    return;
  }
  errors[id] = "";
  names[id] = name;
  if (name === settings.platformNames[id]) return;
  try {
    await settings.setPlatformName(id, name);
  } catch (cause) {
    errors[id] = String(cause?.message || cause || "保存失败");
  }
}

async function restore() {
  const restored = await save(() => settings.resetPlatformNames(reset.value));
  if (!restored) return;
  for (const { id } of platformDefinitions) {
    names[id] = settings.platformNames[id];
    errors[id] = "";
  }
  reset.value = "";
}
</script>

<template>
  <section>
    <h2 class="pref-heading">平台原名与显示名称</h2>
    <div class="pref-group">
      <label v-for="platform in platformDefinitions" :key="platform.id" class="pref-row platform">
        <span>{{ platform.originalName }}</span>
        <span class="pref-copy">
          <input v-model="names[platform.id]" class="pref-input" :aria-label="`${platform.originalName}的显示名称`"
            :aria-invalid="Boolean(errors[platform.id])" :maxlength="MAX_PLATFORM_NAME_LENGTH"
            autocomplete="off" spellcheck="false" :disabled="!settings.desktopAvailable || Boolean(reset)" :readonly="settings.saving"
            @input="errors[platform.id] = ''" @blur="commit(platform.id)"
            @keydown.enter.prevent="!$event.isComposing && $event.target.blur()" />
          <small v-if="errors[platform.id]" class="pref-error" role="alert">{{ errors[platform.id] }}</small>
        </span>
      </label>
    </div>
    <p class="pref-note">按回车或离开输入框时自动保存。新名称会用于搜索、歌单、排行榜和播放页。</p>
    <div v-if="reset" class="reset" role="group" aria-label="确认批量修改">
      <p>将所有显示名称替换为{{ reset === 'original' ? '平台原名' : '默认名称' }}？</p>
      <button class="pref-action" type="button" :disabled="disabled" @click="reset = ''">取消</button>
      <button class="pref-action primary" type="button" :disabled="disabled" @click="restore">确认恢复</button>
    </div>
    <div v-else class="reset">
      <button class="pref-action" type="button" :disabled="disabled" @mousedown.prevent @click="reset = 'default'">恢复默认</button>
      <button class="pref-action" type="button" :disabled="disabled" @mousedown.prevent @click="reset = 'original'">恢复原名</button>
    </div>
  </section>
</template>

<style scoped>
.platform .pref-copy { width: min(58%, 330px); }
.platform .pref-input { user-select: text; }
.platform .pref-input[aria-invalid="true"] { border-color: #ff8699; }
.reset { display: flex; align-items: center; flex-wrap: wrap; gap: 10px; margin-top: 24px; }
.reset p { margin: 0 auto 0 0; }
.is-mobile .reset button { flex: 1; }
.is-mobile .reset p { width: 100%; }
</style>
