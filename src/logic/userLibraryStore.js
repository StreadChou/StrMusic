import { computed, ref } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { platformDisplayName } from "./settingsStore";
import {
  createUserPlaylist,
  deleteUserPlaylist,
  forkUserPlaylist,
  getUserLibrary,
  getUserPlaylist,
  setUserPlaylistCover,
  toggleLikedTrack,
  updateUserPlaylist,
} from "./userDataService";

const fallbackLiked = Object.freeze({
  id: null,
  kind: "liked",
  title: "我喜欢的音乐",
  description: "",
  trackCount: 0,
  coverMode: "auto",
  coverTrackId: null,
  cover: null,
  customCoverData: null,
  createdAt: 0,
  updatedAt: 0,
});

const likedPlaylist = ref(null);
const playlists = ref([]);
const likedTracks = ref([]);
const details = ref({});
const loading = ref(false);
const loaded = ref(false);
const error = ref("");
const pendingLikeKeys = ref(new Set());
let loadPromise = null;

const visibleLikedPlaylist = computed(() => likedPlaylist.value || fallbackLiked);
const likedTrackKeys = computed(() => new Set(likedTracks.value.map(trackKey)));

function sourceLabel(providerId) {
  return platformDisplayName(providerId, providerId);
}

function normalizePlaylist(playlist) {
  if (!playlist) return null;
  return {
    ...playlist,
    kind: playlist.kind || "custom",
    trackCount: Number(playlist.trackCount || 0),
    coverMode: playlist.coverMode || "auto",
    coverTrackId: playlist.coverTrackId ?? null,
    cover: playlist.cover || null,
    customCoverData: playlist.customCoverData || null,
  };
}

function normalizeUserTrack(track) {
  const providerId = track.providerId || "";
  return {
    ...track,
    rowId: track.id,
    id: track.trackId,
    source: providerId,
    source_name: sourceLabel(providerId),
    duration_seconds: Number(track.durationSeconds || 0),
    cover: track.cover || null,
    playback: track.playback || null,
  };
}

function normalizeDetail(detail) {
  return {
    playlist: normalizePlaylist(detail.playlist),
    tracks: (detail.tracks || []).map(normalizeUserTrack),
  };
}

function trackKey(track) {
  const source = track?.source || track?.providerId || "";
  const id = track?.id ?? track?.trackId ?? "";
  return source && id ? `${source}:${id}` : "";
}

function userTrackInput(track) {
  return {
    providerId: track.source || track.providerId || "",
    trackId: String(track.id ?? track.trackId ?? ""),
    title: track.title || "",
    artist: track.artist || "",
    album: track.album || "",
    durationSeconds: Math.max(0, Math.round(Number(track.duration_seconds ?? track.durationSeconds) || 0)),
    cover: track.cover || null,
    playback: track.playback || null,
  };
}

function sortPlaylists(items) {
  return [...items].sort((left, right) => {
    const created = Number(right.createdAt || 0) - Number(left.createdAt || 0);
    return created || Number(right.id || 0) - Number(left.id || 0);
  });
}

function upsertPlaylist(playlist) {
  const normalized = normalizePlaylist(playlist);
  if (!normalized) return null;
  if (normalized.kind === "liked") {
    likedPlaylist.value = normalized;
    return normalized;
  }
  playlists.value = sortPlaylists([
    normalized,
    ...playlists.value.filter((item) => item.id !== normalized.id),
  ]);
  return normalized;
}

function updateCachedDetail(playlist) {
  const current = details.value[playlist.id];
  if (!current) return;
  details.value = {
    ...details.value,
    [playlist.id]: { ...current, playlist: normalizePlaylist(playlist) },
  };
}

export async function loadUserLibrary({ force = false } = {}) {
  if (!isTauri()) {
    likedPlaylist.value = { ...fallbackLiked };
    playlists.value = [];
    likedTracks.value = [];
    loaded.value = true;
    return;
  }
  if (loadPromise && !force) return loadPromise;
  loadPromise = (async () => {
    loading.value = true;
    error.value = "";
    try {
      const library = await getUserLibrary();
      likedPlaylist.value = normalizePlaylist(library.likedPlaylist);
      likedTracks.value = (library.likedTracks || []).map(normalizeUserTrack);
      playlists.value = sortPlaylists((library.playlists || []).map(normalizePlaylist));
      loaded.value = true;
      if (likedPlaylist.value?.id && details.value[likedPlaylist.value.id]) {
        details.value = {
          ...details.value,
          [likedPlaylist.value.id]: {
            ...details.value[likedPlaylist.value.id],
            playlist: likedPlaylist.value,
            tracks: likedTracks.value,
          },
        };
      }
      return library;
    } catch (cause) {
      error.value = String(cause?.message || cause || "本地音乐库加载失败");
      throw cause;
    } finally {
      loading.value = false;
      loadPromise = null;
    }
  })();
  return loadPromise;
}

export async function refreshSyncedLibrary() {
  const cached = Object.keys(details.value).map(Number);
  await loadUserLibrary({ force: true });
  const available = new Set(playlists.value.map(item => item.id));
  details.value = {};
  for (const id of cached) {
    if (id === likedPlaylist.value?.id || available.has(id)) {
      await loadUserPlaylist(id, { force: true });
    }
  }
}

export async function loadUserPlaylist(id, { force = false } = {}) {
  const numericId = Number(id);
  if (!numericId) throw new Error("歌单编号无效");
  if (!isTauri()) throw new Error("请在 StrMusic 应用中查看本地歌单");
  if (!force && details.value[numericId]) return details.value[numericId];
  const detail = normalizeDetail(await getUserPlaylist(numericId));
  details.value = { ...details.value, [numericId]: detail };
  if (detail.playlist.kind === "liked") {
    likedPlaylist.value = detail.playlist;
    likedTracks.value = detail.tracks;
  } else {
    upsertPlaylist(detail.playlist);
  }
  return detail;
}

export function getCachedUserPlaylist(id) {
  return details.value[Number(id)]?.playlist
    || playlists.value.find((playlist) => playlist.id === Number(id))
    || null;
}

export function getCachedUserTracks(id) {
  return details.value[Number(id)]?.tracks || [];
}

export async function createPlaylist(values) {
  const playlist = normalizePlaylist(await createUserPlaylist({
    title: values.title,
    description: values.description || "",
  }));
  upsertPlaylist(playlist);
  return playlist;
}

export async function updatePlaylist(playlist, values) {
  const saved = normalizePlaylist(await updateUserPlaylist({
    id: playlist.id,
    title: values.title,
    description: values.description || "",
  }));
  upsertPlaylist(saved);
  updateCachedDetail(saved);
  return saved;
}

export async function updatePlaylistCover(playlist, cover) {
  const saved = normalizePlaylist(await setUserPlaylistCover({
    id: playlist.id,
    coverMode: cover.coverMode,
    coverTrackId: cover.coverTrackId ?? null,
    customCoverData: cover.customCoverData ?? null,
  }));
  upsertPlaylist(saved);
  updateCachedDetail(saved);
  return saved;
}

export async function removePlaylist(playlist) {
  if (!playlist || playlist.kind === "liked") throw new Error("我喜欢的音乐不能删除");
  await deleteUserPlaylist(playlist.id);
  playlists.value = playlists.value.filter((item) => item.id !== playlist.id);
  const nextDetails = { ...details.value };
  delete nextDetails[playlist.id];
  details.value = nextDetails;
}

export async function toggleTrackLike(track) {
  const key = trackKey(track);
  if (!key) throw new Error("歌曲信息不完整，无法加入我喜欢的音乐");
  if (pendingLikeKeys.value.has(key)) return null;
  const nextPending = new Set(pendingLikeKeys.value);
  nextPending.add(key);
  pendingLikeKeys.value = nextPending;
  try {
    const result = await toggleLikedTrack(userTrackInput(track));
    likedPlaylist.value = normalizePlaylist(result.playlist);
    const normalized = normalizeUserTrack({
      ...userTrackInput(track),
      id: null,
      addedAt: Math.floor(Date.now() / 1000),
    });
    if (result.liked) {
      likedTracks.value = [
        normalized,
        ...likedTracks.value.filter((item) => trackKey(item) !== key),
      ];
    } else {
      likedTracks.value = likedTracks.value.filter((item) => trackKey(item) !== key);
    }
    if (likedPlaylist.value?.id && details.value[likedPlaylist.value.id]) {
      details.value = {
        ...details.value,
        [likedPlaylist.value.id]: {
          playlist: likedPlaylist.value,
          tracks: likedTracks.value,
        },
      };
      // 封面选择依赖数据库行 ID，刷新一次避免乐观更新留下空 ID。
      await loadUserPlaylist(likedPlaylist.value.id, { force: true }).catch(() => {});
    }
    return result.liked;
  } finally {
    const pending = new Set(pendingLikeKeys.value);
    pending.delete(key);
    pendingLikeKeys.value = pending;
  }
}

export async function forkPlaylist({ title, description, coverData, tracks }) {
  const detail = normalizeDetail(await forkUserPlaylist({
    title,
    description: description || "",
    customCoverData: coverData || null,
    tracks: tracks.map(userTrackInput),
  }));
  upsertPlaylist(detail.playlist);
  details.value = { ...details.value, [detail.playlist.id]: detail };
  return detail;
}

export function useUserLibrary() {
  return {
    likedPlaylist: visibleLikedPlaylist,
    playlists,
    likedTracks,
    details,
    loading,
    loaded,
    error,
    pendingLikeKeys,
    isTrackLiked(track) {
      return likedTrackKeys.value.has(trackKey(track));
    },
    isLikePending(track) {
      return pendingLikeKeys.value.has(trackKey(track));
    },
    loadUserLibrary,
    loadUserPlaylist,
    createPlaylist,
    updatePlaylist,
    updatePlaylistCover,
    removePlaylist,
    toggleTrackLike,
    forkPlaylist,
    getCachedUserPlaylist,
    getCachedUserTracks,
  };
}
