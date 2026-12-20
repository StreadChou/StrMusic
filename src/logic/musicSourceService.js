import { invoke, isTauri } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";

export const musicSourceRepositoryUrl = "https://github.com/pdone/lx-music-source";

function requireTauri() {
  if (!isTauri()) throw new Error("音乐源管理只能在 Tauri 应用中使用");
}

export async function listMusicSources() {
  requireTauri();
  return invoke("list_music_sources");
}

export async function importMusicSourceFromFile({ content, fileName }) {
  requireTauri();
  return invoke("import_music_source_from_file", { request: { content, fileName } });
}

export async function importMusicSourceFromUrl(url) {
  requireTauri();
  return invoke("import_music_source_from_url", { request: { url } });
}

export async function updateMusicSource(request) {
  requireTauri();
  return invoke("update_music_source", { request });
}

export async function setMusicSourceOptions(request) {
  requireTauri();
  return invoke("set_music_source_options", { request });
}

export async function refreshMusicSource(request) {
  requireTauri();
  return invoke("refresh_music_source", { request });
}

export async function setMusicSourceEnabled(id, enabled) {
  requireTauri();
  return invoke("set_music_source_enabled", { request: { id, enabled } });
}

export async function deleteMusicSource(id) {
  requireTauri();
  return invoke("delete_music_source", { request: { id } });
}

export async function reorderMusicSources(ids) {
  requireTauri();
  return invoke("reorder_music_sources", { request: { ids } });
}

export async function openMusicSourceRepository() {
  if (!isTauri()) {
    window.open(musicSourceRepositoryUrl, "_blank", "noopener,noreferrer");
    return;
  }
  await openUrl(musicSourceRepositoryUrl);
}
