import { reactive, watch } from "vue";
import {
  activeAudioOutputSignature,
  applyAudioOutputPreferences,
  listAudioOutputDevices,
  resumeAudioOutput,
} from "./audioOutput";
import { resolveMusicUrl, setPlaybackSleepInhibitor } from "./playbackService";
import { useSettingsStore } from "./settingsStore";

const navigationItems = [
  { id: "home", label: "主页", icon: "home" },
  { id: "library", label: "我的歌单", icon: "library_music" },
  { id: "playlists", label: "歌单广场", icon: "playlist" },
  { id: "rankings", label: "排行榜", icon: "ranking" },
  { id: "music-sources", label: "音乐源", icon: "source" },
  { id: "settings", label: "系统设置", icon: "settings" },
];

const repeatModes = ["all", "one", "off"];
const state = reactive({
  queue: [],
  currentIndex: -1,
  positionSeconds: 0,
  durationSeconds: 0,
  isPlaying: false,
  isLoading: false,
  error: "",
  repeatMode: "all",
  shuffle: false,
  volume: 0.8,
  resolvedSourceName: "",
  resolvedQuality: "",
  audioOutputError: "",
});

const settings = useSettingsStore();
let audio = null;
let generation = 0;
let loadedGeneration = -1;
let pendingSeekSeconds = 0;
let playbackBlocked = false;
let sleepInhibitorApplied = false;
let sleepInhibitorQueue = Promise.resolve();
let audioPreferenceGeneration = 0;
let audioOutputSnapshot = "";
let audioOutputSnapshotReady = false;
let audioOutputMonitorStarted = false;
let audioOutputRefresh = Promise.resolve();

function trackKey(track) {
  if (!track) return "";
  if (track.queueId) return String(track.queueId);
  return `${track.source || "local"}:${track.id || track.title || "unknown"}:${track.artist || ""}`;
}

function normalizeTrack(track) {
  return {
    ...track,
    artist: track.artist || "",
    album: track.album || "",
    duration_seconds: Math.max(0, Number(track.duration_seconds) || 0),
    queueId: track.queueId || trackKey(track),
  };
}

function randomIndex() {
  if (state.queue.length <= 1) return state.currentIndex;
  let index = state.currentIndex;
  while (index === state.currentIndex) {
    index = Math.floor(Math.random() * state.queue.length);
  }
  return index;
}

function setError(message) {
  state.error = String(message || "播放失败");
  state.isLoading = false;
  state.isPlaying = false;
}

function pausePlaybackInternal() {
  state.isPlaying = false;
  playbackBlocked = false;
  audio?.pause();
}

function audioErrorMessage(error) {
  const code = error?.target?.error?.code;
  if (code === 2) return "音频网络连接失败，请重试";
  if (code === 3) return "音频解码失败，当前音质可能不可用";
  if (code === 4) return "音频格式不受支持，或播放地址已失效";
  return "音频加载失败，请重试";
}

function discardAudio() {
  loadedGeneration = -1;
  if (!audio) return;
  audio.pause();
  audio.removeAttribute("src");
  audio.load();
}

function applyPendingSeek() {
  if (!audio || pendingSeekSeconds <= 0 || audio.readyState < 1) return;
  const duration = Number(audio.duration);
  const target = Number.isFinite(duration) && duration > 0
    ? Math.min(pendingSeekSeconds, duration)
    : pendingSeekSeconds;
  try {
    audio.currentTime = target;
    state.positionSeconds = target;
  } catch {
    return;
  }
  pendingSeekSeconds = 0;
}

async function playAudio() {
  const player = ensureAudio();
  if (!player || loadedGeneration !== generation || !player.getAttribute("src")) {
    return false;
  }
  const resumeOutput = resumeAudioOutput().catch((error) => {
    console.warn("恢复音频输出失败", error);
  });
  try {
    await player.play();
    await resumeOutput;
    if (loadedGeneration !== generation) return false;
    playbackBlocked = false;
    state.error = "";
    state.isPlaying = true;
    state.isLoading = false;
    return true;
  } catch (error) {
    if (loadedGeneration !== generation || error?.name === "AbortError") {
      return false;
    }
    if (error?.name === "NotAllowedError") {
      playbackBlocked = true;
      state.isPlaying = false;
      state.isLoading = false;
      state.error = "系统阻止了自动播放，请再次点击播放";
    } else {
      setError(error?.message || "音频播放失败，请重试");
    }
    return false;
  }
}

function handleEnded() {
  if (loadedGeneration !== generation) return;
  if (state.repeatMode === "one") {
    if (!audio) return;
    audio.currentTime = 0;
    state.positionSeconds = 0;
    state.isPlaying = true;
    void playAudio();
    return;
  }
  if (state.shuffle) {
    const target = randomIndex();
    if (target >= 0) setCurrent(target, true);
    return;
  }
  if (state.currentIndex < state.queue.length - 1) {
    setCurrent(state.currentIndex + 1, true);
    return;
  }
  if (state.repeatMode === "all" && state.queue.length) {
    setCurrent(0, true);
    return;
  }
  state.isPlaying = false;
  state.isLoading = false;
  state.positionSeconds = state.durationSeconds;
}

function ensureAudio() {
  if (audio) return audio;
  if (typeof Audio === "undefined") return null;
  audio = new Audio();
  audio.preload = "auto";
  audio.crossOrigin = "anonymous";
  audio.volume = state.volume;
  audio.addEventListener("loadedmetadata", () => {
    if (!audio || loadedGeneration !== generation) return;
    const duration = Number(audio.duration);
    if (Number.isFinite(duration) && duration > 0) {
      state.durationSeconds = duration;
    }
    applyPendingSeek();
  });
  audio.addEventListener("durationchange", () => {
    if (!audio || loadedGeneration !== generation) return;
    const duration = Number(audio.duration);
    if (Number.isFinite(duration) && duration > 0) {
      state.durationSeconds = duration;
    }
  });
  audio.addEventListener("timeupdate", () => {
    if (!audio || loadedGeneration !== generation) return;
    state.positionSeconds = Math.max(0, Number(audio.currentTime) || 0);
  });
  audio.addEventListener("canplay", () => {
    if (!audio || loadedGeneration !== generation) return;
    state.isLoading = false;
    applyPendingSeek();
  });
  audio.addEventListener("playing", () => {
    if (!audio || loadedGeneration !== generation) return;
    state.isLoading = false;
    state.isPlaying = true;
  });
  audio.addEventListener("waiting", () => {
    if (loadedGeneration === generation && state.isPlaying) {
      state.isLoading = true;
    }
  });
  audio.addEventListener("error", () => {
    if (!audio?.getAttribute("src") || loadedGeneration !== generation) return;
    loadedGeneration = -1;
    playbackBlocked = false;
    setError(audioErrorMessage({ target: audio }));
  });
  audio.addEventListener("ended", handleEnded);
  void syncAudioPreferences();
  return audio;
}

function setCurrent(index, autoplay = true) {
  if (index < 0 || index >= state.queue.length) return false;
  const track = state.queue[index];
  generation += 1;
  state.currentIndex = index;
  state.positionSeconds = 0;
  state.durationSeconds = Math.max(0, Number(track.duration_seconds) || 0);
  state.isPlaying = Boolean(autoplay);
  state.isLoading = true;
  state.error = "";
  state.resolvedSourceName = "";
  state.resolvedQuality = "";
  pendingSeekSeconds = 0;
  playbackBlocked = false;
  discardAudio();
  void loadTrack(track, generation);
  return true;
}

function resumeCurrent() {
  if (state.currentIndex < 0 || state.currentIndex >= state.queue.length) {
    return false;
  }
  if (playbackBlocked && loadedGeneration === generation && audio?.getAttribute("src")) {
    playbackBlocked = false;
    state.error = "";
    state.isPlaying = true;
    void playAudio();
    return true;
  }
  if (state.error) return retry();
  if (
    loadedGeneration === generation
    && audio
    && audio.currentTime >= Math.max(0, state.durationSeconds - 0.1)
  ) {
    audio.currentTime = 0;
    state.positionSeconds = 0;
  }
  state.isPlaying = true;
  if (loadedGeneration === generation && audio?.getAttribute("src")) {
    void playAudio();
  } else if (!state.isLoading) {
    return retry();
  }
  return true;
}

function stopPlayback() {
  generation += 1;
  state.isPlaying = false;
  state.isLoading = false;
  state.error = "";
  state.positionSeconds = 0;
  state.durationSeconds = 0;
  state.resolvedSourceName = "";
  state.resolvedQuality = "";
  pendingSeekSeconds = 0;
  playbackBlocked = false;
  discardAudio();
}

function clearQueueState() {
  state.queue.splice(0, state.queue.length);
  state.currentIndex = -1;
  stopPlayback();
}

function retry() {
  if (state.currentIndex < 0 || state.currentIndex >= state.queue.length) {
    return false;
  }
  return setCurrent(state.currentIndex, true);
}

async function loadTrack(track, requestedGeneration) {
  let resolved;
  try {
    resolved = await resolveMusicUrl(track, settings.playback.qualityPriority);
  } catch (error) {
    if (requestedGeneration !== generation) return;
    setError(error?.message || error || "无法解析当前歌曲的播放地址");
    return;
  }
  if (requestedGeneration !== generation) return;
  const player = ensureAudio();
  if (!player) {
    setError("当前环境不支持音频播放");
    return;
  }
  state.resolvedSourceName = resolved.sourceName || "";
  state.resolvedQuality = resolved.quality || "";
  player.src = resolved.mediaUrl;
  player.volume = state.volume;
  loadedGeneration = requestedGeneration;
  player.load();
  applyPendingSeek();
  if (state.isPlaying) {
    await playAudio();
  }
}

async function syncAudioPreferences() {
  if (!audio) return;
  const requestedGeneration = ++audioPreferenceGeneration;
  try {
    await applyAudioOutputPreferences(audio, {
      maxOutputChannelCount: settings.playback.maxOutputChannelCount,
      mediaDeviceId: settings.playback.mediaDeviceId,
    });
    if (requestedGeneration !== audioPreferenceGeneration) return;
    state.audioOutputError = "";
  } catch (error) {
    if (requestedGeneration !== audioPreferenceGeneration) return;
    state.audioOutputError = String(error?.message || error || "音频输出设置应用失败");
    console.warn("音频输出设置应用失败", error);
  }
}

function scheduleSleepInhibitorSync() {
  sleepInhibitorQueue = sleepInhibitorQueue
    .then(async () => {
      const enabled = state.isPlaying && settings.playback.powerSaveBlocker;
      if (enabled === sleepInhibitorApplied) return;
      await setPlaybackSleepInhibitor(enabled);
      sleepInhibitorApplied = enabled;
    })
    .catch((error) => {
      console.warn("同步播放防休眠状态失败", error);
    });
}

async function refreshAudioOutputState({ pauseOnChange }) {
  try {
    const devices = await listAudioOutputDevices();
    const selectedDeviceId = settings.playback.mediaDeviceId;
    const selectedDeviceExists = selectedDeviceId === "default"
      || devices.some((device) => device.deviceId === selectedDeviceId);

    if (!selectedDeviceExists) {
      if (pauseOnChange && state.isPlaying && settings.playback.pauseOnDeviceChange) {
        pausePlaybackInternal();
      }
      try {
        await settings.setMediaDeviceId("default");
      } catch (error) {
        console.warn("恢复默认音频输出设备失败", error);
      }
    }

    const effectiveDeviceId = selectedDeviceExists ? selectedDeviceId : "default";
    const signature = activeAudioOutputSignature(devices, effectiveDeviceId);
    if (
      pauseOnChange
      && audioOutputSnapshotReady
      && signature !== audioOutputSnapshot
      && state.isPlaying
      && settings.playback.pauseOnDeviceChange
    ) {
      pausePlaybackInternal();
    }
    audioOutputSnapshot = signature;
    audioOutputSnapshotReady = true;
  } catch (error) {
    console.warn("读取音频输出设备失败", error);
  }
}

function queueAudioOutputRefresh(pauseOnChange) {
  audioOutputRefresh = audioOutputRefresh
    .then(() => refreshAudioOutputState({ pauseOnChange }))
    .catch((error) => {
      console.warn("刷新音频输出设备失败", error);
    });
}

function startAudioOutputMonitoring() {
  if (audioOutputMonitorStarted) return;
  audioOutputMonitorStarted = true;
  queueAudioOutputRefresh(false);
  if (typeof navigator !== "undefined" && navigator.mediaDevices?.addEventListener) {
    navigator.mediaDevices.addEventListener("devicechange", () => {
      queueAudioOutputRefresh(true);
      if (settings.playback.maxOutputChannelCount) {
        void syncAudioPreferences();
      }
    });
  }
}

watch(
  () => [settings.playback.maxOutputChannelCount, settings.playback.mediaDeviceId],
  () => {
    void syncAudioPreferences();
  },
);
watch(
  () => settings.playback.mediaDeviceId,
  () => {
    queueAudioOutputRefresh(false);
  },
);
watch(
  () => state.isPlaying && settings.playback.powerSaveBlocker,
  scheduleSleepInhibitorSync,
);
startAudioOutputMonitoring();

export function usePlayerStore() {
  return {
    navigationItems,
    get queue() { return state.queue; },
    get queueLength() { return state.queue.length; },
    get currentIndex() { return state.currentIndex; },
    get currentTrack() { return state.queue[state.currentIndex] || null; },
    get positionSeconds() { return state.positionSeconds; },
    get durationSeconds() { return state.durationSeconds; },
    get hasCurrentTrack() { return state.currentIndex >= 0 && state.currentIndex < state.queue.length; },
    get isPlaying() { return state.isPlaying; },
    get isLoading() { return state.isLoading; },
    get error() { return state.error; },
    get repeatMode() { return state.repeatMode; },
    get shuffle() { return state.shuffle; },
    get volume() { return state.volume; },
    get resolvedSourceName() { return state.resolvedSourceName; },
    get resolvedQuality() { return state.resolvedQuality; },
    get audioOutputError() { return state.audioOutputError; },
    get hasPrevious() {
      return state.currentIndex >= 0
        && (state.shuffle || state.currentIndex > 0 || (state.repeatMode === "all" && state.queue.length > 1));
    },
    get hasNext() {
      return state.currentIndex >= 0
        && (state.shuffle || state.currentIndex < state.queue.length - 1 || (state.repeatMode === "all" && state.queue.length > 1));
    },
    play(track) {
      if (!track) return false;
      const key = trackKey(track);
      let index = state.queue.findIndex((item) => item.queueId === key);
      if (index < 0) {
        state.queue.push(normalizeTrack(track));
        index = state.queue.length - 1;
      }
      if (index === state.currentIndex) return resumeCurrent();
      return setCurrent(index, true);
    },
    pause() {
      pausePlaybackInternal();
    },
    seek(seconds) {
      const duration = state.durationSeconds;
      if (duration <= 0) return false;
      const target = Math.min(Math.max(Number(seconds) || 0, 0), duration);
      state.positionSeconds = target;
      if (loadedGeneration === generation && audio && audio.readyState >= 1) {
        try {
          audio.currentTime = target;
        } catch {
          pendingSeekSeconds = target;
        }
      } else {
        pendingSeekSeconds = target;
      }
      return true;
    },
    togglePlay() {
      if (state.currentIndex < 0 || state.currentIndex >= state.queue.length) {
        return false;
      }
      if (state.isPlaying) {
        pausePlaybackInternal();
        return false;
      }
      return resumeCurrent();
    },
    retry,
    previous() {
      if (!state.queue.length) return false;
      const target = state.shuffle
        ? randomIndex()
        : state.currentIndex > 0
          ? state.currentIndex - 1
          : state.repeatMode === "all" && state.queue.length > 1
            ? state.queue.length - 1
            : -1;
      if (target < 0) return false;
      return setCurrent(target, true);
    },
    next() {
      if (!state.queue.length) return false;
      const target = state.shuffle
        ? randomIndex()
        : state.currentIndex < state.queue.length - 1
          ? state.currentIndex + 1
          : state.repeatMode === "all" && state.queue.length > 1
            ? 0
            : -1;
      if (target < 0) {
        pausePlaybackInternal();
        return false;
      }
      return setCurrent(target, true);
    },
    enqueue(track, { play = false } = {}) {
      if (!track) return -1;
      const key = trackKey(track);
      let index = state.queue.findIndex((item) => item.queueId === key);
      if (index < 0) {
        state.queue.push(normalizeTrack(track));
        index = state.queue.length - 1;
      }
      if (play) {
        if (index === state.currentIndex) resumeCurrent();
        else setCurrent(index, true);
      }
      return index;
    },
    setQueue(tracks, { index = 0, autoplay = true } = {}) {
      const nextQueue = tracks.filter(Boolean).map(normalizeTrack);
      state.queue.splice(0, state.queue.length, ...nextQueue);
      if (!nextQueue.length) {
        state.currentIndex = -1;
        stopPlayback();
        return false;
      }
      return setCurrent(Math.min(Math.max(index, 0), nextQueue.length - 1), autoplay);
    },
    removeFromQueue(index) {
      if (index < 0 || index >= state.queue.length) return false;
      const wasCurrent = index === state.currentIndex;
      const wasPlaying = state.isPlaying;
      state.queue.splice(index, 1);
      if (!state.queue.length) {
        state.currentIndex = -1;
        stopPlayback();
      } else if (index < state.currentIndex) {
        state.currentIndex -= 1;
      } else if (wasCurrent) {
        setCurrent(Math.min(index, state.queue.length - 1), wasPlaying);
      }
      return true;
    },
    moveInQueue(from, to) {
      if (from === to || from < 0 || to < 0 || from >= state.queue.length || to >= state.queue.length) {
        return false;
      }
      const [item] = state.queue.splice(from, 1);
      state.queue.splice(to, 0, item);
      if (state.currentIndex === from) state.currentIndex = to;
      else if (from < state.currentIndex && to >= state.currentIndex) state.currentIndex -= 1;
      else if (from > state.currentIndex && to <= state.currentIndex) state.currentIndex += 1;
      return true;
    },
    selectQueueTrack(index) {
      if (index === state.currentIndex) return resumeCurrent();
      return setCurrent(index, true);
    },
    clearQueue: clearQueueState,
    setVolume(value) {
      const volume = Math.min(Math.max(Number(value) / 100, 0), 1);
      state.volume = volume;
      if (audio) audio.volume = volume;
      return volume;
    },
    toggleShuffle() {
      state.shuffle = !state.shuffle;
      return state.shuffle;
    },
    toggleRepeat() {
      state.repeatMode = repeatModes[(repeatModes.indexOf(state.repeatMode) + 1) % repeatModes.length];
      return state.repeatMode;
    },
    clear: clearQueueState,
  };
}
