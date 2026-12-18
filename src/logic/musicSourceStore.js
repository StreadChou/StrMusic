import { ref } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import {
  deleteMusicSource as deleteMusicSourceCommand,
  importMusicSourceFromFile,
  importMusicSourceFromUrl,
  listMusicSources,
  reorderMusicSources,
  setMusicSourceEnabled as setMusicSourceEnabledCommand,
  updateMusicSource as updateMusicSourceCommand,
} from "./musicSourceService";

export const MAX_MUSIC_SOURCE_BYTES = 9_000_000;

const sources = ref([]);
const loading = ref(false);
const loaded = ref(false);
const error = ref("");
const mutating = ref(false);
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
  if (loadingPromise && !force) return loadingPromise;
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

export async function importSourceFromFile(file) {
  if (!(file instanceof File)) throw new Error("请选择要导入的音乐源文件");
  if (!file.size) throw new Error("音乐源文件不能为空");
  if (file.size > MAX_MUSIC_SOURCE_BYTES) throw new Error("音乐源脚本不能超过 9 MB");
  return mutate(async () => {
    let content;
    try {
      const bytes = await file.arrayBuffer();
      content = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
    } catch {
      throw new Error("无法读取音乐源文件，请确认文件为 UTF-8 文本");
    }
    const saved = await importMusicSourceFromFile({ content, fileName: file.name });
    loaded.value = true;
    return replaceSource(saved);
  });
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
    setSourceEnabled,
    removeSource,
    moveSource,
  };
}
