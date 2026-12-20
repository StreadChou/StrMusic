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
- Android 后台与锁屏续播、系统媒体控制和音频焦点处理
- 桌面系统媒体控制支持 macOS「正在播放」、Windows SMTC 和 Linux MPRIS。控制中心与媒体按键可操作当前播放队列
- 本地歌单、收藏歌单和歌单封面管理
- 从「系统设置 → 数据同步」将喜欢的歌曲、歌单、收藏、封面、音乐源和偏好同步到自己的 WebDAV 目录或 S3 存储桶
- 全屏播放器、歌词显示、歌词进度跳转和封面切换
- 定时关闭可在桌面底部播放栏或手机全屏播放器点击计时器设置，支持预设和自定义 1 至 720 分钟。到点自动暂停并保留播放进度。切歌和暂停期间继续计时，清空队列时自动取消。定时任务仅对本机本次播放生效。
- 从 URL 或本地文件导入 LX Music 自定义音乐源，按音乐源选择解析平台和自动更新方式
- Rust 侧处理网络请求、媒体解析和本地数据存储，前端不直接访问平台接口
- 移动端响应式布局，并提供 `430 × 900` 桌面预览模式

## 检查更新

手机端打开「系统设置 → 应用更新」，桌面端打开「系统设置 → 基本设置」。点击「检查更新」后，StrMusic 会查询 GitHub 上的最新正式版，并列出适合当前系统和架构的安装包。选择格式开始下载，下载期间可以取消。文件大小和 SHA-256 校验通过后，选择保存位置，再打开安装包完成安装。也可直接访问 [GitHub 发布页](https://github.com/StreadChou/StrMusic/releases/latest)。

Android 的 ARM64 和通用版共用同一张长期签名证书。打开新版本 APK，在系统提示中选择「更新」即可保留本机数据。

**从 v0.0.2 迁移**时，旧版使用了临时签名，需要卸载重装一次。请先手动同步音乐库，确认同步成功后导出同步配置，另行备份设备设置和自定义音乐源。卸载会清除本机数据。安装新版后导入配置并同步音乐库。

## 音乐库同步

设备直接访问 WebDAV 或兼容 S3 的对象存储。OpenList 通过 WebDAV 接入。连接方式、授权和恢复步骤见 [GitHub 同步配置指南](https://github.com/StreadChou/StrMusic/blob/docs-sync/docs/sync.md)。

在「设置 → 数据同步」选择「添加同步源」，在两台设备上指定同一私有目录，填入不同的本机名称。保存时检查目录访问权限，首个源保存或导入后自动同步。浏览器模式支持查看表单，连接需要在 Tauri 应用中操作。

已有配置时，在原设备点击「导出配置」，勾选要迁移的同步源后可显示二维码或导出 JSON 文件。手机可在「导入配置」中扫码。较密的二维码会提示改用文件，内容超出二维码容量时页面会隐藏二维码并提示文件导出。**二维码和 `StrMusic-sync.json` 均以明文保存 WebDAV 应用密码或 S3 密钥等敏感信息，请勿随意分享或发送。** 请只导入自己的同步配置。

| 同步源 | 所需配置 |
| --- | --- |
| WebDAV | 公网 HTTPS 地址、用户名、应用密码和可写目录 |
| S3 协议 | 公网 HTTPS Endpoint、存储桶、区域、前缀和有列举及读写权限的密钥，可选路径式访问 |

WebDAV 点击「连接并选择目录」后，进入已有目录并选择「使用当前目录」，或点击「新建文件夹」并自定义名称。名称默认为 `StrMusic-v1`，点击「保存」时创建。OpenList 可从 `/dav/` 进入具体的存储挂载目录。其他设备直接选择同一存档目录。

手机之间共享手机设置，电脑之间共享桌面设置。手机设置首页和桌面「基本设置」的「本地设置 → 同步本机设置」默认开启。关闭后，本机暂停上传和接收偏好，音乐库和音乐源仍在所有设备之间同步。开关和音频输出设备编号仅保存在本机。

在「系统设置 → 音乐源」点开一个音乐源。链接导入的源可以点「检查并更新」，本地导入的源可以点「选择文件更新」。在「高级设置」中可勾选允许解析的平台，默认全选。链接源支持单独开启「自动更新」，默认关闭。开启时和每次启动时检查一次，之后每 24 小时检查一次，发现更新后自动安装。解析平台和自动更新开关随音乐源同步。

应用会在本机保存授权凭据，重启后自动连接。旧版同步源若提示「更新授权」，请补填一次 WebDAV 应用密码或 S3 密钥。拥有云端目录读取权限的人可以读取压缩存档、封面、音乐源脚本和导入链接。请使用私有目录，首次接收已启用的音乐源时核对脚本来源。

每台设备可指定一个自动同步源。应用启动时自动同步一次，随后每分钟检查一次。网络恢复或从系统挂起状态恢复后会补查。两端兼容的修改会自动合并，遇到冲突可逐项选择或以一端为准。「云端历史」展示最近可追溯的 10 个版本，确认恢复后发布一个新版本。替换本地音乐库前自动保留最近 10 份本地恢复记录，恢复本地备份会暂停自动同步。

每个版本包含独立的 `.smc` 快照和 `.commit` 版本记录，自定义封面按摘要去重。云端采用追加写入，历史文件随版本累积。请保留完整的同步目录。单份存档上限为压缩后 32 MiB、解压后 64 MiB，封面数据合计上限为 64 MiB。为防止服务端截断文件列表，当前 WebDAV 适配器在目录内同步文件达到 749 个时会暂停同步。此时请保留原目录，在音乐库完整的设备上选择新目录完成首次同步，再接入其他设备。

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

桌面和手机共用页面地址。浏览器窗口宽度切换到 760px 及以下时自动显示手机布局，也可以用 `?ui=mobile#/` 直接预览。桌面端按 `Ctrl+K` 或 `⌘K` 聚焦搜索框。

| 页面 | 示例地址 |
| --- | --- |
| 首页 | `#/` |
| 歌单广场 | `#/playlists?source=kg` |
| 排行榜 | `#/rankings?source=wy` |
| 搜索结果 | `#/search?query=晚风&type=playlist` |
| 我的喜欢、自建歌单、收藏歌单 | `#/library`、`#/library?section=playlists`、`#/library?section=favorites` |
| 喜欢、公开和本地歌单详情 | `#/playlist/liked`、`#/playlist/remote/wy/123`、`#/playlist/local/1` |
| 系统设置、歌词显示 | `#/settings`、`#/settings?section=lyrics` |
| 系统设置 → 音乐源 | `#/settings?section=sources`（兼容旧地址 `#/music-sources`） |

## 构建

```bash
# 仅构建前端
pnpm build:web

# 前端回归测试（Node.js 22.15+）
pnpm test:navigation
pnpm test:player
pnpm test:sync

# 构建完整 Tauri 应用
pnpm build
```

已有 Android 工程可以直接构建。首次创建平台工程时使用以下命令。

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
4. 校验各平台安装包的大小及 SHA-256 信息，生成并上传更新清单 `strmusic-update.json`，随后发布 Release。任一平台失败时 Release 会保持 draft，修复后重跑同一标签即可继续。

```bash
git tag v0.1.0
git push origin v0.1.0
```

也可以在 Actions 页面手动运行 `Build and release`，填写一个已存在但尚未完成的 draft 标签继续发布。已发布标签的重跑会原地替换资产；如果需要完整的原子重建，请使用新标签。

标签需要指向包含当前发布工作流和 `scripts/release-version.mjs` 的提交；历史 tag 不包含这些文件时请重新打 tag。

桌面端提供 Windows x86_64/ARM64、macOS Intel/Apple Silicon，以及 Linux x86_64 的 AppImage、Debian 和 RPM 包；Android 提供 ARM64-v8a APK 和包含 ARM64、ARMv7、x86、x86_64 的通用 APK。Linux 的 AppImage 适合大多数发行版，Debian 包适合 Ubuntu/Debian 系统，RPM 包适合 Fedora/RHEL 系统。

桌面安装包固定按未签名方式构建，不需要 Apple Developer 账号或 Windows 代码签名证书。macOS 可能在首次打开时提示「无法验证开发者」，用户可在系统设置中允许打开；Windows 可能显示 SmartScreen 提示，用户可选择保留并运行。

#### Android 发布签名

`scripts/sign-android.sh` 使用 Android SDK 的 `apksigner` 签名，并核对包名、版本号和证书 SHA-256 指纹。密钥别名为 `strmusic`，私钥和密钥库共用密码。请离线备份密钥库和密码，妥善保管。

默认采用本地签名。分别从当次 Actions 运行下载 `unsigned-arm64-v8a` 和 `unsigned-universal`，用下方脚本签名，版本参数填写标签的基础版本。每个 Android 任务从导出构建产物起等待 30 分钟。请在此期间将 `StrMusic-arm64-v8a.apk` 和 `StrMusic-universal.apk` 上传到对应标签的草稿 Release。Actions 将下载并校验签名后的 APK，校验成功后继续发布。

如需 Actions 自动签名，可同时配置仓库 Secrets `ANDROID_KEYSTORE_BASE64`（PKCS#12 文件的 Base64）和 `ANDROID_KEYSTORE_PASSWORD`（密钥库密码）。只配置其中一项会导致构建失败。

每次正式发布递增版本号。Android 的 `versionCode` 按 `major × 1000000 + minor × 1000 + patch` 计算，`minor` 和 `patch` 取值为 0 至 999。预发布版沿用基础版本号。

本地签名时，将 `strmusic.p12` 和 `password` 放在 `~/.config/strmusic/android-signing/`，将 `ANDROID_BUILD_TOOLS_DIR` 指向已安装的 Android SDK Build Tools 目录。下例对当前项目版本的 ARM64 构建签名。

```bash
pnpm android:build --target aarch64 --split-per-abi --apk
bash scripts/sign-android.sh artifacts/android/app-arm64-release-unsigned.apk artifacts/android/StrMusic-arm64-v8a.apk "$(node -p 'require("./package.json").version')"
```

## 项目结构

```text
src/                         Vue 界面、状态和跨平台逻辑
src/logic/                   共享路由、导航、播放和数据服务
src/ui/shared/               跨端共用界面组件
src/ui/desktop/              桌面端界面
src/ui/mobile/               移动端界面
src-tauri/src/               Rust/Tauri 后端
src-tauri/src/MusicSourceAdapter/  平台搜索、歌单和排行榜适配器
src-tauri/src/playback/      音乐源运行时与媒体代理
src-tauri/src/storage/       SQLite、本地歌单和设置
src-tauri/src/sync/          音乐库同步、三方合并与云存储适配器
src-tauri/src/update/        GitHub 正式版检查与安装包下载校验
scripts/                     Android 构建包装、发布版本同步与前端回归测试
.github/workflows/           GitHub Actions 打包与发布流程
.github/release-notes.md     Release 正文模板
docs/screenshots/            README 预览截图
```

## 当前限制

- 桌面和 Android 按需缓冲在线音频，单首上限为 128 MB。远距离进度跳转依赖音乐源支持 HTTP Range 请求。
- iOS 尚未完成验证。
- 本地音乐扫描与导入仍在开发中。

## License

[Apache-2.0](LICENSE)
