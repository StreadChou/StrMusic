<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { defaultSearchSource, searchPlatforms } from "../../../logic/searchService";
import { discoverPlaylists } from "../../../logic/playlistService";
import { useRankings } from "../../../logic/useRankings";
import { useUserLibrary } from "../../../logic/userLibraryStore";
import { platformDisplayName } from "../../../logic/settingsStore";
import MobileAppHeader from "../components/MobileAppHeader.vue";
import MobileCover from "../components/MobileCover.vue";
import MobileIcon from "../components/MobileIcon.vue";
import MobilePlaylistCard from "../components/MobilePlaylistCard.vue";
import MobileTrackRow from "../components/MobileTrackRow.vue";

const emit = defineEmits([
  "search",
  "open-menu",
  "open-profile",
  "open-playlist",
  "open-user-playlist",
  "open-liked",
  "open-nav",
]);
const { likedPlaylist, playlists } = useUserLibrary();

const catalog = ref(null);
const catalogLoading = ref(true);
const catalogError = ref("");
const featureIndex = ref(0);
const featuredInitialized = ref(false);
let catalogRequestId = 0;

const featureNotes = [
  "把灯光调暗一点，让熟悉的旋律慢慢铺开。",
  "给忙碌的一天留一条安静的出口。",
  "今天的背景音，一点松弛，一点旧时光。",
  "戴上耳机，这是属于此刻的一段私人时间。",
  "不追赶什么，只把喜欢的歌收进今晚。",
];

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

const issueLabel = computed(() => {
  const today = new Date();
  const month = String(today.getMonth() + 1).padStart(2, "0");
  const day = String(today.getDate()).padStart(2, "0");
  return `${month}.${day}`;
});
const feature = computed(() => catalog.value?.items?.[featureIndex.value] || null);
const featureSource = computed(() => platformDisplayName(
  feature.value?.source,
  feature.value?.source_name || "StrMusic 精选",
));
const featureMeta = computed(() => {
  if (!feature.value) return "";
  const author = feature.value.author || "StrMusic";
  const count = Number(feature.value.song_count || 0);
  return [author, count ? `${count} 首歌曲` : "", featureSource.value].filter(Boolean).join(" · ");
});
const featureNote = computed(
  () => featureNotes[featureIndex.value % featureNotes.length],
);
const continueItems = computed(() => [
  ...(likedPlaylist.value ? [{ ...likedPlaylist.value, kind: "liked" }] : []),
  ...playlists.value.slice(0, 5),
]);
const chartTracks = computed(() => rankingTracks.value.slice(0, 4));
const chartLoading = computed(() => boardLoading.value || trackLoading.value);
const chartError = computed(() => boardError.value || trackError.value);
const chartSource = computed(() => platformDisplayName(defaultSearchSource, defaultSearchSource));
const platformLabel = computed(() => `${searchPlatforms.length} 个音乐平台在线`);
const libraryCount = computed(() => Number(likedPlaylist.value?.trackCount) || 0);

const exploreLinks = computed(() => [
  { id: "playlists", icon: "playlist", title: "歌单广场", description: "五个平台的心情切片" },
  { id: "rankings", icon: "ranking", title: "实时榜单", description: "跟上此刻正在流行的" },
  { id: "liked", icon: "heart", title: "我的收藏", description: `${libraryCount.value || 0} 首喜欢的音乐` },
  { id: "music-sources", icon: "source", title: "自定义音源", description: "管理 LX Music 音乐源" },
]);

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
      catalogError.value = String(cause?.message || cause || "今日推荐加载失败");
    }
  } finally {
    if (requestId === catalogRequestId) catalogLoading.value = false;
  }
}

function nextFeature() {
  const count = catalog.value?.items?.length || 0;
  if (count > 1) featureIndex.value = (featureIndex.value + 1) % count;
}

function openFeature() {
  if (feature.value) emit("open-playlist", feature.value);
}

function openNav(id) {
  if (id === "liked") {
    emit("open-liked");
    return;
  }
  emit("open-nav", id);
}

function openContinue(item) {
  if (item.kind === "liked") emit("open-liked");
  else emit("open-user-playlist", item);
}

function retryChart() {
  if (boardError.value) retryBoards();
  else retryTracks();
}

onMounted(() => {
  void loadFeatured();
});

onBeforeUnmount(() => {
  catalogRequestId += 1;
});
</script>

<template>
  <main class="mobile-page-scroll home-page" aria-label="音乐主页">
    <div class="mobile-page-body">
      <MobileAppHeader
        @open-menu="emit('open-menu')"
        @search="emit('search', $event)"
        @open-profile="emit('open-profile')"
      />

      <article class="home-feature-card" :aria-busy="catalogLoading">
        <div class="home-feature-background" aria-hidden="true">
          <MobileCover :cover="feature?.cover" fill />
          <span class="home-feature-shade"></span>
        </div>
        <span class="home-feature-number" aria-hidden="true">{{ issueLabel }}</span>
        <div class="home-feature-head">
          <span>TODAY'S ROTATION</span>
          <span>{{ platformLabel }}</span>
        </div>

        <template v-if="feature">
          <div class="home-feature-copy">
            <span class="home-feature-source">{{ featureSource }}</span>
            <h2 :title="feature.title">{{ feature.title }}</h2>
            <p>{{ featureMeta }}</p>
            <p class="home-feature-note">{{ featureNote }}</p>
          </div>
          <div class="home-feature-actions">
            <button type="button" class="home-feature-play" @click="openFeature">
              <MobileIcon name="play" />
              打开歌单
            </button>
            <button
              type="button"
              class="home-feature-shuffle"
              :disabled="(catalog?.items?.length || 0) < 2"
              aria-label="换一张推荐"
              @click="nextFeature"
            >
              <MobileIcon name="shuffle" />
            </button>
          </div>
        </template>

        <div v-else-if="catalogLoading" class="home-feature-loading" role="status">
          <span class="m-skeleton home-feature-loading-label"></span>
          <span class="m-skeleton home-feature-loading-title"></span>
          <span class="m-skeleton home-feature-loading-copy"></span>
          <span class="m-skeleton home-feature-loading-button"></span>
        </div>

        <div v-else class="home-feature-error" role="alert">
          <span>ON HOLD</span>
          <h2>今天的好歌还在路上</h2>
          <p>{{ catalogError || "暂时无法加载精选歌单" }}</p>
          <button type="button" @click="loadFeatured">重新加载</button>
        </div>
      </article>

      <section v-if="continueItems.length" class="m-section home-continue">
        <header class="m-section-head">
          <div class="m-section-title">
            <h2>从上次开始</h2>
            <p>你的收藏与自建歌单</p>
          </div>
          <button type="button" class="m-text-button" @click="emit('open-nav', 'library')">
            全部<MobileIcon name="arrow" />
          </button>
        </header>
        <div class="home-horizontal-row">
          <div v-for="item in continueItems" :key="item.kind === 'liked' ? 'liked' : item.id" class="home-horizontal-item">
            <MobilePlaylistCard
              :playlist="item"
              :kind="item.kind === 'liked' ? 'liked' : 'user'"
              @open="openContinue"
            />
          </div>
        </div>
      </section>

      <section class="m-section home-chart">
        <header class="m-section-head">
          <div class="m-section-title">
            <h2>此刻热度</h2>
            <p>{{ chartSource }} · {{ selectedBoard?.name || "实时榜单" }}</p>
          </div>
          <button type="button" class="m-text-button" @click="emit('open-nav', 'rankings')">
            完整榜单<MobileIcon name="arrow" />
          </button>
        </header>
        <div class="m-card home-chart-card">
          <div v-if="chartLoading && !chartTracks.length" class="home-chart-loading">
            <div v-for="index in 3" :key="index">
              <span class="m-skeleton"></span>
              <span class="m-skeleton"></span>
            </div>
          </div>
          <div v-else-if="chartError && !chartTracks.length" class="home-chart-state">
            <span>{{ chartError }}</span>
            <button type="button" @click="retryChart">重试</button>
          </div>
          <div v-else-if="chartTracks.length" class="home-chart-list">
            <MobileTrackRow
              v-for="(track, index) in chartTracks"
              :key="track.id || index"
              :track="track"
              :index="index"
              :source="defaultSearchSource"
              :source-name="chartSource"
              :rank="Number(track.rank) || index + 1"
              :emphasize-top="3"
              :queue="chartTracks"
            />
          </div>
          <div v-else class="home-chart-state">
            <span>这个榜单暂时没有可展示的曲目</span>
          </div>
        </div>
      </section>

      <section class="m-section home-explore-section">
        <header class="m-section-head">
          <div class="m-section-title">
            <h2>继续探索</h2>
            <p>更多入口，留给下一首好歌</p>
          </div>
        </header>
        <div class="home-explore-grid">
          <button
            v-for="(link, index) in exploreLinks"
            :key="link.id"
            type="button"
            class="home-explore-card"
            :class="`home-explore-card--${index + 1}`"
            @click="openNav(link.id)"
          >
            <span class="home-explore-icon"><MobileIcon :name="link.icon" /></span>
            <span>
              <strong>{{ link.title }}</strong>
              <small>{{ link.description }}</small>
            </span>
            <MobileIcon name="arrow" />
          </button>
        </div>
      </section>

      <footer class="home-footer">
        <span class="m-eyebrow">STRMUSIC NOTE</span>
        <p>“音乐让普通的一天，也有了自己的片尾曲。”</p>
        <span>{{ platformLabel }}</span>
      </footer>
    </div>
  </main>
</template>

<style scoped>
.home-page {
  background:
    radial-gradient(circle at 82% 3%, rgba(255, 77, 99, .09), transparent 28%),
    transparent;
}

.home-feature-card {
  position: relative;
  min-height: min(92vw, 400px);
  margin: 12px 18px 0;
  overflow: hidden;
  border: 1px solid rgba(255, 255, 255, .11);
  border-radius: 27px;
  background: #171820;
  box-shadow: 0 25px 55px rgba(0, 0, 0, .24);
  isolation: isolate;
}

.home-feature-background {
  position: absolute;
  z-index: -2;
  inset: 0;
}

.home-feature-background :deep(.m-cover) {
  width: 100%;
  height: 100%;
  border-radius: 0;
}

.home-feature-shade {
  position: absolute;
  inset: 0;
  background:
    linear-gradient(180deg, rgba(6, 7, 10, .08) 0%, rgba(6, 7, 10, .18) 28%, rgba(6, 7, 10, .78) 68%, rgba(6, 7, 10, .95) 100%),
    linear-gradient(90deg, rgba(6, 7, 10, .36), transparent 55%);
}

.home-feature-number {
  position: absolute;
  top: 38px;
  right: 16px;
  color: transparent;
  font-family: "Iowan Old Style", "Baskerville", Georgia, serif;
  font-size: 84px;
  font-weight: 400;
  letter-spacing: -.1em;
  line-height: .8;
  opacity: .7;
  -webkit-text-stroke: 1px rgba(255, 255, 255, .33);
}

.home-feature-head {
  position: absolute;
  top: 20px;
  right: 20px;
  left: 20px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  color: rgba(255, 255, 255, .54);
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 7px;
  letter-spacing: .12em;
}

.home-feature-head span:last-child {
  color: rgba(255, 255, 255, .42);
  font-size: 6px;
}

.home-feature-copy {
  position: absolute;
  right: 22px;
  bottom: 91px;
  left: 22px;
}

.home-feature-source {
  display: inline-flex;
  padding: 3px 8px;
  border: 1px solid rgba(255, 255, 255, .16);
  border-radius: 999px;
  background: rgba(7, 8, 12, .24);
  color: rgba(255, 255, 255, .78);
  font-size: 8px;
  -webkit-backdrop-filter: blur(10px);
  backdrop-filter: blur(10px);
}

.home-feature-copy h2 {
  display: -webkit-box;
  overflow: hidden;
  margin: 10px 0 7px;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  color: #fff;
  font-size: clamp(27px, 7.8vw, 36px);
  font-weight: 690;
  letter-spacing: -.055em;
  line-height: 1.08;
  overflow-wrap: anywhere;
  text-shadow: 0 3px 20px rgba(0, 0, 0, .25);
}

.home-feature-copy > p {
  overflow: hidden;
  margin: 0;
  color: rgba(255, 255, 255, .6);
  font-size: 9px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.home-feature-copy .home-feature-note {
  display: -webkit-box;
  margin-top: 8px;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  color: rgba(255, 255, 255, .43);
  font-size: 9px;
  line-height: 1.5;
  white-space: normal;
}

.home-feature-actions {
  position: absolute;
  right: 20px;
  bottom: 18px;
  left: 20px;
  display: flex;
  align-items: center;
  gap: 9px;
}

.home-feature-play {
  display: inline-flex;
  min-height: 42px;
  flex: 1;
  align-items: center;
  justify-content: center;
  gap: 8px;
  border: 0;
  border-radius: 999px;
  background: #f6f3ed;
  color: #121318;
  font: inherit;
  font-size: 11px;
  font-weight: 680;
  cursor: pointer;
  box-shadow: 0 12px 28px rgba(0, 0, 0, .22);
}

.home-feature-play .mobile-icon {
  width: 15px;
  height: 15px;
  fill: currentColor;
}

.home-feature-shuffle {
  display: grid;
  width: 42px;
  height: 42px;
  flex: 0 0 42px;
  place-items: center;
  border: 1px solid rgba(255, 255, 255, .2);
  border-radius: 50%;
  background: rgba(8, 9, 13, .35);
  color: #fff;
  cursor: pointer;
  -webkit-backdrop-filter: blur(12px);
  backdrop-filter: blur(12px);
}

.home-feature-shuffle:disabled {
  opacity: .35;
}

.home-feature-shuffle .mobile-icon {
  width: 17px;
  height: 17px;
}

.home-feature-loading {
  position: absolute;
  right: 22px;
  bottom: 24px;
  left: 22px;
  display: grid;
  gap: 10px;
}

.home-feature-loading-label { width: 28%; height: 18px; border-radius: 999px; }
.home-feature-loading-title { width: 78%; height: 36px; }
.home-feature-loading-copy { width: 60%; height: 12px; }
.home-feature-loading-button { width: 46%; height: 42px; margin-top: 6px; border-radius: 999px; }

.home-feature-error {
  position: absolute;
  right: 23px;
  bottom: 26px;
  left: 23px;
}

.home-feature-error > span {
  color: #ff9ba8;
  font-family: "SFMono-Regular", monospace;
  font-size: 8px;
  letter-spacing: .14em;
}

.home-feature-error h2 {
  margin: 8px 0 6px;
  color: #fff;
  font-size: 25px;
  letter-spacing: -.04em;
}

.home-feature-error p {
  margin: 0;
  color: rgba(255, 255, 255, .5);
  font-size: 10px;
}

.home-feature-error button {
  margin-top: 14px;
  padding: 7px 12px;
  border: 1px solid rgba(255, 255, 255, .14);
  border-radius: 999px;
  background: rgba(255, 255, 255, .08);
  color: #fff;
}

.home-horizontal-row {
  display: grid;
  grid-auto-columns: 136px;
  grid-auto-flow: column;
  gap: 13px;
  overflow-x: auto;
  padding: 0 20px 4px;
  scroll-snap-type: x proximity;
  scrollbar-width: none;
}

.home-horizontal-row::-webkit-scrollbar {
  display: none;
}

.home-horizontal-item {
  min-width: 0;
  scroll-snap-align: start;
}

.home-horizontal-item :deep(.m-playlist-card-art) {
  border-radius: 17px;
}

.home-horizontal-item :deep(.m-playlist-card-copy strong) {
  font-size: 12px;
}

.home-chart-card {
  margin: 0 14px;
  padding: 7px 7px 6px;
}

.home-chart-list {
  display: grid;
  gap: 1px;
}

.home-chart-loading {
  display: grid;
  gap: 6px;
  padding: 7px;
}

.home-chart-loading > div {
  display: flex;
  gap: 12px;
  padding: 10px 6px;
}

.home-chart-loading span:first-child {
  width: 48px;
  height: 48px;
  flex: 0 0 48px;
}

.home-chart-loading span:last-child {
  width: 62%;
  height: 32px;
  align-self: center;
}

.home-chart-state {
  display: flex;
  min-height: 150px;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  padding: 20px;
  color: var(--m-muted);
  font-size: 10px;
  text-align: center;
}

.home-chart-state button {
  padding: 5px 10px;
  border: 1px solid var(--m-line);
  border-radius: 999px;
  background: rgba(255, 255, 255, .04);
  color: var(--m-text);
  font-size: 9px;
}

.home-explore-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 9px;
  padding: 0 18px;
}

.home-explore-card {
  position: relative;
  display: grid;
  min-height: 112px;
  align-content: space-between;
  gap: 13px;
  overflow: hidden;
  padding: 14px;
  border: 1px solid var(--m-line);
  border-radius: 19px;
  background:
    radial-gradient(circle at 100% 0, rgba(255, 77, 99, .13), transparent 48%),
    linear-gradient(145deg, rgba(255, 255, 255, .055), rgba(255, 255, 255, .018));
  color: inherit;
  text-align: left;
  cursor: pointer;
}

.home-explore-card::after {
  position: absolute;
  right: 11px;
  bottom: 13px;
  color: rgba(255, 255, 255, .22);
  font-family: "Iowan Old Style", serif;
  font-size: 34px;
  font-style: italic;
  content: "0" attr(data-index);
}

.home-explore-icon {
  display: grid;
  width: 34px;
  height: 34px;
  place-items: center;
  border: 1px solid rgba(255, 255, 255, .1);
  border-radius: 11px;
  background: rgba(255, 255, 255, .045);
  color: #ff9ca8;
}

.home-explore-icon .mobile-icon {
  width: 16px;
  height: 16px;
}

.home-explore-card > span:nth-child(2) {
  display: grid;
  gap: 3px;
  padding-right: 22px;
}

.home-explore-card strong {
  color: #f3f1ee;
  font-size: 13px;
  font-weight: 620;
}

.home-explore-card small {
  color: var(--m-faint);
  font-size: 9px;
  line-height: 1.45;
}

.home-explore-card > .mobile-icon {
  position: absolute;
  top: 14px;
  right: 14px;
  width: 13px;
  height: 13px;
  color: rgba(255, 255, 255, .25);
}

.home-explore-card--2 {
  background:
    radial-gradient(circle at 100% 0, rgba(240, 191, 135, .13), transparent 48%),
    linear-gradient(145deg, rgba(255, 255, 255, .055), rgba(255, 255, 255, .018));
}

.home-explore-card--2 .home-explore-icon {
  color: var(--m-gold);
}

.home-footer {
  display: grid;
  justify-items: center;
  gap: 9px;
  margin: 34px 24px 8px;
  padding-top: 25px;
  border-top: 1px solid rgba(255, 255, 255, .06);
  text-align: center;
}

.home-footer p {
  max-width: 280px;
  margin: 0;
  color: #8e8d98;
  font-family: "Iowan Old Style", "Baskerville", Georgia, serif;
  font-size: 14px;
  font-style: italic;
  line-height: 1.6;
}

.home-footer > span:last-child {
  color: #53545f;
  font-family: "SFMono-Regular", monospace;
  font-size: 7px;
  letter-spacing: .1em;
}
</style>
