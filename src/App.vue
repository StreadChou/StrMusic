<script setup>
import { computed, ref } from "vue";
import { isTauri } from "@tauri-apps/api/core";

const drawerOpen = ref(false);
const noticeOpen = ref(false);
const activeSection = ref("library");

const sections = [
  {
    id: "library",
    index: "01",
    label: "音乐库",
    caption: "本地收藏",
    kicker: "LOCAL LIBRARY",
    title: "让音乐回到桌面。",
    description:
      "从本地文件夹建立你的私人音乐库。歌曲、专辑与封面都留在你的设备上。",
  },
  {
    id: "recent",
    index: "02",
    label: "最近播放",
    caption: "继续聆听",
    kicker: "RECENTLY PLAYED",
    title: "从上次停下的地方继续。",
    description: "播放历史将保存在本机，随时回到那些值得再听一遍的旋律。",
  },
  {
    id: "playlists",
    index: "03",
    label: "播放列表",
    caption: "整理收藏",
    kicker: "PLAYLISTS",
    title: "为每一种心情建一张歌单。",
    description: "按场景整理音乐，自由排序、收藏，并在不同设备间保持清晰。",
  },
];

const activeContent = computed(
  () =>
    sections.find((section) => section.id === activeSection.value) ??
    sections[0],
);
const runtimeLabel = isTauri() ? "Tauri 运行时已连接" : "浏览器预览模式";

function openNotice() {
  noticeOpen.value = true;
}

function selectSection(sectionId) {
  activeSection.value = sectionId;
  drawerOpen.value = false;
}
</script>

<template>
  <q-layout view="hHh lpR fFf">
    <q-header class="app-header">
      <q-toolbar class="app-toolbar">
        <q-btn
          class="menu-button"
          flat
          round
          dense
          aria-label="打开导航"
          @click="drawerOpen = !drawerOpen"
        >
          <span class="menu-glyph" aria-hidden="true">☰</span>
        </q-btn>

        <div class="brand-lockup">
          <div class="brand-mark" aria-hidden="true">
            <span></span>
            <span></span>
            <span></span>
          </div>
          <div>
            <div class="brand-name">StrMusic</div>
            <div class="brand-subtitle">LOCAL MUSIC PLAYER</div>
          </div>
        </div>

        <q-space />

        <div class="runtime-chip">
          <span class="runtime-dot"></span>
          {{ runtimeLabel }}
        </div>
        <q-btn
          class="settings-button"
          flat
          no-caps
          dense
          label="设置"
          @click="openNotice"
        />
      </q-toolbar>
    </q-header>

    <q-drawer
      v-model="drawerOpen"
      show-if-above
      :width="272"
      :breakpoint="860"
      class="app-drawer"
    >
      <div class="drawer-inner">
        <div class="drawer-heading">
          <span class="eyebrow">COLLECTION</span>
          <span class="track-count">0 TRACKS</span>
        </div>

        <q-list class="nav-list">
          <q-item
            v-for="section in sections"
            :key="section.id"
            clickable
            :active="activeSection === section.id"
            active-class="nav-item-active"
            class="nav-item"
            @click="selectSection(section.id)"
          >
            <q-item-section avatar class="nav-avatar">
              <span>{{ section.index }}</span>
            </q-item-section>
            <q-item-section>
              <q-item-label class="nav-label">
                {{ section.label }}
              </q-item-label>
              <q-item-label caption class="nav-caption">
                {{ section.caption }}
              </q-item-label>
            </q-item-section>
          </q-item>
        </q-list>

        <div class="playlist-panel">
          <span class="eyebrow">PLAYLISTS</span>
          <p>还没有创建播放列表</p>
          <q-btn
            class="ghost-button"
            unelevated
            no-caps
            label="新建播放列表"
            @click="openNotice"
          />
        </div>

        <div class="drawer-footer">
          <span>StrMusic 0.1.0</span>
          <span>TAURI / VUE / QUASAR</span>
        </div>
      </div>
    </q-drawer>

    <q-page-container>
      <q-page class="app-page">
        <div class="page-grid">
          <section class="library-panel">
            <div class="section-meta">
              <span class="eyebrow">{{ activeContent.kicker }}</span>
              <span class="local-first">
                <span class="local-first-dot"></span>
                本地优先
              </span>
            </div>

            <h1>{{ activeContent.title }}</h1>
            <p class="lede">{{ activeContent.description }}</p>

            <div class="page-actions">
              <q-btn
                class="primary-action"
                unelevated
                no-caps
                label="添加音乐"
                @click="openNotice"
              />
              <q-btn
                class="secondary-action"
                flat
                no-caps
                label="项目说明"
                @click="openNotice"
              />
            </div>

            <div class="vinyl-stage">
              <div class="vinyl" aria-hidden="true">
                <div class="vinyl-sheen"></div>
                <div class="vinyl-label">
                  <span>SM</span>
                  <small>33⅓</small>
                </div>
              </div>

              <div class="stage-readout">
                <span class="eyebrow">YOUR LIBRARY</span>
                <strong>0 首歌曲</strong>
                <p>选择音乐文件夹后，歌曲会出现在这里。</p>
              </div>
            </div>
          </section>

          <aside class="side-column">
            <div class="info-card">
              <div class="card-topline">
                <span>PLAYER STATUS</span>
                <span class="status-light"></span>
              </div>
              <strong class="status-title">等待音乐库</strong>
              <p>
                基础框架已就绪。文件夹选择、元数据扫描和播放队列将在下一阶段接入。
              </p>
              <div class="stat-row">
                <div>
                  <span>0</span>
                  <small>歌曲</small>
                </div>
                <div>
                  <span>0</span>
                  <small>专辑</small>
                </div>
                <div>
                  <span>0</span>
                  <small>歌单</small>
                </div>
              </div>
            </div>

            <div class="info-card stack-card">
              <span class="eyebrow">DESKTOP + MOBILE</span>
              <h2>为每一种听歌场景而生。</h2>
              <p>
                同一套 Vue + Quasar 界面运行在 Tauri 桌面窗口和移动端 WebView
                中，核心能力由 Rust 提供。
              </p>
              <div class="tech-pills">
                <span>Tauri v2</span>
                <span>Vue 3</span>
                <span>Quasar UMD</span>
              </div>
            </div>
          </aside>
        </div>
      </q-page>
    </q-page-container>

    <q-footer class="player-bar">
      <div class="now-playing">
        <div class="now-cover" aria-hidden="true">
          <span>SM</span>
        </div>
        <div class="now-meta">
          <strong>尚未选择歌曲</strong>
          <span>音乐库为空</span>
        </div>
      </div>

      <div class="transport">
        <div class="transport-buttons">
          <q-btn
            class="transport-button"
            flat
            round
            dense
            label="⏮"
            aria-label="上一首"
            disable
          />
          <q-btn
            class="play-button"
            unelevated
            round
            label="▶"
            aria-label="播放"
            disable
          />
          <q-btn
            class="transport-button"
            flat
            round
            dense
            label="⏭"
            aria-label="下一首"
            disable
          />
        </div>
        <q-slider
          class="progress-slider"
          :model-value="0"
          :min="0"
          :max="1"
          disable
        />
      </div>

      <div class="player-tools">
        <span class="time-label">00:00 / 00:00</span>
        <span class="volume-label">VOL</span>
        <q-slider
          class="volume-slider"
          :model-value="45"
          :min="0"
          :max="100"
          disable
        />
      </div>
    </q-footer>

    <q-dialog
      v-model="noticeOpen"
      transition-show="scale"
      transition-hide="scale"
    >
      <q-card class="notice-card">
        <div class="notice-orb" aria-hidden="true"></div>
        <q-card-section class="notice-body">
          <span class="eyebrow">PROJECT INITIALIZED</span>
          <h2>StrMusic 已准备好。</h2>
          <p>
            当前已完成 Tauri v2、Vue 3、Quasar 2 UMD 与 Vite
            的初始化。本地音乐扫描、播放引擎与持久化将在后续接入。
          </p>
          <div class="notice-checklist">
            <div>
              <span>01</span>
              <p>Tauri 桌面与移动端工程基于 v2</p>
            </div>
            <div>
              <span>02</span>
              <p>Quasar UMD 资源随应用本地打包</p>
            </div>
            <div>
              <span>03</span>
              <p>Vue 界面与 Rust 原生层边界已建立</p>
            </div>
          </div>
        </q-card-section>
        <q-card-actions class="notice-actions">
          <q-btn
            class="primary-action"
            unelevated
            no-caps
            label="知道了"
            v-close-popup
          />
        </q-card-actions>
      </q-card>
    </q-dialog>
  </q-layout>
</template>
