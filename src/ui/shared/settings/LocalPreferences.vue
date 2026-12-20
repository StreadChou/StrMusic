<script setup>
import { sync } from "../../../logic/syncStore";
import { usePreferences } from "./preferences";
import ToggleRow from "./ToggleRow.vue";

const { settings, disabled, save } = usePreferences();

async function toggle(enabled) {
  if (await save(() => settings.setSyncSettings(enabled))) {
    sync.review = null;
  }
}
</script>

<template>
  <section>
    <h2 class="pref-heading">本地设置</h2>
    <div class="pref-group">
      <ToggleRow label="同步本机设置" :checked="settings.syncSettings" :disabled="disabled || sync.busy"
        note="手机和电脑各自同步偏好。关闭后，音乐源和音乐库仍会同步。" @toggle="toggle" />
    </div>
  </section>
</template>
