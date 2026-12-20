import { onScopeDispose, ref } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";

export function usePlaylistTracks(source, id) {
  const tracks = ref([]);
  const loading = ref(false);
  const error = ref("");
  const nextPage = ref(1);
  let active = true;
  onScopeDispose(() => { active = false; });

  async function load() {
    if (loading.value || !nextPage.value) return;
    loading.value = true;
    error.value = "";
    try {
      if (!isTauri()) throw new Error("请在 StrMusic 应用中查看歌单曲目");
      const result = await invoke("load_playlist_tracks", { source, id, page: nextPage.value });
      if (!active) return;
      tracks.value = tracks.value.concat(result.tracks);
      nextPage.value = result.next_page;
    } catch (cause) {
      if (active) error.value = String(cause?.message || cause || "加载歌单失败");
    } finally {
      if (active) loading.value = false;
    }
  }
  void load();
  return { tracks, loading, error, nextPage, load };
}
