import { ref, watch } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { platformDefinitions } from "./platformRegistry";
import {
  deleteMusicSource as deleteMusicSourceCommand,
  importMusicSourceFromFile,
  importMusicSourceFromUrl,
  listMusicSources,
  refreshMusicSource,
  reorderMusicSources,
  setMusicSourceOptions,
  setMusicSourceEnabled as setMusicSourceEnabledCommand,
  updateMusicSource as updateMusicSourceCommand,
} from "./musicSourceService";

export const MAX_MUSIC_SOURCE_BYTES = 9_000_000;

const sources = ref([]);
const loading = ref(false);
const loaded = ref(false);
const error = ref("");
const mutating = ref(false);
const updateStatus = ref(new Map());
const platformIds = platformDefinitions.map(platform => platform.id);
const checkInterval = 24 * 60 * 60 * 1000;
export const musicSourceRevision = ref(0);
let loadingPromise = null;

function messageOf(cause, fallback) {
  return String(cause?.message || cause || fallback);
}

function normalizeSource(source) {
  return {
    ...source,
    id: Number(source?.id || 0),
    name: String(source?.name || ""),
    description: String(source?.description || ""),
    author: String(source?.author || ""),
    version: String(source?.version || ""),
    homepage: String(source?.homepage || ""),
    origin: source?.origin === "url" ? "url" : "file",
    sourceUrl: source?.sourceUrl || source?.source_url || null,
    fileName: source?.fileName || source?.file_name || null,
    scriptBytes: Number(source?.scriptBytes ?? source?.script_bytes ?? 0),
    enabled: Boolean(source?.enabled),
    autoUpdate: source?.origin === "url" && source.autoUpdate === true,
    allowedPlatforms: platformIds.filter(id => source?.allowedPlatforms?.includes(id) ?? true),
    sortOrder: Number(source?.sortOrder ?? source?.sort_order ?? 0),
    createdAt: Number(source?.createdAt ?? source?.created_at ?? 0),
    updatedAt: Number(source?.updatedAt ?? source?.updated_at ?? 0),
  };
}

function sortSources(items) {
  return [...items].sort((left, right) => left.sortOrder - right.sortOrder || left.id - right.id);
}

function replaceSource(source) {
  const normalized = normalizeSource(source);
  sources.value = sortSources([
    ...sources.value.filter((item) => item.id !== normalized.id),
    normalized,
  ]);
  return normalized;
}

async function mutate(action) {
  if (mutating.value) throw new Error("另一个音乐源操作正在进行，请稍候");
  mutating.value = true;
  try {
    const result = await action();
    musicSourceRevision.value += 1;
    return result;
  } finally {
    mutating.value = false;
  }
}

export async function loadMusicSources({ force = false } = {}) {
  if (!isTauri()) {
    loaded.value = true;
    sources.value = [];
    return sources.value;
  }
  if (loadingPromise) {
    if (!force) return loadingPromise;
    await loadingPromise.catch(() => {});
  }
  if (loaded.value && !force) return sources.value;
  loadingPromise = (async () => {
    loading.value = true;
    error.value = "";
    try {
      const result = await listMusicSources();
      sources.value = sortSources((result || []).map(normalizeSource));
      loaded.value = true;
      return sources.value;
    } catch (cause) {
      error.value = messageOf(cause, "音乐源加载失败");
      throw cause;
    } finally {
      loading.value = false;
      loadingPromise = null;
    }
  })();
  return loadingPromise;
}

export async function refreshSyncedMusicSources() {
  musicSourceRevision.value += 1;
  await loadMusicSources({ force: true });
}

async function readSourceFile(file) {
  if (!(file instanceof File)) throw new Error("请选择要导入的音乐源文件");
  if (!file.size) throw new Error("音乐源文件不能为空");
  if (file.size > MAX_MUSIC_SOURCE_BYTES) throw new Error("音乐源脚本不能超过 9 MB");
  try {
    const bytes = await file.arrayBuffer();
    const content = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
    return { content, fileName: file.name };
  } catch {
    throw new Error("无法读取音乐源文件，请确认文件为 UTF-8 文本");
  }
}

export async function importSourceFromFile(file) {
  return mutate(async () => {
    const saved = await importMusicSourceFromFile(await readSourceFile(file));
    loaded.value = true;
    return replaceSource(saved);
  });
}

export async function saveSourceOptions(source, allowedPlatforms, autoUpdate) {
  if (!allowedPlatforms.length) throw new Error("请至少选择一个平台");
  const platforms = platformIds.filter(id => allowedPlatforms.includes(id));
  if (source.autoUpdate === autoUpdate && source.allowedPlatforms.join() === platforms.join()) return source;
  return mutate(async () => {
    const saved = await setMusicSourceOptions({ id: source.id, allowedPlatforms: platforms, autoUpdate });
    return replaceSource(saved);
  });
}

export async function checkSourceUpdate(source, { automatic = false, file } = {}) {
  const { id } = source;
  if (updateStatus.value.get(id)?.checking) return;
  updateStatus.value.set(id, { checking: true });
  try {
    const result = await refreshMusicSource({ id, automatic, file: file ? await readSourceFile(file) : null });
    if (result.updated) {
      musicSourceRevision.value += 1;
      // A sync, reorder or deletion may have completed while the request was in flight.
      if (sources.value.find(item => item.id === id) === source && !loading.value && !mutating.value) {
        replaceSource(result.source);
      } else {
        await loadMusicSources({ force: true });
      }
    }
    updateStatus.value.set(id, { message: result.updated ? "已更新脚本" : "已是最新版本", checkedAt: Date.now() });
  } catch (cause) {
    updateStatus.value.set(id, { error: messageOf(cause, "检查更新失败"), checkedAt: Date.now() });
  } finally {
    if (!sources.value.some(item => item.id === id)) updateStatus.value.delete(id);
  }
}

export function startMusicSourceUpdates() {
  if (!isTauri()) return;
  let stopped = false;
  let running = false;
  let timer;
  const subscriptions = () => sources.value.filter(item => item.autoUpdate).map(item => item.id);

  async function checkDue() {
    if (running || stopped || navigator.onLine === false || document.hidden) return;
    running = true;
    clearTimeout(timer);
    try {
      await loadMusicSources();
      while (!stopped && navigator.onLine !== false && !document.hidden) {
        const next = sources.value.find(item => {
          const status = updateStatus.value.get(item.id);
          return item.autoUpdate && !status?.checking && (!status?.checkedAt || Date.now() - status.checkedAt >= checkInterval);
        });
        if (!next) break;
        await checkSourceUpdate(next, { automatic: true });
      }
    } catch {
      // The list exposes the load error and a manual retry action.
    } finally {
      running = false;
      if (!stopped) timer = setTimeout(checkDue, 60 * 60 * 1000);
    }
  }

  const stopWatch = watch(subscriptions, (ids, oldIds) => {
    for (const id of ids) {
      if (!oldIds.includes(id) && !updateStatus.value.get(id)?.checking) updateStatus.value.delete(id);
    }
    for (const id of updateStatus.value.keys()) {
      if (!sources.value.some(item => item.id === id)) updateStatus.value.delete(id);
    }
    if (ids.some(id => !oldIds.includes(id))) void checkDue();
  });
  window.addEventListener("online", checkDue);
  document.addEventListener("visibilitychange", checkDue);
  void checkDue();
  return () => {
    stopped = true;
    clearTimeout(timer);
    stopWatch();
    window.removeEventListener("online", checkDue);
    document.removeEventListener("visibilitychange", checkDue);
  };
}

export async function importSourceFromUrl(url) {
  const value = String(url || "").trim();
  if (!value) throw new Error("请输入音乐源 URL");
  return mutate(async () => {
    const saved = await importMusicSourceFromUrl(value);
    loaded.value = true;
    return replaceSource(saved);
  });
}

export async function updateSource(source, values) {
  return mutate(async () => {
    const saved = await updateMusicSourceCommand({
      id: source.id,
      name: values.name,
      description: values.description || "",
      author: values.author || "",
      version: values.version || "",
      homepage: values.homepage || "",
    });
    return replaceSource(saved);
  });
}

export async function setSourceEnabled(source, enabled) {
  return mutate(async () => {
    const saved = await setMusicSourceEnabledCommand(source.id, Boolean(enabled));
    return replaceSource(saved);
  });
}

export async function removeSource(source) {
  return mutate(async () => {
    await deleteMusicSourceCommand(source.id);
    sources.value = sources.value.filter((item) => item.id !== source.id);
  });
}

export async function moveSource(source, direction) {
  return mutate(async () => {
    const items = [...sources.value];
    const index = items.findIndex((item) => item.id === source.id);
    const target = index + (direction === "up" ? -1 : 1);
    if (index < 0 || target < 0 || target >= items.length) return sources.value;
    [items[index], items[target]] = [items[target], items[index]];
    const result = await reorderMusicSources(items.map((item) => item.id));
    sources.value = sortSources((result || []).map(normalizeSource));
    return sources.value;
  });
}

export function useMusicSources() {
  return {
    sources,
    loading,
    loaded,
    error,
    mutating,
    desktopAvailable: isTauri(),
    loadMusicSources,
    importSourceFromFile,
    importSourceFromUrl,
    updateSource,
    saveSourceOptions,
    checkSourceUpdate,
    updateStatus,
    setSourceEnabled,
    removeSource,
    moveSource,
  };
}
