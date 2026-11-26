import { computed, onScopeDispose, ref, watch } from "vue";
import { discoverPlaylists } from "./playlistService";

export function usePlaylistCatalog(getSource, getSort, getTag) {
  const page = ref(1);
  const loading = ref(false);
  const error = ref("");
  const catalog = ref(null);
  let requestId = 0;
  let requestedPage = 1;

  async function load(targetPage = 1) {
    const id = ++requestId;
    requestedPage = targetPage;
    loading.value = true;
    error.value = "";
    try {
      const result = await discoverPlaylists({
        source: getSource(),
        sort: getSort(),
        tag: getTag(),
        page: targetPage,
      });
      if (id !== requestId) return;
      catalog.value = result;
      page.value = result.page || targetPage;
    } catch (cause) {
      if (id === requestId) error.value = cause?.message || String(cause || "歌单加载失败，请稍后重试");
    } finally {
      if (id === requestId) loading.value = false;
    }
  }

  const totalPages = computed(() => catalog.value?.total_pages ?? 1);
  const changePage = (targetPage) => {
    if (!loading.value && targetPage >= 1 && targetPage <= totalPages.value) void load(targetPage);
  };
  watch([getSource, getSort, getTag], () => {
    page.value = 1;
    catalog.value = null;
    void load(1);
  }, { immediate: true });
  onScopeDispose(() => { requestId += 1; });

  return { page, loading, error, catalog, totalPages, changePage, retry: () => load(requestedPage) };
}
