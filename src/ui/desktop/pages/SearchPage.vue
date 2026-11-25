<script setup>
import { ref, watch } from "vue";
import { searchPlatforms } from "../../../logic/searchService";
import { useSearchResults } from "../../../logic/useSearchResults";
import DesktopIcon from "../components/DesktopIcon.vue";
import SearchCover from "../components/SearchCover.vue";
import SearchField from "../components/SearchField.vue";

const props = defineProps({
  query: { type: String, required: true },
  source: { type: String, required: true },
});
const emit = defineEmits(["back", "search"]);
const draft = ref(props.query);
const { page, loading, error, result, totalPages, changePage, retry } = useSearchResults(
  () => props.query,
  () => props.source,
);
watch(() => props.query, (query) => { draft.value = query; });

function submit(query) {
  draft.value = query;
  if (query !== props.query) emit("search", query, props.source);
  else if (!loading.value) void retry();
}

function formatDuration(seconds) {
  const value = Number(seconds) || 0;
  if (!value) return "—";
  return `${String(Math.floor(value / 60)).padStart(2, "0")}:${String(value % 60).padStart(2, "0")}`;
}
</script>

<template>
  <main class="search-page" aria-label="搜索结果">
    <header class="search-page-header">
      <div class="search-toolbar">
        <button class="search-back-button" type="button" aria-label="返回主页" @click="emit('back')">
          <DesktopIcon name="back" />
        </button>
        <SearchField v-model="draft" class="search-toolbar-field" @search="submit" />
      </div>
      <div class="search-query-line">
        <h1>{{ query }}</h1>
        <span v-if="!loading && !error && result?.total" class="search-count">本页 {{ result.items.length }} 首 · 共 {{ result.total }} 首</span>
      </div>
      <nav class="search-platforms" aria-label="搜索平台">
        <button
          v-for="platform in searchPlatforms"
          :key="platform.id"
          type="button"
          :aria-pressed="source === platform.id"
          @click="emit('search', query, platform.id)"
        >{{ platform.label }}</button>
      </nav>
    </header>

    <div v-if="loading" class="search-state" role="status"><q-spinner-dots color="primary" size="32px" /><span>正在搜索音乐平台…</span></div>
    <div v-else-if="error" class="search-state search-state-error"><span role="alert">{{ error }}</span><button type="button" @click="retry">重试</button></div>
    <div v-else-if="!result?.items.length" class="search-state" role="status">没有找到匹配的歌曲</div>
    <section v-else class="search-results" aria-label="歌曲列表" tabindex="0">
      <table class="search-result-table">
        <thead>
          <tr>
            <th scope="col" class="search-title-column">标题</th>
            <th scope="col">歌手</th>
            <th scope="col">专辑</th>
            <th scope="col" class="search-like-column" title="喜欢功能暂未开放">喜欢</th>
            <th scope="col" class="search-duration-column">时长</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="item in result.items" :key="`${item.source}-${item.id}`">
            <td>
              <div class="search-song">
                <SearchCover :cover="item.cover" />
                <div class="search-song-text">
                  <strong :title="item.title">{{ item.title }}</strong>
                  <span v-if="item.album" class="search-song-album" aria-hidden="true">{{ item.album }}</span>
                </div>
              </div>
            </td>
            <td :title="item.artist">{{ item.artist || "未知歌手" }}</td>
            <td :title="item.album">{{ item.album || "未知专辑" }}</td>
            <td class="search-like-column"><DesktopIcon name="heart" /></td>
            <td class="search-duration-column">{{ formatDuration(item.duration_seconds) }}</td>
          </tr>
        </tbody>
      </table>
    </section>

    <footer v-if="totalPages > 1 && !error" class="search-pagination">
      <button type="button" :disabled="page <= 1 || loading" @click="changePage(page - 1)">上一页</button>
      <span>第 {{ page }} / {{ totalPages }} 页</span>
      <button type="button" :disabled="page >= totalPages || loading" @click="changePage(page + 1)">下一页</button>
    </footer>
  </main>
</template>
