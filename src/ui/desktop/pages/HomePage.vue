<script setup>
import { useHomeMusic } from "../../../logic/useHomeMusic";
import { defaultDiscoverySource } from "../../../logic/platformOptions";
import { usePlayerStore } from "../../../logic/playerStore";
import { useUserLibrary } from "../../../logic/userLibraryStore";
import HomeFeature from "../../shared/HomeFeature.vue";
import DesktopIcon from "../components/DesktopIcon.vue";
import SearchCover from "../components/SearchCover.vue";
import TrackTable from "../components/TrackTable.vue";

const emit = defineEmits(["open-playlist", "open-nav", "open-liked"]);
const player = usePlayerStore();
const { likedTracks } = useUserLibrary();
const {
  feature, featureMeta, picks, loading, error, loadFeatured, rotate,
  chartTitle, chartSource, chartTracks, chartLoading, chartError, retryChart,
} = useHomeMusic();
</script>

<template>
  <main class="home-page" aria-label="音乐主页">
    <HomeFeature :feature="feature" :meta="featureMeta" :can-rotate="Boolean(picks.length)" :loading="loading" :error="error"
      @open="emit('open-playlist', $event)" @rotate="rotate" @retry="loadFeatured" />
    <section v-if="picks.length">
      <header>
        <h2>精选歌单</h2>
        <button type="button" @click="emit('open-nav', 'playlists')">全部歌单 <DesktopIcon name="forward" /></button>
      </header>
      <div class="picks">
        <button v-for="item in picks" :key="item.id" type="button" class="playlist-card" @click="emit('open-playlist', item)">
          <div class="playlist-card-cover">
            <SearchCover :cover="item.cover" fill />
            <span v-if="item.play_count" class="count"><DesktopIcon name="play" />{{ item.play_count }}</span>
          </div>
          <strong :title="item.title">{{ item.title }}</strong>
          <span>{{ item.song_count ? `${item.song_count} 首歌曲` : item.author || chartSource }}</span>
        </button>
      </div>
    </section>
    <section>
      <header>
        <h2>{{ chartTitle }}</h2>
        <span>{{ chartSource }}</span>
        <button type="button" @click="emit('open-nav', 'rankings')">完整榜单 <DesktopIcon name="forward" /></button>
      </header>
      <div v-if="chartError" class="chart-state" role="alert">{{ chartError }} <button type="button" @click="retryChart">重试</button></div>
      <div v-else-if="!chartTracks.length" class="chart-state" role="status">{{ chartLoading ? '正在加载榜单…' : '暂无榜单曲目' }}</div>
      <TrackTable v-else class="charts" :rows="chartTracks" :source="defaultDiscoverySource" index-mode="rank" :emphasize-top="3" />
    </section>
    <section v-if="likedTracks.length" class="liked">
      <button type="button" @click="emit('open-liked')"><DesktopIcon name="heart" />我喜欢的音乐 · {{ likedTracks.length }} 首</button>
      <button type="button" @click="player.setQueue(likedTracks, { index: 0, autoplay: true })"><DesktopIcon name="play" />播放全部</button>
    </section>
  </main>
</template>

<style scoped>
.home-page { flex: 1; min-height: 0; padding: 14px var(--page-edge) 36px; overflow: auto; scrollbar-width: thin; }
section + section { margin-top: 28px; }
header, header button, .liked, .liked button, .count { display: flex; align-items: center; }
header { margin-bottom: 15px; gap: 14px; }
h2 { font-size: 22px; line-height: 1.4; letter-spacing: -.02em; margin: 0; font-weight: 650; }
header span { color: var(--muted); font-size: 13px; }
header button, .liked button, .chart-state button {
  gap: 4px; margin-left: auto; padding: 4px 0; color: var(--muted); background: transparent;
  border: 0; font-size: 13px; cursor: pointer;
}
header button:hover, .liked button:hover, .chart-state button:hover { color: white; }
header .desktop-icon { width: 16px; }
.picks { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: clamp(12px, 1.6vw, 24px); }
.count { position: absolute; right: 0; bottom: 0; left: 0; padding: 18px 10px 8px; justify-content: end; gap: 4px; font-size: 12px; background: linear-gradient(transparent, #0009); }
.count .desktop-icon { width: 13px; height: 13px; fill: white; }
.charts { height: 334px; }
.chart-state { padding: 24px 0; color: var(--muted); }
.liked { border-top: 1px solid var(--line); padding-top: 16px; }
.liked button:first-child { color: var(--text); margin-left: 0; gap: 10px; }
.liked button:first-child .desktop-icon { fill: var(--red); stroke: var(--red); }
</style>
