import { invoke, isTauri } from "@tauri-apps/api/core";
import { defaultDiscoverySource } from "./platformOptions";
import { platformDisplayName } from "./settingsStore";

const previewBoardNames = Object.freeze({
  kw: ["飙升榜", "热歌榜", "新歌榜", "华语榜", "经典怀旧榜"],
  kg: ["TOP500", "飙升榜", "内地榜", "国潮音乐榜", "民谣榜"],
  wy: ["飙升榜", "热歌榜", "新歌榜", "原创榜", "中文说唱榜"],
  tx: ["热歌榜", "新歌榜", "飙升榜", "流行指数榜", "国风热歌榜"],
  mg: ["全网热歌榜", "抖音热歌榜", "收藏人气榜", "国风热歌榜", "原创榜"],
});

const previewTrackTitles = [
  ["晚风", "鹿晗"],
  ["白日梦醒", "周太初"],
  ["谁的人生能够没有遗憾", "艺凌"],
  ["荒啥子嘛（赵本山版）", "赵本山"],
  ["愿与愁", "林俊杰"],
  ["我怀念的", "孙燕姿"],
  ["雨爱", "杨丞琳"],
  ["恋人", "李荣浩"],
  ["晴天", "周杰伦"],
  ["隔岸（女版）", "可楼"],
  ["层叠", "刘惜君"],
  ["时间轴", "陈壹千"],
];

function platformName(source) {
  return platformDisplayName(source, source);
}

function previewBoards(source) {
  return (previewBoardNames[source] || previewBoardNames[defaultDiscoverySource]).map((name, index) => ({
    id: String(910001 + index),
    name,
    description: "浏览器调试预览榜单，真实数据由各音乐平台动态提供。",
    update_note: "浏览器预览",
    track_count: previewTrackTitles.length,
    play_count: null,
    cover: { preview: [5, 1, 3, 2, 4][index] },
  }));
}

function previewTracks(source, boardId) {
  return previewTrackTitles.map(([title, artist], index) => ({
    rank: index + 1,
    id: `${source}-${boardId}-${index + 1}`,
    title,
    artist,
    album: "StrMusic 榜单预览",
    duration_seconds: 180 + index * 7,
    cover: { preview: ((index + 2) % 6) + 1 },
  }));
}

export async function listRankingBoards({ source = defaultDiscoverySource } = {}) {
  if (!isTauri()) {
    return {
      source,
      source_name: platformName(source),
      boards: previewBoards(source),
    };
  }
  return invoke("list_ranking_boards", { request: { source } });
}

export async function loadRankingTracks({
  source = defaultDiscoverySource,
  boardId,
  page = 1,
  pageSize = 60,
} = {}) {
  if (!boardId) throw new Error("未选择榜单");
  if (!isTauri()) {
    const tracks = previewTracks(source, boardId);
    return {
      source,
      board_id: boardId,
      tracks,
      page: 1,
      page_size: pageSize,
      total: tracks.length,
      total_pages: 1,
      next_page: null,
    };
  }
  return invoke("load_ranking_tracks", {
    request: {
      source,
      board_id: boardId,
      page,
      page_size: pageSize,
    },
  });
}

export async function loadAllRankingTracks({ source = defaultDiscoverySource, boardId } = {}) {
  if (!boardId) throw new Error("未选择榜单");
  if (!isTauri()) {
    const tracks = previewTracks(source, boardId);
    return {
      source,
      board_id: boardId,
      tracks,
      total: tracks.length,
    };
  }
  return invoke("load_all_ranking_tracks", {
    request: {
      source,
      board_id: boardId,
    },
  });
}
