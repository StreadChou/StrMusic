import { reactive, watch } from "vue";
import {
  activeAudioOutputSignature,
  applyAudioOutputPreferences,
  listAudioOutputDevices,
  resumeAudioOutput,
} from "./audioOutput";
import {
  cancelMusicUrlResolution,
  closeMediaStream,
  confirmMusicUrlPlayback,
  prefetchMusicUrl,
  resolveMusicUrl,
  resolveNextMusicUrl,
  setPlaybackSleepInhibitor,
} from "./playbackService";
import { platformDisplayName, useSettingsStore } from "./settingsStore";
import { musicSourceRevision } from "./musicSourceStore";
import { createAndroidPlayback, nativeAndroid } from "./androidPlayback";
import { bindMediaSession } from "./mediaSession";

const repeatModes = ["all", "one", "off"];
export const MAX_SLEEP_MINUTES = 720;
// A URL can reach "playing" and fail decoding moments later; keep backups until playback settles.
const RESOLUTION_CONFIRM_DELAY_MS = 1000;
const MAX_PREFETCH_ENTRIES = 4;
const PREDICTION_DELAY_MS = 600;
const PREDICTION_TRACK_COUNT = 2;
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
  sleepDeadline: 0,
});

const settings = useSettingsStore();
const native = nativeAndroid ? createAndroidPlayback(state, settings, setError, clearQueueState) : null;
let audio = null;
let generation = 0;
let loadedGeneration = -1;
let pendingSeekSeconds = 0;
let playbackBlocked = false;
let sleepInhibitorApplied = false;
let sleepInhibitorQueue = Promise.resolve();
let sleepTimeout = null;
let audioPreferenceGeneration = 0;
let audioOutputSnapshot = "";
let audioOutputSnapshotReady = false;
let audioOutputMonitorStarted = false;
let audioOutputRefresh = Promise.resolve();
let resolutionSessionId = "";
let pendingResolutionId = 0;
let requestSequence = Date.now() * 1000;
let playAttempt = 0;
let confirmedResolutionSessionId = "";
let resolutionAutoplay = false;
// Audio error and play() rejection can describe the same candidate; bind fallback to that candidate.
let playbackCandidateId = 0;
let fallbackPendingCandidateId = -1;
const fallbackWorkers = new Set();
let resolutionConfirmTimer = null;
let currentResolved = null;
let currentResolvedQualityKey = "";
let currentCandidateFailed = false;
let freshResolutionGeneration = -1;
const prefetchCache = new Map();
let prefetchQueue = [];
let prefetchRunning = false;
const prefetchInFlight = new Map();
let predictionTimer = null;
let predictionSequence = 0;
let predictionSnapshot = null;
let predictionSignature = "";

function trackKey(track) {
  if (!track) return "";
  if (track.queueId) return String(track.queueId);
  return `${track.source || "local"}:${track.id || track.title || "unknown"}:${track.artist || ""}`;
}

function normalizeTrack(track, fallbackSource = "") {
  const source = track.source || fallbackSource;
  return {
    ...track,
    source,
    source_name: platformDisplayName(source, track.source_name),
    artist: track.artist || "",
    album: track.album || "",
    duration_seconds: Math.max(0, Number(track.duration_seconds) || 0),
    queueId: track.queueId || trackKey({ ...track, source }),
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
  playAttempt += 1;
  clearResolutionConfirmTimer();
  state.isPlaying = false;
  if (loadedGeneration === generation) state.isLoading = false;
  playbackBlocked = false;
  resolutionAutoplay = false;
  if (native) native.control("pause");
  else audio?.pause();
}

function clearSleepTimer() {
  if (sleepTimeout !== null) window.clearTimeout(sleepTimeout);
  sleepTimeout = null;
  state.sleepDeadline = 0;
  globalThis.document?.removeEventListener?.("visibilitychange", expireSleepTimer);
}

function expireSleepTimer() {
  if (!state.sleepDeadline || Date.now() < state.sleepDeadline) return false;
  clearSleepTimer();
  pausePlaybackInternal();
  return true;
}

function scheduleSleepTimeout() {
  if (!state.sleepDeadline || expireSleepTimer()) return;
  sleepTimeout = window.setTimeout(scheduleSleepTimeout, state.sleepDeadline - Date.now());
}

async function setSleepTimer(minutes) {
  if (!Number.isInteger(minutes) || minutes < 0 || minutes > MAX_SLEEP_MINUTES) {
    throw new Error(`请输入 1 至 ${MAX_SLEEP_MINUTES} 的整数分钟数`);
  }
  if (state.currentIndex < 0) throw new Error("请先选择歌曲");
  // Android owns the deadline and reports it with the rest of its playback snapshot.
  if (native) return native.setSleepTimer(minutes);
  clearSleepTimer();
  if (!minutes) return;
  state.sleepDeadline = Date.now() + minutes * 60_000;
  globalThis.document?.addEventListener?.("visibilitychange", expireSleepTimer);
  scheduleSleepTimeout();
}

function audioErrorMessage(error) {
  const code = error?.target?.error?.code;
  if (code === 2) return "音频网络连接失败，请重试";
  if (code === 3) return "音频解码失败，当前音质可能不可用";
  if (code === 4) return "音频格式不受支持，或播放地址已失效";
  return "音频加载失败，请重试";
}

function cancelActiveResolution() {
  clearResolutionConfirmTimer();
  const sessionId = resolutionSessionId;
  const requestId = pendingResolutionId;
  pendingResolutionId = 0;
  resolutionSessionId = "";
  confirmedResolutionSessionId = "";
  resolutionAutoplay = false;
  playbackCandidateId = 0;
  fallbackPendingCandidateId = -1;
  if (sessionId || requestId) {
    void cancelMusicUrlResolution(sessionId, requestId || undefined).catch((error) => {
      console.warn("取消播放地址解析失败", error);
    });
  }
}

function clearResolutionConfirmTimer() {
  if (resolutionConfirmTimer === null) return;
  window.clearTimeout(resolutionConfirmTimer);
  resolutionConfirmTimer = null;
}

function isAudioActuallyPlaying() {
  return Boolean(audio && !audio.paused && Number(audio.currentTime) > 0);
}

function syncPlayingStateFromAudio() {
  if (!resolutionAutoplay || !isAudioActuallyPlaying() || audio.error) return false;
  loadedGeneration = generation;
  state.isPlaying = true;
  state.isLoading = false;
  state.error = "";
  scheduleResolutionConfirmation();
  return true;
}

function confirmActiveResolution() {
  clearResolutionConfirmTimer();
  const sessionId = resolutionSessionId;
  if (!sessionId || confirmedResolutionSessionId === sessionId) return;
  confirmedResolutionSessionId = sessionId;
  fallbackPendingCandidateId = -1;
  void confirmMusicUrlPlayback(sessionId).catch((error) => {
    console.warn("确认播放地址解析结果失败", error);
  });
}

function scheduleResolutionConfirmation(expectedCandidateId = playbackCandidateId) {
  const sessionId = resolutionSessionId;
  if (!sessionId || confirmedResolutionSessionId === sessionId) return;
  clearResolutionConfirmTimer();
  const requestedGeneration = generation;
  resolutionConfirmTimer = window.setTimeout(() => {
    resolutionConfirmTimer = null;
    if (
      requestedGeneration !== generation
      || resolutionSessionId !== sessionId
      || expectedCandidateId !== playbackCandidateId
      || loadedGeneration !== generation
      || !audio
      || audio.paused
      || !state.isPlaying
      || !(Number(audio.currentTime) > 0)
    ) {
      return;
    }
    confirmActiveResolution();
  }, RESOLUTION_CONFIRM_DELAY_MS);
}

async function runResolutionFallback(requestedGeneration) {
  if (fallbackWorkers.has(requestedGeneration)) return;
  fallbackWorkers.add(requestedGeneration);
  try {
    while (fallbackPendingCandidateId >= 0 && requestedGeneration === generation) {
      const failedCandidateId = fallbackPendingCandidateId;
      fallbackPendingCandidateId = -1;
      if (failedCandidateId !== playbackCandidateId) continue;
      const sessionId = resolutionSessionId;
      if (
        !sessionId
        || !resolutionAutoplay
        || confirmedResolutionSessionId === sessionId
      ) {
        return;
      }
      state.isLoading = true;
      state.error = "";
      let resolved;
      try {
        resolved = await resolveNextMusicUrl(sessionId);
      } catch (error) {
        if (requestedGeneration !== generation) return;
        resolutionSessionId = "";
        fallbackPendingCandidateId = -1;
        if (syncPlayingStateFromAudio()) return;
        setError(error?.message || error || "没有更多可用的音乐源候选");
        return;
      }
      if (requestedGeneration !== generation) {
        if (resolved?.sessionId) {
          void cancelMusicUrlResolution(resolved.sessionId).catch(() => {});
        }
        return;
      }
      await applyResolvedCandidate(resolved, requestedGeneration);
    }
  } finally {
    fallbackWorkers.delete(requestedGeneration);
    if (
      fallbackPendingCandidateId >= 0
      && requestedGeneration === generation
      && !fallbackWorkers.has(requestedGeneration)
    ) {
      void runResolutionFallback(requestedGeneration);
    }
  }
}

function requestResolutionFallback(
  requestedGeneration,
  failedCandidateId = playbackCandidateId,
) {
  if (requestedGeneration !== generation) return;
  if (!resolutionAutoplay) return;
  if (failedCandidateId !== playbackCandidateId) return;
  if (!pendingSeekSeconds) pendingSeekSeconds = state.positionSeconds;
  clearResolutionConfirmTimer();
  if (
    !resolutionSessionId
    || confirmedResolutionSessionId === resolutionSessionId
  ) {
    // Prefetched and already-confirmed candidates have no reusable backend session.
    resolutionSessionId = "";
    confirmedResolutionSessionId = "";
    if (freshResolutionGeneration === requestedGeneration) return;
    state.isPlaying = true;
    void resolveCurrentTrackFresh(requestedGeneration);
    return;
  }
  state.isPlaying = true;
  fallbackPendingCandidateId = failedCandidateId;
  if (!fallbackWorkers.has(requestedGeneration)) {
    void runResolutionFallback(requestedGeneration);
  }
}

async function resolveCurrentTrackFresh(requestedGeneration) {
  if (
    requestedGeneration !== generation
    || freshResolutionGeneration === requestedGeneration
  ) {
    return;
  }
  const track = state.queue[state.currentIndex];
  if (!track) return;
  freshResolutionGeneration = requestedGeneration;
  state.isLoading = true;
  state.error = "";
  try {
    const resolved = await resolveForPlayback(track);
    if (requestedGeneration !== generation) {
      if (resolved?.sessionId) {
        void cancelMusicUrlResolution(resolved.sessionId).catch(() => {});
      }
      return;
    }
    await applyResolvedCandidate(resolved, requestedGeneration);
  } catch (error) {
    if (requestedGeneration !== generation) return;
    currentCandidateFailed = true;
    if (syncPlayingStateFromAudio()) return;
    setError(error?.message || error || "无法重新解析当前歌曲的播放地址");
  }
}

function qualitySignature(qualities = settings.playback.qualityPriority) {
  return `${musicSourceRevision.value}:${qualities.join(",")}`;
}

async function resolveForPlayback(track) {
  const id = ++requestSequence;
  pendingResolutionId = id;
  currentResolvedQualityKey = qualitySignature();
  try {
    return await resolveMusicUrl(track, settings.playback.qualityPriority, id);
  } finally {
    if (pendingResolutionId === id) pendingResolutionId = 0;
  }
}

function prefetchKey(track, quality = qualitySignature()) {
  return `${trackKey(track)}|${quality}`;
}

function adjacentPrefetchTargets() {
  const length = state.queue.length;
  const index = state.currentIndex;
  if (
    state.shuffle
    || !currentResolved
    || index < 0
    || index >= length
    || length < 2
  ) {
    return [];
  }
  const qualities = [...settings.playback.qualityPriority];
  const quality = qualitySignature(qualities);
  const indexes = [];
  const previousIndex = index > 0
    ? index - 1
    : state.repeatMode === "all"
      ? length - 1
      : -1;
  const nextIndex = index < length - 1
    ? index + 1
    : state.repeatMode === "all"
      ? 0
      : -1;
  for (const target of [nextIndex, previousIndex]) {
    if (target >= 0 && !indexes.includes(target)) indexes.push(target);
  }
  return indexes.map((target) => {
    const track = state.queue[target];
    return {
      track,
      qualities,
      key: prefetchKey(track, quality),
      generation,
      scope: "adjacent",
    };
  });
}

function predictionPrefetchTargets() {
  if (state.shuffle || !predictionSnapshot) return [];
  const qualities = [...settings.playback.qualityPriority];
  const quality = qualitySignature(qualities);
  const currentTrackKey = state.currentIndex >= 0
    ? trackKey(state.queue[state.currentIndex])
    : "";
  return predictionSnapshot.tracks
    .filter((track) => trackKey(track) !== currentTrackKey)
    .map((track) => {
      return {
        track,
        qualities,
        key: prefetchKey(track, quality),
        generation: predictionSnapshot.generation,
        scope: "prediction",
      };
    });
}

function desiredPrefetchTargets() {
  const predicted = predictionPrefetchTargets();
  const adjacent = adjacentPrefetchTargets();
  const ordered = [...predicted, ...adjacent];
  const seen = new Set();
  return ordered.filter((target) => {
    if (seen.has(target.key)) return false;
    seen.add(target.key);
    return true;
  });
}

function clearPrefetchCache() {
  prefetchCache.clear();
  prefetchQueue = [];
  prefetchInFlight.clear();
}

function storePrefetchedResolution(key, resolved) {
  prefetchCache.delete(key);
  prefetchCache.set(key, {
    ...resolved,
    sessionId: "",
  });
  while (prefetchCache.size > MAX_PREFETCH_ENTRIES) {
    prefetchCache.delete(prefetchCache.keys().next().value);
  }
}

function requestPrefetchedUrl(target) {
  const existing = prefetchInFlight.get(target.key);
  if (existing) return existing;
  const pending = prefetchMusicUrl(target.track, target.qualities);
  prefetchInFlight.set(target.key, pending);
  const release = () => {
    if (prefetchInFlight.get(target.key) === pending) {
      prefetchInFlight.delete(target.key);
    }
  };
  void pending.then(release, release);
  return pending;
}

function prefetchTargetStillNeeded(target) {
  if (!target) return false;
  if (target.scope === "prediction") {
    return predictionSnapshot?.generation === target.generation
      && predictionPrefetchTargets()
        .some((candidate) => {
          return candidate.generation === target.generation
            && candidate.key === target.key;
        });
  }
  if (target.generation !== generation) return false;
  return adjacentPrefetchTargets()
    .some((candidate) => {
      return candidate.generation === target.generation && candidate.key === target.key;
    });
}

function schedulePrefetch() {
  if (native) {
    native.predict(predictionPrefetchTargets());
    return;
  }
  const targets = desiredPrefetchTargets();
  const keepKeys = new Set(targets.map((target) => target.key));
  for (const key of [...prefetchCache.keys()]) {
    if (!keepKeys.has(key)) prefetchCache.delete(key);
  }
  prefetchQueue = targets.filter((target) => !prefetchCache.has(target.key));
  if (prefetchQueue.length && !prefetchRunning) {
    void runPrefetchWorker();
  }
}

function setPlaybackPrediction(tracks, {
  index = 0,
  source = "",
  count = PREDICTION_TRACK_COUNT,
  delay = PREDICTION_DELAY_MS,
} = {}) {
  const offset = Math.max(0, Number(index) || 0);
  const limit = Math.min(
    MAX_PREFETCH_ENTRIES,
    Math.max(0, Number(count) || 0),
  );
  const selected = (Array.isArray(tracks) ? tracks : [])
    .slice(offset, offset + limit)
    .filter(Boolean)
    .map((track) => normalizeTrack(track, source));
  const signature = selected.map(trackKey).join("\u0000");
  if (signature === predictionSignature) return;
  predictionSignature = signature;
  predictionSequence += 1;
  const sequence = predictionSequence;
  if (predictionTimer !== null) {
    window.clearTimeout(predictionTimer);
    predictionTimer = null;
  }
  predictionSnapshot = null;
  schedulePrefetch();
  if (!selected.length) return;
  predictionTimer = window.setTimeout(() => {
    predictionTimer = null;
    if (sequence !== predictionSequence) return;
    predictionSnapshot = {
      tracks: selected,
      generation: sequence,
    };
    schedulePrefetch();
  }, Math.max(0, Number(delay) || 0));
}

function clearPlaybackPrediction() {
  predictionSignature = "";
  predictionSequence += 1;
  if (predictionTimer !== null) {
    window.clearTimeout(predictionTimer);
    predictionTimer = null;
  }
  predictionSnapshot = null;
  schedulePrefetch();
}

async function runPrefetchWorker() {
  if (prefetchRunning) return;
  prefetchRunning = true;
  try {
    while (prefetchQueue.length) {
      const target = prefetchQueue.shift();
      if (!prefetchTargetStillNeeded(target) || prefetchCache.has(target.key)) continue;
      try {
        const resolved = await requestPrefetchedUrl(target);
        if (!prefetchTargetStillNeeded(target)) continue;
        storePrefetchedResolution(target.key, resolved);
      } catch (error) {
        console.warn("预取播放地址失败", target.track?.title || "", error);
      }
    }
  } finally {
    prefetchRunning = false;
    if (prefetchQueue.length) {
      void runPrefetchWorker();
    }
  }
}

function takePrefetchedResolution(track) {
  if (!track || state.shuffle) return null;
  const key = prefetchKey(track);
  const resolved = prefetchCache.get(key);
  if (!resolved) return null;
  prefetchCache.delete(key);
  return resolved;
}

function cacheCurrentResolution(track = state.queue[state.currentIndex]) {
  if (
    !track
    || state.shuffle
    || currentCandidateFailed
    || !currentResolved?.mediaUrl
    || !currentResolvedQualityKey
  ) {
    return;
  }
  storePrefetchedResolution(
    prefetchKey(track, currentResolvedQualityKey),
    currentResolved,
  );
}

function discardAudio() {
  loadedGeneration = -1;
  if (!audio) return;
  const mediaUrl = audio.getAttribute("src");
  audio.pause();
  audio.removeAttribute("src");
  audio.load();
  void closeMediaStream(mediaUrl).catch((error) => console.warn("释放音频流失败", error));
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

async function playAudio(expectedCandidateId = playbackCandidateId) {
  const attempt = ++playAttempt;
  const requestedGeneration = generation;
  const candidateId = expectedCandidateId;
  const player = ensureAudio();
  if (
    !player
    || candidateId !== playbackCandidateId
    || loadedGeneration !== requestedGeneration
    || !player.getAttribute("src")
  ) {
    return false;
  }
  const resumeOutput = resumeAudioOutput().catch((error) => {
    console.warn("恢复音频输出失败", error);
  });
  try {
    await player.play();
    await resumeOutput;
    if (
      attempt !== playAttempt
      || !resolutionAutoplay
      || player.paused
      || requestedGeneration !== generation
      || candidateId !== playbackCandidateId
      || loadedGeneration !== requestedGeneration
    ) {
      return false;
    }
    playbackBlocked = false;
    state.error = "";
    state.isPlaying = true;
    state.isLoading = false;
    scheduleResolutionConfirmation(candidateId);
    return true;
  } catch (error) {
    if (
      attempt !== playAttempt
      || !resolutionAutoplay
      || requestedGeneration !== generation
      || candidateId !== playbackCandidateId
      || loadedGeneration !== requestedGeneration
      || error?.name === "AbortError"
    ) {
      return false;
    }
    if (error?.name === "NotAllowedError") {
      playbackBlocked = true;
      resolutionAutoplay = false;
      state.isPlaying = false;
      state.isLoading = false;
      state.error = "系统阻止了自动播放，请再次点击播放";
    } else {
      currentCandidateFailed = true;
      setError(error?.message || "音频播放失败，请重试");
      requestResolutionFallback(requestedGeneration, candidateId);
    }
    return false;
  }
}

function handleEnded() {
  if (loadedGeneration !== generation || !resolutionAutoplay || expireSleepTimer()) return;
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
    expireSleepTimer();
  });
  audio.addEventListener("canplay", () => {
    if (!audio || loadedGeneration !== generation) return;
    state.isLoading = false;
    applyPendingSeek();
  });
  audio.addEventListener("playing", () => {
    if (!audio || audio.paused || !resolutionAutoplay || loadedGeneration !== generation) return;
    state.isLoading = false;
    state.isPlaying = true;
    state.error = "";
    scheduleResolutionConfirmation(playbackCandidateId);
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
    currentCandidateFailed = true;
    clearResolutionConfirmTimer();
    setError(audioErrorMessage({ target: audio }));
    requestResolutionFallback(generation, playbackCandidateId);
  });
  audio.addEventListener("ended", handleEnded);
  void syncAudioPreferences();
  return audio;
}

function setCurrent(index, autoplay = true, cacheOutgoing = true) {
  if (!Number.isInteger(index) || index < 0 || index >= state.queue.length) return false;
  const track = state.queue[index];
  if (cacheOutgoing && index !== state.currentIndex) cacheCurrentResolution();
  cancelActiveResolution();
  currentResolved = null;
  currentResolvedQualityKey = "";
  freshResolutionGeneration = -1;
  prefetchQueue = [];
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
  resolutionAutoplay = Boolean(autoplay);
  discardAudio();
  if (native) native.load();
  else void loadTrack(track, generation);
  return true;
}

function resumeCurrent() {
  if (state.currentIndex < 0 || state.currentIndex >= state.queue.length) {
    return false;
  }
  if (native) {
    if (state.error) return retry();
    state.isPlaying = true;
    state.error = "";
    native.control("play");
    return true;
  }
  if (playbackBlocked && loadedGeneration === generation && audio?.getAttribute("src")) {
    playbackBlocked = false;
    state.error = "";
    state.isPlaying = true;
    resolutionAutoplay = true;
    void playAudio();
    return true;
  }
  if (state.error) return retry();
  if (
    loadedGeneration === generation
    && audio
    && state.durationSeconds > 0
    && audio.currentTime >= Math.max(0, state.durationSeconds - 0.1)
  ) {
    audio.currentTime = 0;
    state.positionSeconds = 0;
  }
  state.isPlaying = true;
  resolutionAutoplay = true;
  if (loadedGeneration === generation && audio?.getAttribute("src")) {
    void playAudio();
  } else if (!state.isLoading) {
    return retry();
  }
  return true;
}

function stopPlayback(stoppedBySystem = false) {
  clearSleepTimer();
  if (!stoppedBySystem) native?.stop();
  cancelActiveResolution();
  currentResolved = null;
  currentResolvedQualityKey = "";
  freshResolutionGeneration = -1;
  clearPrefetchCache();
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
  clearPlaybackPrediction();
}

function clearQueueState(stoppedBySystem = false) {
  state.queue.splice(0, state.queue.length);
  state.currentIndex = -1;
  stopPlayback(stoppedBySystem === true);
}

function retry() {
  if (state.currentIndex < 0 || state.currentIndex >= state.queue.length) {
    return false;
  }
  return setCurrent(state.currentIndex, true);
}

function setQueue(tracks, { index = 0, autoplay = true, source = "", resume = false } = {}) {
  if (!Array.isArray(tracks) || !Number.isInteger(index)) return false;
  const queue = tracks.filter(Boolean).map((track) => normalizeTrack(track, source));
  if (!queue.length) {
    clearQueueState();
    return false;
  }
  const target = Math.min(Math.max(index, 0), queue.length - 1);
  const sameTrack = resume && trackKey(state.queue[state.currentIndex]) === queue[target].queueId;
  if (!sameTrack) cacheCurrentResolution();
  state.queue = queue;
  if (sameTrack) {
    state.currentIndex = target;
    native?.syncQueue();
    return resumeCurrent();
  }
  return setCurrent(target, autoplay, false);
}

function playFromList(tracks, index, source = "") {
  if (!Array.isArray(tracks) || !Number.isInteger(index) || !tracks[index]) return false;
  const offset = tracks.slice(0, index).filter(Boolean).length;
  return setQueue(tracks, { source, index: offset, resume: true });
}

async function applyResolvedCandidate(resolved, requestedGeneration) {
  if (requestedGeneration !== generation) {
    if (resolved?.sessionId) {
      void cancelMusicUrlResolution(resolved.sessionId).catch(() => {});
    }
    return;
  }
  clearResolutionConfirmTimer();
  if (resolved.sessionId) resolutionSessionId = resolved.sessionId;
  const player = ensureAudio();
  if (!player) {
    setError("当前环境不支持音频播放");
    cancelActiveResolution();
    return;
  }
  playbackCandidateId += 1;
  currentResolved = resolved;
  currentCandidateFailed = false;
  state.isLoading = true;
  state.error = "";
  state.resolvedSourceName = resolved.sourceName || "";
  state.resolvedQuality = resolved.quality || "";
  player.src = resolved.mediaUrl;
  player.volume = state.volume;
  loadedGeneration = requestedGeneration;
  player.load();
  applyPendingSeek();
  schedulePrefetch();
  if (resolutionAutoplay && !expireSleepTimer()) {
    state.isPlaying = true;
    await playAudio(playbackCandidateId);
  }
}

async function loadTrack(track, requestedGeneration) {
  const signature = qualitySignature();
  let prefetched = takePrefetchedResolution(track);
  if (!prefetched && !state.shuffle) {
    const pending = prefetchInFlight.get(prefetchKey(track));
    if (pending) {
      try {
        prefetched = await pending;
      } catch {
        prefetched = null;
      }
    }
  }
  if (requestedGeneration !== generation) return;
  if (state.shuffle || signature !== qualitySignature()) prefetched = null;
  if (prefetched) {
    currentResolvedQualityKey = signature;
    await applyResolvedCandidate(prefetched, requestedGeneration);
    return;
  }
  let resolved;
  try {
    resolved = await resolveForPlayback(track);
  } catch (error) {
    if (requestedGeneration !== generation) return;
    setError(error?.message || error || "无法解析当前歌曲的播放地址");
    return;
  }
  await applyResolvedCandidate(resolved, requestedGeneration);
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
  () => !native && state.isPlaying && settings.playback.powerSaveBlocker,
  scheduleSleepInhibitorSync,
);
watch(
  () => [
    state.currentIndex,
    state.repeatMode,
    state.shuffle,
    state.queue.map((item) => item.queueId).join("\u0000"),
  ],
  schedulePrefetch,
);
watch(
  () => qualitySignature(),
  () => {
    clearPrefetchCache();
    if (native) {
      native.configure(true);
    } else if (state.currentIndex >= 0 && !state.error) {
      // A playing file may finish, but a pending candidate must use the new settings.
      if (loadedGeneration !== generation || currentCandidateFailed) {
        const position = state.positionSeconds;
        setCurrent(state.currentIndex, resolutionAutoplay, false);
        pendingSeekSeconds = position;
      } else {
        const autoplay = resolutionAutoplay;
        cancelActiveResolution();
        resolutionAutoplay = autoplay;
        currentResolvedQualityKey = "";
        freshResolutionGeneration = -1;
      }
    }
    schedulePrefetch();
  },
  { flush: "sync" },
);
if (native) {
  watch(() => [state.repeatMode, state.shuffle, state.volume, settings.playback.powerSaveBlocker,
    settings.playback.pauseOnDeviceChange], () => native.configure(false));
} else {
  startAudioOutputMonitoring();
  bindMediaSession(usePlayerStore());
}

export function usePlayerStore() {
  return {
    nativeAndroid,
    setSleepTimer,
    get sleepDeadline() { return state.sleepDeadline; },
    playFromList,
    setQueue,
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
    resume: resumeCurrent,
    seek(seconds) {
      const duration = state.durationSeconds;
      if (duration <= 0) return false;
      const target = Math.min(Math.max(Number(seconds) || 0, 0), duration);
      state.positionSeconds = target;
      if (native) {
        native.control("seek", Math.round(target * 1000));
        return true;
      }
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
      } else native?.syncQueue();
      return index;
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
        setCurrent(Math.min(index, state.queue.length - 1), wasPlaying, false);
      }
      if (!wasCurrent) native?.syncQueue();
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
      native?.syncQueue();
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
    setRepeat(mode) {
      if (repeatModes.includes(mode)) state.repeatMode = mode;
    },
    toggleRepeat() {
      state.repeatMode = repeatModes[(repeatModes.indexOf(state.repeatMode) + 1) % repeatModes.length];
      return state.repeatMode;
    },
    predictPlayback(tracks, options) {
      setPlaybackPrediction(tracks, options);
    },
    clearPlaybackPrediction,
    clear: clearQueueState,
  };
}
