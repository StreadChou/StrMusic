# AGENTS.md

## 项目概览

StrMusic 是一个基于 **Tauri v2** 构建的音乐播放器，目标同时覆盖桌面端（macOS、Windows、Linux）与移动端（Android、iOS）。

前端负责界面、播放状态和用户交互；Rust/Tauri 侧负责文件系统访问、媒体扫描、持久化及平台相关能力。涉及系统 API 的功能应优先放在 Rust 侧，通过明确的 Tauri command 暴露给前端。

当前仓库已完成 Tauri v2、Vue 3、Quasar UMD 与 Vite 的应用骨架初始化，并已接入由 Rust 主进程负责的音乐平台搜索、歌单目录、动态排行榜和自定义音乐源播放地址解析。涉及运行脚本、目录结构或依赖变更时，需要同步更新本文档，保持命令和路径准确。

## 技术栈

- 应用容器：Tauri v2
- 原生层：Rust + Cargo
- 前端框架：Vue 3
- UI 组件库：Quasar 2，以 UMD 版本接入
- 前端构建工具：Vite
- 包管理器：跟随仓库现有的 lockfile；不要在同一个仓库混用 npm、pnpm、yarn

Quasar 使用 UMD 资源方式加载，不引入 Quasar CLI 或 `@quasar/vite-plugin`。UMD 资源应随应用本地打包，不依赖运行时 CDN。

## 目录约定

初始化和重构后保持以下职责分离，除非已有结构明确不同：

```text
src/                     Vue 界面、Quasar 加载入口与全局样式
src/logic/               跨平台搜索等渲染进程逻辑与服务封装
src/ui/desktop/pages/    桌面端主页、搜索页与歌单详情页
src-tauri/               Rust 后端、Tauri 配置和平台工程
src-tauri/src/MusicSourceAdapter/  音乐源中转层、命令、模型及平台适配器
src-tauri/src/playback/       音乐源运行时、播放地址解析与媒体代理
src-tauri/src/storage/         SQLite、文件存储、迁移和本地用户数据命令
src-tauri/src/           命令、服务、状态与平台适配代码
src-tauri/src/desktop.rs  桌面托盘、主窗口生命周期与透明窗口配置
src-tauri/capabilities/  Tauri v2 权限能力配置
src-tauri/icons/         桌面端与移动端应用图标
public/                  静态资源、favicon 与 LX 音乐源运行时页面
```

生成产物（`node_modules/`、`dist/`、`src-tauri/target/` 等）不要提交到版本库。

## 常用命令

以下命令以当前 `package.json` 和 Tauri 配置为准：

```bash
# 安装依赖
pnpm install

# 直接启动 Tauri 桌面开发环境
pnpm dev

# 仅在浏览器中调试前端（无 Tauri API）
pnpm dev:web

# 桌面端构建
pnpm build
pnpm tauri build

# 仅构建前端资源
pnpm build:web

# 移动端初始化与开发
pnpm tauri android init
pnpm tauri android dev
pnpm tauri ios init
pnpm tauri ios dev

# Rust 格式与静态检查
cargo fmt --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

当前尚未配置前端 lint 或测试脚本；新增测试工具时应同步补充脚本和本文档。提交前至少运行与改动直接相关的检查；前端改动运行 `pnpm build:web`，涉及 Tauri 完整构建时运行 `pnpm build`，涉及 Rust 时同时运行 `cargo fmt` 和 `cargo clippy`。

## 架构约定

- 保持前端 UI、播放器状态、媒体访问和系统集成之间的边界清晰。
- 前端按“渲染进程逻辑层 / 渲染进程 UI 层”分层：`src/logic/` 只放跨平台可复用的状态、领域模型和用例；`src/ui/desktop/` 与 `src/ui/mobile/` 分别承载平台专属布局、样式和交互，二者不得互相依赖。UI 可以通过逻辑层公开的接口复用播放、队列和导航能力，但不能直接修改另一平台 UI 的组件状态。
- 桌面壳层由左侧导航、可伸缩内容区和条件渲染的底部播放器组成；底部播放器仅在逻辑层存在当前曲目时挂载，不能使用固定定位或为不存在的播放器预留空白。
- 桌面端 Tauri 窗口关闭系统装饰（`decorations: false`），窗口控制按钮和拖动区域由桌面 UI 自己提供；可拖动区域使用 `data-tauri-drag-region`，必须避开按钮、输入框等交互元素。关闭、最小化和最大化按钮支持 `windows` / `macos` 两套样式，样式保存在 `app_settings`；未保存时 macOS 使用 macOS 样式，其他系统使用 Windows 样式。
- 桌面端使用 Tauri 的 `tray-icon` feature。关闭主窗口只隐藏、不销毁 WebView；从托盘恢复原窗口或明确退出。窗口控制权限由 `desktop-window` capability 仅授予桌面 `main` 窗口，托盘不向前端开放。普通窗口在透明背景上裁出圆角，最大化或全屏时取消裁切。
- 主进程负责文件系统、媒体扫描、SQLite 持久化和平台 API；外部歌单收藏、自定义音乐源配置和应用设置等持久化数据通过 `src-tauri/src/storage/` 管理，数据库使用版本化迁移并放在系统应用数据目录。应用设置使用 `app_settings` KV 表保存，Rust 设置服务负责校验值并合并默认配置；未保存语言时按系统首选语言匹配支持列表，自动检测结果不写入数据库，无法匹配时回退 `en-US`。五个内置平台的默认显示名固定为小莪音乐、小枸音乐、ICQ音乐、某某云音乐和小沽音乐，可通过系统设置按平台 ID 自定义；平台 ID 与显示名必须分离，搜索、歌单、榜单和播放界面统一从设置状态解析展示名，不得直接使用接口返回的 `source_name` 或硬编码原名。前端由 `src/logic/settingsStore.js` 和 `src/logic/userLibraryStore.js` 分别维护唯一的设置与用户歌单状态；渲染进程 UI 层只负责展示和用户操作，并通过明确的 store/service API 调用逻辑层。跨进程能力必须通过类型明确的 Tauri command 暴露。
- 本地歌单与“我喜欢的音乐”共用 `user_playlists` / `user_playlist_tracks` 数据模型；“我喜欢的音乐”是 `kind=liked` 的唯一系统歌单，不能删除或改名。歌单封面支持自动使用最后加入歌曲的封面、固定选择歌单内歌曲封面，以及经前端裁剪后以 Base64 保存的自定义封面；后端必须校验图片类型、Base64 内容和大小。搜索、排行榜和公开歌单详情中的歌曲通过统一轨道表喜欢/取消喜欢，Fork 公开歌单时复制完整曲目和封面到用户歌单。
- 自定义音乐源配置支持 URL 和本地 LX Music 脚本导入，由 Rust 侧完成协议、私网地址、大小和编码校验并存入 SQLite。启用后的音乐源同时参与播放地址解析，每个音乐源只能运行在独立的隐藏 `music-source-runtime-<id>` WebView 中，并通过受限的 `source_runtime_http` 代理访问网络；不得把脚本直接注入主窗口，也不得向 WebView 开放通用网络、文件或系统权限。多个音乐源并行解析，首个成功结果生效，其余请求立即丢弃；单个音乐源内部按音质候选降级，全部失败时按启用顺序汇总可恢复错误。解析响应必须校验来源音乐源，不能让一个脚本完成另一个音乐源的请求。
- 在线播放命令 `resolve_music_url` 由 Rust 校验平台、音质、曲目 ID 和播放元数据；解析出的媒体地址必须登记为短期 token，通过 `strmusic-media` 协议只向桌面主窗口提供，不得让前端直接加载任意外部媒体地址。自定义音乐源播放目前仅支持桌面端。
- 播放队列、当前曲目、播放/暂停、进度、循环、随机和音量由 `src/logic/playerStore.js` 统一维护；UI 只调用 store 方法，不直接维护第二份播放状态。音频加载与切歌使用 generation 标记避免快速操作产生竞态。播放设置中的防休眠、音质优先级、最大声道数和音频输出设备同样由逻辑层应用；音质优先顺序默认 `320k → 128k → flac → flac24bit`，防休眠通过 Rust 命令和 `keepawake` 系统断言管理，音频输出设备能力依赖当前 WebView 的 `setSinkId` 支持。
- 音乐平台搜索请求和响应解析放在 Rust 主进程；外部命令只能调用 `src-tauri/src/MusicSourceAdapter` 中的中转接口，由中转层归一化请求并选择 `platforms/<platform>/` 下的具体适配器。各平台通过 `MusicSourceAdapter` trait 适配到统一搜索结果，前端只负责搜索输入、路由、结果展示和分页。
- 排行榜目录与曲目同样由 Rust 主进程按平台动态获取，前端不得写死榜单 ID 或复用其他平台的榜单目录。榜单 ID、页码、页大小和曲目总量上限由中转层校验；曲目页使用固定行高虚拟滚动，并以平台总曲目数预先撑满滚动区域；用户首次滚动后通过 `load_all_ranking_tracks` 在后台一次性加载剩余曲目，不再使用「加载更多」。榜单选择和加载状态只保留在渲染进程内存中，不写入数据库。
- 搜索适配器使用 Rust `reqwest`，每次只查询选中的平台。封面通过 `load_search_cover` 在 Rust 侧按需加载，只允许已知的图片域名，响应经过类型和大小校验后用 `base64` 返回，不向 WebView 开放通用网络权限。
- 酷我歌单接口可能返回带单引号的对象文本，由 Rust 的 `json5` 依赖解析；其他搜索接口保持严格 JSON 解析。
- 搜索结果中的歌单通过 `load_playlist_tracks` 读取平台公开的曲目；该命令只接受预设平台、数字歌单 ID 和页码。详情页与桌面壳层共用经过 `load_search_cover` 校验的封面，不向 WebView 开放新网络权限。
- 播放队列和当前播放状态必须有单一数据源，避免多个组件各自维护互相冲突的播放状态。
- 所有原生能力通过 Rust 命令或封装后的服务调用；不要让组件直接散落 `invoke()` 字符串和未校验的参数。
- 前后端命令参数与返回值应有明确类型，并保持命名一致。
- Quasar 通过本地 UMD 资源加载：CSS 使用 `quasar/dist/quasar.prod.css`，UMD 入口由 `src/quasar.js` 动态注入。不要添加 Quasar CLI、`@quasar/vite-plugin` 或运行时 CDN。
- `src/quasar.js` 必须在挂载 Vue 应用前完成 Quasar 安装；不要把 UMD 初始化逻辑散落到组件中。
- 文件扫描、元数据解析、批量导入等耗时任务不得阻塞 UI 或 Tauri 主线程；必要时应使用异步任务或 `spawn_blocking`。
- 可复用的平台差异通过 `#[cfg(...)]` 或平台适配层隔离，不要把大量条件分支混入业务逻辑。
- 用户配置、缓存和音乐库索引写入系统应用数据目录，不要写入源码目录或安装目录。
- 引入本地数据库或持久化格式时，使用带版本号的 schema 和迁移机制。

## 音乐播放器要求

- 正确处理播放、暂停、上一首/下一首、进度跳转、循环模式和随机播放等基础状态转换。
- 对文件不存在、格式不支持、元数据缺失、权限不足等情况提供明确且可恢复的错误反馈。
- 扫描媒体时容忍损坏文件，单个失败项不能中断整个导入或扫描流程。
- 播放状态切换要避免竞态，尤其是快速切歌、异步加载音频和用户连续操作时。
- 桌面端支持常见键盘快捷键和窗口交互；移动端注意触摸目标、安全区域、后台播放和系统音频焦点。
- 修改播放核心逻辑时，补充或更新队列切换、错误处理和边界条件测试。

## Tauri 与安全

- 遵循 Tauri v2 的 capability/permission 模型，只为实际使用的命令和 API 开放最小权限。
- 应用内固定外部链接（例如 LX Music 音乐源仓库）通过 `tauri-plugin-opener` 交给系统默认浏览器打开，capability 必须按完整 URL 限定；不得开放通用外链或 Shell 权限。
- 新增文件系统、网络、Shell 或系统集成能力时，同步更新 `capabilities` 配置并说明用途。
- 不要为了绕过权限问题而放宽整个应用的访问范围。
- 保持内容安全策略（CSP）合理；通过 Tauri asset protocol 加载本地媒体时，限制可访问目录。
- 所有来自前端或外部文件的路径、媒体元数据和命令参数都必须校验。
- 生产 Rust 代码避免 `unwrap()` / `expect()`；返回带上下文的错误，并在前端转换为用户可理解的提示。
- 不要把密钥、令牌或平台签名材料硬编码进源码或提交到仓库。

## 代码风格

- 遵循项目已配置的格式化、lint 和类型检查规则，不另行引入风格工具；当前前端使用 JavaScript 与 Vue SFC。
- 代码标识符使用英文；面向用户的文案与产品现有语言保持一致。
- 优先使用小而清晰的模块和函数，避免把播放器逻辑集中在单个巨型组件中。
- 仅添加解释“为什么”的注释，不复述代码本身。
- 修改功能时同步更新相关类型、文档、权限配置和测试，避免只改 UI 或只改 Rust 单侧。
- 不做与当前任务无关的重构；发现无关问题时可记录，但不要扩大改动范围。

## 验证与完成标准

- 功能实现后有对应验证：单元测试、集成测试或可复现的手动验证步骤。
- 检查正常路径，同时覆盖空音乐库、缺失文件、重复导入和快速操作等边界情况。
- 涉及平台能力或响应式布局的改动，至少说明已验证的平台；无法验证的移动端行为要明确指出。
- 提交前确认没有敏感信息、生成产物或调试代码进入改动。
- 若因环境原因无法运行检查，在交付说明中写明未执行的命令和原因。
