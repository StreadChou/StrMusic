<script setup>
import { vRevealSelection } from "../../shared/usePageScroll";
import { computed, nextTick, onActivated, ref, watch } from "vue";
import { searchPlatforms } from "../../../logic/searchService";
import { useSearchResults } from "../../../logic/useSearchResults";
import MobileEmptyState from "../components/MobileEmptyState.vue";
import MobileIcon from "../components/MobileIcon.vue";
import MobilePlaylistCard from "../components/MobilePlaylistCard.vue";
import MobileSubHeader from "../components/MobileSubHeader.vue";
import MobileTrackList from "../components/MobileTrackList.vue";
import { showMobileToast } from "../useMobileToast";

const props = defineProps({ route: { type: Object, required: true } });
const emit = defineEmits(["search", "open-playlist", "back"]);
const { query, source, searchType, page, sequenceStart, loading, error, result, totalPages, changePage, retry } =
  useSearchResults(() => props.route);
const draft = ref(query.value);
const input = ref(null);
const scroll = ref(null);
const sourceLabel = computed(
  () => searchPlatforms.find((platform) => platform.id === source.value)?.label || source.value,
);
const items = computed(() => (
  searchType.value === "music"
    ? result.value?.items || []
    : result.value?.playlists || []
));

function submit(value = draft.value) {
  const query = String(value || "").trim();
  if (!query) {
    input.value?.focus();
    showMobileToast("先输入想听的歌曲或歌手");
    return;
  }
  draft.value = query;
  emit("search", query, source.value, searchType.value);
}

function changeType(type) {
  if (type === searchType.value) return;
  emit("search", query.value, source.value, type);
}

function changeSource(id) {
  if (id === source.value) return;
  emit("search", query.value, id, searchType.value);
}

function clear() {
  draft.value = "";
  nextTick(() => input.value?.focus());
}

watch([query, source, searchType, page], () => {
  draft.value = query.value;
  if (scroll.value) scroll.value.scrollTop = 0;
});
onActivated(() => {
  if (!query.value) input.value?.focus();
});
</script>

<template>
  <main ref="scroll" class="mobile-page-scroll mobile-search-page" aria-label="搜索结果">
    <div class="mobile-page-body">
      <MobileSubHeader :title="query ? '搜索结果' : '搜索音乐'" @back="emit('back')">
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
            placeholder="歌曲、歌手或歌单"
            aria-label="搜索歌曲、歌手或歌单"
          />
          <button v-if="draft" type="button" class="search-form-clear" aria-label="清空搜索" @click="clear">
            <MobileIcon name="close" />
          </button>
          <button type="submit" class="search-form-submit">搜索</button>
        </form>
      </section>

      <template v-if="query">
        <section class="search-result-controls">
          <nav class="search-type-tabs" aria-label="搜索类型">
            <button type="button" :aria-pressed="searchType === 'music'" @click="changeType('music')">歌曲</button>
            <button type="button" :aria-pressed="searchType === 'playlist'" @click="changeType('playlist')">歌单</button>
          </nav>
          <span v-if="result && !loading && !error" class="search-result-count">
            {{ result.total || 0 }} 项结果
          </span>
        </section>

        <div v-reveal-selection="source" class="m-pill-row search-result-sources" aria-label="搜索平台">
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
            <button type="button" class="m-secondary-button" @click="retry">重试</button>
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
          <button type="button" :disabled="page <= 1" @click="changePage(page - 1)">上一页</button>
          <span>{{ page }} / {{ totalPages }}</span>
          <button type="button" :disabled="page >= totalPages" @click="changePage(page + 1)">下一页</button>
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
  font-size: 12px;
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
  font-size: 12px;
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
  font-size: 12px;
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
  font-size: 12px;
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
  font-size: 12px;
}

.search-pagination button {
  padding: 6px 11px;
  border: 1px solid var(--m-line);
  border-radius: 999px;
  background: rgba(255, 255, 255, .035);
  color: #c8c6c2;
  font: inherit;
  font-size: 12px;
}

.search-pagination button:disabled {
  opacity: .3;
}

@media (min-width: 560px) {
  .search-playlist-grid {
    grid-template-columns: repeat(auto-fill, minmax(136px, 1fr));
  }
}
</style>
