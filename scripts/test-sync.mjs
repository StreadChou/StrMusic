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
