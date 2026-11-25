<script setup>
import { computed, ref } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { usePlayerStore } from "../../logic/playerStore";
import DesktopSidebar from "./components/DesktopSidebar.vue";
import DesktopPlayerBar from "./components/DesktopPlayerBar.vue";
import DesktopIcon from "./components/DesktopIcon.vue";

const player = usePlayerStore();
const activeNav = ref("home");
const drawerOpen = ref(true);
const pageTitle = computed(() => player.navigationItems.find((entry) => entry.id === activeNav.value)?.label ?? "主页");
function selectNavigation(id) { activeNav.value = id; }

async function windowAction(action) {
  if (!isTauri()) return;
  const window = getCurrentWindow();
  if (action === "close") await window.close();
  if (action === "minimize") await window.minimize();
  if (action === "maximize") await window.toggleMaximize();
}

function showTestPlayer() {
  player.play({ title: "示例歌曲", artist: "StrMusic Demo" });
}

</script>

<template>
  <q-layout view="lHh Lpr lFf" class="desktop-shell">
    <q-drawer v-model="drawerOpen" show-if-above :width="224" :breakpoint="760" class="desktop-sidebar-drawer">
      <DesktopSidebar :active-id="activeNav" :items="player.navigationItems" @select="selectNavigation" @window-action="windowAction" />
    </q-drawer>
    <q-page-container class="desktop-page-container">
      <q-page class="desktop-content-page">
        <span class="desktop-drag-region" data-tauri-drag-region aria-label="窗口拖动区域"></span>
        <main class="empty-content" aria-label="内容区域">
          <div class="content-heading"><span class="content-kicker">DESKTOP / {{ activeNav.toUpperCase() }}</span><h1>{{ pageTitle }}</h1></div>
          <div class="empty-content-center"><span class="empty-content-mark">✦</span><p>内容区域</p><button class="test-player-button" type="button" @click="showTestPlayer">显示测试播放器</button></div>
        </main>
      </q-page>
    </q-page-container>
    <DesktopPlayerBar v-if="player.hasCurrentTrack" :player="player" />
  </q-layout>
</template>
