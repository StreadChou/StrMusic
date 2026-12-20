import { invoke, isTauri } from "@tauri-apps/api/core";

function requireTauri() {
  if (!isTauri()) throw new Error("请在 StrMusic 应用中管理本地音乐库");
}

export async function saveFavoritePlaylist(request) {
  requireTauri();
  return invoke("save_favorite_playlist", { request });
}

export async function listFavoritePlaylists() {
  requireTauri();
  return invoke("list_favorite_playlists");
}

export async function removeFavoritePlaylist(providerId, remoteId) {
  requireTauri();
  return invoke("remove_favorite_playlist", { request: { providerId, remoteId } });
}

export async function getUserLibrary() {
  requireTauri();
  return invoke("get_user_library");
}

export async function getUserPlaylist(id) {
  requireTauri();
  return invoke("get_user_playlist", { request: { id } });
}

export async function createUserPlaylist(request) {
  requireTauri();
  return invoke("create_user_playlist", { request });
}

export async function updateUserPlaylist(request) {
  requireTauri();
  return invoke("update_user_playlist", { request });
}

export async function setUserPlaylistCover(request) {
  requireTauri();
  return invoke("set_user_playlist_cover", { request });
}

export async function deleteUserPlaylist(id) {
  requireTauri();
  return invoke("delete_user_playlist", { request: { id } });
}

export async function toggleLikedTrack(track) {
  requireTauri();
  return invoke("toggle_liked_track", { request: { track } });
}

export async function forkUserPlaylist(request) {
  requireTauri();
  return invoke("fork_user_playlist", { request });
}

export async function writeUserFile(namespace, key, data) {
  requireTauri();
  return invoke("write_user_file", { namespace, key, data });
}

export async function readUserFile(namespace, key) {
  requireTauri();
  return invoke("read_user_file", { namespace, key });
}

export async function deleteUserFile(namespace, key) {
  requireTauri();
  return invoke("delete_user_file", { namespace, key });
}
