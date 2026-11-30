# StrMusic

StrMusic 是一个本地优先的音乐播放器，目标是使用同一套界面运行在桌面端（macOS、Windows、Linux）与移动端（Android、iOS）。

项目目前处于初始化阶段，已完成应用骨架、音乐平台搜索、歌单广场、动态排行榜、搜索结果分页、自定义音乐源运行、本地歌单与喜欢功能，以及桌面端与 Android 前台在线播放、播放队列和全屏播放详情。手机端通知栏、后台播放和系统音频焦点尚未接入，本地音乐扫描尚未实现。

## 技术栈

- Tauri v2
- Rust
- Vue 3
- Quasar 2（UMD）
- Vite
- pnpm
- QuickJS（`rquickjs`，桌面端自定义音乐源运行时；Android 构建使用 NDK bindgen）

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

浏览器模式只用于检查界面，真实音乐平台搜索需要 Tauri。

在桌面端以小窗口模拟手机尺寸：

```bash
pnpm dev-m
```

## 桌面窗口与后台运行

- 窗口按钮样式可在「系统设置 > 基本设置 > 窗口按钮样式」中切换为 Windows 或 macOS 样式；未单独设置时，macOS 使用 macOS 样式，其他系统使用 Windows 样式。macOS 样式在左上角显示红黄绿圆形按钮，Windows 样式在右上角显示最小化、最大化和关闭图标。
- 关闭按钮会隐藏窗口但不退出 StrMusic，当前页面和队列保留。点击系统托盘（macOS 为菜单栏）中的 StrMusic 图标，选择「显示主窗口」可恢复原窗口；选择「退出 StrMusic」才会结束进程。macOS 也可以点击 Dock 图标恢复窗口，或用 `⌘Q` 退出。
- 最小化按钮缩小窗口，最大化按钮在最大化和还原之间切换。拖动按钮之间、应用标题或顶部搜索栏旁的空白处可移动窗口，双击这些位置可最大化或还原。搜索框、导航按钮仍可正常输入和点击。
- 普通桌面窗口使用圆角，最大化和全屏时铺满边缘。系统托盘需要桌面环境支持；Linux 桌面可能需要启用 AppIndicator 扩展。以上行为不适用于浏览器和移动端。

**手动验证**：运行 `pnpm dev`，输入一段尚未提交的搜索词，关闭后从托盘恢复，确认文字仍在；再验证最小化、绿色按钮和标题栏双击均可往返，最后从托盘退出并确认进程结束。

**拖动回归**：在 macOS 上先切换到另一个应用，直接按住 StrMusic 标题栏的可见空白处拖动，无需先单击激活。分别从左上窗口按钮下方和右侧搜索框旁的空白处拖动，窗口均应跟随；在搜索框内拖选文字时窗口应保持不动。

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

Android 的 QuickJS 构建需要为 bindgen 指定 NDK 的 clang target 和 sysroot。仓库提供了自动检测 NDK 的包装脚本：

```bash
pnpm android:dev
pnpm android:build --debug --target aarch64 --apk
```

直接运行 `pnpm tauri android dev` 或 `pnpm tauri android build` 时，需要自行设置
`BINDGEN_EXTRA_CLANG_ARGS_<target>`，否则 `rquickjs-sys` 无法找到 Android 头文件。

Android 构建完成后，包装脚本会把 APK/AAB 从仓库根目录和 Gradle 输出目录收集到
`artifacts/android/`。该目录、前端 `dist/`、Cargo 的 `src-tauri/target/` 和
Gradle 的构建缓存均已加入 `.gitignore`，不会进入版本库。

## 目录

```text
src/                      Vue 界面、Quasar 加载入口与全局样式
src/logic/                搜索、歌单目录、排行榜和播放器等渲染进程逻辑
src/ui/desktop/pages/     桌面主页、搜索页、歌单广场、排行榜与歌单详情页
src/ui/mobile/pages/      手机首页、歌单、排行榜、搜索、我的、歌单详情与设置页
src-tauri/                Tauri/Rust 应用与平台工程
src-tauri/src/MusicSourceAdapter/  音乐源中转层、搜索适配器、歌单目录、排行榜和媒体数据命令
src-tauri/src/playback/   音乐源 QuickJS 运行时、播放地址解析与本地媒体代理
src-tauri/capabilities/   Tauri v2 权限能力
src-tauri/tauri.mobile-preview.conf.json  430 × 900 桌面手机预览配置
public/                   静态资源与 favicon
artifacts/android/        Android APK/AAB 构建产物（已忽略）
```

## 当前界面

当前界面包含：

- 响应式桌面/移动端播放器布局
- 手机端底部四栏导航（首页、歌单、排行榜、我的）、顶部搜索入口和全屏播放页；有当前曲目时在导航栏上方显示正在播放条，展示封面、同行排列的歌名与歌手、播放状态和进度，右侧提供上一首、播放暂停、下一首和播放列表操作，点击歌曲信息进入全屏播放页。除全屏播放页外所有页面常驻底部导航，页面头部在顶部透明、滚动后吸顶并转为黑色背景；搜索不单独占用底部导航。“我的”页默认展示「我的喜欢 / 我的歌单 / 收藏的歌单」三个集合分区，点击搜索按钮后 header 动画切换为自动聚焦的搜索框。歌单广场把平台收进一级导航最左侧的下拉选择，一级分类直接加载歌单；存在二级分类时，先在歌单区域平铺展示全部二级标签，选择标签后整组标签收缩到一级导航下方并加载对应歌单。从“我的”或歌单广场进入歌单详情再返回时，会保留当前分区、筛选条件、已展示列表和滚动位置。手机端当前使用 WebView `Audio` 完成前台播放，后台播放和通知栏待后续接入。
- 手机端全屏播放页顶部展示歌曲名、歌手与专辑，右上角显示实际音频源和音质；随后是封面/歌词区域，封面下方根据剩余空间自适应显示同步歌词，点击歌词区域可进入完整歌词界面；进度条上方提供播放队列、喜欢和歌词/封面切换，底部保留进度拖动、随机/循环与播放控制，不提供音量按钮。
- 桌面主页：今日精选歌单、实时氛围与个人收藏概览、编辑精选歌单、平台榜单速览和探索入口；点击歌单进入真实详情，榜单曲目可直接开始播放
- 侧栏「我的音乐」：常驻「我喜欢的音乐」系统歌单与用户创建的歌单；支持创建、编辑名称/描述、更换封面和删除。歌单没有歌曲时显示项目 Logo，有歌曲时默认使用最后加入歌曲的封面；「我喜欢的音乐」封面带爱心遮罩。
- 歌单封面支持自动跟随歌曲、固定选择歌单内某首歌曲的封面，或上传图片并拖拽/缩放裁剪为 512 × 512 后以 Base64 存入 SQLite。
- `#/search` 搜索结果页：修改关键词、切换平台或歌曲/歌单、翻页均不产生新的导航记录；前进和后退只在页面之间切换。旧版带搜索参数的链接仍可打开。
- 桌面窗口默认使用本地 `public/background.webp` 铺满背景，叠加强模糊和渐变遮罩。在歌单搜索结果中点击卡片进入 `#/playlist/平台/编号` 后，同一层背景会切换为歌单封面；无可用封面或离开详情时恢复默认图。详情页直接列出公开曲目；收藏按钮会写入或移除本地收藏歌单，「Fork」会把公开歌单的完整曲目和 Base64 封面复制到用户自己的歌单，「播放全部」会把当前列表加入播放队列并从第一首开始播放。
- 歌曲列表展示标题（封面、歌名和专辑摘要）、歌手、专辑、喜欢按钮和时长，并支持独立滚动和分页；搜索结果、排行榜和公开歌单详情共用喜欢状态，点击后即时加入或移出「我喜欢的音乐」
- 底部播放控制栏：播放/暂停、上一首/下一首、进度跳转、音量、循环和随机播放；播放队列支持切换、移除和排序
- 点击底部播放栏的非交互空白区域会从下方展开全屏播放详情；详情层使用独立布局和同一套播放控制栏，并以默认背景图或当前歌曲封面生成不透明的高斯模糊背景。顶部窗口控制、收起按钮与底部播放栏会在加载完成 2 秒后一起淡出，悬停顶部或底部区域会同步重新显示；歌词按播放进度高亮并自动滚动，手动滚动后短暂暂停跟随，点击歌词行可跳转播放进度
- `#/playlists` 歌单广场：可切换小莪音乐、小枸音乐、ICQ音乐、某某云音乐和小沽音乐，按平台提供的排序、热门标签和分类筛选歌单；点击卡片进入已有的歌单详情页
- 手机端歌单详情统一为 `#/playlist/remote/<平台>/<编号>`、`#/playlist/local/<歌单编号>` 和 `#/playlist/liked`，公开歌单、收藏歌单、自建歌单与“我的喜欢”共用同一详情页面；公开歌单保留收藏与 Fork，自建歌单保留封面、编辑和删除操作
- 侧栏「排行榜」页：切换平台后从对应平台动态加载榜单目录，再读取榜单曲目；曲目列表按平台返回的总量预先撑满滚动高度，并使用固定行高虚拟滚动，首次滚动后在后台一次性加载全部曲目
- 侧栏「排行榜」下方的「音乐源」页：导入、查看、编辑、启用/停用、排序和删除 LX Music 格式的自定义源；支持从 URL 和本地 `.js` 文件导入，启用后参与在线播放地址解析
- 侧栏「系统设置」的「平台设置」：五个内置音乐平台默认显示为小莪音乐、小枸音乐、ICQ音乐、某某云音乐和小沽音乐；可逐平台修改显示名称，修改会同步到搜索、歌单、排行榜和播放界面。「一键默认」恢复预设别名，「一键原名」恢复酷我音乐、酷狗音乐、QQ音乐、网易云音乐和咪咕音乐
- 侧栏「系统设置」的「播放设置」：可阻止播放期间系统空闲休眠、按设备最大声道数输出、在音频输出设备变化时暂停，并可拖动或使用方向键调整音质优先级（默认 `320k → 128k → flac → flac24bit`）；声音输出设备的选择取决于当前系统 WebView 是否支持 `setSinkId`

## 音乐源配置

启用后的 LX Music 音乐源会并行参与在线歌曲的播放地址解析。每个音乐源运行在独立 Rust worker 线程的 QuickJS 上下文里，只能通过受限 `lx` API 和受控原生桥使用计时器与 Rust HTTP 客户端，不创建 WebView，也不获得主窗口、本地文件或通用系统权限。导入文件需要包含 LX Music 自定义源格式的头部信息注释，例如：

```js
/*!
 * @name 示例音乐源
 * @description 示例描述
 * @author Alice
 * @version 1.0.0
 */
```

URL 导入由 Rust 后端下载，仅接受不含账号信息的 HTTP/HTTPS 地址，拒绝本机、私有网络和 IPv4 映射私网地址；脚本上限 9 MB，最多跟随 3 次重定向，并要求 UTF-8 编码。本地文件由用户通过文件选择器显式选取，WebView 只读取所选内容，Rust 侧再解析并写入 SQLite。相同脚本不能重复导入。

后端命令位于 `src-tauri/src/storage/mod.rs`，脚本校验和远程下载位于 `src-tauri/src/storage/music_source.rs`。脚本原文存入数据库但不会返回列表接口；列表只暴露元数据、来源引用和脚本大小。播放时由 `src-tauri/src/playback/runtime/` 为每个音乐源启动独立 QuickJS worker，通过原生桥转发受限网络请求和计时事件，并将解析出的媒体地址转换为只对主窗口开放的本地代理地址。

## 搜索架构

搜索和歌单请求的全部音乐平台交互都在 Tauri Rust 侧完成，前端只通过 `search_music` 和 `discover_playlists` 命令调用统一服务；排行榜使用独立的榜单命令，见下一节。

```text
src/ui/desktop/pages/SearchPage.vue
  -> src/logic/searchService.js
  -> Tauri invoke("search_music")
  -> src-tauri/src/MusicSourceAdapter/command.rs
  -> src-tauri/src/MusicSourceAdapter/gateway.rs
  -> src-tauri/src/MusicSourceAdapter/service.rs
     -> MusicSourceAdapter trait
     -> KuwoAdapter / KugouAdapter / QqAdapter / NeteaseAdapter / MiguAdapter
     -> 统一 SearchResponse
```

歌单广场复用同一组平台适配器旁的目录模块：Rust 负责加载平台分类、热门标签、排序和歌单卡片数据，前端仅维护筛选状态、分页和展示。分类元数据在进入歌单页时与首屏列表一起加载，并按请求参数缓存；歌单详情仍通过 `load_playlist_tracks` 延迟加载。

Rust 侧在 `src-tauri/src/MusicSourceAdapter/` 下组织对外命令、中转层、模型、错误、服务和平台适配器；各平台实现位于 `platforms/<platform>/`。外部调用只能经过 `gateway.rs` 暴露的归一化接口；平台标识校验和不支持平台报错也由中转层完成。各平台适配器及共享 HTTP 实现均封装在该目录内；新增平台应在 `platforms/` 增加实现、在 `adapters.rs` 注册并加入前端的平台选项。搜索接口未返回时长时，列表显示「—」。

封面进入列表可视区域时，前端通过 `load_search_cover` 按需请求。Rust 只从已知 HTTPS 图片域名加载封面；封面缺失或加载失败时显示占位图，不影响搜索和分页。

前端负责搜索输入、路由状态、结果展示和分页；点击歌曲后由 `src/logic/playerStore.js` 维护单一播放队列，并通过 `src/logic/playbackService.js` 调用 Rust 解析播放地址。

## 在线播放架构

在线播放地址由 Rust 主进程解析。`resolve_music_url` 校验平台、音质优先顺序和曲目元数据后，同时向所有支持该平台的 LX Music 音乐源发起解析；每个音乐源运行在独立 Rust worker 线程的 QuickJS 上下文中，通过受控原生桥发起计时器和网络请求，不创建隐藏 WebView。QuickJS 运行时限制内存、栈和执行时长，原生桥限制并发 HTTP 请求、有界原生事件队列和请求载荷；解析响应同时绑定来源音乐源、脚本版本和运行实例，旧实例不能完成新实例的请求。首个成功结果会立即登记为短期媒体 token 并返回，其他候选继续保留在解析会话中；前端的音频稳定播放约 1 秒后通过 `confirm_music_url_playback` 确认并释放其余候选，若播放报错则通过 `resolve_next_music_url` 取下一个候选。切歌或停止会取消会话。单个音乐源内部仍按用户设置的音质顺序降级，全部失败时按音乐源启用顺序汇总错误。后端同一时间只保留一个解析会话，候选队列有界，并有 3 分钟硬超时兜底，避免后台任务和候选无限累积。媒体地址通过 `strmusic-media` 代理只向主 WebView 提供：桌面端使用自定义 scheme，Android 使用 Wry 的 `http://strmusic-media.localhost` 映射，避免把任意网络能力开放给 WebView。

Android WebView 对上述 `*.localhost` 协议桥仍读取应用级明文流量开关，因此 Android release 构建会打开 `usesCleartextTraffic`；network-security-config 保持默认拒绝明文，仅放行 `strmusic-media.localhost`，CSP 的 `media-src` 也只允许该媒体域。普通外网访问继续由 Rust HTTP 客户端完成。

当前曲目解析成功后，前端会通过 `prefetch_music_url` 按顺序播放队列预取相邻曲目：优先下一首，再预取上一首；循环模式为「列表循环」时会覆盖首尾。后台预取会在注册媒体 token 前用受控 Range 请求探测地址，校验 HTTP 状态、文件大小、音频 MIME 和常见文件头；不可播放时继续尝试同一音源的其他音质及下一个音源。切到下一首时，当前曲目未发生播放错误的地址会保留给上一曲，回切时优先复用。预取只缓存媒体地址、不创建额外解析会话，缓存最多保留 4 项；停止播放、队列变化或音质优先级变化后会移除不再相邻的条目。随机播放不预取，避免无法确定目标时产生无效请求。

公开歌单和用户歌单详情页停留约 600 毫秒后，逻辑层会静默预测「播放全部」：优先预热第一首，再预热紧随其后的第二首；页面预测优先于当前播放队列的相邻预取。若用户点击播放时该曲仍在预取中，会复用同一个在途请求。离开歌单页会撤销预测并清理对应缓存，切歌后的旧预测结果不会写回。

```text
src/ui/desktop/pages/*
  -> src/logic/playerStore.js
  -> src/logic/playbackService.js
  -> Tauri invoke("resolve_music_url" / "prefetch_music_url")
  -> src-tauri/src/playback/commands.rs
  -> src-tauri/src/playback/runtime.rs
     -> 每个音乐源一个独立 QuickJS worker，并行解析并保留后备候选
     -> src-tauri/src/playback/probe.rs，预取地址注册前验证可播放性
     -> src-tauri/src/playback/network.rs
  -> src-tauri/src/playback/media.rs
```

播放状态、队列、当前曲目、循环/随机和音量由渲染进程逻辑层统一维护；`Audio` 元素只负责实际媒体播放。播放设置开启防休眠时，渲染进程在播放与暂停状态切换时调用 Rust `set_playback_sleep_inhibitor`，由 `keepawake` 在 macOS、Windows 和 Linux 上持有系统防休眠断言。最大声道数通过 Web Audio 的输出目标配置实现，设备变更监听和输出设备选择由 `src/logic/audioOutput.js` 封装。媒体代理校验 token、Range 请求和响应大小，并限制重定向目标。自定义音乐源播放已覆盖桌面端和 Android；手机端目前是前台 WebView 播放，后台服务、通知栏和系统音频焦点尚未接入，iOS 尚未验证。

播放详情打开或切歌时，前端通过 `load_track_lyrics` 请求当前平台的同步歌词。Rust 按平台校验歌曲编号、播放元数据和时长，使用受限大小和超时时间读取酷我、酷狗、QQ 音乐、网易云音乐及咪咕的歌词响应，统一解析为时间轴后返回；歌词仅保留在渲染进程内存缓存中，不写入数据库。

播放详情会先显示列表中的封面，再通过 `load_track_cover` 请求当前平台的高清封面。Rust 从中转层已有的播放元数据构造 QQ 音乐、酷狗和酷我的 800 × 800 图片地址，读取网易云原图，并从咪咕搜索结果中选择最大尺寸图片；响应继续受图片域名白名单、MIME、大小和超时限制。加载失败时保留原封面，高清图只保存在渲染进程内存缓存中。

## 排行榜架构

排行榜不保存到本地数据库。桌面端每次进入「排行榜」或切换平台时，都会通过 `list_ranking_boards` 请求该平台当前的榜单目录；选择榜单后先通过 `load_ranking_tracks` 读取首屏曲目，再用平台返回的总曲目数撑满虚拟滚动区域。用户首次滚动曲目列表时，前端调用 `load_all_ranking_tracks`，由 Rust 侧聚合并一次性返回全部曲目。榜单选择、加载状态和曲目只保留在渲染进程内存中。

```text
src/ui/desktop/pages/RankingsPage.vue
  -> src/logic/useRankings.js
  -> src/logic/rankingService.js
  -> Tauri invoke("list_ranking_boards" / "load_ranking_tracks" / "load_all_ranking_tracks")
  -> src-tauri/src/MusicSourceAdapter/command.rs
  -> src-tauri/src/MusicSourceAdapter/gateway.rs
  -> src-tauri/src/MusicSourceAdapter/ranking.rs
```

Rust 中转层统一校验平台标识、数字榜单 ID、页码、页大小和总量上限，并分别解析酷我、酷狗、QQ 音乐、网易云音乐和咪咕的榜单目录与曲目响应。全量曲目由 Rust 按平台分页聚合后返回，前端不再提供「加载更多」操作。榜单目录不依赖前端硬编码；只有平台目录接口返回的榜单 ID 才能用于曲目请求。榜单封面同样通过 `load_search_cover` 的域名白名单、类型和大小校验加载。

## 本地用户数据存储

应用启动时会在 Tauri 的系统应用数据目录创建本地存储：

```text
<app-data>/strmusic.db
<app-data>/files/
```

Rust 侧使用 SQLite（`rusqlite` bundled）保存用户数据，并通过 `schema_migrations` 执行版本化迁移。当前数据表包括：

- `favorite_playlists`：收藏的外部歌单快照
- `user_playlists`：用户自建歌单和唯一的 `kind=liked` 系统歌单，包含封面模式、选中封面曲目和 Base64 自定义封面
- `user_playlist_tracks`：本地歌单曲目及其平台、播放元数据和封面快照，按歌单和加入顺序索引
- `music_sources`：用户导入的自定义音乐源脚本、来源信息、启用状态和排序
- `app_settings`：界面语言、窗口按钮样式、各音乐平台显示名称与播放设置等键值设置

收藏歌单、用户歌单、喜欢记录、音乐源配置和应用设置都写入 SQLite。平台显示名称由 Rust 校验非空、控制字符和长度后按平台 ID 保存；缺少或无效的单项会回退对应默认别名。自定义歌单封面以经过 MIME、Base64 解码、文件签名和 4 MB 大小校验的 Data URL 保存；平台歌曲封面仍保存为受封面加载白名单约束的引用。其他文件类数据通过 `write_user_file` / `read_user_file` / `delete_user_file` 命令保存到 `<app-data>/files/`，文件名和目录名会进行路径穿越校验，并采用临时文件替换避免部分写入。音频不直接写入 SQLite。

前端通过 Tauri 命令访问本地数据，命令入口位于 `src-tauri/src/storage/mod.rs`，数据库 Repository 位于 `src-tauri/src/storage/database.rs`。数据库写操作使用事务，SQLite 开启外键、WAL 和 5 秒 busy timeout。
