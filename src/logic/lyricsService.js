import { invoke, isTauri } from "@tauri-apps/api/core";

const lyricsCache = new Map();
const pendingRequests = new Map();
const maxCachedLyrics = 80;

function lyricsKey(track) {
  if (!track?.source || track.id == null) return "";
  return `${track.source}:${track.id}:${track.playback?.hash || ""}`;
}

function normalizeLyrics(response) {
  const lines = Array.isArray(response?.lines)
    ? response.lines
        .map((line) => ({
          timeMs: Math.max(0, Math.round(Number(line?.timeMs) || 0)),
          text: String(line?.text || "").trim(),
        }))
        .filter((line) => line.text)
    : [];
  return {
    source: String(response?.source || ""),
    sourceName: String(response?.sourceName || ""),
    lines,
  };
}

export async function loadTrackLyrics(track) {
  const key = lyricsKey(track);
  if (!key) throw new Error("当前歌曲缺少可用的歌词信息");
  if (lyricsCache.has(key)) return lyricsCache.get(key);
  if (pendingRequests.has(key)) return pendingRequests.get(key);
  if (!isTauri()) throw new Error("同步歌词需要在桌面应用中加载");

  const request = invoke("load_track_lyrics", {
    request: {
      source: track.source,
      track: {
        id: String(track.id),
        title: track.title || "",
        artist: track.artist || "",
        album: track.album || "",
        durationSeconds: Math.max(0, Math.round(Number(track.duration_seconds) || 0)),
        playback: track.playback || undefined,
      },
    },
  })
    .then(normalizeLyrics)
    .then((lyrics) => {
      if (lyrics.lines.length) {
        lyricsCache.set(key, lyrics);
        if (lyricsCache.size > maxCachedLyrics) {
          lyricsCache.delete(lyricsCache.keys().next().value);
        }
      }
      return lyrics;
    })
    .finally(() => pendingRequests.delete(key));

  pendingRequests.set(key, request);
  return request;
}
