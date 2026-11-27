import { reactive } from "vue";
import {
  DEFAULT_APP_SETTINGS,
  loadAppSettings,
  persistAppSettings,
  settingsStorageAvailable,
} from "./settingsService";

const supportedLocales = new Set(["zh-CN", "zh-TW", "en-US", "ko-KR", "ja-JP"]);
const state = reactive({
  locale: DEFAULT_APP_SETTINGS.locale,
  loaded: false,
  loading: false,
  saving: false,
  error: "",
});

let loadPromise = null;
const desktopAvailable = settingsStorageAvailable();

function errorMessage(cause, fallback) {
  return String(cause?.message || cause || fallback);
}

function applySettings(settings) {
  const locale = supportedLocales.has(settings?.locale)
    ? settings.locale
    : DEFAULT_APP_SETTINGS.locale;
  state.locale = locale;
  document.documentElement.lang = locale;
}

export function initializeSettings() {
  if (loadPromise) return loadPromise;
  state.loading = true;
  loadPromise = (async () => {
    try {
      applySettings(await loadAppSettings());
      state.error = "";
    } catch (cause) {
      applySettings(DEFAULT_APP_SETTINGS);
      state.error = errorMessage(cause, "应用设置加载失败");
      console.warn("应用设置加载失败", cause);
    } finally {
      state.loading = false;
      state.loaded = true;
    }
  })();
  return loadPromise;
}

async function setLocale(locale) {
  if (!supportedLocales.has(locale)) {
    throw new Error(`不支持的语言设置「${locale}」`);
  }
  if (locale === state.locale) return;
  if (!desktopAvailable) {
    throw new Error("浏览器调试模式不会保存应用设置");
  }

  const previousLocale = state.locale;
  state.locale = locale;
  state.saving = true;
  state.error = "";
  document.documentElement.lang = locale;

  try {
    applySettings(await persistAppSettings({ locale }));
  } catch (cause) {
    applySettings({ locale: previousLocale });
    state.error = errorMessage(cause, "语言设置保存失败");
    throw cause;
  } finally {
    state.saving = false;
  }
}

export function useSettingsStore() {
  return {
    desktopAvailable,
    initializeSettings,
    setLocale,
    get locale() { return state.locale; },
    get loaded() { return state.loaded; },
    get loading() { return state.loading; },
    get saving() { return state.saving; },
    get error() { return state.error; },
  };
}
