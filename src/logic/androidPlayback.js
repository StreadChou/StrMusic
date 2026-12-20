import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { toPlaybackTrack } from "./playbackService";

export const nativeAndroid = isTauri() && globalThis.__STRMUSIC_ANDROID__ === true;

function queueItem(track) {
  const cover = ["image", "kugou"].includes(track.cover?.kind) ? track.cover : undefined;
  return { source: track.source, track: toPlaybackTrack(track), cover };
}

export function createAndroidPlayback(state, settings, onError, onStop) {
  let revision = Date.now();
  let sequence = 0;
  let lastEvent = 0;
  let prediction = "";
  let pending = Promise.resolve();
  const ready = listen("android-playback", ({ payload }) => {
    if (payload.revision !== revision || payload.sequence < sequence || payload.event <= lastEvent) return;
    if (!state.queue[payload.index]) return;
    lastEvent = payload.event;
    if (payload.stopped) {
      revision += 1;
      prediction = "";
      onStop(true);
      return;
    }
    state.currentIndex = payload.index;
    state.durationSeconds = payload.duration / 1000 || state.queue[payload.index].duration_seconds;
    state.positionSeconds = payload.position / 1000;
    state.isPlaying = payload.playing;
    state.isLoading = payload.loading;
    state.error = payload.error;
    state.resolvedSourceName = payload.sourceName;
    state.resolvedQuality = payload.quality;
    // Native snapshots convert elapsed time to wall time, which may vary by a millisecond.
    const deadline = payload.sleepDeadline || 0;
    if (!deadline || !state.sleepDeadline || Math.abs(deadline - state.sleepDeadline) > 100) {
      state.sleepDeadline = deadline;
    }
  });

  function send(action, fields = {}) {
    const request = { action, revision, sequence: ++sequence, ...fields };
    const result = pending.then(async () => {
      await ready;
      await invoke("android_playback", { request });
    });
    pending = result.catch((error) => {
      if (action !== "timer" && request.revision === revision && request.sequence === sequence) {
        onError(error?.message || error || "无法控制 Android 播放服务");
      }
    });
    return result;
  }

  function options() {
    return {
      repeat: state.repeatMode,
      shuffle: state.shuffle,
      volume: state.volume,
      awake: settings.playback.powerSaveBlocker,
      pauseOnDisconnect: settings.playback.pauseOnDeviceChange,
      qualities: [...settings.playback.qualityPriority],
    };
  }

  function queue(action) {
    if (state.currentIndex < 0) return;
    revision += 1;
    send(action, {
      tracks: state.queue.map(queueItem),
      index: state.currentIndex,
      autoplay: state.isPlaying,
      options: options(),
    });
  }
  return {
    load: () => queue("load"),
    syncQueue: () => queue("sync"),
    configure(invalidate) {
      if (state.currentIndex >= 0) send("configure", { options: options(), invalidate });
    },
    control(action, position) {
      if (state.currentIndex >= 0) send(action, { position });
    },
    setSleepTimer(minutes) {
      return send("timer", { minutes });
    },
    stop() {
      revision += 1;
      prediction = "";
      send("stop");
    },
    predict(targets) {
      const selected = targets.slice(0, 2);
      const signature = selected.map(({ key }) => key).join("\u0000");
      if (signature === prediction) return;
      prediction = signature;
      const tracks = selected.map(({ track }) => queueItem(track));
      const qualities = [...settings.playback.qualityPriority];
      pending = pending.then(() => {
        if (signature === prediction) return invoke("android_predict", { tracks, qualities });
      }).catch((error) => console.warn("预热歌单失败", error));
    },
  };
}
