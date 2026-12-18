# 便捷窗口 DSH 插件 0.3.5

## 支持 DSH 0.3.0-rc.4 和 0.3.0-rc.3

如果更新 DeepSeek Harness 后，侧栏里的便捷窗口因版本不兼容而停用，请在原来的 `desktop` 配置中直接升级插件。无需先卸载或添加版本豁免。设置和窗口布局排除名单会保留。

本次沿用 0.6.15 窗口引擎，继续支持 Windows x64 上的 DSH `0.3.0-rc.2`、`0.3.0-rc.1`、`0.2.2-rc.5` 和 `0.2.2-rc.1`。

## 安装或升级

首次使用请先启动一次 DSH。从系统托盘退出 DSH，在安装包所在目录打开 PowerShell，运行以下命令。

```powershell
$pkg = (Resolve-Path -LiteralPath '.\dsh-convenient-window-0.3.5.tgz').Path
dsh plugin --profile desktop add "file:$pkg" --ignore-scripts
```

重新打开 DSH，点击侧栏里的 **dsh-convenient-window**。首次安装时，功能总开关默认关闭。

## What's new in 0.3.5

The Windows x64 plugin now supports DeepSeek Harness `0.3.0-rc.4` and `0.3.0-rc.3` with the same 0.6.15 window engine. Exit DSH from the system tray, run the PowerShell commands above in the archive directory, then reopen the sidebar. Upgrading in the same `desktop` profile preserves settings and window layout exclusions without a version exemption.
