import { onBeforeUnmount, watch } from "vue";
import { findActiveLyricLineIndex, statusBarLyricText } from "./lyricDisplayService";
import { lyricsKey, loadTrackLyrics } from "./lyricsService";
import { useSettingsStore } from "./settingsStore";
import { setStatusBarLyric } from "./statusBarService";

export function useStatusBarLyrics(player) {
  const settings = useSettingsStore();
  let requestId = 0;
  let loadedKey = "";
  let lines = [];

  function clearStatusLyric() {
    requestId += 1;
    loadedKey = "";
    lines = [];
    setStatusBarLyric("");
  }

  function updateStatusLyric() {
    if (!settings.lyrics.statusBar || !player.currentTrack || !lines.length) {
      setStatusBarLyric("");
      return;
    }
    const positionMs = Math.max(0, Number(player.positionSeconds) || 0) * 1000 + 40;
    const index = findActiveLyricLineIndex(lines, positionMs);
    setStatusBarLyric(
      statusBarLyricText(lines[index], settings.lyrics.playbackTraditional),
    );
  }

  async function loadCurrentTrackLyrics() {
    const track = player.currentTrack;
    const key = lyricsKey(track);
    if (!settings.lyrics.statusBar || !key) {
      clearStatusLyric();
      return;
    }
    if (loadedKey === key) {
      updateStatusLyric();
      return;
    }

    const currentRequest = ++requestId;
    loadedKey = key;
    lines = [];
    updateStatusLyric();
    try {
      const lyrics = await loadTrackLyrics(track);
      if (currentRequest !== requestId || !settings.lyrics.statusBar) return;
      lines = lyrics.lines;
      updateStatusLyric();
    } catch {
      if (currentRequest === requestId) {
        lines = [];
        updateStatusLyric();
      }
    }
  }

  watch(
    () => [settings.lyrics.statusBar, lyricsKey(player.currentTrack)],
    () => {
      void loadCurrentTrackLyrics();
    },
    { immediate: true },
  );

  watch(
    () => [player.positionSeconds, settings.lyrics.playbackTraditional],
    updateStatusLyric,
  );

  onBeforeUnmount(() => {
    requestId += 1;
    setStatusBarLyric("");
  });
}
