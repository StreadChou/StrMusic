# AGENTS.md

## 项目概览

StrMusic 是一个基于 **Tauri v2** 构建的音乐播放器，目标同时覆盖桌面端（macOS、Windows、Linux）与移动端（Android、iOS）。

前端负责界面、播放状态和用户交互；Rust/Tauri 侧负责文件系统访问、媒体扫描、持久化及平台相关能力。涉及系统 API 的功能应优先放在 Rust 侧，通过明确的 Tauri command 暴露给前端。

当前仓库已完成 Tauri v2、Vue 3、Quasar UMD 与 Vite 的应用骨架初始化，并已接入由 Rust 主进程负责的音乐平台搜索、歌单目录、动态排行榜和自定义音乐源播放地址解析。桌面端与手机端使用各自独立的 UI，共享 `src/logic/` 中的路由、状态和用例。Android 已接入原生后台播放、媒体通知与系统音频焦点。涉及运行脚本、目录结构或依赖变更时，需要同步更新本文档，保持命令和路径准确。

## 技术栈

- 应用容器：Tauri v2
- 原生层：Rust + Cargo
- 前端框架：Vue 3
- UI 组件库：Quasar 2，以 UMD 版本接入
- 前端构建工具：Vite
- 音乐库同步复用 `reqwest`、`flate2` 和 `serde_json`，由 `quick-xml` 解析协议响应，`rusty-s3` 生成签名，`uuid` 生成版本号，`ring` 做完整性校验和本机凭据加密。同步配置二维码由 `qrcodegen` 本地生成，Android 扫码使用 ZXing，iOS 扫码使用 AVFoundation。
- 同步配置迁移由 Rust 使用 `tauri-plugin-dialog` 调用系统文件选择器，`tauri-plugin-fs` 读写选中的文件并兼容移动端 URI。
- 应用更新复用 `reqwest`、`ring`、系统文件选择器与文件插件，使用 `semver` 比较版本、`tempfile` 暂存下载、Tokio 异步写入文件。
- 自定义音乐源运行时：QuickJS（`rquickjs`，桌面端与 Android；Android 构建通过 NDK bindgen）
- 包管理器：跟随仓库现有的 lockfile；不要在同一个仓库混用 npm、pnpm、yarn

Quasar 使用 UMD 资源方式加载，不引入 Quasar CLI 或 `@quasar/vite-plugin`。UMD 资源应随应用本地打包，不依赖运行时 CDN。

## 目录约定

初始化和重构后保持以下职责分离，除非已有结构明确不同：

```text
src/                     Vue 界面、Quasar 加载入口与全局样式
src/logic/               跨平台搜索等渲染进程逻辑与服务封装
src/logic/routes.js       两端的地址解析、规范化、导航和设置分类
src/logic/navigation.js   应用级历史、页面跳转和全屏播放器返回
src/logic/useHomeMusic.js 首页精选歌单与榜单数据
src/ui/shared/           首页推荐、滚动恢复、数据同步面板等共用组件与交互
src/ui/shared/SleepTimerButton.vue  桌面播放栏和手机全屏播放器共用的定时关闭面板
src/ui/shared/settings/  设置页共用的音质排序、音频输出、歌词预览、平台名称编辑、音乐源管理与本地设置
src/ui/shared/SyncConfigTransfer.vue  同步配置导入与导出表单
src/ui/shared/WebdavDirectoryPicker.vue  WebDAV 目录浏览与新建文件夹表单
src/ui/desktop/pages/    桌面端主页、搜索页与歌单详情页
src/ui/desktop/components/MusicSourcesPanel.vue  桌面端设置中的音乐源管理面板
src/ui/mobile/pages/     手机端首页、歌单、排行榜、搜索、我的、歌单详情与设置页
src/ui/mobile/components/ 手机端导航、播放器、歌单、弹层与通用交互组件
src/ui/mobile/components/MobileMusicSourcesPanel.vue  手机端设置中的音乐源管理面板
src-tauri/               Rust 后端、Tauri 配置和平台工程
src-tauri/src/MusicSourceAdapter/  音乐源中转层、命令、模型及平台适配器
src-tauri/src/playback/       音乐源 QuickJS 运行时、播放地址解析与媒体代理
src-tauri/gen/android/app/src/main/java/com/stread/strmusic/  Android 播放服务与 Tauri 插件
src-tauri/src/storage/         SQLite、文件存储、迁移和本地用户数据命令
src-tauri/src/storage/database/library_sync.rs  音乐库与偏好快照、同步基准与本地恢复
src-tauri/src/storage/database/source_sync.rs  音乐源元数据、脚本校验与事务写入
src-tauri/src/storage/database/source_update.rs  音乐源平台设置、脚本版本比较、语法检查与原位更新
src-tauri/src/sync/            版本图、三方合并、压缩存档与凭据保护
src-tauri/src/sync/transfer.rs  同步配置明文 JSON 导出与批量导入
src-tauri/src/sync/transfer/qr.rs  同步配置二维码生成与移动端扫码导入
src-tauri/ios-scanner/         iOS 原生二维码扫描插件
src-tauri/src/sync/remote/     WebDAV 目录操作与 S3 适配器
src-tauri/src/update/          GitHub 正式版检查、按平台匹配安装包和下载校验
src-tauri/src/           命令、服务、状态与平台适配代码
src-tauri/src/desktop.rs  桌面托盘、主窗口生命周期与透明窗口配置
src-tauri/tauri.mobile-preview.conf.json  桌面小窗预览手机尺寸界面的 Tauri 配置
src-tauri/capabilities/  Tauri v2 权限能力配置
src-tauri/icons/         桌面端与移动端应用图标
public/                  静态资源与 favicon
public/preview/          浏览器预览用的本地 WebP 封面
docs/sync.md             音乐库同步配置指南，应用链接指向 GitHub docs-sync 分支
scripts/                 Android 构建包装、发布版本同步、导航、播放与同步调度回归测试
scripts/sign-android.sh  Android APK 发布签名、版本和签名证书校验
.github/workflows/       GitHub Actions 打包与发布流程
.github/release-notes.md Release 正文模板
artifacts/android/       Android 构建产物（已忽略，不提交）
```

生成产物（`node_modules/`、`dist/`、`src-tauri/target/`、`artifacts/` 等）不要提交到版本库。Android 构建完成后，包装脚本会把 APK/AAB 收集到 `artifacts/android/`；Cargo 与 Gradle 的中间缓存仍保留在各自标准目录中并全部忽略，不要手工移动工具管理目录。

## 常用命令

以下命令以当前 `package.json` 和 Tauri 配置为准：

```bash
# 安装依赖
pnpm install

# 直接启动 Tauri 桌面开发环境
pnpm dev

# 在 430 × 900 的 Tauri 桌面小窗中预览手机 UI
pnpm dev-m

# 仅在浏览器中调试前端（无 Tauri API）
pnpm dev:web

# 桌面端构建
pnpm build
pnpm tauri build

# 仅构建前端资源
pnpm build:web

# 前端回归测试（Node.js 22.15+，使用 node:test）
pnpm test:navigation
pnpm test:player
pnpm test:sync

# 移动端初始化
pnpm tauri android init
pnpm tauri ios init

# Android 开发与构建（自动为 QuickJS bindgen 配置 NDK clang/sysroot）
pnpm android:dev
pnpm android:build --debug --target aarch64 --apk
# 构建产物统一收集到 artifacts/android/

# 直接运行 Tauri Android 命令时，需自行设置 BINDGEN_EXTRA_CLANG_ARGS_<target>；
# 推荐使用上面的 pnpm android:* 脚本。

# Rust 格式与静态检查
cargo fmt --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --lib sync::
cargo test --manifest-path src-tauri/Cargo.toml --lib update::

# 发布：推送版本标签后由 GitHub Actions 自动打包、创建 draft、上传资产并发布
git tag v0.1.0
git push origin v0.1.0
```

提交前至少运行与改动直接相关的检查。前端改动运行 `pnpm build:web`，路由改动再运行 `pnpm test:navigation`，播放逻辑改动再运行 `pnpm test:player`，涉及 Tauri 完整构建时运行 `pnpm build`，涉及 Rust 时同时运行 `cargo fmt` 和 `cargo clippy`。Android 工程已纳入版本控制，日常构建直接使用 `pnpm android:build`。Gradle 从 `src-tauri/icons/android/` 读取各密度图标、圆形和自适应图标，避免在 `app/src/main/res` 重复定义启动图标。

发布工作流 `.github/workflows/release.yml` 以标签为唯一版本来源。`prepare` 任务会校验标签并把 `package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 和 `src-tauri/Cargo.lock` 同步为标签的基础版本（`v1.2.3-beta.1` 构建为 `1.2.3`，预发布状态只体现在 Release），创建或复用 draft Release，各平台按 Release ID 上传，资产校验通过后自动发布。Android 构建遇到 Gradle 下载依赖返回 HTTP 429 时，依次等待 60 秒、120 秒后重试。任一平台失败时保留 draft，重跑同一标签继续。桌面端固定未签名。

Android 两种 APK 由 `bash scripts/sign-android.sh <未签名 APK> <输出 APK> <基础版本号>` 在构建后统一签名。`ANDROID_BUILD_TOOLS_DIR` 指向含 `aapt2` 和 `apksigner` 的目录。Actions 同时配置 `ANDROID_KEYSTORE_BASE64` 和 `ANDROID_KEYSTORE_PASSWORD` 时自动签名。两者均缺省时，从当次运行下载 `unsigned-arm64-v8a` 和 `unsigned-universal`，使用本机 `~/.config/strmusic/android-signing/` 下的 `strmusic.p12` 和 `password` 签名。各任务导出后 30 分钟内将对应 APK 上传到 draft，Actions 用 `--verify-only` 复核。包名固定为 `com.stread.strmusic`，别名为 `strmusic`。脚本按 Tauri 版本规则检查 `versionCode` 并校验公开证书指纹，失败时中止发布。私钥和密码仅保存在仓库外。

## 架构约定

- `src/App.vue` 在选择布局前创建唯一导航实例。两端使用 `useNavigation()`，由 `routes.js` 解析和生成地址。主导航依次为 `#/`、`#/playlists`、`#/rankings`、`#/library`，音乐库默认展示喜欢歌曲，`section=playlists` 和 `section=favorites` 分别展示自建和收藏歌单。旧 `#/profile` 兼容到 `#/library`。音乐源位于「系统设置 → 音乐源」，使用 `#/settings?section=sources`，旧 `#/music-sources` 原位跳转到该设置项。全屏播放页在当前地址上增加历史记录，返回时先收起播放器。
- 搜索 `#/search` 使用 `query`、`source`、`type`、`page`，歌单广场使用 `source`、`sort`、`group`、`tag`、`page`，排行榜使用 `source` 和 `board`。默认值可省略。筛选和分页替换当前历史记录，搜索新关键词和打开详情新增记录。桌面侧栏和手机底栏通过 `selectTab` 恢复本次运行中各主导航的最近一次选择，首页「全部歌单」和「完整榜单」直接进入默认目录。列表使用 `KeepAlive` 缓存，表单和歌单详情随离开页面卸载。
- 手机设置首页 `#/settings` 展示偏好摘要，通过 `#/settings?section=...` 进入各项设置。音乐源详情、高级设置、编辑、删除确认以及同步表单和二维码预览在当前页内逐层返回，表单和凭据仅由组件管理。桌面设置用横向标签切换分类。两端通过 `src/ui/shared/settings/` 复用控件，设置持久化统一交给 `settingsStore`。音乐源列表与表单通过 `musicSourceStore` 操作，两端分别使用底部面板和桌面对话框。
- `0003_music_source_options.sql` 增加解析平台、自动更新和首次导入摘要。`main` 通过 `set_music_source_options` 配置每个源，默认允许五个平台且自动更新关闭。播放和预取在 Rust 选源及加载脚本时都检查平台，最终能力以脚本声明为准。高级设置随音乐源同步，接收新的自动更新链接时需要确认。合并时以首次导入摘要追踪更新，脚本资产按当前内容摘要校验。
- `musicSourceStore` 在启动、开启自动更新和前台运行满 24 小时后调度检查，恢复网络或前台时检查到期任务。`refresh_music_source` 从数据库读取导入链接或接受本地用户选择的文件，复用导入校验，写入前复查版本、开关、脚本和重复项。使用独立的受限 QuickJS 实例预编译更新文件，播放时通过原有运行时执行。脚本内容变化后刷新播放预取。
- 桌面端「基本设置」与手机端「应用更新」复用 `AppUpdatePanel.vue` 与 `src/logic/updateStore.js`。仅 `main` 窗口可调用 `check_app_update`、`download_app_update`、`cancel_app_update`。发布工作流在 `verify` 阶段从 GitHub 的资源信息生成并上传 `strmusic-update.json`。Rust 读取最新正式版清单，兼容缺少清单的旧 Release。下载仅接受最近一次检查匹配到的版本与文件名，地址由 Rust 构造，校验大小和 SHA-256 后通过系统保存窗口交给用户。修改打包命名时同步检查 `update/mod.rs` 与平台匹配测试。
- 音乐库同步由 `src/logic/syncStore.js` 调度。`main` 窗口通过 `library_sync_status`、`browse_webdav_directory`、`configure_library_sync`、`run_library_sync`、`restore_library_backup` 管理同步。网络访问、目录校验、凭据与存档处理留在 Rust，凭据使用本地随机密钥加密持久化。`sync-device.key` 位于应用数据目录，凭据密文写入 `sync_sources.sealed_secret`，状态接口只暴露 `connected`。旧版凭据需通过「更新授权」重新保存。首个同步源默认自动同步，启动后立即同步一次，此后每分钟检查一次，网络恢复时补查。自动检查在本地内容与云端版本均无变化时跳过快照下载，冲突待确认和本地备份恢复时暂停自动同步。
- 同步配置迁移仅向 `main` 开放明文 JSON 文件及二维码导入导出命令。文件格式为 `StrMusic.sync-config` v1，每份最多 1 MiB、32 个同步源。二维码在 Rust 本机生成，UTF-8 数据最多 2952 字节；较密时建议文件导出，超出容量时不生成二维码并提示使用文件。Android 使用 ZXing，iOS 使用 AVFoundation；相机仅在用户点击扫码导入后请求。导出仅包含所选同步源的类型、必要连接参数和明文授权凭据，界面须提示请勿随意分享或发送。导入时校验整批数据，跳过重复项，在同一事务中新建配置。首次批量导入时仅第一个源启用自动同步。
- 音乐库同步仅提供 WebDAV 和 S3。OpenList 使用 WebDAV。`browse_webdav_directory` 通过 `PROPFIND` 只读列出子目录。WebDAV 的 `folder` 以 `/` 开头，表示相对于服务地址的目标目录，`/` 表示直接使用服务地址，空值兼容旧版的 `StrMusic-v1` 子目录。只有新增配置时显式指定 `createFolder` 才能创建文件夹。S3 的 `folder` 为对象前缀。同步界面仅允许打开 GitHub 配置指南的固定地址。
- 同步仅对 WebDAV 文件 `GET` 手动跟随最多 5 次公网 HTTPS 跳转。直链下载使用独立匿名客户端，通过 Tokio `net` 解析并过滤私有地址，保留签名查询参数，错误信息中隐藏直链。
- `0002_library_sync.sql` 为已有歌单分配稳定 `sync_id`。系统歌单使用 `liked`，指定歌曲封面通过平台和歌曲编号映射。云端快照 v2 兼容读取 v1，新增音乐源元数据、排序、启停和两套偏好。脚本按内容摘要去重为 `.script`，与封面和快照一起校验后发布 `.commit`。同步只在 Rust 侧校验、保存脚本，运行仍由受限 QuickJS 负责。本地提交前复查用户修改，在同一事务内保存恢复点、应用合并结果和更新基准。首次双端都有内容、新增已启用脚本、版本分叉、冲突和大批量删除需要用户确认。
- 「本地设置 → 同步本机设置」写入 `app_settings` 的 `local.sync_settings`，缺省开启。按 Rust 目标平台划分 `desktop` 和 `mobile`，只合并本机所属偏好，保留另一套。关闭后暂停本机偏好的上传和应用，保留上次设置基准，音乐库与音乐源继续同步。本地开关、音频设备编号、同步连接和凭据仅保存在本机。同步完成后 `syncStore` 按变更刷新 `settingsStore` 和 `musicSourceStore`。

- 保持前端 UI、播放器状态、媒体访问和系统集成之间的边界清晰。
- 前端按“渲染进程逻辑层 / 渲染进程 UI 层”分层：`src/logic/` 只放跨平台可复用的状态、领域模型和用例；`src/ui/desktop/` 与 `src/ui/mobile/` 分别承载平台专属布局、样式和交互，二者不得互相依赖。UI 可以通过逻辑层公开的接口复用播放、队列和导航能力，但不能直接修改另一平台 UI 的组件状态。
- 桌面壳层由左侧导航、可伸缩内容区和条件渲染的底部播放器组成；底部播放器仅在逻辑层存在当前曲目时挂载，不能使用固定定位或为不存在的播放器预留空白。
- 手机壳层使用底部四栏主导航（首页、歌单、排行榜、我的）和可展开的全屏播放页。存在当前曲目时，导航栏上方显示正在播放条，包含封面、同行排列的歌名与歌手、播放状态和进度，右侧提供上一首、播放暂停、下一首和播放列表操作，点击歌曲信息进入全屏播放页；全屏播放页打开时隐藏导航与播放条。除全屏播放页外所有页面常驻底部导航，并为播放条、导航栏和安全区预留滚动空间。“我的”页顶部使用「我的喜欢 / 我的歌单 / 收藏的歌单」三个集合分区，默认直接展示全部喜欢歌曲，自建歌单与收藏歌单以歌单列表展示；点击右侧搜索按钮时，header 通过动画切换为搜索框并自动聚焦，提交非空关键词后进入搜索结果页。歌单广场将平台收进一级分类行最左侧的下拉选择，一级分类直接加载歌单列表；一级分类包含二级菜单时，先在歌单区域平铺展示全部二级标签，选择标签后整组标签收缩到一级分类下方并加载对应歌单。从“我的”或歌单广场进入歌单详情再返回时，由共享路由保留分区和筛选条件，`KeepAlive` 与 `src/ui/shared/usePageScroll.js` 保留已展示列表和滚动位置。首页、歌单、排行榜等页面继续使用统一搜索式 header：左侧菜单、中间搜索框、右侧个人入口；搜索框聚焦后右侧切换为搜索按钮。header 背景延伸进系统状态栏，内容纵向滚动后进一步加深并吸顶。全屏播放页顶部展示歌曲名、歌手和专辑，右上角显示实际音频源与音质；封面下方按剩余空间自适应显示同步歌词，进度条上方提供播放队列、喜欢和歌词/封面切换，底部保留进度拖动、随机/循环和播放控制，不显示音量控制。
- 两端歌单详情统一使用 `#/playlist/remote/<平台>/<编号>`（歌单广场与收藏歌单）、`#/playlist/local/<歌单编号>`（自建歌单）和 `#/playlist/liked`（我喜欢的音乐）。手机端由 `MobilePlaylistDetailPage` 统一渲染自适应封面、歌单信息和曲目列表。公开歌单保留收藏与 Fork，自建/喜欢歌单保留封面操作，自建歌单额外保留编辑与删除；旧 `#/playlist/<平台>/<编号>`、`#/library/playlist/<编号>` 和 `#/library/liked` 仅作兼容解析。
- 手机端入口支持 `?ui=mobile`、移动端 User-Agent 和 `max-width: 760px` 自动切换。`pnpm dev-m` 通过 `tauri.mobile-preview.conf.json` 仅调整桌面预览窗口尺寸。桌面与预览使用 WebView `Audio`。音频后端由运行平台决定，与 UI 布局无关。
- 手机横屏由 CSS 适配，左右留出安全区。全屏播放器左侧展示封面或滚动歌词，右侧展示歌曲信息和播放控制。验证时在播放页、队列和封面裁剪中往返切换横竖屏，检查当前歌词定位、按钮可达性和裁剪范围。
- 定时关闭是本机单次播放任务。`playerStore.setSleepTimer` 接受 1 至 720 分钟，0 取消。切歌和暂停期间继续计时，清空队列时取消。WebView 使用截止时间，到期走播放器暂停逻辑。Android 通过 `android_playback` 的 `timer` 操作由原生 `PlaybackService` 按 `elapsedRealtime` 计时，使用 `sleepDeadline` 快照更新界面。验证时覆盖锁屏、恢复前台、切歌、重新计时及取消。
- `src/logic/mediaSession.js` 将系统媒体指令转给 `playerStore`。桌面主窗口通过 `desktop-playback` capability 的 `update_now_playing` 命令发布状态，`playback/now_playing.rs` 通过 `playwire` 接入 macOS Now Playing、Windows SMTC 和 Linux MPRIS，清空队列时释放会话。封面仅传已校验的图片数据。浏览器预览使用 Web Media Session API。
- `playback/stream.rs` 按需读取音频，复用 HTTP 连接和有限的内存缓冲，远距离跳转依赖音源支持 Range。WebView 使用短期 token 分段请求，主窗口通过 `close_media_stream` 按 token 释放旧流。Android `AudioStream.kt` 通过 `jni` 和 `playback/android_reader.rs` 将 `MediaDataSource` 的读取请求交给同一 Rust 读取器。解码器只持有当前流编号，切换或停止时中断等待中的读取。
- 点歌调用 `playerStore.playFromList`，以当前列表为队列，同曲继续原进度。Android 由 `src/logic/androidPlayback.js` 串行发出控制命令，`playback/android.rs` 维护已校验队列镜像，复用音乐源解析、预取和短期媒体 token。后台曲终、系统上下曲、暂停恢复、音频焦点和耳机断开处理由 `PlaybackService` 负责，通过带队列版本、指令序号和事件序号的快照同步到前端。播放确认、失败换源与取消必须在 WebView 挂起时继续工作。
- Android `android-playback` capability 仅授权主窗口调用 `android_playback` 和 `android_predict`。非导出的 `mediaPlayback` 服务使用 `FOREGROUND_SERVICE` 和 `FOREGROUND_SERVICE_MEDIA_PLAYBACK` 发布系统媒体会话和通知，`WAKE_LOCK` 用于按防休眠设置保持 CPU 唤醒。Android 输出设备与声道由系统管理。验证时用至少三首歌测试退后台、锁屏自动切歌、系统控制、回到前台同步、连续切歌和停止清理。
- 手机端 WebView 必须禁用双指缩放、双击缩放和 WebView 内置缩放控件：Android 在 `MainActivity.onWebViewCreate` 中关闭缩放，前端同时固定 viewport 并使用 `touch-action` 和触摸手势守卫覆盖其他 WebView 环境；不得因此禁用页面正常的纵向与横向滚动。
- 桌面端 Tauri 窗口关闭系统装饰（`decorations: false`），窗口控制按钮和拖动区域由桌面 UI 自己提供；可拖动区域使用 `data-tauri-drag-region`，必须避开按钮、输入框等交互元素。关闭、最小化和最大化按钮支持 `windows` / `macos` 两套样式，样式保存在 `app_settings`；未保存时 macOS 使用 macOS 样式，其他系统使用 Windows 样式。
- 桌面端使用 Tauri 的 `tray-icon` feature。关闭主窗口只隐藏、不销毁 WebView；从托盘恢复原窗口或明确退出。窗口控制权限由 `desktop-window` capability 仅授予桌面 `main` 窗口，托盘不向前端开放。普通窗口在透明背景上裁出圆角，最大化或全屏时取消裁切。
- 主进程负责文件系统、媒体扫描、SQLite 持久化和平台 API；外部歌单收藏、自定义音乐源配置和应用设置等持久化数据通过 `src-tauri/src/storage/` 管理，数据库使用版本化迁移并放在系统应用数据目录。应用设置使用 `app_settings` KV 表保存，Rust 设置服务负责校验值并合并默认配置；未保存语言时按系统首选语言匹配支持列表，自动检测结果不写入数据库，无法匹配时回退 `en-US`。五个内置平台的默认显示名固定为小莪音乐、小枸音乐、ICQ音乐、某某云音乐和小沽音乐，可通过系统设置按平台 ID 自定义；平台 ID 与显示名必须分离，搜索、歌单、榜单和播放界面统一从设置状态解析展示名，不得直接使用接口返回的 `source_name` 或硬编码原名。前端由 `src/logic/settingsStore.js` 和 `src/logic/userLibraryStore.js` 分别维护唯一的设置与用户歌单状态；渲染进程 UI 层只负责展示和用户操作，并通过明确的 store/service API 调用逻辑层。跨进程能力必须通过类型明确的 Tauri command 暴露。
- 本地歌单与“我喜欢的音乐”共用 `user_playlists` / `user_playlist_tracks` 数据模型；“我喜欢的音乐”是 `kind=liked` 的唯一系统歌单，不能删除或改名。歌单封面支持自动使用最后加入歌曲的封面、固定选择歌单内歌曲封面，以及经前端裁剪后以 Base64 保存的自定义封面；后端必须校验图片类型、Base64 内容和大小。搜索、排行榜和公开歌单详情中的歌曲通过统一轨道表喜欢/取消喜欢，Fork 公开歌单时复制完整曲目和封面到用户歌单。
- 自定义音乐源配置支持 URL 和本地 LX Music 脚本导入，由 Rust 侧完成协议、私网地址、大小和编码校验并存入 SQLite。启用后的音乐源同时参与播放地址解析，每个音乐源必须运行在独立 Rust worker 线程的 QuickJS runtime/context 中，并通过受限 `lx` API、受控计时器桥和 Rust HTTP 客户端访问网络；不得为音乐源创建隐藏 WebView，不得把脚本直接注入主窗口，也不得向脚本开放通用网络、文件或系统权限。QuickJS 运行时必须限制内存、栈和执行时长，原生桥限制并发请求、载荷大小、事件队列和定时器参数。多个音乐源并行解析，首个成功候选先返回但其余候选继续保留；前端必须在音频稳定播放后确认会话，或在播放失败时请求下一个候选，切歌和停止必须取消会话。后台同一时间只允许一个解析会话，候选通道必须有界并设置硬超时，避免任务、候选和待响应记录无限累积。单个音乐源内部按音质候选降级，全部失败时按启用顺序汇总可恢复错误。解析响应必须校验来源音乐源、脚本版本和运行实例，不能让旧实例或一个脚本完成另一个音乐源的请求。
- 在线播放命令 `resolve_music_url` 由 Rust 校验平台、音质、曲目 ID 和播放元数据；解析出的媒体地址必须登记为短期 token，通过 `strmusic-media` 协议只向主 WebView 提供，不得让前端直接加载任意外部媒体地址。桌面端使用 `strmusic-media://localhost/<token>`；Android 使用 Tauri/Wry 的 `http://strmusic-media.localhost/<token>` workaround。自定义音乐源播放已覆盖桌面端和 Android；iOS 尚未验证。
- Android WebView 对 Wry 的 `*.localhost` 自定义协议仍会读取应用级 `usesCleartextTraffic`，因此 release 构建必须打开该开关，域名级 network-security-config 不能替代这一行为。网络安全配置仍需保持默认禁止明文流量，只对 `strmusic-media.localhost` 放行，并依靠 CSP 的 `media-src` 白名单限制 WebView 可加载的 HTTP 媒体地址；普通外网请求继续由 Rust HTTP 客户端处理。
- 播放队列、当前曲目、播放/暂停、进度、循环、随机和音量由 `src/logic/playerStore.js` 统一维护；UI 只调用 store 方法，不直接维护第二份播放状态。音频加载与切歌使用 generation 标记避免快速操作产生竞态。当前曲目解析成功后应优先预取下一首、再预取上一首，列表循环时支持首尾相邻；切到下一首时应保留未失败的当前地址供上一曲复用。预取地址在缓存前必须由 Rust 侧做受控 Range 探测，验证 HTTP 状态、大小、音频 MIME 和常见文件头；不可播放时继续尝试该音源的其他音质及后续音源，不能把坏地址写入预取缓存。歌单详情页停留后应静默预测「播放全部」并优先预热前两首，离开页面必须撤销预测。预取缓存必须有界（最多 4 项），并在停止播放、队列变化和音质优先级变化时清理失效项；随机播放不预取。预取不能创建额外解析会话，切歌或离页后的旧预取结果必须丢弃。播放设置中的防休眠、音质优先级、最大声道数和音频输出设备同样由逻辑层应用；音质优先顺序默认 `320k → 128k → flac → flac24bit`，防休眠通过 Rust 命令和 `keepawake` 系统断言管理，音频输出设备能力依赖当前 WebView 的 `setSinkId` 支持。
- 音乐平台搜索请求和响应解析放在 Rust 主进程；外部命令只能调用 `src-tauri/src/MusicSourceAdapter` 中的中转接口，由中转层归一化请求并选择 `platforms/<platform>/` 下的具体适配器。各平台通过 `MusicSourceAdapter` trait 适配到统一搜索结果，前端只负责搜索输入、路由、结果展示和分页。
- 歌单广场和排行榜共用 `src/logic/platformOptions.js` 中的 `discoveryPlatforms`，按 `wy → kg → tx → kw → mg` 展示。两端首页精选歌单、榜单和桌面歌单预加载都取首个平台作为默认数据源。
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
