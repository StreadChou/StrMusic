import { invoke, isTauri } from "@tauri-apps/api/core";

export const playlistSources = Object.freeze([
  { id: "kw", label: "酷我" },
  { id: "kg", label: "酷狗" },
  { id: "wy", label: "网易云" },
  { id: "tx", label: "QQ 音乐" },
  { id: "mg", label: "咪咕" },
]);

const catalogCache = new Map();

const browserPreviewCatalog = Object.freeze({
  source: "kw",
  source_name: "酷我音乐",
  sorts: [{ id: "hot", name: "最热" }, { id: "new", name: "最新" }],
  hot_tags: [
    { id: "12-10000", name: "经典" },
    { id: "20-10000", name: "英语" },
    { id: "571-10000", name: "00后" },
    { id: "578-10000", name: "伤感" },
  ],
  tag_groups: [
    { name: "主题", tags: [{ id: "12-10000", name: "经典" }, { id: "35-10000", name: "网络" }, { id: "68-10000", name: "情歌对唱" }, { id: "74-10000", name: "游戏" }] },
    { name: "语种", tags: [{ id: "20-10000", name: "英语" }, { id: "19-10000", name: "粤语" }, { id: "21-10000", name: "日语" }, { id: "22-10000", name: "韩语" }] },
    { name: "心情", tags: [{ id: "578-10000", name: "伤感" }, { id: "44-10000", name: "安静" }, { id: "49-10000", name: "快乐" }, { id: "50-10000", name: "兴奋" }] },
    { name: "年代", tags: [{ id: "13-10000", name: "70后" }, { id: "14-10000", name: "80后" }, { id: "76-10000", name: "90后" }, { id: "571-10000", name: "00后" }] },
    { name: "场景", tags: [{ id: "587-10000", name: "学习" }, { id: "64-10000", name: "夜店" }, { id: "10-10000", name: "运动" }] },
  ],
  items: [
    { id: "9000001", title: "晚风里的华语精选", author: "StrMusic 预览", description: "浏览器调试预览歌单", song_count: 32, source: "kw", source_name: "酷我音乐", cover: null, play_count: "12.4万" },
    { id: "9000002", title: "经典老歌 · 时光放映室", author: "StrMusic 预览", description: "浏览器调试预览歌单", song_count: 48, source: "kw", source_name: "酷我音乐", cover: null, play_count: "8.7万" },
    { id: "9000003", title: "00后循环歌单", author: "StrMusic 预览", description: "浏览器调试预览歌单", song_count: 26, source: "kw", source_name: "酷我音乐", cover: null, play_count: "6.3万" },
    { id: "9000004", title: "安静工作 BGM", author: "StrMusic 预览", description: "浏览器调试预览歌单", song_count: 40, source: "kw", source_name: "酷我音乐", cover: null, play_count: "4.8万" },
    { id: "9000005", title: "英语流行精选", author: "StrMusic 预览", description: "浏览器调试预览歌单", song_count: 30, source: "kw", source_name: "酷我音乐", cover: null, play_count: "3.9万" },
    { id: "9000006", title: "夜晚的轻柔旋律", author: "StrMusic 预览", description: "浏览器调试预览歌单", song_count: 36, source: "kw", source_name: "酷我音乐", cover: null, play_count: "2.1万" },
  ],
  page: 1,
  page_size: 24,
  total: 6,
  total_pages: 1,
});

export async function discoverPlaylists({ source = "kw", sort = "hot", tag = "", page = 1, pageSize = 24 } = {}) {
  const key = JSON.stringify({ source, sort, tag, page, pageSize });
  if (catalogCache.has(key)) return catalogCache.get(key);
  if (!isTauri()) {
    const tagSeed = tag ? [...tag].reduce((sum, character) => sum + character.charCodeAt(0), 0) : 0;
    const previewTags = [
      ...browserPreviewCatalog.hot_tags,
      ...browserPreviewCatalog.tag_groups.flatMap((group) => group.tags),
    ];
    const previewTagName = previewTags.find((item) => item.id === tag)?.name || "精选";
    const previewSorts = source === "wy" ? [{ id: "hot", name: "最热" }] : browserPreviewCatalog.sorts;
    const items = browserPreviewCatalog.items.map((item, index) => ({
      ...item,
      title: tag ? `${item.title} · ${previewTagName}` : item.title,
      id: String(Number(item.id) + tagSeed + index),
      source,
      source_name: playlistSources.find((entry) => entry.id === source)?.label || source,
    }));
    return {
      ...browserPreviewCatalog,
      sorts: previewSorts,
      source,
      source_name: playlistSources.find((item) => item.id === source)?.label || source,
      items,
      page,
      page_size: pageSize,
    };
  }
  const request = invoke("discover_playlists", {
    request: { source, sort, tag: tag || null, page, page_size: pageSize },
  });
  catalogCache.set(key, request);
  try {
    return await request;
  } catch (error) {
    catalogCache.delete(key);
    throw error;
  }
}

export function clearPlaylistCatalogCache() {
  catalogCache.clear();
}

export async function loadAllPlaylistTracks(source, id) {
  if (!isTauri()) throw new Error("请在桌面应用中 Fork 歌单");
  return invoke("load_all_playlist_tracks", { source, id });
}
