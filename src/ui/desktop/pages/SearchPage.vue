<script setup>
import { computed } from "vue";
import { searchPlatforms } from "../../../logic/searchService";
import { useSearchResults } from "../../../logic/useSearchResults";
import SearchCover from "../components/SearchCover.vue";
import TrackTable from "../components/TrackTable.vue";

const props = defineProps({
  query: { type: String, required: true },
  source: { type: String, required: true },
  searchType: { type: String, required: true },
});
const emit = defineEmits(["search", "open-playlist"]);
const { page, loading, error, result, totalPages, changePage, retry } = useSearchResults(
  () => props.query,
  () => props.source,
  () => props.searchType,
);
const sequenceStart = computed(() => {
  const pageSize = Number(result.value?.page_size) || 20;
  const currentPage = Math.max(Number(page.value) || 1, 1);
  return (currentPage - 1) * pageSize + 1;
});
</script>

<template>
  <main class="search-page" aria-label="搜索结果">
    <header class="search-page-header">
      <div class="search-query-line">
        <div class="search-title-group">
          <h1>{{ query }}</h1>
          <nav class="search-type-tabs" aria-label="搜索类型">
            <button type="button" :aria-pressed="searchType === 'music'" @click="emit('search', query, source, 'music')">歌曲</button>
            <button type="button" :aria-pressed="searchType === 'playlist'" @click="emit('search', query, source, 'playlist')">歌单</button>
          </nav>
        </div>
        <span v-if="!loading && !error && result?.total" class="search-count">本页 {{ searchType === 'music' ? result.items.length : result.playlists.length }} 项 · 共 {{ result.total }} 项</span>
      </div>
      <nav class="search-platforms" aria-label="搜索平台">
        <button
          v-for="platform in searchPlatforms"
          :key="platform.id"
          type="button"
          :aria-pressed="source === platform.id"
          @click="emit('search', query, platform.id, searchType)"
        >{{ platform.label }}</button>
      </nav>
    </header>

    <div v-if="loading" class="search-state" role="status"><q-spinner-dots color="primary" size="32px" /><span>正在搜索音乐平台…</span></div>
    <div v-else-if="error" class="search-state search-state-error"><span role="alert">{{ error }}</span><button type="button" @click="retry">重试</button></div>
    <div v-else-if="!result || (searchType === 'music' ? !result.items.length : !result.playlists.length)" class="search-state" role="status">没有找到匹配的{{ searchType === 'music' ? '歌曲' : '歌单' }}</div>
    <section v-else-if="searchType === 'music'" class="search-track-results" aria-label="歌曲列表">
      <TrackTable :rows="result.items" :sequence-start="sequenceStart" aria-label="歌曲列表" />
    </section>
    <section v-else class="search-results" aria-label="歌单列表" tabindex="0">
      <div class="search-playlist-grid">
        <button v-for="playlist in result.playlists" :key="`${playlist.source}-${playlist.id}`" type="button" class="search-playlist-card" @click="emit('open-playlist', playlist)">
          <SearchCover :cover="playlist.cover" />
          <span class="search-playlist-text"><strong :title="playlist.title">{{ playlist.title }}</strong><span>{{ playlist.author || '未知作者' }}</span><small>{{ playlist.song_count || 0 }} 首歌曲</small></span>
        </button>
      </div>
    </section>

    <footer v-if="totalPages > 1 && !error" class="search-pagination">
      <button type="button" :disabled="page <= 1 || loading" @click="changePage(page - 1)">上一页</button>
      <span>第 {{ page }} / {{ totalPages }} 页</span>
      <button type="button" :disabled="page >= totalPages || loading" @click="changePage(page + 1)">下一页</button>
    </footer>
  </main>
</template>
