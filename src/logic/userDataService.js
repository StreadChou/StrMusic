import { invoke, isTauri } from "@tauri-apps/api/core";

function requireTauri() {
  if (!isTauri()) throw new Error("本地用户数据只能在桌面应用中使用");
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
