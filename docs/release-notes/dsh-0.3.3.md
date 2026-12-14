# 便捷窗口 DSH 插件 · 0.3.3

## 支持 DeepSeek Harness 0.3.0-rc.2

如果升级 DSH 后，便捷窗口 0.3.2 因版本不兼容而停用，直接升级插件即可。不用先卸载，也不用添加版本豁免。沿用原来的 `desktop` 配置，保留设置和布局偏好。

插件仍内置 **0.6.14** 窗口引擎。Windows x64 上同时支持 DSH `0.3.0-rc.2`、`0.3.0-rc.1`、`0.2.2-rc.5` 和 `0.2.2-rc.1`。独立桌面版和 uTools 无需更新。

### 安装或升级

首次安装请先启动一次 DSH。然后从系统托盘退出 DSH，在 PowerShell 执行：

```powershell
dsh plugin --profile desktop add dsh-convenient-window@0.3.3 --ignore-scripts --registry=https://registry.npmjs.org/
```

也可以下载本页附件 `dsh-convenient-window-0.3.3.tgz`，在下载目录执行：

```powershell
$pkg = (Resolve-Path -LiteralPath '.\dsh-convenient-window-0.3.3.tgz').Path
dsh plugin --profile desktop add "file:$pkg" --ignore-scripts
```

重启 DSH，在侧栏打开 `dsh-convenient-window`。首次安装时功能总开关默认关闭。社区目录可能稍后才会显示新版本。

---

## What's new · DSH 0.3.0-rc.2 support

If DSH disabled plugin 0.3.2 after a host upgrade, install 0.3.3 in the same `desktop` profile. There is no need to uninstall or grant a version exemption. Exit DSH from the system tray, run either PowerShell command above, then reopen the sidebar.

The Windows x64 package retains support for `0.3.0-rc.1`, `0.2.2-rc.5` and `0.2.2-rc.1`. The bundled window engine stays at `0.6.14`. See `SHA256SUMS` and `release-manifest.json` for the archive checksum and build source.
