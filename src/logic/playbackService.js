import { invoke, isTauri } from "@tauri-apps/api/core";
import { DEFAULT_PLAYBACK_QUALITY_PRIORITY } from "./settingsService";

export function toPlaybackTrack(track) {
  return {
    id: String(track.id),
    title: track.title,
    artist: track.artist || "",
    album: track.album || "",
    durationSeconds: Math.max(0, Math.round(Number(track.duration_seconds) || 0)),
    playback: track.playback || undefined,
  };
}

export async function resolveMusicUrl(track, qualities = DEFAULT_PLAYBACK_QUALITY_PRIORITY, requestId) {
  if (!isTauri()) throw new Error("请在 StrMusic 应用中播放音乐");
  const resolved = await invoke("resolve_music_url", {
    requestId,
    request: resolveRequest(track, qualities),
  });
  return requireMediaUrl(resolved);
}

export async function prefetchMusicUrl(track, qualities = DEFAULT_PLAYBACK_QUALITY_PRIORITY) {
  const resolved = await invoke("prefetch_music_url", {
    request: resolveRequest(track, qualities),
  });
  return requireMediaUrl(resolved);
}

export async function resolveNextMusicUrl(sessionId) {
  const resolved = await invoke("resolve_next_music_url", { sessionId });
  return requireMediaUrl(resolved);
}

export async function confirmMusicUrlPlayback(sessionId) {
  if (!sessionId) return;
  await invoke("confirm_music_url_playback", { sessionId });
}

export async function cancelMusicUrlResolution(sessionId, requestId) {
  if (!sessionId && !requestId) return;
  await invoke("cancel_music_url_resolution", { sessionId, requestId });
}

export async function closeMediaStream(mediaUrl) {
  if (!mediaUrl || !isTauri()) return;
  const token = mediaUrl.split("/").at(-1);
  if (token) await invoke("close_media_stream", { token });
}

function requireMediaUrl(resolved) {
  if (!resolved?.mediaUrl) {
    throw new Error("音乐源没有返回可播放的媒体地址");
  }
  return resolved;
}

function resolveRequest(track, qualities) {
  return {
    source: track.source,
    qualities: [...qualities],
    track: toPlaybackTrack(track),
  };
}

export async function setPlaybackSleepInhibitor(enabled) {
  if (!isTauri()) return;
  await invoke("set_playback_sleep_inhibitor", { enabled: Boolean(enabled) });
}
