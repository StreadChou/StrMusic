<script setup>
import { searchPlatforms } from "../../../logic/searchService";
import { useSearchResults } from "../../../logic/useSearchResults";
import { usePlayerStore } from "../../../logic/playerStore";
import DesktopIcon from "../components/DesktopIcon.vue";
import SearchCover from "../components/SearchCover.vue";

const props = defineProps({
  query: { type: String, required: true },
  source: { type: String, required: true },
  searchType: { type: String, required: true },
});
const emit = defineEmits(["search", "open-playlist"]);
const player = usePlayerStore();
const { page, loading, error, result, totalPages, changePage, retry } = useSearchResults(
  () => props.query,
  () => props.source,
  () => props.searchType,
);
function formatDuration(seconds) {
  const value = Number(seconds) || 0;
  if (!value) return "—";
  return `${String(Math.floor(value / 60)).padStart(2, "0")}:${String(value % 60).padStart(2, "0")}`;
}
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
    <section v-else-if="searchType === 'music'" class="search-results" aria-label="歌曲列表" tabindex="0">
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
          <tr v-for="item in result.items" :key="`${item.source}-${item.id}`" class="search-song-row" :class="{ 'search-song-row--active': player.currentTrack?.id === item.id && player.currentTrack?.source === item.source }" @click="player.play(item)">
            <td>
              <div class="search-song">
                <button type="button" class="search-song-play" aria-label="加入并播放" @click.stop="player.play(item)"><SearchCover :cover="item.cover" /><span class="search-song-play-icon"><DesktopIcon name="play" /></span></button>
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
