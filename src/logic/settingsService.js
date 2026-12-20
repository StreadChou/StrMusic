import { invoke, isTauri } from "@tauri-apps/api/core";
import { defaultPlatformNames } from "./platformRegistry";

export const DEFAULT_LYRIC_SETTINGS = Object.freeze({
  showTranslation: true,
  showRomanization: false,
  swapTranslationAndRomanization: false,
  karaoke: false,
  playbackTraditional: false,
  downloadTraditional: false,
  statusBar: false,
});

export const PLAYBACK_QUALITY_VALUES = Object.freeze([
  "320k",
  "128k",
  "flac",
  "flac24bit",
]);
export const DEFAULT_PLAYBACK_QUALITY_PRIORITY = Object.freeze([
  "320k",
  "128k",
  "flac",
  "flac24bit",
]);
export const DEFAULT_MEDIA_DEVICE_ID = "default";
export const DEFAULT_PLAYBACK_SETTINGS = Object.freeze({
  powerSaveBlocker: true,
  maxOutputChannelCount: false,
  pauseOnDeviceChange: false,
  qualityPriority: DEFAULT_PLAYBACK_QUALITY_PRIORITY,
  mediaDeviceId: DEFAULT_MEDIA_DEVICE_ID,
});

export const DEFAULT_APP_SETTINGS = Object.freeze({
  syncSettings: true,
  locale: "en-US",
  platformNames: defaultPlatformNames,
  windowControlStyle: null,
  lyrics: DEFAULT_LYRIC_SETTINGS,
  playback: DEFAULT_PLAYBACK_SETTINGS,
});

export function settingsStorageAvailable() {
  return isTauri();
}

export async function loadAppSettings() {
  if (!isTauri()) return { ...DEFAULT_APP_SETTINGS };
  return invoke("get_app_settings");
}

export async function persistAppSettings(patch) {
  if (!isTauri()) throw new Error("浏览器调试模式不会保存应用设置");
  return invoke("update_app_settings", { request: patch });
}
