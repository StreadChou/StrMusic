import { platformDefinition } from "./platformRegistry.js";

export const primaryNavigation = [
  { id: "home", label: "首页", icon: "home" },
  { id: "playlists", label: "歌单广场", compactLabel: "歌单", icon: "playlist" },
  { id: "rankings", label: "排行榜", icon: "ranking" },
  { id: "library", label: "我的音乐", compactLabel: "我的", icon: "user" },
];
export const toolsNavigation = [
  { id: "settings", label: "系统设置", icon: "settings" },
];
export const librarySections = [
  { id: "liked", label: "我的喜欢" },
  { id: "playlists", label: "我的歌单" },
  { id: "favorites", label: "收藏的歌单" },
];
export const settingsSections = [
  { id: "quality", label: "音质优先级" },
  { id: "playback", label: "播放与音频" },
  { id: "lyrics", label: "歌词显示" },
  { id: "sources", label: "音乐源" },
  { id: "platforms", label: "平台名称" },
  { id: "sync", label: "数据同步" },
  { id: "language", label: "界面语言" },
  { id: "update", label: "应用更新" },
];

export const defaultSearchSource = "kw";
export const defaultSearchType = "music";
export const defaultDiscoverySource = "wy";
const numericId = /^\d{1,20}$/;
const pageNumber = value => /^\d+$/.test(value) && value > 0 && value <= 10000 ? Number(value) : 1;

function detailRoute(path, state) {
  if (path === "/playlist/liked" || path === "/library/liked") {
    return { name: "playlist-detail", kind: "liked", origin: "library" };
  }
  const local = /^\/(?:playlist\/local|library\/playlist)\/(\d{1,20})$/.exec(path);
  if (local) {
    const playlistId = Number(local[1]);
    if (playlistId > 0 && Number.isSafeInteger(playlistId)) {
      return { name: "playlist-detail", kind: "local", playlistId, origin: "library" };
    }
  }
  const remote = /^\/playlist\/(?:remote\/)?(\w+)\/(\d{1,20})$/.exec(path);
  if (!remote || !platformDefinition(remote[1])) return null;
  const [, source, remoteId] = remote;
  const saved = state?.playlist;
  const origin = state?.playlistOrigin === "profile" ? "library" : state?.playlistOrigin;
  return {
    name: "playlist-detail", kind: "remote", source, remoteId,
    origin: primaryNavigation.some(item => item.id === origin) ? origin : "playlists",
    playlist: saved?.source === source && String(saved.id) === remoteId
      ? { ...saved, id: remoteId }
      : { source, id: remoteId, title: "歌单详情" },
  };
}

export function parseRoute(hash, state = null) {
  const [path, query] = hash.replace(/^#/, "").split(/\?(.*)/s, 2);
  const params = new URLSearchParams(query);
  const section = params.get("section");
  const source = platformDefinition(params.get("source"))?.id;
  const page = pageNumber(params.get("page"));
  switch (path) {
    case "/search": {
      // Older versions stored searches only in the history entry.
      const saved = state?.search;
      const provider = platformDefinition(params.get("source") ?? saved?.source);
      return {
        name: "search", query: String(params.get("query") ?? saved?.query ?? "").trim(),
        source: provider?.id || defaultSearchSource, page,
        searchType: (params.get("type") ?? saved?.searchType) === "playlist" ? "playlist" : defaultSearchType,
        origin: primaryNavigation.find(item => item.id === state?.searchOrigin)?.id || "home",
      };
    }
    case "/profile":
    case "/library":
      return { name: "library", section: librarySections.find(item => item.id === section)?.id || "liked" };
    case "/settings":
      return { name: "settings", section: settingsSections.find(item => item.id === section)?.id || "" };
    case "/music-sources":
      return { name: "settings", section: "sources" };
    case "/rankings": {
      const board = params.get("board");
      return { name: "rankings", source: source || defaultDiscoverySource, board: numericId.test(board) ? board : "" };
    }
    case "/playlists": {
      const sort = params.get("sort") || "";
      const group = params.get("group") || "";
      const tag = params.get("tag") || "";
      const platform = source || defaultDiscoverySource;
      const validTag = platform === "wy" ? /^[^\p{Cc}]{1,80}$/u : /^[\w.-]{1,80}$/;
      return {
        name: "playlists", source: platform, page,
        sort: /^(hot|new|recommend|-?\d{1,4})$/.test(sort) ? sort : "",
        group: /^(hot|group:[^\p{Cc}]{1,80})$/u.test(group) ? group : "default",
        tag: validTag.test(tag) ? tag : "",
      };
    }
    default:
      return detailRoute(path, state) || { name: "home" };
  }
}

export function routeHash(route) {
  const { name, section, source, page } = route;
  if (name === "home") return "#/";
  if (name === "playlist-detail") {
    if (route.kind === "liked") return "#/playlist/liked";
    if (route.kind === "local") return `#/playlist/local/${route.playlistId}`;
    return `#/playlist/remote/${source}/${route.remoteId}`;
  }
  const params = new URLSearchParams();
  if (section && section !== "liked") params.set("section", section);
  if (name === "search") {
    if (route.query) params.set("query", route.query);
    if (source && source !== defaultSearchSource) params.set("source", source);
    if (route.searchType === "playlist") params.set("type", "playlist");
  }
  if (name === "playlists" || name === "rankings") {
    if (source && source !== defaultDiscoverySource) params.set("source", source);
    if (route.board) params.set("board", route.board);
    if (route.sort) params.set("sort", route.sort);
    if (route.group && route.group !== "default") params.set("group", route.group);
    if (route.tag) params.set("tag", route.tag);
  }
  if (page > 1) params.set("page", page);
  const query = params.toString();
  return `#/${name}${query ? `?${query}` : ""}`;
}
