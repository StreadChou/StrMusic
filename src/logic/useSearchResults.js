import { computed, onScopeDispose, ref, watch } from "vue";
import { useNavigation } from "./navigation";
import { searchMusic } from "./searchService";

export function useSearchResults(getRoute) {
  const { updateRoute, route: currentRoute } = useNavigation();
  const query = computed(() => getRoute().query);
  const source = computed(() => getRoute().source);
  const searchType = computed(() => getRoute().searchType);
  const page = computed(() => getRoute().page);
  const loading = ref(false);
  const error = ref("");
  const result = ref(null);
  const totalPages = computed(() => result.value?.total_pages || 1);
  const sequenceStart = computed(() => (page.value - 1) * (result.value?.page_size || 20) + 1);
  let requestId = 0;

  async function load() {
    const id = ++requestId;
    result.value = null;
    error.value = "";
    loading.value = Boolean(query.value);
    if (!query.value) return;
    try {
      const response = await searchMusic(getRoute());
      if (id !== requestId) return;
      const lastPage = response.total_pages || 1;
      if (page.value > lastPage) {
        if (getRoute() === currentRoute.value) updateRoute({ page: lastPage });
        return;
      }
      result.value = response;
    } catch (cause) {
      if (id === requestId) error.value = cause?.message || String(cause || "搜索失败，请稍后重试");
    } finally {
      if (id === requestId) loading.value = false;
    }
  }

  function changePage(target) {
    if (!loading.value && target >= 1 && target <= totalPages.value) updateRoute({ page: target });
  }

  watch([query, source, searchType, page], load, { immediate: true });
  onScopeDispose(() => { requestId += 1; });
  return { query, source, searchType, page, sequenceStart, loading, error, result, totalPages, changePage, retry: load };
}
