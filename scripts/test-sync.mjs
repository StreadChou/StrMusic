import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { setImmediate as tick } from "node:timers/promises";

registerHooks({
  resolve(specifier, context, next) {
    if (specifier.startsWith(".") && !/\.\w+$/.test(specifier)) specifier += ".js";
    return next(specifier, context);
  },
});

globalThis.isTauri = true;
globalThis.window = new EventTarget();
const { startLibrarySync, sync, importSyncConfig } = await import("../src/logic/syncStore.js");
globalThis.document = new EventTarget();
const active = { id: "primary", automatic: true, connected: true };

function start(t, sources, onRun, onImport) {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  Object.defineProperty(navigator, "onLine", { configurable: true, writable: true, value: true });
  const requests = [];
  window.__TAURI_INTERNALS__ = {
    async invoke(command, args) {
      if (command === "library_sync_status") return { sources };
      if (command === "import_sync_config") return onImport(args.request);
      assert.equal(command, "run_library_sync");
      requests.push(args.request);
      return onRun?.() ?? { state: "unchanged" };
    },
  };
  const stop = startLibrarySync();
  t.after(() => {
    stop();
    sync.review = null;
    sync.configuring = false;
    sync.transferring = false;
  });
  return requests;
}

test("启动加载配置后同步一次，随后每 60 秒检查选中的源", async t => {
  const requests = start(t, [{ ...active, id: "other", automatic: false }, active]);
  assert.equal(startLibrarySync(), undefined);
  await tick();
  assert.deepEqual(requests, [{ id: "primary", automatic: true }]);
  t.mock.timers.tick(59_999);
  assert.equal(requests.length, 1);
  t.mock.timers.tick(1);
  await tick();
  assert.equal(requests.length, 2);
  navigator.onLine = false;
  t.mock.timers.tick(60_000);
  assert.equal(requests.length, 2);
  navigator.onLine = true;
  window.dispatchEvent(new Event("online"));
  t.mock.timers.tick(0);
  await tick();
  assert.equal(requests.length, 3);
});

test("长时间同步和待确认的冲突都阻止重复检查", async t => {
  let finish;
  const requests = start(t, [active], () => new Promise(resolve => { finish = resolve; }));
  await tick();
  t.mock.timers.tick(60_000);
  assert.equal(requests.length, 1);
  finish({ state: "review", mergeable: true, conflicts: [] });
  await tick();
  assert.equal(sync.review.id, active.id);
  t.mock.timers.tick(60_000);
  assert.equal(requests.length, 1);
});

test("导入本机首个源后立即同步，导入请求只需要设备名称", async t => {
  const requests = start(t, [], null, request => {
    assert.deepEqual(request, { device: "手机" });
    return { imported: 1, skipped: 0, status: { sources: [active] } };
  });
  await tick();
  assert.equal(requests.length, 0);
  assert.equal(await importSyncConfig({ device: "手机" }), true);
  t.mock.timers.tick(0);
  await tick();
  assert.equal(requests.length, 1);
});

test("设置开关只写本机，音乐源独立刷新并使播放预取失效", async () => {
  const { runSync } = await import("../src/logic/syncStore.js");
  const { useSettingsStore } = await import("../src/logic/settingsStore.js");
  const { DEFAULT_APP_SETTINGS } = await import("../src/logic/settingsService.js");
  const { useMusicSources, musicSourceRevision } = await import("../src/logic/musicSourceStore.js");
  document.documentElement = { dataset: {} };
  const settings = useSettingsStore();
  const revision = musicSourceRevision.value;
  let enabled = true;
  let reads = 0;
  window.__TAURI_INTERNALS__ = {
    async invoke(command, args) {
      switch (command) {
        case "update_app_settings":
          assert.deepEqual(Object.keys(args.request), ["syncSettings"]);
          enabled = args.request.syncSettings;
          return { ...DEFAULT_APP_SETTINGS, syncSettings: enabled };
        case "get_app_settings":
          reads++;
          return { ...DEFAULT_APP_SETTINGS, locale: "zh-TW", syncSettings: enabled };
        case "run_library_sync":
          assert.deepEqual(args.request, { id: active.id });
          return { state: "done", changed: true, settingsChanged: enabled, sourcesChanged: !enabled };
        case "get_user_library": return {};
        case "list_favorite_playlists": return [];
        case "list_music_sources": return [{ id: 4, name: "音乐源", enabled: true }];
        case "library_sync_status": return { sources: [active] };
        default: throw new Error(command);
      }
    },
  };
  assert.equal(settings.syncSettings, true);
  await settings.setSyncSettings(false);
  assert.equal(await runSync(active.id), true, sync.error);
  assert.equal(settings.syncSettings, false);
  assert.equal(reads, 0);
  assert.equal(musicSourceRevision.value, revision + 1);
  assert.equal(useMusicSources().sources.value[0].name, "音乐源");
  await settings.setSyncSettings(true);
  assert.equal(await runSync(active.id), true, sync.error);
  assert.equal(settings.locale, "zh-TW");
  assert.equal(musicSourceRevision.value, revision + 1);
});

test("音乐源按需自动更新，跳过本地文件和未订阅的源，失败后继续，内容变化才清缓存", async t => {
  const { startMusicSourceUpdates, useMusicSources, musicSourceRevision } = await import("../src/logic/musicSourceStore.js");
  const { loadMusicSources, sources, updateStatus, saveSourceOptions, checkSourceUpdate } = useMusicSources();
  t.mock.timers.enable({ apis: ["Date", "setTimeout"], now: 1000 });
  Object.defineProperty(navigator, "onLine", { configurable: true, writable: true, value: false });
  const data = [
    { id: 1, origin: "url" }, { id: 2, origin: "file", autoUpdate: true },
    { id: 3, origin: "url", autoUpdate: true }, { id: 4, origin: "url", autoUpdate: true },
  ];
  const calls = [];
  let finish;
  window.__TAURI_INTERNALS__ = {
    async invoke(command, args) {
      if (command === "list_music_sources") return data;
      const request = args.request;
      const source = data.find(item => item.id === request.id);
      if (command === "set_music_source_options") return Object.assign(source, request);
      assert.equal(command, "refresh_music_source");
      calls.push([request.id, request.automatic]);
      if (source.id === 3) throw new Error("下载失败");
      if (calls.length === 2) await new Promise(resolve => { finish = resolve; });
      const updated = source.id === 4 && !source.version;
      source.version = "2.0";
      return { source, updated };
    },
  };
  await loadMusicSources({ force: true });
  const revision = musicSourceRevision.value;
  const stop = startMusicSourceUpdates();
  t.after(stop);
  await tick();
  assert.deepEqual(calls, []);
  navigator.onLine = true;
  window.dispatchEvent(new Event("online"));
  await tick();
  assert.deepEqual(calls, [[3, true], [4, true]]);
  assert.equal(updateStatus.value.get(3).error, "下载失败");
  await checkSourceUpdate(sources.value[3]);
  assert.equal(calls.length, 2);
  finish();
  await tick();
  assert.equal(sources.value[3].version, "2.0");
  assert.equal(musicSourceRevision.value, revision + 1);
  await checkSourceUpdate(sources.value[3]);
  assert.deepEqual(calls.at(-1), [4, false]);
  assert.equal(musicSourceRevision.value, revision + 1);
  await saveSourceOptions(sources.value[0], ["kw"], true);
  await tick();
  assert.deepEqual(calls.at(-1), [1, true]);
  assert.deepEqual(sources.value[0].allowedPlatforms, ["kw"]);
  t.mock.timers.tick(24 * 60 * 60 * 1000);
  await tick();
  assert.deepEqual(calls.slice(4), [[1, true], [3, true], [4, true]]);
  stop();
  t.mock.timers.tick(24 * 60 * 60 * 1000);
  window.dispatchEvent(new Event("online"));
  await tick();
  assert.equal(calls.length, 7);
});
