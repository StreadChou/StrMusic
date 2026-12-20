import { invoke, isTauri } from "@tauri-apps/api/core";

const lyricsCache = new Map();
const pendingRequests = new Map();
const maxCachedLyrics = 80;

export function lyricsKey(track) {
  if (!track?.source || track.id == null) return "";
  return `${track.source}:${track.id}:${track.playback?.hash || ""}`;
}

function normalizeWords(line, timeMs) {
  if (!Array.isArray(line?.words)) return [];
  return line.words
    .map((word) => ({
      timeMs: Math.max(timeMs, Math.round(Number(word?.timeMs) || timeMs)),
      durationMs: Math.max(0, Math.round(Number(word?.durationMs) || 0)),
      text: String(word?.text ?? ""),
    }))
    .filter((word) => word.text && word.text.trim())
    .sort((left, right) => left.timeMs - right.timeMs);
}

export function normalizeLyricLines(lines) {
  if (!Array.isArray(lines)) return [];
  return lines
    .map((line) => {
      const timeMs = Math.max(0, Math.round(Number(line?.timeMs) || 0));
      const translation = String(line?.translation || "").trim();
      const romanization = String(line?.romanization || "").trim();
      return {
        timeMs,
        text: String(line?.text || "").trim(),
        translation,
        romanization,
        words: normalizeWords(line, timeMs),
      };
    })
    .filter((line) => line.text)
    .sort((left, right) => left.timeMs - right.timeMs);
}

function normalizeLyrics(response) {
  const lines = normalizeLyricLines(response?.lines);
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
  if (!isTauri()) throw new Error("请在 StrMusic 应用中加载同步歌词");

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
