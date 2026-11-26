import { invoke } from "@tauri-apps/api/core";

export const playbackQuality = "320k";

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

export async function resolveMusicUrl(track, quality = playbackQuality) {
  const resolved = await invoke("resolve_music_url", {
    request: {
      source: track.source,
      quality,
      track: toPlaybackTrack(track),
    },
  });
  if (!resolved?.mediaUrl) {
    throw new Error("音乐源没有返回可播放的媒体地址");
  }
  return resolved;
}
