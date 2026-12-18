<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { defaultDiscoverySource, discoveryPlatforms } from "../../../logic/platformOptions";
import { usePlaylistCatalog } from "../../../logic/usePlaylistCatalog";
import SearchCover from "../components/SearchCover.vue";

const emit = defineEmits(["open-playlist"]);
const source = ref(defaultDiscoverySource);
const sort = ref("hot");
const tag = ref("");
const primaryFilter = ref("default");
const secondaryTabsRef = ref(null);
const canScrollSecondaryLeft = ref(false);
const canScrollSecondaryRight = ref(false);
const { page, loading, error, catalog, totalPages, changePage, retry } = usePlaylistCatalog(
  () => source.value,
  () => sort.value,
  () => tag.value,
);

const currentSource = computed(() => discoveryPlatforms.find((item) => item.id === source.value));
const sortOptions = computed(() => catalog.value?.sorts || []);
const primaryFilters = computed(() => [
  ...(catalog.value?.hot_tags?.length ? [{ id: "hot", name: "热门标签" }] : []),
  ...(catalog.value?.tag_groups || [])
    .filter((group) => group.tags?.length)
    .map((group) => ({ id: `group:${group.name}`, name: group.name })),
]);
const activeChildTags = computed(() => {
  if (primaryFilter.value === "default") return [];
  if (primaryFilter.value === "hot") return catalog.value?.hot_tags || [];
  const groupName = primaryFilter.value.slice("group:".length);
  return catalog.value?.tag_groups?.find((group) => group.name === groupName)?.tags || [];
});
const visibleChildTags = computed(() => {
  return activeChildTags.value;
});
watch(primaryFilters, (filters) => {
  if (!catalog.value || !filters.length) return;
  if (primaryFilter.value !== "default" && !filters.some((item) => item.id === primaryFilter.value)) {
    primaryFilter.value = "default";
    tag.value = "";
  }
}, { immediate: true });

function chooseSource(id) {
  if (source.value === id) return;
  source.value = id;
  sort.value = "";
  tag.value = "";
  primaryFilter.value = "default";
}
function chooseSort(id) {
  sort.value = id;
  tag.value = "";
}
function chooseTag(id) {
  tag.value = tag.value === id ? "" : id;
}
function choosePrimaryFilter(id) {
  primaryFilter.value = id;
  tag.value = "";
}
function updateSecondaryScroll() {
  const element = secondaryTabsRef.value;
  if (!element) {
    canScrollSecondaryLeft.value = false;
    canScrollSecondaryRight.value = false;
    return;
  }
  const maxScrollLeft = Math.max(0, element.scrollWidth - element.clientWidth);
  canScrollSecondaryLeft.value = element.scrollLeft > 1;
  canScrollSecondaryRight.value = maxScrollLeft - element.scrollLeft > 1;
}
function scrollSecondary(direction) {
  const element = secondaryTabsRef.value;
  if (!element) return;
  element.scrollBy({ left: direction * Math.max(180, element.clientWidth * 0.72), behavior: "smooth" });
}
watch(visibleChildTags, () => {
  void nextTick(() => {
    if (secondaryTabsRef.value) secondaryTabsRef.value.scrollLeft = 0;
    updateSecondaryScroll();
  });
}, { flush: "post" });
onMounted(() => {
  window.addEventListener("resize", updateSecondaryScroll);
  void nextTick(updateSecondaryScroll);
});
onBeforeUnmount(() => window.removeEventListener("resize", updateSecondaryScroll));
function playCount(value) {
  if (!value) return "";
  return `${value} 播放`;
}
</script>

<template>
  <main class="playlist-hub" aria-label="歌单广场">
    <section class="playlist-controls" aria-label="歌单筛选">
      <div class="playlist-filter-row playlist-primary-row">
        <div class="playlist-filter-main">
          <label class="playlist-platform-picker">
            <select :value="source" aria-label="选择音乐平台" @change="chooseSource($event.target.value)">
              <option v-for="item in discoveryPlatforms" :key="item.id" :value="item.id">{{ item.label }}</option>
            </select>
          </label>
          <nav class="playlist-primary-tabs" aria-label="歌单分类">
            <button type="button" class="playlist-default-filter" :class="{ active: primaryFilter === 'default' }" @click="choosePrimaryFilter('default')">默认</button>
            <button v-for="item in primaryFilters" :key="item.id" type="button" :class="{ active: primaryFilter === item.id }" @click="choosePrimaryFilter(item.id)">{{ item.name }}</button>
          </nav>
        </div>
        <aside class="playlist-sort-side" aria-label="排序方式">
          <nav class="playlist-sort-tabs">
            <button v-for="item in sortOptions" :key="item.id" type="button" :class="{ active: (sort || sortOptions[0]?.id) === item.id }" @click="chooseSort(item.id)">{{ item.name }}</button>
          </nav>
        </aside>
      </div>
      <div v-if="visibleChildTags.length" class="playlist-filter-row playlist-secondary-row">
        <button v-if="canScrollSecondaryLeft" type="button" class="playlist-secondary-arrow" aria-label="向左滚动标签" @click="scrollSecondary(-1)">‹</button>
        <nav ref="secondaryTabsRef" class="playlist-secondary-tabs" aria-label="歌单二级标签" @scroll="updateSecondaryScroll">
          <button v-for="item in visibleChildTags" :key="item.id" type="button" :class="{ active: tag === item.id }" @click="chooseTag(item.id)">{{ item.name }}</button>
        </nav>
        <button v-if="canScrollSecondaryRight" type="button" class="playlist-secondary-arrow" aria-label="向右滚动标签" @click="scrollSecondary(1)">›</button>
      </div>
    </section>

    <div v-if="loading" class="playlist-state" role="status"><q-spinner-dots color="primary" size="32px" /><span>正在整理 {{ currentSource?.label }} 的歌单…</span></div>
    <div v-else-if="error" class="playlist-state playlist-state-error" role="alert"><span>{{ error }}</span><button type="button" @click="retry">重试</button></div>
    <div v-else-if="!catalog?.items?.length" class="playlist-state" role="status"><span>暂时没有找到歌单，换一个平台或标签试试。</span></div>
    <section v-else class="playlist-grid" aria-label="歌单列表">
      <button v-for="item in catalog.items" :key="`${item.source}-${item.id}`" type="button" class="playlist-card" @click="emit('open-playlist', item)">
        <div class="playlist-card-cover"><SearchCover :cover="item.cover" fill /><span v-if="item.play_count" class="playlist-card-count">{{ playCount(item.play_count) }}</span></div>
        <strong :title="item.title">{{ item.title }}</strong>
        <span>{{ item.author || currentSource?.label }}<template v-if="item.song_count"> · {{ item.song_count }} 首</template></span>
      </button>
    </section>

    <footer v-if="totalPages > 1 && !error" class="playlist-pagination">
      <button type="button" :disabled="page <= 1 || loading" @click="changePage(page - 1)">上一页</button>
      <span>第 {{ page }} / {{ totalPages }} 页 · 共 {{ catalog?.total || 0 }} 张</span>
      <button type="button" :disabled="page >= totalPages || loading" @click="changePage(page + 1)">下一页</button>
    </footer>
  </main>
</template>
