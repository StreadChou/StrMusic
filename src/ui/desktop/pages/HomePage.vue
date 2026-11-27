<script setup>
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { usePlayerStore } from "../../../logic/playerStore";
import { discoverPlaylists, playlistSources } from "../../../logic/playlistService";
import { loadSearchCover, defaultSearchSource, searchPlatforms } from "../../../logic/searchService";
import { useRankings } from "../../../logic/useRankings";
import { useUserLibrary } from "../../../logic/userLibraryStore";
import DesktopIcon from "../components/DesktopIcon.vue";
import PlayingWave from "../components/PlayingWave.vue";
import SearchCover from "../components/SearchCover.vue";

const emit = defineEmits(["open-playlist", "open-nav"]);
const player = usePlayerStore();
const { likedPlaylist, playlists, likedTracks } = useUserLibrary();

const now = ref(new Date());
const catalog = ref(null);
const catalogLoading = ref(true);
const catalogError = ref("");
const featureIndex = ref(0);
const featureCover = ref("");
const featuredInitialized = ref(false);
const featureNotes = [
  "把灯光调暗一点，让熟悉的旋律慢慢铺开。",
  "给忙碌的一天留一条安静的出口。",
  "今天的背景音，一点松弛，一点旧时光。",
  "戴上耳机，这是属于此刻的一段私人时间。",
  "不追赶什么，只把喜欢的歌收进今晚。",
];
const momentBarHeights = [20, 34, 15, 28, 42, 24, 36, 18, 30, 44, 22, 33, 16, 27];
let catalogRequestId = 0;
let coverRequestId = 0;
let clockTimer = 0;

const {
  tracks: rankingTracks,
  boardLoading,
  trackLoading,
  boardError,
  trackError,
  selectedBoard,
  retryBoards,
  retryTracks,
} = useRankings(() => defaultSearchSource);

const clockText = computed(() => {
  const hour = String(now.value.getHours()).padStart(2, "0");
  const minute = String(now.value.getMinutes()).padStart(2, "0");
  return `${hour}:${minute}`;
});

const dateText = computed(() => new Intl.DateTimeFormat("zh-CN", {
  month: "long",
  day: "numeric",
  weekday: "long",
}).format(now.value));

const issueLabel = computed(() => {
  const month = String(now.value.getMonth() + 1).padStart(2, "0");
  const day = String(now.value.getDate()).padStart(2, "0");
  return `${month} / ${day}`;
});

const greeting = computed(() => {
  const hour = now.value.getHours();
  if (hour < 5) return "夜深了";
  if (hour < 9) return "早上好";
  if (hour < 12) return "上午好";
  if (hour < 14) return "中午好";
  if (hour < 18) return "下午好";
  return "晚上好";
});

const moment = computed(() => {
  const hour = now.value.getHours();
  if (hour < 5) {
    return {
      kicker: "LATE NIGHT / 深夜频道",
      title: "把世界暂时调成静音",
      subtitle: "如果还醒着，就让一段旋律陪你走完今天。",
    };
  }
  if (hour < 9) {
    return {
      kicker: "MORNING TONE / 清晨频道",
      title: "让今天慢慢展开",
      subtitle: "先用一首轻盈的歌，把早晨的节奏找回来。",
    };
  }
  if (hour < 12) {
    return {
      kicker: "FOCUS MODE / 上午频道",
      title: "给思绪一点从容",
      subtitle: "适合专注的声音，已经替你留好位置。",
    };
  }
  if (hour < 14) {
    return {
      kicker: "SLOW HOUR / 午间频道",
      title: "把时间调慢一点",
      subtitle: "暂时离开待办清单，听一首不赶时间的歌。",
    };
  }
  if (hour < 18) {
    return {
      kicker: "AFTERNOON GLOW / 午后频道",
      title: "给灵感留个入口",
      subtitle: "让旋律接住还没说完的想法，慢慢向前。",
    };
  }
  return {
    kicker: "EVENING RADIO / 夜晚频道",
    title: "把今晚交给音乐",
    subtitle: "灯亮着，歌放着，一天里最松弛的时刻开始了。",
  };
});

const feature = computed(() => {
  const items = catalog.value?.items || [];
  return items[featureIndex.value] || null;
});

const featureNotesForToday = computed(
  () => featureNotes[featureIndex.value % featureNotes.length],
);

const featureSourceLabel = computed(() => {
  const sourceId = feature.value?.source;
  return playlistSources.find((source) => source.id === sourceId)?.label
    || feature.value?.source_name
    || "精选歌单";
});

const featureMeta = computed(() => {
  if (!feature.value) return "";
  const author = feature.value.author || "StrMusic";
  const count = Number(feature.value.song_count) || 0;
  return [author, count ? `${count} 首歌曲` : "", featureSourceLabel.value].filter(Boolean).join(" · ");
});

const featureIndexLabel = computed(() => String(featureIndex.value + 1).padStart(2, "0"));

const pickItems = computed(() => {
  const items = catalog.value?.items || [];
  return items
    .filter((_, index) => index !== featureIndex.value)
    .slice(0, 8)
    .map((item, index) => ({
      item,
      serial: String(index + 2).padStart(2, "0"),
    }));
});

const likedCount = computed(() => Number(likedPlaylist.value?.trackCount) || 0);
const customPlaylistCount = computed(() => playlists.value.length);
const platformOnlineLabel = computed(() => `${searchPlatforms.length} 个平台已接入`);
const chartSourceLabel = computed(
  () => searchPlatforms.find((platform) => platform.id === defaultSearchSource)?.label || "平台榜单",
);
const chartBoardName = computed(() => selectedBoard.value?.name || "实时热度");
const chartTracks = computed(() => rankingTracks.value.slice(0, 5));
const chartLoading = computed(() => boardLoading.value || trackLoading.value);
const chartError = computed(() => boardError.value || trackError.value);
const exploreLinks = computed(() => [
  {
    id: "playlists",
    icon: "playlist",
    title: "歌单广场",
    description: "浏览五个平台的心情与主题",
  },
  {
    id: "rankings",
    icon: "ranking",
    title: "排行榜",
    description: `${chartSourceLabel.value} · ${chartBoardName.value}`,
  },
  {
    id: "music-sources",
    icon: "source",
    title: "音乐源",
    description: "管理你的自定义播放来源",
  },
]);

function refreshClock() {
  now.value = new Date();
}

async function loadFeatured() {
  const requestId = ++catalogRequestId;
  catalogLoading.value = true;
  catalogError.value = "";
  try {
    const result = await discoverPlaylists({
      source: defaultSearchSource,
      sort: "hot",
      page: 1,
    });
    if (requestId !== catalogRequestId) return;
    catalog.value = result;
    const items = result.items || [];
    if (items.length && (!featuredInitialized.value || featureIndex.value >= items.length)) {
      const today = new Date();
      const daySerial = today.getFullYear() * 372 + today.getMonth() * 31 + today.getDate();
      featureIndex.value = daySerial % items.length;
      featuredInitialized.value = true;
    }
  } catch (cause) {
    if (requestId === catalogRequestId) {
      catalogError.value = String(cause?.message || cause || "精选歌单加载失败");
    }
  } finally {
    if (requestId === catalogRequestId) catalogLoading.value = false;
  }
}

function nextFeature() {
  const itemCount = catalog.value?.items?.length || 0;
  if (itemCount < 2) return;
  featureIndex.value = (featureIndex.value + 1) % itemCount;
}

function openFeature() {
  if (!feature.value) return;
  emit("open-playlist", feature.value);
}

function openPick(item) {
  emit("open-playlist", item);
}

function openNav(id) {
  emit("open-nav", id);
}

function startLikedMix() {
  if (!likedTracks.value.length) {
    openNav("library");
    return;
  }
  player.setQueue(likedTracks.value, { index: 0, autoplay: true });
}

function sourceNameFor(sourceId) {
  return playlistSources.find((source) => source.id === sourceId)?.label
    || searchPlatforms.find((platform) => platform.id === sourceId)?.label
    || sourceId;
}

function playChartTrack(track) {
  player.play({
    ...track,
    source: defaultSearchSource,
    source_name: chartSourceLabel.value,
  });
}

function isCurrentChartTrack(track) {
  const current = player.currentTrack;
  return Boolean(
    current
    && current.source === defaultSearchSource
    && String(current.id) === String(track.id),
  );
}

function retryChart() {
  if (boardError.value) retryBoards();
  else retryTracks();
}

function formatDuration(seconds) {
  const value = Math.max(0, Math.round(Number(seconds) || 0));
  if (!value) return "—";
  return `${String(Math.floor(value / 60)).padStart(2, "0")}:${String(value % 60).padStart(2, "0")}`;
}

watch(feature, async (item, _, onCleanup) => {
  let active = true;
  onCleanup(() => {
    active = false;
  });
  const requestId = ++coverRequestId;
  featureCover.value = "";
  if (!item?.cover) return;
  const cover = await loadSearchCover(item.cover).catch(() => null);
  if (active && requestId === coverRequestId) featureCover.value = cover || "";
}, { immediate: true });

onMounted(() => {
  refreshClock();
  clockTimer = window.setInterval(refreshClock, 30_000);
  void loadFeatured();
});

onBeforeUnmount(() => {
  window.clearInterval(clockTimer);
  catalogRequestId += 1;
  coverRequestId += 1;
});
</script>

<template>
  <main class="home-page" aria-label="音乐主页">
    <header class="home-intro">
      <div class="home-intro-copy">
        <p class="home-eyebrow">
          <span class="home-pulse" aria-hidden="true"></span>
          STRMUSIC / YOUR DAILY RADIO
        </p>
        <h1>{{ greeting }}，<span>听点什么？</span></h1>
      </div>
      <div class="home-intro-side">
        <span class="home-date">{{ dateText }}</span>
        <span class="home-platforms">
          <i aria-hidden="true"></i>
          {{ platformOnlineLabel }}
        </span>
      </div>
    </header>

    <div class="home-hero">
      <section class="home-feature" :aria-busy="catalogLoading">
        <div v-if="featureCover" class="feature-backdrop" aria-hidden="true">
          <img :src="featureCover" alt="" />
        </div>
        <div class="feature-copy">
          <div class="feature-kicker">
            <span>TODAY'S ROTATION</span>
            <span>{{ issueLabel }}</span>
          </div>

          <template v-if="feature">
            <div class="feature-heading-row">
              <span class="feature-index" aria-hidden="true">{{ featureIndexLabel }}</span>
              <div class="feature-title-copy">
                <h2 :title="feature.title">{{ feature.title }}</h2>
                <p>{{ featureMeta }}</p>
              </div>
            </div>
            <p class="feature-note">{{ featureNotesForToday }}</p>
            <div class="feature-actions">
              <button type="button" class="feature-primary" @click="openFeature">
                打开歌单
                <DesktopIcon name="arrow" />
              </button>
              <button
                type="button"
                class="feature-secondary"
                :disabled="(catalog?.items?.length || 0) < 2"
                @click="nextFeature"
              >
                <DesktopIcon name="shuffle" />
                换一张
              </button>
            </div>
          </template>

          <div v-else-if="catalogLoading" class="feature-loading" role="status">
            <span class="home-shimmer feature-loading-title"></span>
            <span class="home-shimmer feature-loading-meta"></span>
            <span class="home-shimmer feature-loading-note"></span>
            <span class="feature-loading-label">正在调好今天的频道…</span>
          </div>

          <div v-else class="feature-error" role="alert">
            <span class="feature-error-label">ON HOLD</span>
            <h2>今天的好歌还在路上</h2>
            <p>{{ catalogError || "暂时无法加载精选歌单，请稍后再试。" }}</p>
            <button type="button" @click="loadFeatured">重新加载</button>
          </div>
        </div>

        <div class="feature-art" aria-hidden="true">
          <span class="feature-art-label">STRMUSIC SELECTS</span>
          <span class="feature-record"></span>
          <div class="feature-artwork">
            <SearchCover :cover="feature?.cover || null" fill />
            <span class="feature-artwork-shade"></span>
            <span class="feature-artwork-source">{{ featureSourceLabel }}</span>
          </div>
          <span class="feature-art-caption">把时间交给音乐。</span>
        </div>
      </section>

      <aside class="home-moment" aria-label="此刻推荐">
        <header class="moment-header">
          <span>{{ moment.kicker }}</span>
          <span class="moment-live"><i aria-hidden="true"></i> ON AIR</span>
        </header>

        <div class="moment-orbit">
          <span class="moment-ring moment-ring--outer" aria-hidden="true"></span>
          <span class="moment-ring" aria-hidden="true"></span>
          <div class="moment-clock">
            <strong>{{ clockText }}</strong>
            <span>{{ dateText }}</span>
          </div>
          <div class="moment-wave" aria-hidden="true">
            <i
              v-for="(height, index) in momentBarHeights"
              :key="index"
              :style="{ height: `${height}px`, animationDelay: `${index * -0.12}s` }"
            ></i>
          </div>
        </div>

        <div class="moment-copy">
          <h2>{{ moment.title }}</h2>
          <p>{{ moment.subtitle }}</p>
        </div>

        <div class="moment-stats">
          <div>
            <strong>{{ likedCount }}</strong>
            <span>首喜欢</span>
          </div>
          <div>
            <strong>{{ customPlaylistCount }}</strong>
            <span>个自建歌单</span>
          </div>
        </div>

        <button type="button" class="moment-action" @click="startLikedMix">
          <span class="moment-action-label">
            <DesktopIcon :name="likedTracks.length ? 'play' : 'library_music'" />
            {{ likedTracks.length ? "播放我喜欢的音乐" : "打开我的歌单" }}
          </span>
          <DesktopIcon name="arrow" />
        </button>
      </aside>
    </div>

    <section class="home-section" aria-labelledby="home-editor-title">
      <header class="home-section-head">
        <div>
          <span class="home-section-kicker">HANDPICKED FOR YOU</span>
          <div class="home-section-title-line">
            <h2 id="home-editor-title">编辑精选</h2>
            <p>从歌单广场里，挑了几张适合现在打开的</p>
          </div>
        </div>
        <button type="button" class="home-text-link" @click="openNav('playlists')">
          查看全部歌单
          <DesktopIcon name="arrow" />
        </button>
      </header>

      <div v-if="catalogLoading && !pickItems.length" class="home-picks" aria-busy="true">
        <div v-for="index in 5" :key="index" class="pick-skeleton" aria-hidden="true">
          <span class="home-shimmer"></span>
          <span class="home-shimmer"></span>
          <span class="home-shimmer"></span>
        </div>
      </div>

      <div v-else-if="catalogError && !pickItems.length" class="home-inline-state" role="alert">
        <span>{{ catalogError }}</span>
        <button type="button" @click="loadFeatured">重试</button>
      </div>

      <div v-else-if="pickItems.length" class="home-picks">
        <button
          v-for="pick in pickItems"
          :key="`${pick.item.source}-${pick.item.id}`"
          type="button"
          class="pick-card"
          :aria-label="`打开歌单：${pick.item.title}`"
          @click="openPick(pick.item)"
        >
          <span class="pick-cover">
            <SearchCover :cover="pick.item.cover" fill />
            <span class="pick-serial">{{ pick.serial }}</span>
            <span class="pick-open" aria-hidden="true"><DesktopIcon name="arrow" /></span>
          </span>
          <strong :title="pick.item.title">{{ pick.item.title }}</strong>
          <span>
            {{ pick.item.author || sourceNameFor(pick.item.source) }}
            <template v-if="pick.item.song_count"> · {{ pick.item.song_count }} 首</template>
          </span>
        </button>
      </div>

      <div v-else class="home-inline-state">
        <span>更多精选歌单正在整理中。</span>
      </div>
    </section>

    <div class="home-lower">
      <section class="home-panel home-chart-panel" aria-labelledby="home-chart-title">
        <header class="home-panel-head">
          <div>
            <span class="home-section-kicker">RISING RIGHT NOW</span>
            <div class="home-section-title-line">
              <h2 id="home-chart-title">此刻热度</h2>
              <p>{{ chartSourceLabel }} · {{ chartBoardName }}</p>
            </div>
          </div>
          <button type="button" class="home-text-link" @click="openNav('rankings')">
            完整榜单
            <DesktopIcon name="arrow" />
          </button>
        </header>

        <div v-if="chartLoading && !chartTracks.length" class="chart-skeleton-list" aria-busy="true" aria-label="正在加载榜单">
          <div v-for="index in 5" :key="index" class="chart-skeleton-row" aria-hidden="true">
            <span class="home-shimmer"></span>
            <span class="home-shimmer"></span>
            <span class="home-shimmer"></span>
          </div>
        </div>

        <div v-else-if="chartError && !chartTracks.length" class="home-inline-state home-chart-state" role="alert">
          <span>{{ chartError }}</span>
          <button type="button" @click="retryChart">重试</button>
        </div>

        <div v-else-if="!chartTracks.length" class="home-inline-state home-chart-state">
          <span>这个榜单暂时没有可展示的曲目。</span>
        </div>

        <div v-else class="home-chart-list" aria-label="榜单前五首">
          <button
            v-for="(track, index) in chartTracks"
            :key="`${track.id}-${index}`"
            type="button"
            class="home-chart-row"
            :class="{ 'is-current': isCurrentChartTrack(track) }"
            :aria-label="`播放 ${track.title}，${track.artist || '未知歌手'}`"
            @click="playChartTrack(track)"
          >
            <span class="chart-rank" :class="{ 'chart-rank--top': Number(track.rank) <= 3 }">
              <PlayingWave v-if="isCurrentChartTrack(track)" :playing="player.isPlaying" />
              <template v-else>{{ String(track.rank || index + 1).padStart(2, "0") }}</template>
            </span>
            <span class="chart-cover"><SearchCover :cover="track.cover" fill /></span>
            <span class="chart-track-copy">
              <strong :title="track.title">{{ track.title }}</strong>
              <small :title="track.artist">{{ track.artist || "未知歌手" }}</small>
            </span>
            <span class="chart-duration">{{ formatDuration(track.duration_seconds) }}</span>
            <span class="chart-play" aria-hidden="true">
              <DesktopIcon :name="isCurrentChartTrack(track) && player.isPlaying ? 'pause' : 'play'" />
            </span>
          </button>
        </div>
      </section>

      <aside class="home-panel home-explore" aria-labelledby="home-explore-title">
        <header class="home-panel-head">
          <div>
            <span class="home-section-kicker">KEEP EXPLORING</span>
            <div class="home-section-title-line">
              <h2 id="home-explore-title">继续探索</h2>
            </div>
          </div>
        </header>

        <div class="explore-links">
          <button
            v-for="link in exploreLinks"
            :key="link.id"
            type="button"
            class="explore-link"
            @click="openNav(link.id)"
          >
            <span class="explore-icon"><DesktopIcon :name="link.icon" /></span>
            <span class="explore-copy">
              <strong>{{ link.title }}</strong>
              <small>{{ link.description }}</small>
            </span>
            <DesktopIcon name="arrow" />
          </button>
        </div>

        <div class="explore-note">
          <span aria-hidden="true">“</span>
          <p>音乐让普通的一天，也有了自己的片尾曲。</p>
          <small>STRMUSIC NOTE</small>
        </div>
      </aside>
    </div>
  </main>
</template>

<style scoped>
.home-page {
  --home-border: rgba(255, 255, 255, .085);
  display: flex;
  min-width: 0;
  min-height: 0;
  flex: 1;
  flex-direction: column;
  overflow: auto;
  padding: 26px clamp(22px, 3.6vw, 44px) 38px;
  scrollbar-width: thin;
  overscroll-behavior: contain;
}

.home-intro {
  display: flex;
  flex: 0 0 auto;
  align-items: flex-end;
  justify-content: space-between;
  gap: 24px;
  margin-bottom: 19px;
}

.home-intro-copy {
  min-width: 0;
}

.home-eyebrow,
.home-section-kicker {
  color: #858590;
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 9px;
  letter-spacing: .17em;
}

.home-eyebrow {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0 0 9px;
}

.home-pulse {
  width: 5px;
  height: 5px;
  flex: 0 0 auto;
  border-radius: 50%;
  background: var(--red);
  box-shadow: 0 0 0 4px rgba(250, 59, 85, .11);
}

.home-intro h1 {
  margin: 0;
  font-size: clamp(26px, 3vw, 38px);
  font-weight: 660;
  letter-spacing: -.055em;
  line-height: 1.14;
}

.home-intro h1 span {
  color: #aaa8b1;
  font-weight: 510;
}

.home-intro-side {
  display: grid;
  flex: 0 0 auto;
  justify-items: end;
  gap: 7px;
  padding-bottom: 3px;
}

.home-date {
  color: #bebdc5;
  font-size: 11px;
}

.home-platforms {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: #83838f;
  font-size: 9px;
  letter-spacing: .04em;
}

.home-platforms i {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: #84c6a6;
  box-shadow: 0 0 8px rgba(132, 198, 166, .55);
}

.home-hero {
  display: grid;
  flex: 0 0 auto;
  grid-template-columns: minmax(0, 1.72fr) minmax(268px, .72fr);
  gap: 16px;
}

.home-feature {
  position: relative;
  display: grid;
  min-width: 0;
  min-height: 318px;
  grid-template-columns: minmax(0, 1fr) clamp(190px, 20vw, 236px);
  overflow: hidden;
  border: 1px solid var(--home-border);
  border-radius: 17px;
  background:
    radial-gradient(circle at 76% 20%, rgba(250, 59, 85, .14), transparent 33%),
    linear-gradient(132deg, rgba(39, 31, 39, .96), rgba(15, 16, 23, .96) 58%, rgba(20, 20, 28, .98));
  box-shadow: 0 18px 50px rgba(0, 0, 0, .16);
  isolation: isolate;
}

.home-feature::before {
  position: absolute;
  z-index: -1;
  inset: 0;
  background:
    linear-gradient(90deg, rgba(14, 15, 21, .95) 20%, rgba(14, 15, 21, .7) 58%, rgba(14, 15, 21, .24)),
    repeating-linear-gradient(90deg, transparent 0 47px, rgba(255, 255, 255, .024) 47px 48px);
  content: "";
  pointer-events: none;
}

.home-feature::after {
  position: absolute;
  z-index: 3;
  inset: 0;
  border-radius: inherit;
  box-shadow: inset 0 1px rgba(255, 255, 255, .04);
  content: "";
  pointer-events: none;
}

.feature-backdrop {
  position: absolute;
  z-index: -2;
  inset: -24%;
  opacity: .36;
  filter: blur(36px) saturate(1.3);
}

.feature-backdrop img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.feature-copy {
  display: flex;
  min-width: 0;
  flex-direction: column;
  align-items: flex-start;
  padding: clamp(22px, 2.8vw, 30px);
}

.feature-kicker {
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  color: #98939e;
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 8px;
  letter-spacing: .16em;
}

.feature-heading-row {
  display: flex;
  min-width: 0;
  align-items: flex-start;
  gap: 14px;
  margin-top: 23px;
}

.feature-index {
  flex: 0 0 auto;
  padding-top: 1px;
  color: transparent;
  font-family: "Iowan Old Style", "Baskerville", Georgia, serif;
  font-size: clamp(38px, 4.3vw, 54px);
  font-weight: 400;
  letter-spacing: -.07em;
  line-height: .82;
  -webkit-text-stroke: 1px rgba(255, 255, 255, .3);
}

.feature-title-copy {
  min-width: 0;
}

.feature-title-copy h2 {
  display: -webkit-box;
  overflow: hidden;
  margin: -4px 0 8px;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  font-size: clamp(23px, 2.8vw, 34px);
  font-weight: 680;
  letter-spacing: -.045em;
  line-height: 1.08;
  overflow-wrap: anywhere;
}

.feature-title-copy p {
  overflow: hidden;
  margin: 0;
  color: #b7b3bc;
  font-size: 10px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.feature-note {
  max-width: 430px;
  margin: 20px 0 20px;
  color: #b8b4bd;
  font-size: 12px;
  line-height: 1.7;
}

.feature-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: auto;
}

.feature-actions button {
  display: inline-flex;
  min-height: 36px;
  align-items: center;
  justify-content: center;
  gap: 7px;
  padding: 0 14px;
  border-radius: 8px;
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
}

.feature-actions .desktop-icon {
  width: 14px;
  height: 14px;
}

.feature-primary {
  border: 0;
  background: var(--red);
  color: #fff;
  box-shadow: 0 8px 22px rgba(250, 59, 85, .2);
}

.feature-primary:hover {
  background: #ff4b62;
}

.feature-secondary {
  border: 1px solid rgba(255, 255, 255, .13);
  background: rgba(255, 255, 255, .045);
  color: #c3c0c8;
}

.feature-secondary:hover:not(:disabled) {
  border-color: rgba(255, 255, 255, .2);
  background: rgba(255, 255, 255, .085);
  color: #fff;
}

.feature-secondary:disabled {
  cursor: default;
  opacity: .4;
}

.feature-art {
  position: relative;
  display: flex;
  min-width: 0;
  align-items: center;
  justify-content: center;
  padding: 28px 23px 27px 0;
}

.feature-art-label {
  position: absolute;
  top: 27px;
  right: 24px;
  color: rgba(255, 255, 255, .44);
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 7px;
  letter-spacing: .14em;
  writing-mode: vertical-rl;
}

.feature-record {
  position: absolute;
  width: 220px;
  height: 220px;
  top: 45px;
  right: 2px;
  border-radius: 50%;
  background:
    radial-gradient(circle, #25212a 0 19%, #111117 20% 21%, transparent 22%),
    repeating-radial-gradient(circle, #22212a 0 2px, #17161d 3px 7px);
  box-shadow: 0 22px 45px rgba(0, 0, 0, .36);
  opacity: .72;
  transform: translateX(26%) rotate(11deg);
}

.feature-artwork {
  position: relative;
  z-index: 1;
  width: min(100%, 204px);
  aspect-ratio: 1;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, .11);
  border-radius: 13px;
  background:
    radial-gradient(circle at 32% 26%, rgba(250, 59, 85, .28), transparent 42%),
    linear-gradient(145deg, #2d2c37, #171820);
  box-shadow: 0 25px 48px rgba(0, 0, 0, .38);
  transform: rotate(-3deg);
  transition: transform .32s cubic-bezier(.22, 1, .36, 1), box-shadow .32s ease;
}

.home-feature:hover .feature-artwork {
  box-shadow: 0 29px 56px rgba(0, 0, 0, .46);
  transform: translateY(-4px) rotate(-1deg);
}

.feature-artwork :deep(.song-cover) {
  width: 100%;
  height: 100%;
  min-width: 0;
  min-height: 0;
  border-radius: 0;
}

.feature-artwork :deep(.song-cover .desktop-icon) {
  width: 34%;
  height: 34%;
  opacity: .46;
}

.feature-artwork-shade {
  position: absolute;
  inset: 0;
  background: linear-gradient(180deg, transparent 54%, rgba(8, 9, 13, .78));
}

.feature-artwork-source {
  position: absolute;
  right: 11px;
  bottom: 10px;
  left: 11px;
  overflow: hidden;
  color: rgba(255, 255, 255, .82);
  font-size: 8px;
  font-weight: 600;
  letter-spacing: .08em;
  text-overflow: ellipsis;
  text-transform: uppercase;
  white-space: nowrap;
}

.feature-art-caption {
  position: absolute;
  right: 25px;
  bottom: 24px;
  color: rgba(255, 255, 255, .38);
  font-size: 8px;
  letter-spacing: .08em;
}

.feature-loading {
  display: flex;
  width: min(100%, 420px);
  flex-direction: column;
  gap: 12px;
  margin-top: 35px;
}

.home-shimmer {
  display: block;
  overflow: hidden;
  border-radius: 6px;
  background:
    linear-gradient(100deg, rgba(255, 255, 255, .045) 18%, rgba(255, 255, 255, .095) 42%, rgba(255, 255, 255, .045) 66%);
  background-size: 220% 100%;
  animation: home-shimmer 1.6s ease-in-out infinite;
}

.feature-loading-title {
  width: 74%;
  height: 36px;
}

.feature-loading-meta {
  width: 45%;
  height: 10px;
}

.feature-loading-note {
  width: 86%;
  height: 30px;
  margin-top: 10px;
}

.feature-loading-label {
  margin-top: 10px;
  color: #86828d;
  font-size: 9px;
  letter-spacing: .08em;
}

.feature-error {
  display: flex;
  max-width: 410px;
  flex-direction: column;
  align-items: flex-start;
  margin-top: 30px;
}

.feature-error-label {
  color: #ff8e9c;
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 8px;
  letter-spacing: .18em;
}

.feature-error h2 {
  margin: 9px 0 8px;
  font-size: 25px;
  font-weight: 650;
  letter-spacing: -.04em;
}

.feature-error p {
  margin: 0;
  color: #a9a5af;
  font-size: 11px;
  line-height: 1.6;
}

.feature-error button {
  margin-top: 18px;
  padding: 7px 12px;
  border: 1px solid rgba(255, 255, 255, .14);
  border-radius: 7px;
  background: rgba(255, 255, 255, .055);
  color: #fff;
  font-size: 11px;
  cursor: pointer;
}

.feature-error button:hover {
  background: rgba(255, 255, 255, .1);
}

.home-moment {
  position: relative;
  display: flex;
  min-width: 0;
  flex-direction: column;
  overflow: hidden;
  padding: 19px 20px 17px;
  border: 1px solid var(--home-border);
  border-radius: 17px;
  background:
    radial-gradient(circle at 50% 29%, rgba(250, 59, 85, .2), transparent 43%),
    linear-gradient(155deg, rgba(45, 31, 38, .84), rgba(15, 16, 23, .96) 65%);
  box-shadow: 0 18px 50px rgba(0, 0, 0, .14);
}

.home-moment::before {
  position: absolute;
  inset: 0;
  background: repeating-linear-gradient(135deg, transparent 0 17px, rgba(255, 255, 255, .014) 17px 18px);
  content: "";
  pointer-events: none;
}

.home-moment > * {
  position: relative;
}

.moment-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  color: #918c97;
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 8px;
  letter-spacing: .12em;
}

.moment-live {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: #c6bdc4;
  letter-spacing: .08em;
}

.moment-live i {
  width: 4px;
  height: 4px;
  border-radius: 50%;
  background: var(--red);
  box-shadow: 0 0 8px rgba(250, 59, 85, .7);
}

.moment-orbit {
  position: relative;
  display: grid;
  min-height: 134px;
  place-items: center;
  margin: 1px 0 7px;
}

.moment-ring {
  position: absolute;
  width: 122px;
  height: 122px;
  border: 1px solid rgba(255, 255, 255, .07);
  border-radius: 50%;
}

.moment-ring--outer {
  width: 166px;
  height: 166px;
  border-color: rgba(255, 255, 255, .045);
}

.moment-ring--outer::after {
  position: absolute;
  top: 20px;
  right: 17px;
  width: 4px;
  height: 4px;
  border-radius: 50%;
  background: rgba(250, 59, 85, .76);
  box-shadow: 0 0 10px rgba(250, 59, 85, .6);
  content: "";
}

.moment-clock {
  position: relative;
  z-index: 1;
  display: grid;
  justify-items: center;
  margin-top: -13px;
}

.moment-clock strong {
  color: #f6f2f4;
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 39px;
  font-weight: 350;
  letter-spacing: -.08em;
  line-height: 1;
}

.moment-clock span {
  margin-top: 7px;
  color: #8f8995;
  font-size: 8px;
  letter-spacing: .08em;
}

.moment-wave {
  position: absolute;
  bottom: 4px;
  display: flex;
  height: 44px;
  align-items: flex-end;
  gap: 4px;
  opacity: .46;
}

.moment-wave i {
  width: 2px;
  border-radius: 999px;
  background: linear-gradient(180deg, rgba(255, 255, 255, .7), rgba(250, 59, 85, .5));
  animation: moment-breathe 1.6s ease-in-out infinite alternate;
  transform-origin: bottom;
}

.moment-copy h2 {
  margin: 0 0 7px;
  font-size: clamp(20px, 2.1vw, 25px);
  font-weight: 650;
  letter-spacing: -.04em;
  line-height: 1.2;
}

.moment-copy p {
  max-width: 270px;
  margin: 0;
  color: #aaa5b0;
  font-size: 10.5px;
  line-height: 1.65;
}

.moment-stats {
  display: flex;
  gap: 22px;
  margin-top: 15px;
  padding-top: 12px;
  border-top: 1px solid rgba(255, 255, 255, .07);
}

.moment-stats div {
  display: flex;
  align-items: baseline;
  gap: 5px;
}

.moment-stats strong {
  color: #f2eef0;
  font-size: 16px;
  font-weight: 560;
  font-variant-numeric: tabular-nums;
}

.moment-stats span {
  color: #89838e;
  font-size: 8px;
}

.moment-action {
  display: flex;
  width: 100%;
  min-height: 38px;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  margin-top: auto;
  padding: 0 12px;
  border: 1px solid rgba(255, 255, 255, .1);
  border-radius: 8px;
  background: rgba(255, 255, 255, .05);
  color: #eeeaf0;
  font-size: 10px;
  cursor: pointer;
  transition: border-color .2s ease, background .2s ease;
}

.moment-action:hover {
  border-color: rgba(250, 59, 85, .32);
  background: rgba(250, 59, 85, .09);
}

.moment-action-label {
  display: inline-flex;
  min-width: 0;
  align-items: center;
  gap: 7px;
}

.moment-action .desktop-icon {
  width: 14px;
  height: 14px;
}

.moment-action-label .desktop-icon {
  color: #ff8f9e;
}

.home-section {
  flex: 0 0 auto;
  margin-top: 27px;
}

.home-section-head,
.home-panel-head {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 20px;
}

.home-section-head {
  margin-bottom: 14px;
}

.home-section-title-line {
  display: flex;
  min-width: 0;
  align-items: baseline;
  flex-wrap: wrap;
  gap: 5px 12px;
  margin-top: 5px;
}

.home-section-title-line h2 {
  margin: 0;
  font-size: 21px;
  font-weight: 650;
  letter-spacing: -.04em;
  line-height: 1.2;
}

.home-section-title-line p {
  min-width: 0;
  margin: 0;
  overflow: hidden;
  color: #8f8c96;
  font-size: 10px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.home-text-link {
  display: inline-flex;
  flex: 0 0 auto;
  align-items: center;
  gap: 5px;
  padding: 4px 0;
  border: 0;
  background: transparent;
  color: #9996a1;
  font-size: 10px;
  cursor: pointer;
}

.home-text-link:hover {
  color: #fff;
}

.home-text-link .desktop-icon {
  width: 13px;
  height: 13px;
}

.home-picks {
  display: grid;
  grid-template-columns: repeat(5, minmax(0, 1fr));
  gap: 15px;
}

.pick-card {
  display: block;
  min-width: 0;
  padding: 0;
  border: 0;
  background: transparent;
  color: inherit;
  text-align: left;
  cursor: pointer;
}

.pick-cover {
  position: relative;
  display: block;
  aspect-ratio: 1;
  margin-bottom: 9px;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, .055);
  border-radius: 11px;
  background:
    radial-gradient(circle at 26% 20%, rgba(250, 59, 85, .16), transparent 41%),
    rgba(255, 255, 255, .045);
  box-shadow: 0 10px 24px rgba(0, 0, 0, .18);
  transition: transform .24s ease, box-shadow .24s ease, border-color .24s ease;
}

.pick-cover :deep(.song-cover) {
  width: 100%;
  height: 100%;
  min-width: 0;
  min-height: 0;
  border-radius: 0;
}

.pick-cover::after {
  position: absolute;
  inset: 0;
  background: linear-gradient(180deg, rgba(8, 9, 13, .08), transparent 52%, rgba(8, 9, 13, .34));
  content: "";
}

.pick-card:hover .pick-cover {
  border-color: rgba(255, 255, 255, .13);
  box-shadow: 0 16px 30px rgba(0, 0, 0, .3);
  transform: translateY(-4px);
}

.pick-serial {
  position: absolute;
  z-index: 1;
  top: 9px;
  left: 10px;
  color: rgba(255, 255, 255, .64);
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 8px;
  letter-spacing: .08em;
  text-shadow: 0 1px 5px rgba(0, 0, 0, .4);
}

.pick-open {
  position: absolute;
  z-index: 2;
  right: 9px;
  bottom: 9px;
  display: grid;
  width: 28px;
  height: 28px;
  place-items: center;
  border: 1px solid rgba(255, 255, 255, .14);
  border-radius: 50%;
  background: rgba(12, 13, 18, .64);
  color: #fff;
  opacity: 0;
  transform: translateY(5px);
  transition: opacity .2s ease, transform .2s ease;
  backdrop-filter: blur(10px);
}

.pick-card:hover .pick-open,
.pick-card:focus-visible .pick-open {
  opacity: 1;
  transform: translateY(0);
}

.pick-open .desktop-icon {
  width: 13px;
  height: 13px;
}

.pick-card > strong,
.pick-card > span:last-child {
  display: block;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.pick-card > strong {
  font-size: 12px;
  font-weight: 590;
}

.pick-card > span:last-child {
  margin-top: 3px;
  color: #8c8994;
  font-size: 9.5px;
}

.pick-skeleton {
  min-width: 0;
}

.pick-skeleton > span:first-child {
  display: block;
  aspect-ratio: 1;
  margin-bottom: 10px;
  border-radius: 11px;
}

.pick-skeleton > span:nth-child(2) {
  width: 77%;
  height: 11px;
  margin-bottom: 7px;
}

.pick-skeleton > span:last-child {
  width: 51%;
  height: 8px;
}

.home-inline-state {
  display: flex;
  min-height: 82px;
  align-items: center;
  justify-content: center;
  gap: 12px;
  padding: 20px;
  border: 1px dashed rgba(255, 255, 255, .1);
  border-radius: 11px;
  color: #918d98;
  font-size: 11px;
  text-align: center;
}

.home-inline-state button {
  padding: 5px 9px;
  border: 1px solid rgba(255, 255, 255, .14);
  border-radius: 5px;
  background: rgba(255, 255, 255, .05);
  color: #fff;
  font-size: 10px;
  cursor: pointer;
}

.home-lower {
  display: grid;
  flex: 0 0 auto;
  grid-template-columns: minmax(0, 1.62fr) minmax(250px, .7fr);
  gap: 16px;
  margin-top: 28px;
}

.home-panel {
  min-width: 0;
  overflow: hidden;
  border: 1px solid var(--home-border);
  border-radius: 14px;
  background: rgba(11, 12, 18, .34);
}

.home-panel-head {
  padding: 15px 17px 12px;
  border-bottom: 1px solid var(--line);
}

.home-chart-list {
  padding: 5px 6px 7px;
}

.home-chart-row {
  display: grid;
  width: 100%;
  min-width: 0;
  grid-template-columns: 28px 38px minmax(0, 1fr) auto 24px;
  align-items: center;
  gap: 10px;
  padding: 7px 9px;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: #c5c2ca;
  text-align: left;
  cursor: pointer;
  transition: background .16s ease;
}

.home-chart-row:hover,
.home-chart-row.is-current {
  background: rgba(255, 255, 255, .055);
}

.home-chart-row.is-current {
  box-shadow: inset 2px 0 var(--red);
}

.chart-rank {
  color: #7f7c86;
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 9px;
  text-align: center;
}

.chart-rank--top {
  color: #ff8e9c;
}

.chart-rank :deep(.playing-wave) {
  height: 13px;
}

.chart-rank :deep(.playing-wave i) {
  height: 13px;
}

.chart-cover {
  width: 38px;
  height: 38px;
  overflow: hidden;
  border-radius: 6px;
  background: rgba(255, 255, 255, .05);
}

.chart-cover :deep(.song-cover) {
  width: 100%;
  height: 100%;
  min-width: 0;
  min-height: 0;
  border-radius: 0;
}

.chart-track-copy {
  display: grid;
  min-width: 0;
  gap: 2px;
}

.chart-track-copy strong,
.chart-track-copy small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.chart-track-copy strong {
  color: #eeeaf1;
  font-size: 11px;
  font-weight: 560;
}

.chart-track-copy small {
  color: #8c8994;
  font-size: 9.5px;
}

.chart-duration {
  color: #7d7a84;
  font-size: 9px;
  font-variant-numeric: tabular-nums;
}

.chart-play {
  display: grid;
  width: 23px;
  height: 23px;
  place-items: center;
  border: 1px solid rgba(255, 255, 255, .1);
  border-radius: 50%;
  color: #d8d4db;
  opacity: 0;
  transition: opacity .16s ease, background .16s ease;
}

.home-chart-row:hover .chart-play,
.home-chart-row.is-current .chart-play {
  opacity: 1;
}

.home-chart-row:hover .chart-play {
  background: rgba(255, 255, 255, .08);
}

.chart-play .desktop-icon {
  width: 11px;
  height: 11px;
}

.chart-skeleton-list {
  padding: 8px 10px;
}

.chart-skeleton-row {
  display: grid;
  grid-template-columns: 38px minmax(0, 1fr) 40px;
  align-items: center;
  gap: 11px;
  height: 52px;
}

.chart-skeleton-row > span:first-child {
  width: 38px;
  height: 38px;
}

.chart-skeleton-row > span:nth-child(2) {
  width: 66%;
  height: 10px;
}

.chart-skeleton-row > span:last-child {
  width: 34px;
  height: 8px;
}

.home-chart-state {
  min-height: 272px;
  border: 0;
  border-radius: 0;
}

.home-explore {
  display: flex;
  flex-direction: column;
}

.explore-links {
  display: grid;
  padding: 6px;
}

.explore-link {
  display: flex;
  width: 100%;
  min-width: 0;
  align-items: center;
  gap: 10px;
  padding: 9px 10px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: inherit;
  text-align: left;
  cursor: pointer;
  transition: background .16s ease;
}

.explore-link:hover {
  background: rgba(255, 255, 255, .05);
}

.explore-icon {
  display: grid;
  width: 34px;
  height: 34px;
  flex: 0 0 34px;
  place-items: center;
  border: 1px solid rgba(255, 255, 255, .07);
  border-radius: 9px;
  background: rgba(255, 255, 255, .04);
  color: #c8c3cb;
}

.explore-icon .desktop-icon {
  width: 15px;
  height: 15px;
}

.explore-copy {
  display: grid;
  min-width: 0;
  flex: 1;
  gap: 3px;
}

.explore-copy strong,
.explore-copy small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.explore-copy strong {
  font-size: 11px;
  font-weight: 580;
}

.explore-copy small {
  color: #85828c;
  font-size: 9px;
}

.explore-link > .desktop-icon {
  width: 13px;
  height: 13px;
  flex: 0 0 auto;
  color: #6f6c76;
}

.explore-note {
  position: relative;
  min-height: 92px;
  margin: auto 10px 10px;
  overflow: hidden;
  padding: 19px 17px 15px;
  border: 1px solid rgba(255, 255, 255, .07);
  border-radius: 10px;
  background:
    radial-gradient(circle at 10% 14%, rgba(250, 59, 85, .16), transparent 38%),
    rgba(255, 255, 255, .025);
}

.explore-note > span {
  position: absolute;
  top: 2px;
  left: 10px;
  color: rgba(250, 59, 85, .26);
  font-family: Georgia, serif;
  font-size: 50px;
  line-height: 1;
}

.explore-note p {
  position: relative;
  max-width: 240px;
  margin: 0 0 9px;
  color: #bbb6bf;
  font-size: 10px;
  line-height: 1.65;
}

.explore-note small {
  color: #696670;
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 7px;
  letter-spacing: .15em;
}

@keyframes home-shimmer {
  from { background-position: 100% 0; }
  to { background-position: -100% 0; }
}

@keyframes moment-breathe {
  from { transform: scaleY(.42); opacity: .55; }
  to { transform: scaleY(1); opacity: .9; }
}

@media (max-width: 1120px) {
  .home-hero {
    grid-template-columns: minmax(0, 1fr);
  }

  .home-moment {
    display: grid;
    grid-template-areas:
      "momentHeader momentHeader momentHeader"
      "momentOrbit momentCopy momentStats"
      "momentOrbit momentAction momentStats";
    grid-template-columns: 172px minmax(0, 1fr) auto;
    grid-template-rows: auto auto auto;
    column-gap: 20px;
    min-height: 190px;
    padding: 18px 21px;
  }

  .moment-header { grid-area: momentHeader; }

  .moment-orbit {
    grid-area: momentOrbit;
    min-height: 140px;
    margin: -4px 0 -8px;
  }

  .moment-ring {
    width: 108px;
    height: 108px;
  }

  .moment-ring--outer {
    width: 144px;
    height: 144px;
  }

  .moment-clock strong { font-size: 34px; }

  .moment-copy {
    align-self: end;
    grid-area: momentCopy;
  }

  .moment-stats {
    align-self: stretch;
    grid-area: momentStats;
    flex-direction: column;
    justify-content: center;
    gap: 9px;
    margin-top: 6px;
    padding: 0 0 0 20px;
    border-top: 0;
    border-left: 1px solid rgba(255, 255, 255, .07);
  }

  .moment-action {
    align-self: start;
    grid-area: momentAction;
    margin-top: 10px;
  }
}

@media (max-width: 900px) {
  .home-picks {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

  .home-lower {
    grid-template-columns: minmax(0, 1fr);
  }

  .home-explore {
    min-height: 230px;
  }
}

@media (max-width: 760px) {
  .home-page {
    padding: 22px 18px 30px;
  }

  .home-intro {
    align-items: flex-start;
    flex-direction: column;
    gap: 10px;
  }

  .home-intro-side {
    width: 100%;
    grid-auto-flow: column;
    justify-content: space-between;
    justify-items: start;
  }

  .home-feature {
    min-height: 360px;
    grid-template-columns: minmax(0, 1fr) minmax(150px, 188px);
  }

  .feature-copy {
    padding: 20px;
  }

  .feature-art {
    padding-right: 16px;
  }

  .feature-index {
    display: none;
  }

  .feature-art-label {
    right: 17px;
  }

  .feature-record {
    width: 180px;
    height: 180px;
    right: -11px;
  }

  .feature-artwork {
    width: min(100%, 166px);
  }

  .feature-art-caption {
    display: none;
  }

  .home-moment {
    display: flex;
    min-height: 315px;
    padding: 18px 20px;
  }

  .moment-header { align-self: stretch; }

  .moment-orbit {
    align-self: stretch;
    min-height: 142px;
    margin: 4px 0 3px;
  }

  .moment-ring {
    width: 116px;
    height: 116px;
  }

  .moment-ring--outer {
    width: 156px;
    height: 156px;
  }

  .moment-copy { align-self: stretch; }

  .moment-stats {
    align-self: stretch;
    flex-direction: row;
    justify-content: flex-start;
    gap: 22px;
    margin-top: 15px;
    padding: 12px 0 0;
    border-top: 1px solid rgba(255, 255, 255, .07);
    border-left: 0;
  }

  .moment-action {
    align-self: stretch;
    margin-top: 15px;
  }

  .home-section-head {
    align-items: flex-start;
    flex-direction: column;
    gap: 8px;
  }

  .home-section-title-line p {
    white-space: normal;
  }

  .home-picks {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 18px 12px;
  }

  .home-panel-head {
    align-items: flex-start;
  }

  .home-chart-row {
    grid-template-columns: 24px 36px minmax(0, 1fr) auto;
  }

  .chart-duration {
    display: none;
  }

  .chart-play {
    opacity: 1;
  }
}

@media (max-width: 540px) {
  .home-feature {
    display: block;
    min-height: 0;
  }

  .feature-copy {
    min-height: 305px;
  }

  .feature-art {
    position: absolute;
    right: -26px;
    bottom: -22px;
    width: 190px;
    padding: 0;
    opacity: .34;
    pointer-events: none;
  }

  .feature-art-label,
  .feature-artwork-source {
    display: none;
  }

  .feature-artwork {
    width: 166px;
  }

  .feature-note {
    max-width: 70%;
  }

  .home-picks {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .home-panel-head .home-text-link {
    font-size: 0;
  }

  .home-panel-head .home-text-link .desktop-icon {
    width: 15px;
    height: 15px;
  }
}

@media (prefers-reduced-motion: reduce) {
  .home-shimmer,
  .moment-wave i {
    animation: none;
  }

  .feature-artwork,
  .pick-cover,
  .pick-open {
    transition: none;
  }
}
</style>
