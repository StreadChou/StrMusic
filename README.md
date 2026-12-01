<p align="center">
  <img src="public/logo.png" alt="StrMusic" width="220">
</p>

<h1 align="center">StrMusic</h1>

<p align="center">
  本地优先的跨平台音乐播放器<br>
  <sub>Tauri 2 · Vue 3 · Rust</sub>
</p>

<p align="center">
  <img alt="Release" src="https://img.shields.io/badge/release-v0.0.1-e83e5a?style=for-the-badge">
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/badge/license-Apache--2.0-2f81f7?style=for-the-badge"></a>
  <img alt="Tauri" src="https://img.shields.io/badge/Tauri-2-24C8DB?style=for-the-badge&logo=tauri&logoColor=white">
  <img alt="Vue" src="https://img.shields.io/badge/Vue-3-42B883?style=for-the-badge&logo=vuedotjs&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-stable-000000?style=for-the-badge&logo=rust&logoColor=white">
</p>

<p align="center">
  设计参考 <a href="https://github.com/lyswhut/lx-music-desktop">洛雪音乐（LX Music）</a><br>
  <a href="https://github.com/lyswhut/lx-music-desktop">桌面版仓库</a> ·
  <a href="https://github.com/lyswhut/lx-music-mobile">手机版仓库</a><br>
  参考基线：<a href="https://github.com/lyswhut/lx-music-desktop/tree/v2.12.6">桌面版 v2.12.6</a> ·
  <a href="https://github.com/lyswhut/lx-music-mobile/tree/v1.9.2">手机版 v1.9.2</a><br>
  <sub>独立实现，非洛雪音乐官方项目</sub>
</p>

一个基于 **Tauri 2 + Vue 3 + Rust** 的本地优先音乐播放器，同时支持桌面端和移动端。

StrMusic 将搜索、歌单、排行榜、本地歌单和播放队列集中在一个界面中，并支持导入 LX Music 格式的自定义音乐源。

> 项目仍在持续开发中，欢迎试用、反馈和提交 Pull Request。

## 预览

### 桌面端

| 首页 | 歌单广场 |
| --- | --- |
| ![桌面首页](docs/screenshots/desktop-home.png) | ![桌面歌单广场](docs/screenshots/desktop-playlists.png) |

| 排行榜 | 全屏播放 |
| --- | --- |
| ![桌面排行榜](docs/screenshots/desktop-rankings.png) | ![桌面全屏播放](docs/screenshots/desktop-player.png) |

### 移动端

| 首页 | 歌单广场 |
| --- | --- |
| ![移动首页](docs/screenshots/mobile-home.png) | ![移动歌单广场](docs/screenshots/mobile-playlists.png) |

| 排行榜 | 我的音乐 |
| --- | --- |
| ![移动排行榜](docs/screenshots/mobile-rankings.png) | ![我的音乐](docs/screenshots/mobile-library.png) |

| 歌单详情 | 播放器 |
| --- | --- |
| ![歌单详情](docs/screenshots/mobile-playlist-detail.png) | ![移动播放器](docs/screenshots/mobile-player.png) |

| 歌词页 |
| --- |
| ![移动歌词页](docs/screenshots/mobile-lyrics.png) |

## 功能

- 桌面端（macOS、Windows、Linux）与移动端（Android；iOS 尚未验证）
- 聚合多个音乐平台的歌曲搜索、歌单广场和动态排行榜
- 播放队列、播放历史、喜欢、循环、随机和音质优先级
- 本地歌单、收藏歌单和歌单封面管理
- 全屏播放器、歌词显示、歌词进度跳转和封面切换
- 从 URL 或本地文件导入 LX Music 自定义音乐源
- Rust 侧处理网络请求、媒体解析和本地数据存储，前端不直接访问平台接口
- 移动端响应式布局，并提供 `430 × 900` 桌面预览模式

## 技术栈

- [Tauri 2](https://v2.tauri.app/)
- [Vue 3](https://vuejs.org/)
- [Quasar 2](https://quasar.dev/)（本地 UMD 资源）
- Rust、SQLite、QuickJS（`rquickjs`）
- Vite、pnpm

## 开始开发

### 环境要求

- Node.js 20.19+ 或 22.12+
- pnpm
- Rust stable
- 当前平台对应的 [Tauri 系统依赖](https://v2.tauri.app/start/prerequisites/)

### 安装与运行

```bash
pnpm install
pnpm dev
```

仅调试前端界面：

```bash
pnpm dev:web
```

使用桌面窗口预览移动端界面：

```bash
pnpm dev-m
```

## 构建

```bash
# 仅构建前端
pnpm build:web

# 构建完整 Tauri 应用
pnpm build
```

移动端工程初始化：

```bash
pnpm tauri android init
pnpm tauri ios init
```

Android 开发与构建：

```bash
pnpm android:dev
pnpm android:build --debug --target aarch64 --apk
```

Android 构建产物会收集到 `artifacts/android/`，该目录不会提交到版本库。

### 发布与安装包

发布以 Git 标签为唯一版本来源。推送形如 `v0.1.0` 或 `v0.1.0-beta.1` 的标签后，GitHub Actions 会：

1. 检出该标签，并把 `package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 和 `src-tauri/Cargo.lock` 的版本同步为标签的基础版本（例如 `v0.1.0-beta.1` 构建为 `0.1.0`，预发布状态由 GitHub Release 标记）；
2. 创建 draft Release；
3. 并行构建桌面端和 Android 安装包并上传到该 Release；
4. 校验所有平台资产齐全后，自动把 draft Release 发布；任一平台失败时 Release 会保持 draft，修复后重跑同一标签即可继续。

```bash
git tag v0.1.0
git push origin v0.1.0
```

也可以在 Actions 页面手动运行 `Build and release`，填写一个已存在但尚未完成的 draft 标签继续发布。已发布标签的重跑会原地替换资产；如果需要完整的原子重建，请使用新标签。

标签需要指向包含当前发布工作流和 `scripts/release-version.mjs` 的提交；历史 tag 不包含这些文件时请重新打 tag。

桌面端提供 Windows x86_64/ARM64、macOS Intel/Apple Silicon，以及 Linux x86_64 的 AppImage、Debian 和 RPM 包；Android 提供 ARM64-v8a APK 和包含 ARM64、ARMv7、x86、x86_64 的通用 APK。Linux 的 AppImage 适合大多数发行版，Debian 包适合 Ubuntu/Debian 系统，RPM 包适合 Fedora/RHEL 系统。

桌面安装包固定按未签名方式构建，不需要 Apple Developer 账号或 Windows 代码签名证书。macOS 可能在首次打开时提示「无法验证开发者」，用户可在系统设置中允许打开；Windows 可能显示 SmartScreen 提示，用户可选择保留并运行。

发布流程不要求配置任何 Secrets。只有在需要 Android 跨版本覆盖安装时，才需要额外配置并长期保留一套 keystore。

Android APK 必须签名才能安装。当前流程未配置 `ANDROID_KEYSTORE_BASE64`、`ANDROID_KEYSTORE_PASSWORD`、`ANDROID_KEY_ALIAS`、`ANDROID_KEY_PASSWORD` 时会生成一次性测试证书；这种 APK 可以侧载，但跨版本覆盖安装需要先卸载旧版本。需要长期升级时再配置并保留同一套 keystore。当前发布不包含应用内自动更新。

## 项目结构

```text
src/                         Vue 界面、状态和跨平台逻辑
src/ui/desktop/              桌面端界面
src/ui/mobile/               移动端界面
src-tauri/src/               Rust/Tauri 后端
src-tauri/src/MusicSourceAdapter/  平台搜索、歌单和排行榜适配器
src-tauri/src/playback/      音乐源运行时与媒体代理
src-tauri/src/storage/       SQLite、本地歌单和设置
scripts/                     Android 构建包装与发布版本同步脚本
.github/workflows/           GitHub Actions 打包与发布流程
.github/release-notes.md     Release 正文模板
docs/screenshots/            README 预览截图
```

## 当前限制

- 手机端目前是前台 WebView 播放，通知栏、后台播放和系统音频焦点尚未接入。
- iOS 尚未完成验证。
- 本地音乐扫描与导入仍在开发中。

## License

[Apache-2.0](LICENSE)
