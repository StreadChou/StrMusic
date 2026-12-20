import { computed, onScopeDispose, ref, watch } from "vue";
import { discoverPlaylists } from "./playlistService";
import { useNavigation } from "./navigation";
import { defaultDiscoverySource, routeHash } from "./routes";

export function usePlaylistCatalog(getRoute, { append = false } = {}) {
  const { updateRoute } = useNavigation();
  const source = computed(() => getRoute().source);
  const sort = computed(() => getRoute().sort);
  const tag = computed(() => getRoute().tag);
  const page = computed(() => getRoute().page);
  const primaryFilter = computed(() => getRoute().group);
  const loading = ref(false);
  const error = ref("");
  const catalog = ref(null);
  const displayedItems = ref([]);
  let requestId = 0;
  let lastQuery;
  let loadedPage = 0;

  async function load() {
    const id = ++requestId;
    const route = getRoute();
    const query = routeHash({ ...route, group: "default", page: 1 });
    const continuing = append && query === lastQuery && loadedPage + 1 === route.page;
    if (!continuing) displayedItems.value = [];
    if (catalog.value?.source !== route.source) catalog.value = null;
    loading.value = true;
    error.value = "";
    try {
      const result = await discoverPlaylists({
        ...route, sort: route.sort || (route.source === defaultDiscoverySource ? "hot" : ""),
      });
      if (id !== requestId) return;
      catalog.value = result;
      lastQuery = query;
      loadedPage = route.page;
      const seen = new Set(displayedItems.value.map(item => item.id));
      const additions = result.items.filter(item => !seen.has(item.id));
      displayedItems.value = [...displayedItems.value, ...additions];
    } catch (cause) {
      if (id === requestId) error.value = cause?.message || String(cause || "歌单加载失败，请稍后重试");
    } finally {
      if (id === requestId) loading.value = false;
    }
  }

  const totalPages = computed(() => catalog.value?.total_pages || 1);
  const sortOptions = computed(() => catalog.value?.sorts || []);
  const primaryFilters = computed(() => {
    const filters = [];
    if (catalog.value?.hot_tags?.length) {
      filters.push({ id: "hot", name: "热门标签", tags: catalog.value.hot_tags });
    }
    for (const group of catalog.value?.tag_groups || []) {
      if (group.tags?.length && !filters.some(item => item.name === group.name)) {
        filters.push({ id: `group:${group.name}`, name: group.name, tags: group.tags });
      }
    }
    return filters;
  });
  const activeGroup = computed(() => primaryFilters.value.find(item => item.id === primaryFilter.value));
  const activeChildTags = computed(() => activeGroup.value?.tags || []);

  function changePage(target) {
    if (!loading.value && target >= 1 && target <= totalPages.value) updateRoute({ page: target });
  }
  function chooseSource(id) {
    if (source.value !== id) updateRoute({ source: id, sort: "", group: "default", tag: "", page: 1 });
  }
  function chooseSort(id) {
    if (sort.value !== id) updateRoute({ sort: id, page: 1 });
  }
  function choosePrimaryFilter(id) {
    updateRoute({ group: id, tag: "", page: 1 });
  }
  function chooseTag(id) {
    updateRoute({ tag: id, page: 1 });
  }

  watch([source, sort, tag, page], load, { immediate: true });
  onScopeDispose(() => { requestId += 1; });
  return {
    source, sort, tag, primaryFilter, page, loading, error, catalog, totalPages, displayedItems,
    sortOptions, primaryFilters, activeGroup, activeChildTags, changePage, retry: load,
    chooseSource, chooseSort, choosePrimaryFilter, chooseTag,
  };
}
