# 便捷窗口 DSH 插件 · 0.3.0

在 DeepSeek Harness 侧栏管理窗口，内置 **0.6.13** 窗口引擎。

## 本次更新

### 新增：悬浮收纳

把常看的聊天窗口或参考资料收成一个小图标，需要时再展开。在「悬浮收纳」里绑定鼠标手势或触发角，就能收纳当前窗口。

- 默认单击图案展开，白边可拖动。开启「悬停展开」后，停留 300 毫秒即可预览；只看不点，移开就收起。
- 移动窗口时，图标跟着走。把图标拖到屏幕边缘松手，它会藏入一半，默认不透明度为 50%。普通图标、贴边图标和展开窗口的不透明度可以分别调整。
- 再次触发收纳，或点图标右上角的 **×**，即可恢复窗口，不会关闭应用。

### 新增：WebDAV 配置同步

在「设置 → WebDAV 云同步」连接自己的服务器，跨设备同步功能设置、手势、主题和语言。首次同步由你选择上传或下载；自动同步默认关闭，两端都改过时会暂停。

显示器布局、窗口布局、功能总开关、启动选项与权限保留在各自设备上。

**界面改进**：拉开配置管理与云同步区域的间距，减少误触。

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
