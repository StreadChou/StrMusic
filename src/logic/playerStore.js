import { reactive } from "vue";

const state = reactive({ currentTrack: null, isPlaying: false });
const navigationItems = [
  { id: "home", label: "主页", icon: "home" },
  { id: "playlists", label: "歌单", icon: "playlist" },
  { id: "rankings", label: "排行榜", icon: "ranking" },
  { id: "music-sources", label: "音乐源", icon: "source" },
];

export function usePlayerStore() {
  return {
    navigationItems,
    get currentTrack() { return state.currentTrack; },
    get hasCurrentTrack() { return state.currentTrack !== null; },
    get isPlaying() { return state.isPlaying; },
    play(track) { state.currentTrack = track; state.isPlaying = true; },
    pause() { state.isPlaying = false; },
    clear() { state.currentTrack = null; state.isPlaying = false; },
  };
}
