import { computed, onScopeDispose, ref, watch } from "vue";
import { searchMusic } from "./searchService";

export function useSearchResults(getQuery, getSource, getSearchType) {
  const page = ref(1);
  const loading = ref(false);
  const error = ref("");
  const result = ref(null);
  const totalPages = computed(() => result.value?.total_pages ?? 1);
  let requestId = 0;
  let requestedPage = 1;

  async function load(targetPage) {
    const id = ++requestId;
    requestedPage = targetPage;
    loading.value = true;
    error.value = "";
    try {
      const response = await searchMusic({ query: getQuery(), source: getSource(), searchType: getSearchType(), page: targetPage });
      if (id !== requestId) return;
      if (targetPage > response.total_pages) return load(response.total_pages);
      result.value = response;
      page.value = response.page;
    } catch (cause) {
      if (id === requestId) error.value = cause?.message || String(cause || "搜索失败，请稍后重试");
    } finally {
      if (id === requestId) loading.value = false;
    }
  }

  function changePage(targetPage) {
    if (!loading.value && targetPage !== page.value && targetPage >= 1 && targetPage <= totalPages.value) {
      void load(targetPage);
    }
  }

  watch([getQuery, getSource, getSearchType], () => {
    result.value = null;
    page.value = 1;
    void load(1);
  }, { immediate: true });
  onScopeDispose(() => { requestId += 1; });

  return { page, loading, error, result, totalPages, changePage, retry: () => load(requestedPage) };
}
