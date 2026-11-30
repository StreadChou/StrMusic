<script setup>
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import {
  defaultSearchSource,
  defaultSearchType,
  searchMusic,
  searchPlatforms,
} from "../../../logic/searchService";
import MobileEmptyState from "../components/MobileEmptyState.vue";
import MobileIcon from "../components/MobileIcon.vue";
import MobilePlaylistCard from "../components/MobilePlaylistCard.vue";
import MobileSubHeader from "../components/MobileSubHeader.vue";
import MobileTrackList from "../components/MobileTrackList.vue";
import { showMobileToast } from "../useMobileToast";

const props = defineProps({
  query: { type: String, default: "" },
  source: { type: String, default: defaultSearchSource },
  searchType: { type: String, default: defaultSearchType },
});
const emit = defineEmits(["search", "open-playlist", "back"]);

const draft = ref(props.query);
const input = ref(null);
const loading = ref(false);
const error = ref("");
const result = ref(null);
const activePage = ref(1);
let requestId = 0;

const sourceLabel = computed(
  () => searchPlatforms.find((platform) => platform.id === props.source)?.label || props.source,
);
const totalPages = computed(() => result.value?.total_pages || 1);
const sequenceStart = computed(() => {
  const pageSize = Number(result.value?.page_size) || 20;
  return (Math.max(activePage.value, 1) - 1) * pageSize + 1;
});
const hasQuery = computed(() => Boolean(props.query.trim()));
const items = computed(() => (
  props.searchType === "music"
    ? result.value?.items || []
    : result.value?.playlists || []
));

async function load(page = activePage.value) {
  if (!props.query.trim()) {
    result.value = null;
    loading.value = false;
    error.value = "";
    return;
  }
  const id = ++requestId;
  loading.value = true;
  error.value = "";
  try {
    const response = await searchMusic({
      query: props.query,
      source: props.source,
      searchType: props.searchType,
      page,
    });
    if (id !== requestId) return;
    if (page > response.total_pages && response.total_pages > 0) {
      await load(response.total_pages);
      return;
    }
    result.value = response;
    activePage.value = response.page || page;
  } catch (cause) {
    if (id === requestId) {
      error.value = String(cause?.message || cause || "搜索失败，请稍后重试");
    }
  } finally {
    if (id === requestId) loading.value = false;
  }
}

function submit(value = draft.value) {
  const query = String(value || "").trim();
  if (!query) {
    input.value?.focus();
    showMobileToast("先输入想听的歌曲或歌手");
    return;
  }
  draft.value = query;
  emit("search", query, props.source, props.searchType);
}

function changeType(type) {
  if (type === props.searchType) return;
  emit("search", props.query, props.source, type);
}

function changeSource(source) {
  if (source === props.source) return;
  emit("search", props.query, source, props.searchType);
}

function clear() {
  draft.value = "";
  nextTick(() => input.value?.focus());
}

function changePage(target) {
  if (loading.value || target < 1 || target > totalPages.value) return;
  void load(target);
}

watch(() => props.query, (query) => {
  draft.value = query;
  activePage.value = 1;
  void load(1);
}, { immediate: true });

watch([() => props.source, () => props.searchType], () => {
  activePage.value = 1;
  void load(1);
});

onBeforeUnmount(() => {
  requestId += 1;
});
</script>

<template>
  <main class="mobile-page-scroll mobile-search-page" aria-label="搜索结果">
    <div class="mobile-page-body">
      <MobileSubHeader title="搜索结果" kicker="SEARCH / RESULTS" @back="emit('back')">
        <template #actions>
          <span class="search-top-note">{{ sourceLabel }}</span>
        </template>
      </MobileSubHeader>

      <section class="search-panel">
        <form class="search-form" role="search" @submit.prevent="submit()">
          <span class="search-form-icon"><MobileIcon name="search" /></span>
          <input
            ref="input"
            v-model="draft"
            type="search"
            inputmode="search"
            autocomplete="off"
            placeholder="歌曲、歌手或专辑"
            aria-label="搜索歌曲、歌手或专辑"
          />
          <button v-if="draft" type="button" class="search-form-clear" aria-label="清空搜索" @click="clear">
            <MobileIcon name="close" />
          </button>
          <button type="submit" class="search-form-submit">搜索</button>
        </form>
      </section>

      <template v-if="hasQuery">
        <section class="search-result-controls">
          <nav class="search-type-tabs" aria-label="搜索类型">
            <button type="button" :aria-pressed="searchType === 'music'" @click="changeType('music')">歌曲</button>
            <button type="button" :aria-pressed="searchType === 'playlist'" @click="changeType('playlist')">歌单</button>
          </nav>
          <span v-if="result && !loading && !error" class="search-result-count">
            {{ result.total || 0 }} 项结果
          </span>
        </section>

        <div class="m-pill-row search-result-sources" aria-label="搜索平台">
          <button
            v-for="platform in searchPlatforms"
            :key="platform.id"
            type="button"
            class="m-pill"
            :aria-pressed="source === platform.id"
            @click="changeSource(platform.id)"
          >{{ platform.label }}</button>
        </div>

        <section class="search-result-body" aria-live="polite">
          <div v-if="loading" class="search-result-state">
            <span class="m-spinner"></span>
            <span>正在 {{ sourceLabel }} 寻找「{{ query }}」…</span>
          </div>
          <div v-else-if="error" class="m-state">
            <span class="m-state-mark"><MobileIcon name="close" /></span>
            <strong>搜索暂时没有回应</strong>
            <p>{{ error }}</p>
            <button type="button" class="m-secondary-button" @click="load(activePage)">重试</button>
          </div>
          <template v-else-if="items.length">
            <MobileTrackList
              v-if="searchType === 'music'"
              :tracks="items"
              :source="source"
              :source-name="sourceLabel"
              :sequence-start="sequenceStart"
            />
            <div v-else class="search-playlist-grid">
              <MobilePlaylistCard
                v-for="playlist in items"
                :key="`${playlist.source}-${playlist.id}`"
                :playlist="playlist"
                @open="emit('open-playlist', $event)"
              />
            </div>
          </template>
          <MobileEmptyState
            v-else
            :icon="searchType === 'music' ? 'music' : 'playlist'"
            :title="`没有找到「${query}」`"
            :description="`换一个关键词，或试试其他平台。当前正在搜索 ${sourceLabel}。`"
          />
        </section>

        <footer v-if="totalPages > 1 && !error && !loading" class="search-pagination">
          <button type="button" :disabled="activePage <= 1" @click="changePage(activePage - 1)">上一页</button>
          <span>{{ activePage }} / {{ totalPages }}</span>
          <button type="button" :disabled="activePage >= totalPages" @click="changePage(activePage + 1)">下一页</button>
        </footer>
      </template>
    </div>
  </main>
</template>

<style scoped>
.mobile-search-page {
  background:
    radial-gradient(circle at 80% 4%, rgba(255, 77, 99, .1), transparent 28%),
    transparent;
}

.search-top-note {
  color: #70717d;
  font-family: "SFMono-Regular", monospace;
  font-size: 8px;
  letter-spacing: .08em;
}

.search-panel {
  padding: 13px 20px 12px;
}

.search-form {
  display: flex;
  min-height: 52px;
  align-items: center;
  gap: 7px;
  padding: 5px 5px 5px 14px;
  border: 1px solid rgba(255, 255, 255, .11);
  border-radius: 17px;
  background: rgba(255, 255, 255, .055);
  box-shadow: 0 14px 36px rgba(0, 0, 0, .13);
  -webkit-backdrop-filter: blur(16px);
  backdrop-filter: blur(16px);
}

.search-form:focus-within {
  border-color: rgba(255, 77, 99, .42);
  box-shadow: 0 0 0 3px rgba(255, 77, 99, .08), 0 14px 36px rgba(0, 0, 0, .13);
}

.search-form-icon {
  display: grid;
  place-items: center;
  color: #777884;
}

.search-form-icon .mobile-icon {
  width: 18px;
  height: 18px;
}

.search-form input {
  min-width: 0;
  flex: 1;
  padding: 0 3px;
  border: 0;
  outline: 0;
  background: transparent;
  color: #f6f4f0;
  font: inherit;
  font-size: 13px;
}

.search-form input::placeholder {
  color: #646571;
}

.search-form input::-webkit-search-cancel-button {
  display: none;
}

.search-form-clear {
  display: grid;
  width: 28px;
  height: 28px;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: rgba(255, 255, 255, .06);
  color: #858691;
}

.search-form-clear .mobile-icon {
  width: 13px;
  height: 13px;
}

.search-form-submit {
  align-self: stretch;
  min-width: 62px;
  border: 0;
  border-radius: 13px;
  background: var(--m-red);
  color: #fff;
  font: inherit;
  font-size: 10px;
  font-weight: 640;
  cursor: pointer;
}

.search-result-controls {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 12px 20px 10px;
}

.search-type-tabs {
  display: inline-flex;
  gap: 17px;
}

.search-type-tabs button {
  padding: 3px 0 5px;
  border: 0;
  border-bottom: 2px solid transparent;
  background: transparent;
  color: #777884;
  font: inherit;
  font-size: 12px;
  font-weight: 600;
}

.search-type-tabs button[aria-pressed="true"] {
  border-bottom-color: var(--m-red);
  color: #f4f2ee;
}

.search-result-count {
  color: #686974;
  font-size: 9px;
}

.search-result-sources {
  padding-bottom: 3px;
}

.search-result-body {
  min-height: 280px;
  padding-top: 12px;
}

.search-result-state {
  display: flex;
  min-height: 230px;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 13px;
  color: #82838f;
  font-size: 10px;
}

.search-playlist-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 22px 13px;
  padding: 0 18px;
}

.search-pagination {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 18px;
  padding: 24px 20px 8px;
  color: #6d6e79;
  font-size: 9px;
}

.search-pagination button {
  padding: 6px 11px;
  border: 1px solid var(--m-line);
  border-radius: 999px;
  background: rgba(255, 255, 255, .035);
  color: #c8c6c2;
  font: inherit;
  font-size: 9px;
}

.search-pagination button:disabled {
  opacity: .3;
}

@media (min-width: 560px) {
  .search-playlist-grid {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
}
</style>
