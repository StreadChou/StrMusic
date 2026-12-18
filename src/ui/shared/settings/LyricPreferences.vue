<script setup>
import { computed } from "vue";
import { buildLyricDisplayLines } from "../../../logic/lyricDisplayService";
import ToggleRow from "./ToggleRow.vue";
import { usePreferences } from "./preferences";

defineProps({ compact: Boolean });
const { settings, disabled, save } = usePreferences();
const lyrics = computed(() => settings.lyrics);
const sample = [{
  text: "風に乗って、海の向こうへ",
  translation: "乘着风，去往大海的另一边",
  romanization: "Kaze ni notte, umi no mukō e",
}];
const preview = computed(() => buildLyricDisplayLines(sample, lyrics.value)[0]);

function toggle(key, enabled) {
  void save(() => settings.setLyricSetting(key, enabled));
}
</script>

<template>
  <div class="pref-stack">
    <div class="preview" role="group" aria-label="歌词预览">
      <strong :class="{ highlight: lyrics.karaoke }" lang="ja">{{ preview.text }}</strong>
      <span v-for="item in preview.extras" :key="item.kind" :class="item.kind">{{ item.text }}</span>
    </div>
    <section>
      <h2 class="pref-heading">播放页歌词</h2>
      <div class="pref-group">
        <ToggleRow label="逐字歌词" note="歌曲支持时，跟随演唱进度逐字点亮。"
          :disabled="disabled" :checked="lyrics.karaoke" @toggle="toggle('karaoke', $event)" />
        <ToggleRow label="显示歌词翻译" :disabled="disabled" :checked="lyrics.showTranslation"
          @toggle="toggle('showTranslation', $event)" />
        <ToggleRow label="显示罗马音" :disabled="disabled" :checked="lyrics.showRomanization"
          @toggle="toggle('showRomanization', $event)" />
        <ToggleRow v-if="lyrics.showTranslation && lyrics.showRomanization" label="翻译显示在罗马音上方"
          :disabled="disabled" :checked="lyrics.swapTranslationAndRomanization"
          @toggle="toggle('swapTranslationAndRomanization', $event)" />
        <ToggleRow label="中文歌词转为繁体" :disabled="disabled" :checked="lyrics.playbackTraditional"
          @toggle="toggle('playbackTraditional', $event)" />
      </div>
    </section>
    <section v-if="!compact">
      <h2 class="pref-heading">其他显示选项</h2>
      <div class="pref-group">
        <ToggleRow label="在系统状态栏显示歌词" note="支持 macOS 菜单栏和 Linux 状态栏。"
          :disabled="disabled" :checked="lyrics.statusBar" @toggle="toggle('statusBar', $event)" />
        <ToggleRow label="下载时将中文歌词转为繁体" note="歌词下载功能上线后生效。"
          :disabled="disabled" :checked="lyrics.downloadTraditional" @toggle="toggle('downloadTraditional', $event)" />
      </div>
    </section>
  </div>
</template>

<style scoped>
.preview {
  display: grid;
  min-height: 148px;
  padding: 20px 12px;
  border-radius: var(--pref-radius);
  background:
    radial-gradient(ellipse at 95% 0, #91414e7a, transparent 68%),
    radial-gradient(ellipse at 0 100%, #53539975, transparent 75%), #251f2d;
  box-shadow: inset 0 0 0 1px var(--pref-line);
  align-content: center;
  justify-items: center;
  color: #e9dfea;
  gap: 5px;
  text-align: center;
}
.preview strong {
  margin-bottom: 2px;
  color: white;
  font-size: clamp(17px, 4.8vw, 23px);
  font-weight: 650;
}
.preview .highlight {
  color: transparent;
  background: linear-gradient(90deg, white 54%, #fff6 54%);
  -webkit-background-clip: text;
  background-clip: text;
}
.romanization { font-size: 13px; color: #cdc4d7; }
</style>
