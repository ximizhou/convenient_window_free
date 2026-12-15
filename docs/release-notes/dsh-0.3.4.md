# 便捷窗口 DSH 插件 · 0.3.4

### 拖拽缩放

在「设置 → 功能入口 → 备用入口」打开「拖拽缩放」，可分别设置移动和缩放的按键，不必再瞄准标题栏或边框。底栏最多六项，运行中心固定显示；其余入口可随时调换。

### 悬浮收纳与开关

开启「仅图标中心触发」后，图标内部留白也可触发，只有最外圈留给拖动。关闭上级开关后，下级选项变灰并保留原设置。

### 后台同步

内置 0.6.15 窗口引擎。WebDAV 同步较慢时，仍可查看状态、启动和停止助手。支持 Windows x64 的 DSH 0.3.0-rc.2。

### 安装或升级

首次使用先启动一次 DSH。下载本页的 `dsh-convenient-window-0.3.4.tgz`，从托盘退出 DSH，在下载目录打开 PowerShell，执行：

```powershell
$pkg = (Resolve-Path -LiteralPath '.\dsh-convenient-window-0.3.4.tgz').Path
dsh plugin --profile desktop add "file:$pkg" --ignore-scripts
```

重新启动 DSH，在侧栏打开 `dsh-convenient-window`。升级沿用原配置。首次安装需手动开启功能总开关。

## What's new

**Move and resize** has a separate panel under Settings → Feature entries → Spare entries. Keep up to six tabs, including Center. **Floating Stash** accepts clicks on the inner padding while reserving the rim for dragging. Slow WebDAV requests no longer block helper controls. To install or upgrade, exit DSH from the tray, run the command above beside the downloaded archive, then reopen DSH.
