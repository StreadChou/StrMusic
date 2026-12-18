import { isTauri, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { shallowRef, watch } from "vue";
import { loadSearchCover } from "./searchService";

export function bindMediaSession(player) {
  if (isTauri() && globalThis.__STRMUSIC_DESKTOP__) {
    bindDesktopSession(player);
  } else {
    bindWebSession(player);
  }
}

export function handleMediaControl(player, { action, value }) {
  if (!player.hasCurrentTrack) return;
  switch (action) {
    case "play": return player.resume();
    case "pause": return player.pause();
    case "toggle": return player.togglePlay();
    case "stop": return player.clearQueue();
    case "next": return player.hasNext && player.next();
    case "previous": return player.hasPrevious && player.previous();
    case "seekTo": return Number.isFinite(value) && player.seek(value);
    case "seekBy": return Number.isFinite(value) && player.seek(player.positionSeconds + value);
    case "volume": return Number.isFinite(value) && player.setVolume(value * 100);
    case "shuffle":
      if (typeof value === "boolean" && value !== player.shuffle) player.toggleShuffle();
      break;
    case "repeat":
      if (["all", "one", "off"].includes(value)) player.setRepeat(value);
      break;
  }
}

function bindDesktopSession(player) {
  const artwork = shallowRef(null);
  let id = 0;
  let publishedArtwork = null;
  let publishedId;
  let pending;
  let publishing = false;
  const ready = listen("media-control", ({ payload }) => handleMediaControl(player, payload));
  watch(() => player.currentTrack, async (track, _, onCleanup) => {
    id += 1;
    artwork.value = null;
    if (!track) return;
    let current = true;
    onCleanup(() => { current = false; });
    const image = await loadSearchCover(track.cover);
    if (current && image) artwork.value = image;
  }, { immediate: true });

  // Keep at most one unsent snapshot when the OS is slow or the user scrubs.
  async function publish() {
    if (publishing) return;
    publishing = true;
    try {
      await ready;
      while (pending !== undefined) {
        const snapshot = pending;
        pending = undefined;
        const image = snapshot?.artwork;
        if (snapshot && snapshot.track.id === publishedId && publishedArtwork === image) {
          delete snapshot.artwork;
        }
        try {
          await invoke("update_now_playing", { snapshot });
          publishedId = snapshot?.track.id;
          publishedArtwork = image;
        } catch (error) {
          console.warn("系统媒体信息同步失败", error);
        }
      }
    } catch (error) {
      console.warn("系统媒体控制不可用", error);
    } finally {
      publishing = false;
    }
  }

  watch([
    () => player.currentTrack, () => player.isPlaying, () => player.isLoading,
    () => Math.floor(player.positionSeconds), () => player.durationSeconds,
    () => player.hasNext, () => player.hasPrevious, () => player.shuffle,
    () => player.repeatMode, () => player.volume, artwork,
  ], ([track]) => {
    pending = track ? {
      track: { id, title: track.title || "", artist: track.artist, album: track.album },
      playing: player.isPlaying && !player.isLoading,
      positionMs: Math.round(player.positionSeconds * 1000),
      durationMs: Math.round(player.durationSeconds * 1000),
      next: player.hasNext,
      previous: player.hasPrevious,
      repeat: player.repeatMode,
      shuffle: player.shuffle,
      volume: player.volume,
      artwork: artwork.value,
    } : null;
    void publish();
  }, { immediate: true });
}

function bindWebSession(player) {
  const session = globalThis.navigator?.mediaSession;
  if (!session || typeof MediaMetadata === "undefined") return;
  const handlers = {
    play: player.resume,
    pause: player.pause,
    stop: player.clearQueue,
    previoustrack: player.previous,
    nexttrack: player.next,
    seekto: ({ seekTime }) => player.seek(seekTime),
    seekbackward: ({ seekOffset = 10 }) => player.seek(player.positionSeconds - seekOffset),
    seekforward: ({ seekOffset = 10 }) => player.seek(player.positionSeconds + seekOffset),
  };
  watch(() => [player.currentTrack, player.hasNext, player.hasPrevious], ([track, next, previous]) => {
    for (const [action, handler] of Object.entries(handlers)) {
      const available = track && (action !== "nexttrack" || next) && (action !== "previoustrack" || previous);
      try {
        session.setActionHandler(action, available ? handler : null);
      } catch {
        // WebKit versions support different subsets of the transport actions.
      }
    }
  });
  watch(() => player.currentTrack, async (track, _, onCleanup) => {
    if (!track) {
      session.metadata = null;
      return;
    }
    let active = true;
    onCleanup(() => { active = false; });
    const { title, artist, album } = track;
    session.metadata = new MediaMetadata({ title, artist, album });
    const image = await loadSearchCover(track.cover);
    if (active && image) {
      session.metadata = new MediaMetadata({ title, artist, album, artwork: [{ src: image }] });
    }
  });
  watch(() => [player.currentTrack, player.isPlaying, player.isLoading], ([track, playing, loading]) => {
    session.playbackState = track ? (playing && !loading ? "playing" : "paused") : "none";
  });
  watch(() => [player.durationSeconds, Math.floor(player.positionSeconds)], ([duration, position]) => {
    if (!Number.isFinite(duration) || duration <= 0) session.setPositionState?.();
    else session.setPositionState?.({ duration, position: Math.min(duration, position), playbackRate: 1 });
  });
}
