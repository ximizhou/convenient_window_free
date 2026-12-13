# 便捷窗口 DSH 插件 · 0.3.1

## 本次更新

### 支持 DeepSeek Harness 0.3.0-rc.1

升级 DSH 后，可从侧栏打开便捷窗口、查看助手状态并修改设置。面板和控制接口使用新版宿主提供的登录身份，只接受已认证的本机所有者请求。旧版 DSH 继续使用原来的认证方式。

插件内置的窗口引擎仍为 **0.6.13**。保留[悬浮收纳与 WebDAV 配置同步](https://github.com/ximizhou/convenient_window_free/releases/tag/dsh-v0.3.0)，不需要重新下载助手或升级独立桌面版。

## 安装或升级

适用于 Windows x64。支持 DSH `0.3.0-rc.1`、`0.2.2-rc.5`、`0.2.2-rc.1`。本次在 `0.3.0-rc.1` 上完成桌面实装、侧栏导航、语言切换、助手连接、最小化、重启和卸载验证。

首次安装先运行一次 DSH。升级前建议导出设置，使用原来的 `desktop` 配置。从系统托盘完全退出 DSH，下载本页附件 `dsh-convenient-window-0.3.1.tgz`，在下载目录打开 PowerShell：

```powershell
$pkg = (Resolve-Path -LiteralPath '.\dsh-convenient-window-0.3.1.tgz').Path
dsh plugin --profile desktop add "file:$pkg" --ignore-scripts
```

重启 DSH，从侧栏进入 `dsh-convenient-window`。首次安装默认关闭功能总开关。一次只在一个宿主中启用窗口助手。

**升级遇到回滚？** 如果日志末尾出现 `installation rejected` 和 `restored package.json`，说明整次安装已撤销。请先检查日志点名的插件是否兼容当前 DSH，升级它后再试。仅有其他插件的兼容警告不代表本次安装失败。

## 校验

安装包共 7,248,399 字节，SHA-256 为 `dddfbbf347368a4966dce8440d5c134c32fe545f43ab7ecbde364c2eb44b4e79`。构建提交为 `7bd15025568bd84bc5271267ad5901e7dc55e02f`。另见附件 `release-manifest.json` 与 `SHA256SUMS`。程序尚未签名。

[本版源码](https://github.com/ximizhou/convenient_window_free/tree/dsh-v0.3.1/apps/dsh-plugin) · [安装与维护指南](https://github.com/ximizhou/convenient_window_free/blob/main/apps/dsh-plugin/README.md) · [桌面 0.6.13](https://github.com/ximizhou/convenient_window_free/releases/tag/v0.6.13)
