import { invoke, isTauri } from "@tauri-apps/api/core";

export const defaultSearchSource = "kw";
export const defaultSearchType = "music";

export const searchPlatforms = Object.freeze([
  { id: "kw", label: "酷我音乐" },
  { id: "kg", label: "酷狗音乐" },
  { id: "tx", label: "QQ 音乐" },
  { id: "wy", label: "网易云音乐" },
  { id: "mg", label: "咪咕音乐" },
]);

export async function searchMusic({
  query, page = 1, source = defaultSearchSource, searchType = defaultSearchType,
  pageSize = searchType === "playlist" && source !== "tx" ? 18 : 20,
} = {}) {
  if (!isTauri()) {
    return {
      query,
      page,
      page_size: pageSize,
      total: 0,
      total_pages: 1,
      items: [],
      playlists: [],
    };
  }

  return invoke("search_music", {
    request: {
      query,
      page,
      page_size: pageSize,
      source,
      search_type: searchType,
    },
  });
}

const coverRequests = new Map();
const maxCoverRequests = 120;

export async function loadSearchCover(cover) {
  if (!cover || !isTauri()) return null;

  const key = JSON.stringify(cover);
  const existing = coverRequests.get(key);
  if (existing) return existing;

  const request = invoke("load_search_cover", { cover }).catch(() => null);
  coverRequests.set(key, request);
  if (coverRequests.size > maxCoverRequests) {
    coverRequests.delete(coverRequests.keys().next().value);
  }
  const image = await request;
  if (!image && coverRequests.get(key) === request) coverRequests.delete(key);
  return image;
}
