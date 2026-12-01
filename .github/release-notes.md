跨平台 StrMusic 构建，由 GitHub Actions 在标签发布后自动生成。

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
