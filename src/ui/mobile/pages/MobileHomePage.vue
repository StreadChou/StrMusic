<script setup>
import { computed } from "vue";
import { useHomeMusic } from "../../../logic/useHomeMusic";
import { defaultDiscoverySource } from "../../../logic/platformOptions";
import { useUserLibrary } from "../../../logic/userLibraryStore";
import HomeFeature from "../../shared/HomeFeature.vue";
import MobileAppHeader from "../components/MobileAppHeader.vue";
import MobileIcon from "../components/MobileIcon.vue";
import MobileCover from "../components/MobileCover.vue";
import MobileTrackRow from "../components/MobileTrackRow.vue";
import MobileUserCover from "../components/MobileUserCover.vue";

const emit = defineEmits([
  "search", "open-menu", "open-profile", "open-playlist", "open-user-playlist", "open-liked", "open-nav",
]);
const {
  feature, featureMeta, picks, loading, error, loadFeatured, rotate,
  chartTitle, chartSource, chartTracks, chartLoading, chartError, retryChart,
} = useHomeMusic();
const { likedPlaylist, playlists } = useUserLibrary();
const personal = computed(() => [likedPlaylist.value, ...playlists.value.slice(0, 3)]
  .filter(item => item?.trackCount));
</script>

<template>
  <main class="mobile-page-scroll" aria-label="音乐主页">
    <div class="mobile-page-body">
      <MobileAppHeader @open-menu="emit('open-menu')" @search="emit('search', $event)" @open-profile="emit('open-profile')" />
      <HomeFeature :feature="feature" :meta="featureMeta" :can-rotate="Boolean(picks.length)" :loading="loading" :error="error"
        @open="emit('open-playlist', $event)" @rotate="rotate" @retry="loadFeatured" />
      <section v-if="personal.length" class="personal">
        <button v-for="item in personal" :key="item.id" type="button"
          @click="item.kind === 'liked' ? emit('open-liked') : emit('open-user-playlist', item)">
          <MobileUserCover :playlist="item" />{{ item.title }}
        </button>
      </section>
      <section v-if="picks.length" class="m-section">
        <header class="m-section-head">
          <h2>精选歌单</h2>
          <button type="button" class="m-text-button" @click="emit('open-nav', 'playlists')">
            全部歌单<MobileIcon name="forward" />
          </button>
        </header>
        <div data-page-scroll class="picks">
          <button v-for="item in picks" :key="item.id" type="button" @click="emit('open-playlist', item)">
            <MobileCover :cover="item.cover" />
            <strong :title="item.title">{{ item.title }}</strong>
            <small>{{ item.song_count ? `${item.song_count} 首歌曲` : item.author || chartSource }}</small>
          </button>
        </div>
      </section>
      <section class="m-section">
        <header class="m-section-head">
          <h2>{{ chartTitle }}</h2>
          <button type="button" class="m-text-button" @click="emit('open-nav', 'rankings')">
            完整榜单<MobileIcon name="forward" />
          </button>
        </header>
        <div v-if="chartError" class="m-state" role="alert">
          <p>{{ chartError }}</p>
          <button type="button" class="m-secondary-button" @click="retryChart">重试</button>
        </div>
        <div v-else-if="!chartTracks.length" class="m-state" role="status">{{ chartLoading ? '正在加载榜单…' : '暂无榜单曲目' }}</div>
        <div v-else class="tracks">
          <MobileTrackRow v-for="(track, index) in chartTracks" :key="track.id" :track="track" :index="index"
            :source="defaultDiscoverySource" :source-name="chartSource" :rank="Number(track.rank) || index + 1"
            :emphasize-top="3" :queue="chartTracks" />
        </div>
      </section>
    </div>
  </main>
</template>

<style scoped>
.m-section-head { align-items: center; margin-bottom: 10px; }
h2 { margin: 0; font-size: 20px; line-height: 1.4; font-weight: 650; letter-spacing: -.02em; }
.personal, .picks {
  display: grid;
  grid-auto-flow: column;
  grid-auto-columns: clamp(116px, 32vw, 160px);
  gap: 12px;
  overflow-x: auto;
  scroll-snap-type: x proximity;
  scroll-padding-inline: 18px;
  padding-inline: 18px;
  scrollbar-width: none;
}
.personal { margin-top: 18px; grid-auto-columns: minmax(0, 1fr); grid-template-columns: repeat(2, minmax(0, 1fr)); grid-auto-flow: row; }
.personal button, .picks button {
  border: 0;
  background: transparent;
  text-align: left;
  padding: 0;
  color: inherit;
  cursor: pointer;
  scroll-snap-align: start;
}
.personal button { display: flex; gap: 8px; align-items: center; font-size: 13px; overflow: hidden; white-space: nowrap; }
.personal .m-user-cover { width: 40px; height: 40px; flex: none; border-radius: 8px; }
.picks .m-cover { width: 100%; aspect-ratio: 1; border-radius: 12px; }
.picks strong, .picks small { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.picks strong { font-size: 14px; margin-top: 9px; font-weight: 590; }
.picks small { color: var(--m-muted); font-size: 12px; margin-top: 2px; }
.tracks { padding: 0 12px; }
</style>
