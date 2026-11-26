import { reactive } from "vue";

const state = reactive({ queue: [], currentIndex: -1, positionSeconds: 0, isPlaying: false, repeatMode: "all", shuffle: false });
const navigationItems = [
  { id: "home", label: "主页", icon: "home" },
  { id: "playlists", label: "歌单", icon: "playlist" },
  { id: "rankings", label: "排行榜", icon: "ranking" },
  { id: "music-sources", label: "音乐源", icon: "source" },
];

const repeatModes = ["all", "one", "off"];

function trackKey(track) {
  if (!track) return "";
  if (track.queueId) return String(track.queueId);
  return `${track.source || "local"}:${track.id || track.title || "unknown"}:${track.artist || ""}`;
}

function normalizeTrack(track) {
  return { ...track, queueId: track.queueId || trackKey(track) };
}

function setCurrent(index, autoplay = true) {
  if (index < 0 || index >= state.queue.length) return false;
  state.currentIndex = index;
  state.positionSeconds = 0;
  state.isPlaying = autoplay;
  return true;
}

function randomIndex() {
  if (state.queue.length <= 1) return state.currentIndex;
  let index = state.currentIndex;
  while (index === state.currentIndex) index = Math.floor(Math.random() * state.queue.length);
  return index;
}

export function usePlayerStore() {
  return {
    navigationItems,
    get queue() { return state.queue; },
    get queueLength() { return state.queue.length; },
    get currentIndex() { return state.currentIndex; },
    get currentTrack() { return state.queue[state.currentIndex] || null; },
    get positionSeconds() { return state.positionSeconds; },
    get hasCurrentTrack() { return state.currentIndex >= 0 && state.currentIndex < state.queue.length; },
    get isPlaying() { return state.isPlaying; },
    get repeatMode() { return state.repeatMode; },
    get shuffle() { return state.shuffle; },
    get hasPrevious() { return state.currentIndex >= 0 && (state.shuffle || state.repeatMode !== "off" || state.currentIndex > 0); },
    get hasNext() { return state.currentIndex >= 0 && (state.shuffle || state.repeatMode !== "off" || state.currentIndex < state.queue.length - 1); },
    play(track) {
      if (!track) return false;
      const key = trackKey(track);
      let index = state.queue.findIndex((item) => item.queueId === key);
      if (index < 0) { state.queue.push(normalizeTrack(track)); index = state.queue.length - 1; }
      return setCurrent(index, true);
    },
    pause() { state.isPlaying = false; },
    seek(seconds) {
      const track = state.queue[state.currentIndex];
      const duration = Number(track?.duration_seconds) || 0;
      if (!track || duration <= 0) {
        state.positionSeconds = 0;
        return false;
      }
      state.positionSeconds = Math.min(Math.max(Number(seconds) || 0, 0), duration);
      return true;
    },
    togglePlay() {
      if (state.currentIndex < 0 || state.currentIndex >= state.queue.length) return false;
      state.isPlaying = !state.isPlaying;
      return state.isPlaying;
    },
    previous() {
      if (!state.queue.length) return false;
      if (state.repeatMode === "one") return setCurrent(state.currentIndex, true);
      const target = state.shuffle ? randomIndex() : state.currentIndex > 0 ? state.currentIndex - 1 : state.repeatMode === "all" ? state.queue.length - 1 : -1;
      if (target < 0) return false;
      return setCurrent(target, true);
    },
    next() {
      if (!state.queue.length) return false;
      if (state.repeatMode === "one") return setCurrent(state.currentIndex, true);
      const target = state.shuffle ? randomIndex() : state.currentIndex < state.queue.length - 1 ? state.currentIndex + 1 : state.repeatMode === "all" ? 0 : -1;
      if (target < 0) { state.isPlaying = false; return false; }
      return setCurrent(target, true);
    },
    enqueue(track, { play = false } = {}) {
      if (!track) return -1;
      const key = trackKey(track);
      let index = state.queue.findIndex((item) => item.queueId === key);
      if (index < 0) { state.queue.push(normalizeTrack(track)); index = state.queue.length - 1; }
      if (play) setCurrent(index, true);
      return index;
    },
    setQueue(tracks, { index = 0, autoplay = true } = {}) {
      const nextQueue = tracks.filter(Boolean).map(normalizeTrack);
      state.queue.splice(0, state.queue.length, ...nextQueue);
      if (!nextQueue.length) { state.currentIndex = -1; state.positionSeconds = 0; state.isPlaying = false; return false; }
      return setCurrent(Math.min(Math.max(index, 0), nextQueue.length - 1), autoplay);
    },
    removeFromQueue(index) {
      if (index < 0 || index >= state.queue.length) return false;
      const wasCurrent = index === state.currentIndex;
      state.queue.splice(index, 1);
      if (!state.queue.length) { state.currentIndex = -1; state.positionSeconds = 0; state.isPlaying = false; }
      else if (index < state.currentIndex) state.currentIndex -= 1;
      else if (wasCurrent) {
        state.currentIndex = Math.min(index, state.queue.length - 1);
        state.positionSeconds = 0;
      }
      return true;
    },
    moveInQueue(from, to) {
      if (from === to || from < 0 || to < 0 || from >= state.queue.length || to >= state.queue.length) return false;
      const [item] = state.queue.splice(from, 1);
      state.queue.splice(to, 0, item);
      if (state.currentIndex === from) state.currentIndex = to;
      else if (from < state.currentIndex && to >= state.currentIndex) state.currentIndex -= 1;
      else if (from > state.currentIndex && to <= state.currentIndex) state.currentIndex += 1;
      return true;
    },
    selectQueueTrack(index) { return setCurrent(index, true); },
    clearQueue() { state.queue.splice(0, state.queue.length); state.currentIndex = -1; state.positionSeconds = 0; state.isPlaying = false; },
    toggleShuffle() { state.shuffle = !state.shuffle; return state.shuffle; },
    toggleRepeat() { state.repeatMode = repeatModes[(repeatModes.indexOf(state.repeatMode) + 1) % repeatModes.length]; return state.repeatMode; },
    clear() { state.queue.splice(0, state.queue.length); state.currentIndex = -1; state.positionSeconds = 0; state.isPlaying = false; },
  };
}
