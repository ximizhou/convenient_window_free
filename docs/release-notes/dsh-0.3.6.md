# 便捷窗口 DSH 插件 0.3.6

## 使用统计

打开「设置 → 功能入口」，点击备用区的「使用统计」，查看操作次数、使用趋势与估算节省时间。常用时可将它拖入底栏。右侧的「操作明细」可按动作筛选。统计记录保存在本机的 DSH 配置中。

本版内置 0.6.16 窗口引擎，支持 Windows x64 上的 DSH 0.3.0-rc.4。升级使用原来的 desktop 配置，可以保留设置和窗口布局排除名单。

## 安装或升级

首次使用请先启动一次 DSH。从系统托盘退出 DSH，在安装包所在目录打开 PowerShell，运行以下命令。

```powershell
$pkg = (Resolve-Path -LiteralPath '.\dsh-convenient-window-0.3.6.tgz').Path
dsh plugin --profile desktop add "file:$pkg" --ignore-scripts
```

重新打开 DSH，点击侧栏里的 **dsh-convenient-window**。首次安装时，功能总开关默认关闭。

## What’s new in 0.3.6

### Usage Statistics

Open Settings → Feature navigation and choose Usage Statistics from the spare row. You can pin it to the bottom bar. See action counts, usage trends, estimated time saved and a breakdown by action. Usage records stay in your local DSH profile.

This release includes the 0.6.16 window engine and supports DSH 0.3.0-rc.4 on Windows x64. Use the PowerShell commands above to install or upgrade in your existing desktop profile and keep your settings.
