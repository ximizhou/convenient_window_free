# dsh-convenient-window · 便捷窗口第三方适配版

本分支由 **zeki520** 维护，适配包版本 **0.2.0-adapt.3**，兼容声明仅限 Windows x64 的 **DSH 0.2.2-rc.1 与 0.2.2-rc.5**。原作者与原项目为 [ximizhou/convenient_window_free](https://github.com/ximizhou/convenient_window_free)，基线为 `dsh-v0.2.0`（`e3c783dbdbfd637f6ded8d2ede024b142d83a95b`）。保留原作者署名及仓库许可证。

插件沿用上游桌面界面和助手，提供触发角、贴边隐藏、鼠标手势、窗口布局与启动项管理。本分支修改 DSH 适配层和打包检查；产品版本仍为 `0.6.12`，原生二进制逐字节复用上游发布物。完整说明见 [ADAPTATION.md](ADAPTATION.md)、[CHANGELOG.md](CHANGELOG.md) 和 [AUDIT-REPORT.md](AUDIT-REPORT.md)。

## 本版语言与更新

新安装首次打开默认简体中文，不受英文系统或 DSH 页面语言影响；已保存的中英文选择优先，英文仍可选择。默认语言不自动写入偏好。跟进官方 0.2.0 的共享前端、翻译及 0.6.12 helper，并保留 adapt.2 的宿主健壮性修复。

本版是独立第三方适配，而非原作者发行。

## 本地安装

从[个人 fork 的适配版 Release](https://github.com/zeki520/convenient_window_free/releases/tag/dsh-v0.2.0-adapt.3)下载明确版本的包。

保留下载或构建得到的 tarball。先从系统托盘退出 DSH，在安装包目录打开 PowerShell；若找不到 `dsh`，使用安装目录下 `resources/runtime/cli/bin/dsh.cmd` 的完整路径。

```powershell
$pkg = (Resolve-Path '.\dsh-convenient-window-0.2.0-adapt.3.tgz').Path
dsh plugin --profile desktop add "file:$pkg" --ignore-scripts
```

重新打开 DSH，在侧栏进入 `dsh-convenient-window`。配置保存在当前 profile 的 `convenient-window/`。保持 DSH 普通权限运行；助手管理员模式与登录自启在面板中由用户显式选择。

首次安装通常无需卸载；若曾安装旧包名 `dsh-plugin-convenient-window`，先在旧面板关闭登录自启，再移除旧包，避免重复运行。回滚时移除当前包并安装保留的旧 tarball，配置应先备份。

```powershell
dsh plugin --profile desktop remove dsh-convenient-window
```

## 兼容声明与验证边界

`engines.dsh` 声明为 `0.2.2-rc.1 || 0.2.2-rc.5`。本机实际验证宿主为 **0.2.2-rc.1**；rc.5 为上游声明的验证环境，未在本机运行；其他版本不在本版声明中。这些信息分别记录，版本区间本身不等于全区间运行验证。

HTTP 路由、认证、设置持久化与冲突处理有实测，前端适配模块有 VM 回归测试。热区、多屏 DPI、手势、截图/OCR、UAC 与登录自启的实际桌面体验仍需单独验收。原生桥退出码 78 表示权限前置条件不满足，特别是宿主已提权时；它不用于区分 CLI 与桌面启动方式。

## 开发与打包

```powershell
cd apps/dsh-plugin
npm ci
npm test
npm run prepack
npm pack --pack-destination ../../../_work
```

按 `runtime-assets.json` 准备上游 helper payload，并从上游 `0.2.0` tarball 取得 `lib/cw-dsh-native.exe`、`lib/native-identity.json` 和 `lib/NATIVE-NOTICES.txt`。这些二进制不提交进 Git。资产来源为 [上游插件发布页](https://github.com/ximizhou/convenient_window_free/releases/tag/dsh-v0.2.0) 与 [helper v0.6.12](https://github.com/ximizhou/convenient-window-helper-releases/releases/tag/v0.6.12)。

`prepack` 校验 exe、内嵌 HUD、notices 与明确复核过的本地原生输入指纹。原生源码或 HUD 构建结果变化会报错，要求重新复核或重编；此流程不将本地源码重新编译成 Rust exe。完整原生构建仍使用上游 `build:native` 流程，并应发布新的产品资产。

本分支尚未向 npm 或插件市场发布；安装请使用此适配版本的明确 tarball。原项目后续发布与本分支版本分开维护。
