# 便捷窗口 DSH 插件 0.3.7

## 支持 DSH 0.3.0-rc.5

本次适配 DeepSeek Harness Windows x64 稳定通道的 `0.3.0-rc.5`，沿用 0.6.16 窗口引擎。请在原有的 `desktop` 配置中直接升级，以保留设置。无需卸载或添加版本豁免。

退出系统托盘中的 DSH，在 PowerShell 中运行下列命令，然后重新打开 DSH，从侧栏进入便捷窗口。

```powershell
dsh plugin --profile desktop add dsh-convenient-window@0.3.7 --ignore-scripts --registry=https://registry.npmjs.org/
```

也可使用 GitHub 附件，[查看安装步骤](../../apps/dsh-plugin/README.md#安装)。

## What's new in 0.3.7

Adds support for DeepSeek Harness `0.3.0-rc.5` on Windows x64 with the existing 0.6.16 window engine. Upgrade in the same `desktop` profile to preserve settings, then reopen DSH and select the plugin from the sidebar.
