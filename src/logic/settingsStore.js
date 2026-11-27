import { reactive } from "vue";
import {
  defaultPlatformNames,
  normalizePlatformName,
  originalPlatformNames,
  platformDefinition,
  platformNamesOrDefaults,
} from "./platformRegistry";
import {
  DEFAULT_APP_SETTINGS,
  loadAppSettings,
  persistAppSettings,
  settingsStorageAvailable,
} from "./settingsService";

const supportedLocales = new Set(["zh-CN", "zh-TW", "en-US", "ko-KR", "ja-JP"]);
const supportedWindowControlStyles = new Set(["windows", "macos"]);
const systemWindowControlStyle = detectSystemWindowControlStyle();
const state = reactive({
  locale: DEFAULT_APP_SETTINGS.locale,
  platformNames: { ...defaultPlatformNames },
  windowControlStyle: null,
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

function detectSystemWindowControlStyle() {
  if (typeof navigator === "undefined") return "windows";
  const platform = navigator.userAgentData?.platform
    || navigator.platform
    || navigator.userAgent
    || "";
  return /mac/i.test(platform) ? "macos" : "windows";
}

function normalizeWindowControlStyle(style) {
  return supportedWindowControlStyles.has(style) ? style : null;
}

function effectiveWindowControlStyle() {
  return state.windowControlStyle || systemWindowControlStyle;
}

function applyWindowControlStyle() {
  if (typeof document === "undefined") return;
  document.documentElement.dataset.windowControlStyle = effectiveWindowControlStyle();
}

function applySettings(settings) {
  const locale = supportedLocales.has(settings?.locale)
    ? settings.locale
    : DEFAULT_APP_SETTINGS.locale;
  state.locale = locale;
  state.platformNames = platformNamesOrDefaults(settings?.platformNames);
  state.windowControlStyle = normalizeWindowControlStyle(settings?.windowControlStyle);
  document.documentElement.lang = locale;
  applyWindowControlStyle();
}

applyWindowControlStyle();

export function platformDisplayName(platformId, fallback = "") {
  const id = String(platformId || "");
  const platform = platformDefinition(id);
  if (!platform) return fallback || id;
  return state.platformNames[id] || platform.defaultName || fallback || id;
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

  const previousSettings = {
    locale: state.locale,
    platformNames: state.platformNames,
    windowControlStyle: state.windowControlStyle,
  };
  state.locale = locale;
  state.saving = true;
  state.error = "";
  document.documentElement.lang = locale;

  try {
    applySettings(await persistAppSettings({ locale }));
  } catch (cause) {
    applySettings(previousSettings);
    state.error = errorMessage(cause, "语言设置保存失败");
    throw cause;
  } finally {
    state.saving = false;
  }
}

async function savePlatformNames(names) {
  if (!desktopAvailable) {
    throw new Error("浏览器调试模式不会保存应用设置");
  }

  const nextNames = platformNamesOrDefaults(names);
  const previousNames = state.platformNames;
  state.platformNames = nextNames;
  state.saving = true;
  state.error = "";

  try {
    applySettings(await persistAppSettings({ platformNames: nextNames }));
  } catch (cause) {
    state.platformNames = previousNames;
    state.error = errorMessage(cause, "平台显示名称保存失败");
    throw cause;
  } finally {
    state.saving = false;
  }
}

async function setWindowControlStyle(style) {
  if (!supportedWindowControlStyles.has(style)) {
    throw new Error(`不支持的窗口按钮样式「${style}」`);
  }
  if (style === effectiveWindowControlStyle()) return;
  if (!desktopAvailable) {
    throw new Error("浏览器调试模式不会保存应用设置");
  }

  const previousStyle = state.windowControlStyle;
  state.windowControlStyle = style;
  state.saving = true;
  state.error = "";
  applyWindowControlStyle();

  try {
    applySettings(await persistAppSettings({ windowControlStyle: style }));
  } catch (cause) {
    state.windowControlStyle = previousStyle;
    applyWindowControlStyle();
    state.error = errorMessage(cause, "窗口按钮样式保存失败");
    throw cause;
  } finally {
    state.saving = false;
  }
}

async function setPlatformName(platformId, value) {
  const platform = platformDefinition(platformId);
  if (!platform) throw new Error(`未知的音乐平台「${platformId}」`);

  const name = normalizePlatformName(value);
  if (!name) {
    throw new Error("显示名称不能为空，不能包含控制字符，且最多 24 个字符");
  }
  if (state.platformNames[platform.id] === name) return state.platformNames;

  return savePlatformNames({
    ...state.platformNames,
    [platform.id]: name,
  });
}

async function resetPlatformNames(kind = "default") {
  const names = kind === "original" ? originalPlatformNames : defaultPlatformNames;
  const unchanged = Object.entries(names).every(
    ([platformId, name]) => state.platformNames[platformId] === name,
  );
  if (unchanged) return state.platformNames;
  return savePlatformNames(names);
}

export function useSettingsStore() {
  return {
    desktopAvailable,
    initializeSettings,
    setLocale,
    platformDisplayName,
    setWindowControlStyle,
    setPlatformName,
    resetPlatformNames,
    get locale() { return state.locale; },
    get platformNames() { return state.platformNames; },
    get windowControlStyle() { return effectiveWindowControlStyle(); },
    get windowControlStyleIsDefault() { return state.windowControlStyle === null; },
    get loaded() { return state.loaded; },
    get loading() { return state.loading; },
    get saving() { return state.saving; },
    get error() { return state.error; },
  };
}
