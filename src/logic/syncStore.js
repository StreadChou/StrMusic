import { invoke, isTauri } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { reactive } from "vue";
import { refreshSyncedLibrary } from "./userLibraryStore";
import { loadFavoritePlaylists } from "./favoritePlaylistStore";
import { refreshSyncedSettings } from "./settingsStore";
import { refreshSyncedMusicSources } from "./musicSourceStore";

export const providers = {
  webdav: {
    kind: "webdav", name: "WebDAV", account: "用户名", secret: "应用密码",
    hint: "填写 HTTPS 服务地址，连接后选择可写目录。OpenList 可从 /dav/ 进入已挂载的存储。",
  },
  s3: {
    kind: "s3", name: "S3 协议", account: "Access Key ID", secret: "Secret Access Key",
    hint: "需要列举、读取和写入权限。Endpoint 请填写 HTTPS 服务地址。",
  },
};

export function newSyncForm(kind, device) {
  return {
    action: "add", createFolder: false,
    config: {
      kind, label: providers[kind].name, device, endpoint: "", account: "", bucket: "",
      folder: kind === "s3" ? "StrMusic" : "", region: kind === "s3" ? "us-east-1" : "", pathStyle: false,
    },
    credentials: { secret: "" },
  };
}

export function webdavLocation({ endpoint, folder }) {
  const parent = endpoint.replace(/\/+$/, "");
  return parent + (folder || "/StrMusic-v1");
}

export const syncGuideUrl = "https://github.com/StreadChou/StrMusic/blob/docs-sync/docs/sync.md";
export async function openSyncGuide() {
  const url = syncGuideUrl;
  if (!isTauri()) {
    window.open(url, "_blank", "noopener,noreferrer");
    return;
  }
  try {
    await openUrl(url);
  } catch {
    sync.error = `无法打开浏览器，请手动访问 ${url}`;
  }
}

export async function browseWebdavDirectory({ config, credentials }, folder) {
  let directory = null;
  await task(async () => {
    const request = { config: { ...config, folder }, credentials: { ...credentials } };
    const listing = await invoke("browse_webdav_directory", { request });
    directory = { ...listing, folder };
  });
  return directory;
}

export const sync = reactive({
  available: isTauri(), canScanQr: false, sources: [], backups: [], review: null, history: null,
  busy: false, message: "", error: "", transferring: false, configuring: false,
});

async function task(action) {
  if (sync.busy || !sync.available) return false;
  sync.busy = true;
  sync.error = "";
  sync.message = "";
  try {
    await action();
    return true;
  } catch (cause) {
    sync.error = String(cause?.message || cause || "同步失败，请重试");
    return false;
  } finally {
    sync.busy = false;
  }
}

async function loadStatus() {
  Object.assign(sync, await invoke("library_sync_status"));
}

export async function exportSyncConfig(ids) {
  let saved = false;
  await task(async () => {
    saved = await invoke("export_sync_config", { request: { ids: [...ids] } });
    if (saved) sync.message = `已导出 ${ids.length} 个同步源。文件含明文凭据，请勿随意分享或发送。`;
  });
  return saved;
}

export async function exportSyncQr(ids) {
  let preview = null;
  await task(async () => {
    preview = await invoke("export_sync_qr", { request: { ids: [...ids] } });
  });
  return preview;
}

export async function importSyncConfig({ device }, scan = false) {
  if (scan && !sync.canScanQr) return false;
  let complete = false;
  await task(async () => {
    const command = scan ? "scan_sync_qr" : "import_sync_config";
    const result = await invoke(command, { request: { device } });
    if (!result) return;
    const { status, imported, skipped } = result;
    const first = !sync.sources.length;
    Object.assign(sync, status);
    const duplicates = skipped ? `已跳过 ${skipped} 个重复配置。` : "";
    sync.message = imported
      ? `已导入 ${imported} 个同步源。${duplicates}`
      : duplicates;
    if (first && imported) scheduleCheck?.();
    complete = true;
  });
  return complete;
}

export function configure(request) {
  return task(async () => {
    Object.assign(sync, await invoke("configure_library_sync", { request }));
    const { action } = request;
    sync.history = null;
    sync.review = null;
    sync.message = {
      add: "同步源已保存", renew: "已更新授权", remove: "已移除本机配置", automatic: "已更新自动同步设置",
    }[action];
    const active = automaticSource();
    if (active && (action === "add" ? sync.sources.length === 1 : active.id === request.id)) {
      scheduleCheck?.();
    }
  });
}

async function reloadLibrary({ sourcesChanged = true, settingsChanged = true } = {}) {
  await Promise.all([
    refreshSyncedLibrary(),
    loadFavoritePlaylists({ force: true }),
    sourcesChanged && refreshSyncedMusicSources(),
    settingsChanged && refreshSyncedSettings(),
  ]);
}

export function restoreBackup(id) {
  return task(async () => {
    Object.assign(sync, await invoke("restore_library_backup", { id }));
    sync.review = null;
    sync.history = null;
    await reloadLibrary();
    sync.message = "本地备份已恢复，自动同步已暂停。";
  });
}

let historyVersion = 0;
export function closeHistory() {
  historyVersion++;
  sync.history = null;
}

export function runSync(id, options = {}) {
  return task(async () => {
    const requestedVersion = historyVersion;
    sync.review = null;
    sync.history = null;
    const result = await invoke("run_library_sync", { request: { id, ...options } });
    if (result.state === "review") {
      sync.review = { ...result, id, restore: options.restore, mode: result.mergeable ? "merge" : "remote", answers: result.conflicts.map(() => "") };
    } else if (result.state === "history") {
      if (requestedVersion === historyVersion) {
        sync.history = { id, revisions: result.revisions, skipped: result.skipped };
      }
    } else {
      if (result.state === "unchanged") return;
      if (result.changed) await reloadLibrary(result);
      await loadStatus();
      sync.message = result.pending ? "还有其他设备的版本需要合并，请再次同步。" : "同步完成";
    }
  });
}

export function confirmSync() {
  const { id, token, mode, answers, restore } = sync.review;
  return runSync(id, { restore, decision: { token, mode, answers: mode === "merge" ? [...answers] : [] } });
}

const CHECK_INTERVAL = 60_000;
let scheduleCheck;

function automaticSource() {
  return sync.sources.find(item => item.automatic && item.connected);
}

export function startLibrarySync() {
  if (!sync.available || scheduleCheck) return;
  let stopped = false;
  let loaded = false;
  let timer;
  let lastCheck = 0;
  async function check() {
    if (stopped) return;
    timer = setTimeout(check, CHECK_INTERVAL);
    if (sync.busy || sync.transferring || sync.configuring || sync.review || sync.history) return;
    if (!loaded) loaded = await task(loadStatus);
    if (stopped || !loaded || navigator.onLine === false) return;
    const active = automaticSource();
    if (active) {
      lastCheck = Date.now();
      await runSync(active.id, { automatic: true });
    }
  }
  function scheduleNow() {
    clearTimeout(timer);
    timer = setTimeout(check, 0);
  }
  scheduleCheck = scheduleNow;
  const resume = () => {
    if (!document.hidden && Date.now() - lastCheck >= CHECK_INTERVAL) scheduleNow();
  };
  void check();
  document.addEventListener("visibilitychange", resume);
  window.addEventListener("online", scheduleNow);
  return () => {
    stopped = true;
    clearTimeout(timer);
    document.removeEventListener("visibilitychange", resume);
    window.removeEventListener("online", scheduleNow);
    scheduleCheck = undefined;
  };
}
