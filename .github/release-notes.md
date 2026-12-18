## 本版本

- 重做手机和桌面系统设置。手机首页展示常用设置，支持逐层返回、拖动音质排序和实时歌词预览。
- 新增 GitHub 更新检查与安装包下载校验。手机端打开「系统设置 → 应用更新」，桌面端打开「系统设置 → 基本设置」。
- 音乐库启动时自动同步，随后每分钟检查一次。旧版同步源若提示「更新授权」，请补填一次 WebDAV 应用密码或 S3 密钥。
- 修复 OpenList 通过 HTTP 302 返回 HTTPS 直链时下载和回读校验失败的问题。

## 下载

- Windows：x64 / ARM64 的 `.msi` 和 NSIS `.exe`
- macOS：Intel / Apple Silicon 的 `.dmg`
- Linux x86_64：`.AppImage`、`.deb`、`.rpm`
- Android：`StrMusic-arm64-v8a.apk` 和 `StrMusic-universal.apk`

## 说明

- 桌面安装包未做代码签名。macOS 首次打开可能需要在系统设置中允许，Windows 可能显示 SmartScreen 提示。
- Android 的 ARM64 和通用版使用同一张长期签名证书。后续版本下载后打开 APK，选择「更新」即可覆盖安装。
- **Android 从 v0.0.2 迁移**需要卸载重装一次。卸载会清除本机数据，请先手动同步音乐库，确认成功并导出同步配置，另行备份设备设置和自定义音乐源。配置文件和二维码含明文凭据，请妥善保管。
