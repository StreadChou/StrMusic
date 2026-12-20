import { computed, onScopeDispose, ref } from "vue";
import { defaultDiscoverySource } from "./platformOptions";
import { discoverPlaylists } from "./playlistService";
import { platformDisplayName } from "./settingsStore";
import { useRankings } from "./useRankings";

export function useHomeMusic() {
  const catalog = ref([]);
  const loading = ref(true);
  const error = ref("");
  const current = ref(0);
  let requestId = 0;
  const feature = computed(() => catalog.value[current.value]);
  const featureMeta = computed(() => {
    const item = feature.value;
    if (!item) return "";
    return [item.author || platformDisplayName(item.source), item.song_count && `${item.song_count} 首歌曲`]
      .filter(Boolean).join(" · ");
  });
  const picks = computed(() => catalog.value.filter(item => item !== feature.value).slice(0, 5));
  const charts = useRankings(() => defaultDiscoverySource);
  const chartTracks = computed(() => charts.tracks.value.slice(0, 5));
  const chartLoading = computed(() => charts.boardLoading.value || charts.trackLoading.value);
  const chartError = computed(() => charts.boardError.value || charts.trackError.value);
  const chartTitle = computed(() => charts.selectedBoard.value?.name || "排行榜");
  const chartSource = computed(() => platformDisplayName(defaultDiscoverySource));

  function retryChart() {
    if (charts.boardError.value) charts.retryBoards();
    else charts.retryTracks();
  }

  async function loadFeatured() {
    const id = ++requestId;
    loading.value = true;
    error.value = "";
    try {
      const result = await discoverPlaylists();
      if (id !== requestId) return;
      catalog.value = result.items || [];
      if (catalog.value.length) {
        const date = new Date();
        const day = date.getFullYear() * 372 + date.getMonth() * 31 + date.getDate();
        current.value = day % catalog.value.length;
      }
    } catch (cause) {
      if (id === requestId) error.value = String(cause?.message || cause || "精选歌单加载失败");
    } finally {
      if (id === requestId) loading.value = false;
    }
  }

  function rotate(direction) {
    const length = catalog.value.length;
    if (length) current.value = (current.value + direction + length) % length;
  }

  void loadFeatured();
  onScopeDispose(() => { requestId += 1; });
  return {
    feature, featureMeta, picks, loading, error, loadFeatured, rotate,
    chartTitle, chartSource, chartTracks, chartLoading, chartError, retryChart,
  };
}
