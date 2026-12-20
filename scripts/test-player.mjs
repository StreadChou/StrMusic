import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { beforeEach, test } from "node:test";
import { setImmediate as tick } from "node:timers/promises";

// Resolve the same extensionless local imports as Vite without starting a dev server.
registerHooks({
  resolve(specifier, context, next) {
    if (specifier.startsWith(".") && !/\.\w+$/.test(specifier)) specifier += ".js";
    return next(specifier, context);
  },
});

let audio;
let delayedPlay;
let intercept;
let sessionId = 0;
const calls = [];
const timers = new Map();
const handlers = new Map();
const tracks = ["A", "B", "C"].map((id) => ({ id, title: id, artist: "Singer", duration_seconds: 120 }));
const commands = (name) => calls.filter(({ command }) => command === name);
const resolved = (id, session = "") => ({
  mediaUrl: `strmusic-media://localhost/${id}`,
  sessionId: session,
  sourceName: `Source ${id}`,
  quality: "320k",
});

globalThis.isTauri = true;
globalThis.window = {
  setTimeout(callback, delay) { timers.set(callback, delay); return callback; },
  clearTimeout(callback) { timers.delete(callback); },
  __TAURI_INTERNALS__: {
    async invoke(command, args) {
      const id = args.request?.track?.id;
      calls.push({ command, args, id });
      const value = intercept?.(command, id);
      if (value !== undefined) return value;
      if (command === "resolve_music_url") return resolved(id, String(++sessionId));
      if (command === "prefetch_music_url") return resolved(id);
      if (command === "resolve_next_music_url") return resolved("backup", args.sessionId);
      if (command === "set_music_source_enabled") return args;
    },
  },
};
globalThis.Audio = class extends EventTarget {
  constructor() { super(); audio = this; }
  readyState = 4;
  getAttribute(name) { return this[name]; }
  removeAttribute(name) { delete this[name]; }
  pause() { this.paused = true; }
  load() { this.currentTime = 0; this.error = null; }
  async play() {
    this.paused = false;
    this.currentTime ||= 0.1;
    return delayedPlay?.promise;
  }
};
globalThis.MediaMetadata = class { constructor(fields) { Object.assign(this, fields); } };
const mediaSession = { setActionHandler(action, handler) { handlers.set(action, handler); } };
Object.defineProperty(navigator, "mediaSession", { value: mediaSession });
const { usePlayerStore } = await import("../src/logic/playerStore.js");
const { setSourceEnabled } = await import("../src/logic/musicSourceStore.js");
const player = usePlayerStore();

function fireTimers(ms) {
  for (const [callback, delay] of [...timers]) {
    if (delay === ms) {
      timers.delete(callback);
      callback();
    }
  }
}

beforeEach(async () => {
  delayedPlay = intercept = undefined;
  player.clearQueue();
  if (player.shuffle) player.toggleShuffle();
  while (player.repeatMode !== "all") player.toggleRepeat();
  await tick();
  calls.length = 0;
});

test("列表点歌跳过空项，再点同曲保留进度，媒体控件随队列同步", async () => {
  assert.equal(player.playFromList([], 0), false);
  player.playFromList([tracks[0], null, ...tracks.slice(1)], 2, "kw");
  await tick();
  assert.equal(player.currentIndex, 1);
  assert.equal(player.currentTrack.source, "kw");
  assert.deepEqual(commands("prefetch_music_url").map(({ id }) => id), ["C", "A"]);
  assert.equal(mediaSession.metadata.title, "B");
  handlers.get("seekto")({ seekTime: 42 });
  handlers.get("pause")();
  player.playFromList(tracks, 1, "kw");
  await tick();
  assert.equal(audio.currentTime, 42);
  assert.equal(mediaSession.playbackState, "playing");
  handlers.get("nexttrack")();
  await tick();
  assert.equal(mediaSession.metadata.title, "C");
  audio.dispatchEvent(new Event("ended"));
  await tick();
  assert.equal(player.currentIndex, 0);
  player.toggleRepeat();
  audio.dispatchEvent(new Event("ended"));
  await tick();
  assert.equal(player.currentIndex, 0);
  player.setQueue([]);
  await tick();
  assert.equal(mediaSession.metadata, null);
  assert.equal(handlers.get("play"), null);
  assert.equal(player.next(), false);
});

test("候选解码失败时按原进度换源，稳定后确认", async () => {
  player.playFromList(tracks, 0, "kw");
  await tick();
  player.seek(30);
  audio.pause();
  audio.error = { code: 3 };
  audio.dispatchEvent(new Event("error"));
  await tick();
  assert.equal(player.resolvedSourceName, "Source backup");
  assert.equal(audio.currentTime, 30);
  assert.equal(player.error, "");
  assert.equal(commands("resolve_next_music_url").length, 1);
  fireTimers(1000);
  assert.equal(commands("confirm_music_url_playback").length, 1);
});

test("切歌时取消未返回的请求，迟到结果不能覆盖或取消新歌确认", async () => {
  const old = Promise.withResolvers();
  intercept = (cmd, id) => cmd === "resolve_music_url" && id === "A" ? old.promise : undefined;
  player.playFromList(tracks, 0, "kw");
  player.next();
  await tick();
  assert.equal(commands("cancel_music_url_resolution")[0].args.requestId, commands("resolve_music_url")[0].args.requestId);
  old.resolve(resolved("A", "obsolete"));
  await tick();
  fireTimers(1000);
  assert.equal(player.resolvedSourceName, "Source B");
  assert.equal(commands("confirm_music_url_playback")[0].args.sessionId, String(sessionId));
});

test("快速连切期间旧预取失败不会重新发起正式解析", async (t) => {
  const old = Promise.withResolvers();
  intercept = (cmd, id) => cmd === "prefetch_music_url" && id === "B" ? old.promise : undefined;
  t.mock.method(console, "warn", () => {});
  player.playFromList(tracks, 0, "kw");
  await tick();
  player.next();
  player.next();
  old.reject(new Error("预取超时"));
  await tick();
  assert.deepEqual(commands("resolve_music_url").map(({ id }) => id), ["A", "C"]);
  assert.equal(player.resolvedSourceName, "Source C");
});

test("暂停优先于延迟完成的 play()", async () => {
  delayedPlay = Promise.withResolvers();
  player.playFromList(tracks, 0, "kw");
  await tick();
  player.pause();
  delayedPlay.resolve();
  await tick();
  assert.equal(player.isPlaying, false);
  assert.equal(player.isLoading, false);
});

test("定时关闭跨切歌、暂停和重新计时，到点保留队列和进度", async t => {
  t.mock.timers.enable({ apis: ["Date"], now: 1000 });
  await assert.rejects(player.setSleepTimer(5), /选择歌曲/);
  player.playFromList(tracks, 0, "kw");
  await tick();
  await player.setSleepTimer(1);
  for (const invalid of [-1, 1.5, 721, NaN]) await assert.rejects(player.setSleepTimer(invalid), /分钟/);
  assert.equal(player.sleepDeadline, 61_000);
  player.pause();
  t.mock.timers.tick(30_000);
  player.next();
  await tick();
  assert.equal(player.sleepDeadline, 61_000);
  player.seek(42);
  await player.setSleepTimer(2);
  t.mock.timers.tick(30_000);
  fireTimers(60_000);
  assert.equal(player.isPlaying, true);
  t.mock.timers.tick(90_000);
  fireTimers(120_000);
  assert.equal(player.sleepDeadline, 0);
  assert.equal(player.isPlaying, false);
  assert.equal(audio.paused, true);
  assert.equal(player.queueLength, 3);
  assert.equal(player.positionSeconds, 42);
  assert.equal(player.currentIndex, 1);
  player.resume();
  assert.equal(player.isPlaying, true);
  assert.equal(audio.currentTime, 42);
});

test("取消或清空队列解除定时，延迟触发时优先于单曲循环和加载完成", async t => {
  t.mock.timers.enable({ apis: ["Date"], now: 1000 });
  const pending = Promise.withResolvers();
  intercept = cmd => cmd === "resolve_music_url" ? pending.promise : undefined;
  player.playFromList(tracks, 0, "kw");
  await player.setSleepTimer(1);
  t.mock.timers.tick(60_000);
  pending.resolve(resolved("A", "late"));
  await tick();
  assert.equal(player.sleepDeadline, 0);
  assert.equal(player.isPlaying, false);
  player.resume();
  await player.setSleepTimer(720);
  await player.setSleepTimer(0);
  assert.equal(player.sleepDeadline, 0);
  assert.equal(player.isPlaying, true);
  player.toggleRepeat();
  await player.setSleepTimer(1);
  t.mock.timers.tick(60_001);
  audio.dispatchEvent(new Event("ended"));
  assert.equal(player.isPlaying, false);
  assert.equal(player.sleepDeadline, 0);
  await player.setSleepTimer(10);
  player.clearQueue();
  assert.equal(player.sleepDeadline, 0);
  assert.equal([...timers.values()].includes(600_000), false);
});

test("音乐源变更淘汰预取，随机和清空队列时取消歌单预测", async () => {
  player.playFromList(tracks, 0, "kw");
  await tick();
  await setSourceEnabled({ id: 1 }, false);
  await tick();
  assert.deepEqual(commands("prefetch_music_url").map(({ id }) => id), ["B", "C", "B", "C"]);
  player.toggleShuffle();
  player.predictPlayback(tracks);
  fireTimers(600);
  await tick();
  assert.equal(commands("prefetch_music_url").length, 4);
  player.clearQueue();
  player.toggleShuffle();
  await tick();
  assert.equal(commands("prefetch_music_url").length, 4);
});

test("Android 按顺序执行加载和暂停，忽略旧快照并处理系统停止", async () => {
  const { createAndroidPlayback } = await import("../src/logic/androidPlayback.js");
  const { useSettingsStore } = await import("../src/logic/settingsStore.js");
  let receive;
  window.__TAURI_INTERNALS__.transformCallback = (handler) => { receive = handler; return 1; };
  const state = {
    queue: tracks, currentIndex: 0, isPlaying: true, volume: 0.8, shuffle: false, repeatMode: "all",
  };
  let stopped = false;
  const bridge = createAndroidPlayback(state, useSettingsStore(), assert.fail, () => { stopped = true; });
  bridge.load();
  bridge.control("pause");
  await tick();
  const requests = commands("android_playback").map(({ args }) => args.request);
  assert.deepEqual(requests.map(({ action }) => action), ["load", "pause"]);
  const { revision, sequence } = requests[1];
  const emit = (fields) => receive({ payload: {
    revision, sequence, event: 4, index: 1, duration: 120000, position: 3700, playing: false, ...fields,
  } });
  emit({ sequence: sequence - 1 });
  emit({ revision: revision - 1 });
  assert.equal(state.currentIndex, 0);
  emit({});
  emit({ event: 3, index: 2, playing: true });
  assert.equal(state.currentIndex, 1);
  assert.equal(state.isPlaying, false);
  assert.equal(state.positionSeconds, 3.7);
  await bridge.setSleepTimer(30);
  const timer = commands("android_playback").at(-1).args.request;
  assert.equal(timer.action, "timer");
  assert.equal(timer.minutes, 30);
  emit({ event: 5, sequence: timer.sequence, sleepDeadline: 105000, playing: true });
  emit({ event: 6, sleepDeadline: 0 });
  assert.equal(state.sleepDeadline, 105000);
  emit({ event: 7, sequence: timer.sequence, sleepDeadline: 0, playing: false });
  assert.equal(state.sleepDeadline, 0);
  assert.equal(state.isPlaying, false);
  emit({ event: 8, sequence: timer.sequence, stopped: true });
  assert.equal(stopped, true);
});

test("桌面媒体会话操作同一播放队列，清空后释放音频流", async () => {
  const { bindMediaSession } = await import("../src/logic/mediaSession.js");
  let receive;
  window.__TAURI_INTERNALS__.transformCallback = (handler) => { receive = handler; return 1; };
  globalThis.__STRMUSIC_DESKTOP__ = true;
  bindMediaSession(player);
  const send = (action, value) => receive({ payload: { action, value } });
  const snapshot = () => commands("update_now_playing").at(-1).args.snapshot;
  player.playFromList(tracks, 0, "kw");
  await tick();
  assert.equal(snapshot().track.title, "A");
  assert.equal(snapshot().playing, true);
  send("seekTo", 12.5);
  send("seekBy", 3);
  send("pause");
  await tick();
  assert.equal(snapshot().positionMs, 15500);
  assert.equal(snapshot().playing, false);
  send("play");
  send("next");
  await tick();
  assert.equal(snapshot().track.title, "B");
  send("repeat", "off");
  send("previous");
  await tick();
  assert.equal(player.repeatMode, "off");
  assert.equal(player.currentIndex, 0);
  send("previous");
  assert.equal(player.currentIndex, 0);
  send("stop");
  await tick();
  assert.equal(snapshot(), null);
  assert.equal(commands("close_media_stream").at(-1).args.token, "A");
  delete globalThis.__STRMUSIC_DESKTOP__;
});
