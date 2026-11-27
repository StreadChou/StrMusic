import { invoke, isTauri } from "@tauri-apps/api/core";

const coverCache = new Map();
const pendingRequests = new Map();
const maxCachedCovers = 40;

function coverKey(track) {
  if (!track?.source || track.id == null) return "";
  return [
    track.source,
    track.id,
    track.playback?.album_mid || "",
    track.playback?.hash || "",
    track.cover?.kind || "",
    track.cover?.url || "",
  ].join(":");
}

export async function loadTrackCover(track) {
  const key = coverKey(track);
  if (!key || !isTauri()) return null;
  if (coverCache.has(key)) return coverCache.get(key);
  if (pendingRequests.has(key)) return pendingRequests.get(key);

  const request = invoke("load_track_cover", {
    request: {
      source: track.source,
      track: {
        id: String(track.id),
        title: track.title || "",
        artist: track.artist || "",
        album: track.album || "",
        cover: track.cover || undefined,
        playback: track.playback || undefined,
      },
    },
  })
    .then((image) => {
      if (!image) return null;
      coverCache.set(key, image);
      if (coverCache.size > maxCachedCovers) {
        coverCache.delete(coverCache.keys().next().value);
      }
      return image;
    })
    .catch(() => null)
    .finally(() => pendingRequests.delete(key));

  pendingRequests.set(key, request);
  return request;
}
