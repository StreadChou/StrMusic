import { computed, inject, onScopeDispose, provide, ref, shallowRef, toRaw, watch } from "vue";
import { favoriteToPlaylist } from "./favoritePlaylistStore";
import { defaultSearchSource, defaultSearchType, parseRoute, primaryNavigation, routeHash } from "./routes";

const navigationKey = Symbol("navigation");

export function useNavigation() {
  return inject(navigationKey);
}

export function provideNavigation(player) {
  const navigation = createNavigation(window, player);
  provide(navigationKey, navigation);
  onScopeDispose(navigation.dispose);
}

export function createNavigation(browser, player) {
  const { history, location } = browser;
  const previousRestoration = history.scrollRestoration;
  history.scrollRestoration = "manual";
  const route = shallowRef();
  const canGoBack = ref(false);
  const canGoForward = ref(false);
  const nowPlayingOpen = ref(false);
  const nowPlayingQueueOpen = ref(false);
  const tabRoutes = new Map();
  const lastSearch = shallowRef({ source: defaultSearchSource, searchType: defaultSearchType });
  const activeNav = computed(() => route.value.origin || route.value.name);
  const activeTab = computed(() => primaryNavigation.some(item => item.id === activeNav.value)
    ? activeNav.value : "library");
  let handleSettingsBack;
  let handlePlayerBack;
  let closingPlayer = false;
  let lastHash;

  function sync() {
    const state = history.state || {};
    const current = parseRoute(location.hash, state);
    const hash = routeHash(current);
    const open = Boolean(state.nowPlaying && player.hasCurrentTrack);
    if (hash !== location.hash || state.mobileNowPlaying || (state.nowPlaying && !open) || state.search) {
      const normalized = { ...state, nowPlaying: open };
      delete normalized.mobileNowPlaying;
      delete normalized.search;
      history.replaceState(normalized, "", hash);
    }
    canGoBack.value = Boolean(state.canGoBack || state.fromApp);
    canGoForward.value = Boolean(state.canGoForward);
    closingPlayer = false;
    nowPlayingOpen.value = open;
    nowPlayingQueueOpen.value = open && Boolean(state.queue);
    if (current.name === "search") lastSearch.value = current;
    if (primaryNavigation.some(item => item.id === current.name)) {
      tabRoutes.set(current.name, current);
    }
    lastHash = hash;
    route.value = current;
  }

  function push(hash, state) {
    history.replaceState({ ...history.state, canGoForward: true }, "");
    history.pushState({ ...state, canGoBack: true, canGoForward: false }, "", hash);
    sync();
  }

  function navigate(target, { replace = false, state = {} } = {}) {
    const hash = routeHash(typeof target === "string" ? { name: target } : target);
    if (hash === location.hash) return;
    if (replace) {
      history.replaceState({ canGoBack: canGoBack.value, canGoForward: canGoForward.value, ...state }, "", hash);
      sync();
    } else {
      push(hash, state);
    }
  }

  function updateRoute(changes) {
    const current = route.value;
    const state = current.name === "search" ? { searchOrigin: current.origin } : {};
    navigate({ ...current, ...changes }, { replace: true, state });
  }

  function selectTab(id) {
    navigate(tabRoutes.get(id) || id);
  }

  function openSearch(query = "", source = lastSearch.value.source, searchType = lastSearch.value.searchType) {
    const text = query.trim();
    const current = route.value;
    const replace = current.name === "search" && (!current.query || current.query === text);
    navigate({ name: "search", query: text, source, searchType }, {
      replace, state: { searchOrigin: activeTab.value },
    });
  }

  function openPlaylist(item, origin = activeTab.value) {
    const target = { name: "playlist-detail", kind: "remote", source: item?.source, remoteId: item?.id };
    if (parseRoute(routeHash(target)).kind !== "remote") return;
    navigate(target, { state: { playlist: toRaw(item), playlistOrigin: origin } });
  }

  function openUserPlaylist(item) {
    const playlistId = Number(item?.id);
    if (!Number.isSafeInteger(playlistId) || playlistId < 1) return;
    navigate({ name: "playlist-detail", kind: "local", playlistId });
  }

  function openLibrary(section = "liked") {
    navigate({ name: "library", section }, { replace: route.value.name === "library" });
  }

  function goBack() {
    if (canGoBack.value && history.length > 1) {
      history.back();
      return;
    }
    const current = route.value;
    let fallback = "home";
    if (current.name === "playlist-detail") fallback = current.origin;
    if (current.kind === "local") fallback = { name: "library", section: "playlists" };
    if (current.name === "settings" && current.section) fallback = "settings";
    navigate(fallback, { replace: true });
  }

  function openNowPlaying({ queue = false } = {}) {
    if (!player.hasCurrentTrack || nowPlayingOpen.value) return;
    // Keep the underlying page address while giving system Back its own player entry.
    push(location.hash, { ...history.state, nowPlaying: true, queue });
  }

  function closeNowPlaying() {
    if (!nowPlayingOpen.value || closingPlayer) return;
    closingPlayer = true;
    history.back();
  }

  function onPopState() {
    if (nowPlayingOpen.value && player.hasCurrentTrack && !closingPlayer && handlePlayerBack?.()) {
      push(lastHash, { ...history.state, nowPlaying: true });
      return;
    }
    if (!nowPlayingOpen.value && route.value.name === "settings" && route.value.section
      && location.hash === "#/settings" && handleSettingsBack?.()) {
      push(lastHash, {});
      return;
    }
    sync();
  }

  function onHashChange() {
    if (location.hash !== lastHash) sync();
  }

  sync();
  browser.addEventListener("popstate", onPopState);
  browser.addEventListener("hashchange", onHashChange);
  const stop = watch(() => nowPlayingOpen.value && !player.hasCurrentTrack, shouldClose => {
    if (shouldClose) closeNowPlaying();
  });

  return {
    route, activeNav, activeTab, canGoBack, canGoForward,
    nowPlayingOpen, nowPlayingQueueOpen, openNowPlaying, closeNowPlaying,
    navigate, selectTab, updateRoute, goBack, goForward: () => { if (canGoForward.value) history.forward(); },
    openSearch, openPlaylist, openUserPlaylist, openLibrary,
    openFavoritePlaylist: favorite => openPlaylist(favoriteToPlaylist(favorite), "library"),
    openLiked: () => navigate({ name: "playlist-detail", kind: "liked" }),
    openSettings: section => navigate({ name: "settings", section }),
    afterDelete: () => navigate({ name: "library", section: "playlists" }, { replace: true }),
    setSettingsBackHandler(handler) { handleSettingsBack = handler; },
    setPlayerBackHandler(handler) { handlePlayerBack = handler; },
    dispose() {
      stop();
      history.scrollRestoration = previousRestoration;
      browser.removeEventListener("popstate", onPopState);
      browser.removeEventListener("hashchange", onHashChange);
    },
  };
}
