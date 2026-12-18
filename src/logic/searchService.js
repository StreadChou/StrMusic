import { invoke, isTauri } from "@tauri-apps/api/core";
export { searchPlatforms } from "./platformOptions";

export const defaultSearchSource = "kw";
export const defaultSearchType = "music";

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
