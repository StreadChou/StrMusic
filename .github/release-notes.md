跨平台 StrMusic 构建，由 GitHub Actions 在标签发布后自动生成。

## 本版本

- 支持在 Android 后台播放音乐，并通过锁屏媒体控件、通知栏控制播放。
- 支持将音乐库同步到 WebDAV、OpenList 的 WebDAV 接口或 S3 兼容存储，并提供冲突处理与本地恢复记录。
- 支持导出同步配置文件或二维码，在手机扫码导入；配置内凭据为明文，请谨慎传递。
- 桌面端接入系统媒体控制，并改进多音源切换、预取和播放失败恢复。

## 下载

- Windows：x64 / ARM64 的 `.msi` 和 NSIS `.exe`
- macOS：Intel / Apple Silicon 的 `.dmg`
- Linux x86_64：`.AppImage`、`.deb`、`.rpm`
- Android：`StrMusic-arm64-v8a.apk` 和 `StrMusic-universal.apk`

## 说明

- 桌面安装包未做代码签名。macOS 首次打开可能需要在系统设置中允许，Windows 可能显示 SmartScreen 提示。
- Android APK 必须签名；未配置持久 keystore 时使用一次性测试证书，跨版本覆盖安装需要先卸载旧版本。
- 当前发布不包含应用内自动更新。
- 所有平台构建成功并通过资产校验后，Release 才会从 draft 自动发布；任一平台失败时 Release 会保持 draft。
