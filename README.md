# StrMusic

StrMusic 是一个本地优先的音乐播放器，目标是使用同一套界面运行在桌面端（macOS、Windows、Linux）与移动端（Android、iOS）。

项目目前处于初始化阶段，已完成应用骨架和空音乐库界面。本地音乐扫描、播放引擎、播放队列与数据持久化将在后续实现。

## 技术栈

- Tauri v2
- Rust
- Vue 3
- Quasar 2（UMD）
- Vite
- pnpm

Quasar 不通过 Quasar CLI 或 `@quasar/vite-plugin` 接入：

- `quasar/dist/quasar.prod.css` 由 Vite 引入。
- `quasar/dist/quasar.umd.prod.js` 作为本地资源写入构建产物，并由 `src/quasar.js` 在挂载应用前加载。
- 应用运行时不依赖 CDN。

## 开始开发

环境要求：

- Node.js 20.19+ 或 22.12+
- pnpm
- Rust stable
- 对应平台的 [Tauri 系统依赖](https://v2.tauri.app/start/prerequisites/)

```bash
pnpm install
pnpm dev
```

`pnpm dev` 会直接启动 Tauri，并由 Tauri 自动拉起 Vite。它等价于
`pnpm tauri dev`。

只调试前端界面、不需要 Tauri API 时可以运行：

```bash
pnpm dev:web
```

浏览器模式会显示“浏览器预览模式”；通过 Tauri 启动时会显示运行时连接状态。

## 构建

```bash
pnpm build        # 构建 Tauri 应用
pnpm build:web    # 只构建前端资源到 dist/
```

移动端工程需要先初始化对应平台：

```bash
pnpm tauri android init
pnpm tauri ios init
```

之后使用 `pnpm tauri android dev` 或 `pnpm tauri ios dev` 运行。

## 目录

```text
src/                      Vue 界面、Quasar 加载入口与全局样式
src-tauri/                Tauri/Rust 应用与平台工程
src-tauri/capabilities/   Tauri v2 权限能力
public/                   静态资源与 favicon
```

## 当前界面

初始化界面包含：

- 响应式桌面/移动端播放器布局
- 音乐库、最近播放和播放列表空状态
- 底部播放控制栏
- 项目初始化说明弹窗
