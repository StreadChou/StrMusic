import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { test } from "node:test";
import { nextTick, reactive } from "vue";
import {
  librarySections, parseRoute, primaryNavigation, routeHash, settingsSections, toolsNavigation,
} from "../src/logic/routes.js";

registerHooks({
  resolve(specifier, context, next) {
    if (specifier.startsWith(".") && !/\.\w+$/.test(specifier)) specifier += ".js";
    return next(specifier, context);
  },
});
const { createNavigation } = await import("../src/logic/navigation.js");

function setup(t, hash = "", state = null) {
  const browser = new EventTarget();
  const entries = [{ hash, state }];
  let index = 0;
  function move(offset) {
    if (!entries[index + offset]) return;
    index += offset;
    browser.dispatchEvent(new Event("popstate"));
  }
  browser.location = { get hash() { return entries[index].hash; } };
  browser.history = {
    get state() { return entries[index].state; },
    get length() { return entries.length; },
    pushState(state, _, hash) {
      entries.splice(++index, entries.length, { hash, state: structuredClone(state) });
    },
    replaceState(state, _, hash = browser.location.hash) {
      entries[index] = { hash, state: structuredClone(state) };
    },
    back: () => move(-1),
    forward: () => move(1),
  };
  const player = reactive({ hasCurrentTrack: false });
  const nav = createNavigation(browser, player);
  t.after(nav.dispose);
  return { nav, player, ...browser };
}

test("主导航、音乐库分区与设置分类都能从地址恢复", () => {
  for (const item of [...primaryNavigation, ...toolsNavigation]) {
    assert.equal(parseRoute(routeHash({ name: item.id })).name, item.id);
  }
  for (const [name, sections] of [["library", librarySections], ["settings", settingsSections]]) {
    for (const { id } of sections) {
      const target = { name, section: id };
      assert.deepEqual(parseRoute(routeHash(target)), target);
    }
  }
  assert.equal(parseRoute("#/settings?section=unknown").section, "");
  assert.equal(parseRoute("#/search").name, "search");
});

test("旧地址与旧历史记录原位迁移，公开歌单长编号不丢精度", t => {
  const aliases = [
    ["#/profile", "#/library"],
    ["#/library/liked", "#/playlist/liked"],
    ["#/library/playlist/17", "#/playlist/local/17"],
    ["#/playlist/kg/12345678901234567890", "#/playlist/remote/kg/12345678901234567890"],
  ];
  for (const [old, target] of aliases) {
    const { location, history } = setup(t, old);
    assert.equal(location.hash, target);
    assert.equal(history.length, 1);
  }
  const search = { query: "夏天 & ? # +", source: "tx", searchType: "playlist" };
  const { location, history, nav } = setup(t, "#/search", { search, fromApp: true });
  assert.equal(nav.canGoBack.value, true);
  assert.equal(history.state.search, undefined);
  assert.equal(parseRoute(location.hash).query, search.query);
  assert.equal(parseRoute(location.hash).source, "tx");
  assert.equal(parseRoute(location.hash).searchType, "playlist");
});

test("音乐源是设置子页，旧链接原位迁移，后退返回系统设置", t => {
  const { nav, location, history } = setup(t, "#/music-sources");
  assert.equal(location.hash, "#/settings?section=sources");
  assert.equal(history.length, 1);
  assert.equal(nav.activeNav.value, "settings");
  assert.ok(![...primaryNavigation, ...toolsNavigation].some(item => item.id === "music-sources"));
  nav.goBack();
  assert.equal(location.hash, "#/settings");
  nav.openSettings("sources");
  assert.equal(location.hash, "#/settings?section=sources");
  nav.goBack();
  assert.equal(location.hash, "#/settings");
});

test("拒绝无效编号和跨平台元数据，过滤无效查询条件", () => {
  for (const path of ["/playlist/other/123", "/playlist/local/0", "/playlist/local/9007199254740993",
    "/playlist/remote/wy/a", "/playlist/kw/123456789012345678901", "/unknown"]) {
    assert.equal(parseRoute(`#${path}`).name, "home");
  }
  const mismatched = { playlist: { source: "kg", id: "1", title: "错误的歌单" } };
  assert.equal(parseRoute("#/playlist/wy/1", mismatched).playlist.title, "歌单详情");
  assert.equal(routeHash(parseRoute("#/playlists?tag=%26foo%3D1&source=kg&sort=%3F&page=0")), "#/playlists?source=kg");
  assert.equal(routeHash(parseRoute("#/rankings?board=invalid&source=invalid")), "#/rankings");
  assert.equal(routeHash(parseRoute("#/search?source=bad&type=bad&page=-7")), "#/search");
});

test("搜索、翻页与收藏详情在前进后退时恢复，重新导航会截断前进记录", t => {
  const { nav, location, history } = setup(t);
  nav.openLibrary("favorites");
  nav.openFavoritePlaylist({ providerId: "wy", remoteId: "15", title: "收藏" });
  assert.equal(nav.activeTab.value, "library");
  nav.goBack();
  assert.equal(nav.route.value.section, "favorites");
  nav.goForward();
  assert.equal(nav.route.value.playlist.title, "收藏");
  nav.goBack();
  nav.openSearch("  周末  ");
  nav.openSearch("周末", "kg", "playlist");
  nav.updateRoute({ page: 3 });
  assert.equal(history.length, 3);
  assert.equal(nav.canGoForward.value, false);
  const search = location.hash;
  nav.openPlaylist(reactive({ source: "kg", id: 33, title: "周末" }));
  assert.equal(nav.route.value.playlist.id, "33");
  nav.goBack();
  assert.equal(location.hash, search);
  assert.equal(nav.route.value.page, 3);
  nav.goBack();
  assert.equal(nav.route.value.section, "favorites");
});

test("筛选和榜单选择写入地址，详情返回保留原来的筛选", t => {
  const { nav, location } = setup(t, "#/playlists");
  nav.updateRoute({ group: "group:场景", tag: "旅行", page: 2 });
  const filters = parseRoute(location.hash);
  assert.equal(filters.tag, "旅行");
  nav.openPlaylist({ source: "wy", id: "99" });
  nav.goBack();
  assert.deepEqual(nav.route.value, filters);
  nav.navigate("rankings");
  nav.updateRoute({ source: "tx", board: "999" });
  assert.equal(parseRoute(location.hash).board, "999");
  nav.goBack();
  assert.deepEqual(nav.route.value, filters);
});

test("侧栏和底栏恢复各自分区，显式打开全部歌单仍可重置筛选", t => {
  const { nav, location, history } = setup(t, "#/playlists?source=kg&sort=6&page=2");
  const filtered = location.hash;
  nav.openPlaylist({ source: "kg", id: "123" });
  nav.selectTab("playlists");
  assert.equal(location.hash, filtered);
  nav.openLibrary("favorites");
  nav.selectTab("rankings");
  nav.updateRoute({ source: "tx", board: "12" });
  const length = history.length;
  nav.selectTab("rankings");
  assert.equal(history.length, length);
  nav.selectTab("library");
  assert.equal(nav.route.value.section, "favorites");
  nav.selectTab("rankings");
  assert.equal(location.hash, "#/rankings?source=tx&board=12");
  nav.navigate("playlists");
  assert.equal(location.hash, "#/playlists");
});

test("直接打开本地歌单后返回自建歌单分区", t => {
  const { nav, location } = setup(t, "#/playlist/local/32");
  nav.goBack();
  assert.equal(location.hash, "#/library?section=playlists");
});

test("播放器仅在有曲目时占一条历史，后退收起，清空队列禁止前进重开", async t => {
  const { nav, history, player, location } = setup(t, "#/settings?section=playback");
  nav.openNowPlaying();
  assert.equal(history.length, 1);
  player.hasCurrentTrack = true;
  nav.openNowPlaying({ queue: true });
  nav.openNowPlaying();
  assert.equal(history.length, 2);
  assert.equal(nav.nowPlayingQueueOpen.value, true);
  history.back();
  assert.equal(nav.nowPlayingOpen.value, false);
  nav.goForward();
  assert.equal(nav.nowPlayingOpen.value, true);
  player.hasCurrentTrack = false;
  await nextTick();
  assert.equal(nav.nowPlayingOpen.value, false);
  nav.goForward();
  assert.equal(nav.nowPlayingOpen.value, false);
  assert.equal(location.hash, "#/settings?section=playback");
});

test("系统返回先关定时面板，再收起播放器", t => {
  const { nav, player, history, location } = setup(t, "#/library");
  player.hasCurrentTrack = true;
  nav.openNowPlaying();
  let open = true;
  nav.setPlayerBackHandler(() => {
    if (!open) return false;
    open = false;
    return true;
  });
  history.back();
  assert.equal(open, false);
  assert.equal(nav.nowPlayingOpen.value, true);
  assert.equal(history.length, 2);
  history.back();
  assert.equal(nav.nowPlayingOpen.value, false);
  assert.equal(location.hash, "#/library");
});

test("同步子表单先返回上一级，外部直达的设置详情返回设置首页", t => {
  const { nav, history, location } = setup(t, "#/settings?section=lyrics");
  nav.goBack();
  assert.equal(location.hash, "#/settings");
  assert.equal(history.length, 1);
  nav.openSettings("sync");
  let steps = 2;
  nav.setSettingsBackHandler(() => steps-- > 0);
  history.back();
  history.back();
  assert.equal(location.hash, "#/settings?section=sync");
  assert.equal(history.length, 2);
  history.back();
  assert.equal(location.hash, "#/settings");
});

test("音乐源编辑和详情逐层返回，关闭弹层后再回到设置首页", t => {
  const { nav, history, location } = setup(t, "#/settings");
  nav.openSettings("sources");
  const steps = ["details", "edit"];
  nav.setSettingsBackHandler(() => Boolean(steps.pop()));
  history.back();
  assert.deepEqual(steps, ["details"]);
  assert.equal(location.hash, "#/settings?section=sources");
  history.back();
  assert.equal(location.hash, "#/settings?section=sources");
  assert.equal(history.length, 2);
  history.back();
  assert.equal(location.hash, "#/settings");
});
