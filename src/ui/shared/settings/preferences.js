import { computed } from "vue";
import { useSettingsStore } from "../../../logic/settingsStore";

export const languages = [
  { value: "zh-CN", label: "简体中文" },
  { value: "zh-TW", label: "繁體中文" },
  { value: "en-US", label: "English" },
  { value: "ko-KR", label: "한국어" },
  { value: "ja-JP", label: "日本語" },
];

export const qualities = {
  "320k": { label: "高品质", format: "MP3 · 320 kbps" },
  "128k": { label: "标准", format: "MP3 · 128 kbps" },
  flac: { label: "无损", format: "FLAC" },
  flac24bit: { label: "高解析无损", format: "FLAC · 24-bit" },
};

export function usePreferences() {
  const settings = useSettingsStore();
  const disabled = computed(() => !settings.desktopAvailable || settings.saving);
  const failure = computed(() => settings.error);

  async function save(change) {
    if (disabled.value) return false;
    try {
      await change();
      return true;
    } catch {
      // The store rolls back optimistic changes and exposes the error to the page.
      return false;
    }
  }

  return { settings, disabled, failure, save };
}
