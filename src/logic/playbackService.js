import { invoke, isTauri } from "@tauri-apps/api/core";
import { DEFAULT_PLAYBACK_QUALITY_PRIORITY } from "./settingsService";

function toPlaybackTrack(track) {
  return {
    id: String(track.id),
    title: track.title,
    artist: track.artist || "",
    album: track.album || "",
    durationSeconds: Math.max(0, Math.round(Number(track.duration_seconds) || 0)),
    playback: track.playback || undefined,
  };
}

export async function resolveMusicUrl(track, qualities = DEFAULT_PLAYBACK_QUALITY_PRIORITY) {
  const resolved = await invoke("resolve_music_url", {
    request: {
      source: track.source,
      qualities: [...qualities],
      track: toPlaybackTrack(track),
    },
  });
  if (!resolved?.mediaUrl) {
    throw new Error("音乐源没有返回可播放的媒体地址");
  }
  return resolved;
}

export async function setPlaybackSleepInhibitor(enabled) {
  if (!isTauri()) return;
  await invoke("set_playback_sleep_inhibitor", { enabled: Boolean(enabled) });
}
