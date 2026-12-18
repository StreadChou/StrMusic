import { invoke, isTauri } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { reactive, watch } from "vue";
import { refreshSyncedLibrary, useUserLibrary } from "./userLibraryStore";
import { loadFavoritePlaylists, useFavoritePlaylists } from "./favoritePlaylistStore";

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
    action: "add", password: "", createFolder: false,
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

export async function importSyncConfig({ device, localPassword }, scan = false) {
  if (scan && !sync.canScanQr) return false;
  let complete = false;
  await task(async () => {
    const command = scan ? "scan_sync_qr" : "import_sync_config";
    const result = await invoke(command, { request: { device, localPassword } });
    if (!result) return;
    const { status, imported, skipped } = result;
    Object.assign(sync, status);
    const duplicates = skipped ? `已跳过 ${skipped} 个重复配置。` : "";
    sync.message = imported
      ? `已导入 ${imported} 个同步源。${duplicates}请点击「立即同步」完成首次同步。`
      : duplicates;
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
      add: "已验证目录，请点击「立即同步」完成首次同步。",
      unlock: "已解锁", renew: "已更新授权", remove: "已移除本机配置", automatic: "已更新自动同步设置",
    }[action];
    if (["unlock", "renew", "automatic"].includes(action)) schedule(1500);
  });
}

async function reloadLibrary() {
  await Promise.all([refreshSyncedLibrary(), loadFavoritePlaylists({ force: true })]);
}

export function restoreBackup(id) {
  return task(async () => {
    Object.assign(sync, await invoke("restore_library_backup", { id }));
    sync.review = null;
    sync.history = null;
    await reloadLibrary();
    sync.message = "本地音乐库已恢复，自动同步已暂停。";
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
      if (result.changed) await reloadLibrary();
      await loadStatus();
      sync.message = result.pending ? "还有其他设备的版本需要合并，请再次同步。" : "音乐库已同步";
    }
  });
}

export function confirmSync() {
  const { id, token, mode, answers, restore } = sync.review;
  return runSync(id, { restore, decision: { token, mode, answers: mode === "merge" ? [...answers] : [] } });
}

let timer;
function schedule(delay = 20000) {
  clearTimeout(timer);
  timer = setTimeout(() => {
    if (sync.busy || sync.transferring || sync.configuring || sync.review || sync.history || document.hidden || !navigator.onLine) return;
    const active = sync.sources.find(item => item.automatic && item.unlocked);
    if (active) void runSync(active.id);
  }, delay);
}

export function startLibrarySync() {
  if (!sync.available) return;
  void task(loadStatus);
  const { playlists, likedPlaylist, likedTracks } = useUserLibrary();
  const { favorites } = useFavoritePlaylists();
  const unwatch = watch([playlists, likedPlaylist, likedTracks, favorites], () => schedule());
  const resume = () => schedule(1500);
  const interval = setInterval(resume, 5 * 60 * 1000);
  document.addEventListener("visibilitychange", resume);
  window.addEventListener("online", resume);
  return () => {
    clearInterval(interval);
    clearTimeout(timer);
    unwatch();
    document.removeEventListener("visibilitychange", resume);
    window.removeEventListener("online", resume);
  };
}
