import { computed, onScopeDispose, ref, watch } from "vue";
import {
  listRankingBoards,
  loadAllRankingTracks as loadAllRankingTracksRequest,
  loadRankingTracks,
} from "./rankingService";

const PAGE_SIZE = 60;
const MAX_VIRTUAL_TRACKS = 1000;

export function useRankings(getSource, getBoard = () => "") {
  const boards = ref([]);
  const boardLoading = ref(false);
  const boardError = ref("");
  const selectedBoardId = ref("");
  const tracks = ref([]);
  const trackLoading = ref(false);
  const loadingAll = ref(false);
  const allLoaded = ref(false);
  const trackError = ref("");
  const total = ref(0);
  let boardRequestId = 0;
  let trackRequestId = 0;
  let allRequestPending = false;

  const selectedBoard = computed(
    () => boards.value.find((board) => board.id === selectedBoardId.value) || null,
  );
  const displayTotal = computed(() => total.value || selectedBoard.value?.track_count || 0);
  const virtualTotal = computed(() => Math.min(MAX_VIRTUAL_TRACKS, Math.max(total.value, tracks.value.length)));

  function rowsForRange(from, size) {
    return Array.from({ length: size }, (_, offset) => tracks.value[from + offset] || null);
  }

  function resetTracks() {
    trackRequestId += 1;
    tracks.value = [];
    trackError.value = "";
    trackLoading.value = false;
    loadingAll.value = false;
    allLoaded.value = false;
    total.value = 0;
    allRequestPending = false;
  }

  function isCurrentTrackRequest(requestId, boardId, source) {
    return (
      requestId === trackRequestId
      && selectedBoardId.value === boardId
      && getSource() === source
    );
  }

  async function loadBoards() {
    const requestId = ++boardRequestId;
    const source = getSource();
    boardLoading.value = true;
    boardError.value = "";
    boards.value = [];
    selectedBoardId.value = "";
    resetTracks();
    try {
      const result = await listRankingBoards({ source });
      if (requestId !== boardRequestId) return;
      boards.value = result.boards || [];
      if (!boards.value.length) {
        boardError.value = "当前平台暂未返回可用榜单";
        return;
      }
      syncBoard();
    } catch (cause) {
      if (requestId !== boardRequestId) return;
      boardError.value = cause?.message || String(cause || "榜单加载失败，请稍后重试");
    } finally {
      if (requestId === boardRequestId) boardLoading.value = false;
    }
  }

  async function loadFirstPage() {
    const boardId = selectedBoardId.value;
    if (!boardId || trackLoading.value) return;
    const requestId = ++trackRequestId;
    const source = getSource();
    let shouldLoadAll = false;
    trackLoading.value = true;
    trackError.value = "";
    try {
      const result = await loadRankingTracks({
        source,
        boardId,
        page: 1,
        pageSize: PAGE_SIZE,
      });
      if (!isCurrentTrackRequest(requestId, boardId, source)) return;
      const firstPage = Array.isArray(result.tracks) ? result.tracks : [];
      const hasNextPage = Boolean(result.next_page);
      tracks.value = firstPage;
      total.value = hasNextPage
        ? Math.max(Number(result.total) || 0, firstPage.length)
        : firstPage.length;
      allLoaded.value = !hasNextPage || firstPage.length >= total.value;
      shouldLoadAll = allRequestPending && !allLoaded.value && firstPage.length > 0;
      allRequestPending = false;
    } catch (cause) {
      if (isCurrentTrackRequest(requestId, boardId, source)) {
        allRequestPending = false;
        trackError.value = cause?.message || String(cause || "榜单曲目加载失败");
      }
    } finally {
      if (isCurrentTrackRequest(requestId, boardId, source)) {
        trackLoading.value = false;
      }
    }
    if (shouldLoadAll && isCurrentTrackRequest(requestId, boardId, source)) {
      void loadAllTracks();
    }
  }

  async function loadAllTracks() {
    if (loadingAll.value || allLoaded.value) return;
    const boardId = selectedBoardId.value;
    if (!boardId) return;
    if (trackLoading.value) {
      allRequestPending = true;
      return;
    }
    const requestId = ++trackRequestId;
    const source = getSource();
    loadingAll.value = true;
    trackError.value = "";
    try {
      const result = await loadAllRankingTracksRequest({ source, boardId });
      if (!isCurrentTrackRequest(requestId, boardId, source)) return;
      const completeTracks = Array.isArray(result.tracks) ? result.tracks : [];
      if (!completeTracks.length && tracks.value.length) {
        throw new Error("后台未返回完整榜单曲目");
      }
      tracks.value = completeTracks;
      total.value = completeTracks.length;
      allLoaded.value = true;
    } catch (cause) {
      if (isCurrentTrackRequest(requestId, boardId, source)) {
        trackError.value = cause?.message || String(cause || "榜单曲目加载失败");
      }
    } finally {
      if (isCurrentTrackRequest(requestId, boardId, source)) {
        loadingAll.value = false;
      }
    }
  }

  function requestAllTracks() {
    if (!selectedBoardId.value || allLoaded.value || loadingAll.value || trackError.value) return;
    if (trackLoading.value) {
      allRequestPending = true;
      return;
    }
    if (tracks.value.length || total.value) void loadAllTracks();
  }

  function syncBoard() {
    const selected = boards.value.find(board => board.id === getBoard());
    selectedBoardId.value = selected?.id || boards.value[0]?.id || "";
  }
  watch(getBoard, syncBoard);

  function retryTracks() {
    if (trackLoading.value || loadingAll.value) return;
    if (tracks.value.length) {
      void loadAllTracks();
    } else {
      void loadFirstPage();
    }
  }

  watch(
    getSource,
    () => {
      void loadBoards();
    },
    { immediate: true },
  );

  watch(selectedBoardId, (boardId, previousBoardId) => {
    resetTracks();
    if (boardId && boardId !== previousBoardId) void loadFirstPage();
  });

  onScopeDispose(() => {
    boardRequestId += 1;
    trackRequestId += 1;
  });

  return {
    boards,
    boardLoading,
    boardError,
    selectedBoard,
    selectedBoardId,
    tracks,
    trackLoading,
    loadingAll,
    allLoaded,
    trackError,
    displayTotal,
    virtualTotal,
    rowsForRange,
    requestAllTracks,
    retryBoards: loadBoards,
    retryTracks,
  };
}
