import { computed, ref, toRaw } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import {
  listFavoritePlaylists,
  removeFavoritePlaylist,
  saveFavoritePlaylist,
} from "./userDataService";
import { playlistSources } from "./playlistService";

const favorites = ref([]);
const loading = ref(false);
const error = ref("");
const loaded = ref(false);
let loadingPromise = null;

function providerIdOf(playlist) {
  return playlist?.providerId ?? playlist?.provider_id ?? playlist?.source ?? "";
}

function remoteIdOf(playlist) {
  return String(playlist?.remoteId ?? playlist?.remote_id ?? playlist?.id ?? "");
}

function normalizeFavorite(favorite) {
  return {
    ...favorite,
    providerId: providerIdOf(favorite),
    remoteId: remoteIdOf(favorite),
  };
}

function sortFavorites(items) {
  return [...items].sort((left, right) => {
    const timeDifference = Number(right.favoritedAt || 0) - Number(left.favoritedAt || 0);
    return timeDifference || Number(right.id || 0) - Number(left.id || 0);
  });
}

function favoriteKey(playlist) {
  const providerId = providerIdOf(playlist);
  const remoteId = remoteIdOf(playlist);
  return providerId && remoteId ? `${providerId}:${remoteId}` : "";
}

export function favoriteToPlaylist(favorite) {
  const normalized = normalizeFavorite(favorite);
  const source = playlistSources.find((item) => item.id === normalized.providerId);
  return {
    id: normalized.remoteId,
    title: normalized.title,
    author: normalized.author || "",
    description: normalized.description || "",
    song_count: normalized.songCount || 0,
    source: normalized.providerId,
    source_name: source?.label || normalized.providerId,
    cover: normalized.cover ? toRaw(normalized.cover) : null,
    play_count: null,
  };
}

export async function loadFavoritePlaylists({ force = false } = {}) {
  if (!isTauri()) {
    loaded.value = true;
    favorites.value = [];
    return favorites.value;
  }
  if (loadingPromise && !force) return loadingPromise;
  loadingPromise = (async () => {
    loading.value = true;
    error.value = "";
    try {
      const result = await listFavoritePlaylists();
      favorites.value = sortFavorites((result || []).map(normalizeFavorite));
      loaded.value = true;
      return favorites.value;
    } catch (cause) {
      error.value = String(cause?.message || cause || "收藏歌单加载失败");
      throw cause;
    } finally {
      loading.value = false;
      loadingPromise = null;
    }
  })();
  return loadingPromise;
}

export function isFavoritePlaylist(playlist) {
  const key = favoriteKey(playlist);
  return Boolean(key && favorites.value.some((favorite) => favoriteKey(favorite) === key));
}

export async function addFavoritePlaylist(playlist) {
  const saved = normalizeFavorite(await saveFavoritePlaylist({
    providerId: providerIdOf(playlist),
    remoteId: remoteIdOf(playlist),
    title: playlist?.title || "",
    author: playlist?.author || "",
    description: playlist?.description || "",
    songCount: playlist?.song_count || playlist?.songCount || 0,
    cover: playlist?.cover || null,
  }));
  favorites.value = sortFavorites([
    ...favorites.value.filter((favorite) => favoriteKey(favorite) !== favoriteKey(saved)),
    saved,
  ]);
  return saved;
}

export async function removeFavoritePlaylistByItem(playlist) {
  const providerId = providerIdOf(playlist);
  const remoteId = remoteIdOf(playlist);
  await removeFavoritePlaylist(providerId, remoteId);
  favorites.value = favorites.value.filter((favorite) => favoriteKey(favorite) !== `${providerId}:${remoteId}`);
}

export async function toggleFavoritePlaylist(playlist) {
  if (isFavoritePlaylist(playlist)) {
    await removeFavoritePlaylistByItem(playlist);
    return false;
  }
  await addFavoritePlaylist(playlist);
  return true;
}

export function useFavoritePlaylists() {
  return {
    favorites,
    visibleFavorites: computed(() => favorites.value.slice(0, 20)),
    loading,
    error,
    loaded,
    loadFavoritePlaylists,
    isFavoritePlaylist,
    addFavoritePlaylist,
    removeFavoritePlaylistByItem,
    toggleFavoritePlaylist,
  };
}
