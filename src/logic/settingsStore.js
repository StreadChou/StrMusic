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
  DEFAULT_LYRIC_SETTINGS,
  DEFAULT_MEDIA_DEVICE_ID,
  DEFAULT_PLAYBACK_QUALITY_PRIORITY,
  DEFAULT_PLAYBACK_SETTINGS,
  PLAYBACK_QUALITY_VALUES,
  loadAppSettings,
  persistAppSettings,
  settingsStorageAvailable,
} from "./settingsService";

const supportedLocales = new Set(["zh-CN", "zh-TW", "en-US", "ko-KR", "ja-JP"]);
const supportedWindowControlStyles = new Set(["windows", "macos"]);
const lyricSettingKeys = new Set(Object.keys(DEFAULT_LYRIC_SETTINGS));
const playbackBooleanKeys = new Set([
  "powerSaveBlocker",
  "maxOutputChannelCount",
  "pauseOnDeviceChange",
]);
const playbackQualityValues = new Set(PLAYBACK_QUALITY_VALUES);
const MAX_MEDIA_DEVICE_ID_CHARS = 256;
const systemWindowControlStyle = detectSystemWindowControlStyle();
const state = reactive({
  syncSettings: DEFAULT_APP_SETTINGS.syncSettings,
  locale: DEFAULT_APP_SETTINGS.locale,
  platformNames: { ...defaultPlatformNames },
  windowControlStyle: null,
  lyrics: { ...DEFAULT_LYRIC_SETTINGS },
  playback: { ...DEFAULT_PLAYBACK_SETTINGS },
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

function normalizeLyricSettings(settings) {
  const normalized = {};
  for (const key of lyricSettingKeys) {
    normalized[key] = Boolean(settings?.[key]);
  }
  return normalized;
}

function normalizeQualityPriority(priority) {
  const normalized = [];
  if (Array.isArray(priority)) {
    for (const rawQuality of priority) {
      const quality = String(rawQuality || "").trim().toLowerCase();
      if (playbackQualityValues.has(quality) && !normalized.includes(quality)) {
        normalized.push(quality);
      }
    }
  }
  for (const quality of DEFAULT_PLAYBACK_QUALITY_PRIORITY) {
    if (!normalized.includes(quality)) normalized.push(quality);
  }
  return normalized;
}

function normalizeMediaDeviceId(deviceId) {
  const normalized = String(deviceId || "").trim();
  if (!normalized) return DEFAULT_MEDIA_DEVICE_ID;
  if (normalized.length > MAX_MEDIA_DEVICE_ID_CHARS || /[\u0000-\u001f\u007f]/.test(normalized)) {
    return DEFAULT_MEDIA_DEVICE_ID;
  }
  return normalized;
}

function normalizePlaybackSettings(settings) {
  return {
    powerSaveBlocker: Boolean(settings?.powerSaveBlocker),
    maxOutputChannelCount: Boolean(settings?.maxOutputChannelCount),
    pauseOnDeviceChange: Boolean(settings?.pauseOnDeviceChange),
    qualityPriority: normalizeQualityPriority(settings?.qualityPriority),
    mediaDeviceId: normalizeMediaDeviceId(settings?.mediaDeviceId),
  };
}

function applySettings(settings) {
  state.syncSettings = settings?.syncSettings !== false;
  const locale = supportedLocales.has(settings?.locale)
    ? settings.locale
    : DEFAULT_APP_SETTINGS.locale;
  state.locale = locale;
  state.platformNames = platformNamesOrDefaults(settings?.platformNames);
  state.windowControlStyle = normalizeWindowControlStyle(settings?.windowControlStyle);
  state.lyrics = normalizeLyricSettings(settings?.lyrics);
  state.playback = normalizePlaybackSettings(settings?.playback);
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

export async function refreshSyncedSettings() {
  applySettings(await loadAppSettings());
}

async function setSyncSettings(enabled) {
  if (!desktopAvailable || state.saving || enabled === state.syncSettings) return;
  state.saving = true;
  state.error = "";
  try {
    applySettings(await persistAppSettings({ syncSettings: Boolean(enabled) }));
  } catch (cause) {
    state.error = errorMessage(cause, "设置同步开关保存失败");
    throw cause;
  } finally {
    state.saving = false;
  }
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
    syncSettings: state.syncSettings,
    locale: state.locale,
    platformNames: state.platformNames,
    windowControlStyle: state.windowControlStyle,
    lyrics: { ...state.lyrics },
    playback: {
      ...state.playback,
      qualityPriority: [...state.playback.qualityPriority],
    },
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

async function setLyricSetting(key, enabled) {
  if (!lyricSettingKeys.has(key)) {
    throw new Error(`未知的歌词设置「${key}」`);
  }
  const value = Boolean(enabled);
  if (state.lyrics[key] === value) return state.lyrics;
  if (!desktopAvailable) {
    throw new Error("浏览器调试模式不会保存应用设置");
  }

  const previousLyrics = { ...state.lyrics };
  const nextLyrics = { ...state.lyrics, [key]: value };
  state.lyrics = nextLyrics;
  state.saving = true;
  state.error = "";

  try {
    applySettings(await persistAppSettings({ lyrics: nextLyrics }));
    return state.lyrics;
  } catch (cause) {
    state.lyrics = previousLyrics;
    state.error = errorMessage(cause, "歌词设置保存失败");
    throw cause;
  } finally {
    state.saving = false;
  }
}

async function savePlaybackSettings(patch) {
  if (!desktopAvailable) {
    throw new Error("浏览器调试模式不会保存应用设置");
  }

  const previousPlayback = {
    ...state.playback,
    qualityPriority: [...state.playback.qualityPriority],
  };
  const nextPlayback = normalizePlaybackSettings({
    ...state.playback,
    ...patch,
  });
  const unchanged = Object.keys(nextPlayback).every((key) => {
    if (key === "qualityPriority") {
      return nextPlayback[key].every((value, index) => value === state.playback[key][index]);
    }
    return nextPlayback[key] === state.playback[key];
  });
  if (unchanged) return state.playback;

  state.playback = nextPlayback;
  state.saving = true;
  state.error = "";

  try {
    applySettings(await persistAppSettings({ playback: nextPlayback }));
    return state.playback;
  } catch (cause) {
    state.playback = previousPlayback;
    state.error = errorMessage(cause, "播放设置保存失败");
    throw cause;
  } finally {
    state.saving = false;
  }
}

async function setPlaybackToggle(key, enabled) {
  if (!playbackBooleanKeys.has(key)) {
    throw new Error(`未知的播放设置「${key}」`);
  }
  return savePlaybackSettings({ [key]: Boolean(enabled) });
}

async function setMaxOutputChannelCount(enabled) {
  const patch = { maxOutputChannelCount: Boolean(enabled) };
  if (enabled) patch.mediaDeviceId = DEFAULT_MEDIA_DEVICE_ID;
  return savePlaybackSettings(patch);
}

async function setQualityPriority(priority) {
  if (!Array.isArray(priority)) {
    throw new Error("播放音质优先级格式无效");
  }
  const normalized = normalizeQualityPriority(priority);
  if (normalized.length !== PLAYBACK_QUALITY_VALUES.length) {
    throw new Error("播放音质优先级不完整");
  }
  return savePlaybackSettings({ qualityPriority: normalized });
}

async function setMediaDeviceId(deviceId) {
  const normalized = normalizeMediaDeviceId(deviceId);
  if (!normalized) {
    throw new Error("音频输出设备编号无效");
  }
  return savePlaybackSettings({ mediaDeviceId: normalized });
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
    setSyncSettings,
    setLocale,
    platformDisplayName,
    setWindowControlStyle,
    setLyricSetting,
    setPlaybackToggle,
    setMaxOutputChannelCount,
    setQualityPriority,
    setMediaDeviceId,
    setPlatformName,
    resetPlatformNames,
    get syncSettings() { return state.syncSettings; },
    get locale() { return state.locale; },
    get platformNames() { return state.platformNames; },
    get windowControlStyle() { return effectiveWindowControlStyle(); },
    get windowControlStyleIsDefault() { return state.windowControlStyle === null; },
    get lyrics() { return state.lyrics; },
    get playback() { return state.playback; },
    get loaded() { return state.loaded; },
    get loading() { return state.loading; },
    get saving() { return state.saving; },
    get error() { return state.error; },
  };
}
