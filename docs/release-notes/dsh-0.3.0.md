# 便捷窗口 DSH 插件 · 0.3.0

在 DeepSeek Harness 侧栏管理窗口，内置 **0.6.13** 窗口引擎。

## 本次更新

- **悬浮收纳**：把窗口收成一个小图标。默认单击图案展开，白边可拖动。启用悬停后，默认等待 300 毫秒展开，移开即收起。点击小叉退出收纳，不关闭应用。
- 图标随窗口移动，触到屏幕边缘后半隐藏，默认贴边不透明度 50%。可分别设置普通图标、贴边图标和展开窗口的不透明度。
- **WebDAV 配置同步**：在自己指定的服务器上同步功能设置、手势、主题和语言。显示器布局、窗口布局、总开关、启动选项和权限仍留在本机。
- 调整配置管理和云同步之间的间距，减少误触。

## 安装或升级

适用于 Windows 11 x64，声明兼容 DSH `0.2.2-rc.1` 及 `0.2.2-rc.5`。本版真实桌面安装、导航、语言切换、最小化、重启和卸载验证使用 `0.2.2-rc.5`。

首次安装请先打开一次 DSH，让它创建 `desktop` 配置。然后从系统托盘退出 DSH，下载本页的 `dsh-convenient-window-0.3.0.tgz`，在下载目录打开 PowerShell：

```powershell
$pkg = (Resolve-Path -LiteralPath '.\dsh-convenient-window-0.3.0.tgz').Path
dsh plugin --profile desktop add "file:$pkg" --ignore-scripts
```

重新打开 DSH，从侧栏进入 `dsh-convenient-window`。首次安装默认关闭总开关。已有用户使用原来的 profile 安装，建议先导出设置备份。一次只在一个宿主中启用窗口助手。

## 校验

安装包共 7,247,584 字节，SHA-256 为 `1cdea8a8c4bc3598023e1e84eaeefefa3a7efbc6f4394de1b73b4c1fd6eaabc1`。构建提交为 `66b75439e4820ab962f086b0fa7f05e44ca46f74`。另见附件 `release-manifest.json` 与 `SHA256SUMS`。程序尚未签名。

[本版源码](https://github.com/ximizhou/convenient_window_free/tree/dsh-v0.3.0/apps/dsh-plugin) · [安装与维护指南](https://github.com/ximizhou/convenient_window_free/blob/dsh-v0.3.0/apps/dsh-plugin/README.md) · [桌面 0.6.13](https://github.com/ximizhou/convenient_window_free/releases/tag/v0.6.13)
