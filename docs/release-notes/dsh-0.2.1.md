# 便捷窗口 DSH 插件 · 0.2.1

在 DeepSeek Harness 侧栏管理窗口，内置窗口引擎保持 **0.6.12**。

## 本次更新

- 新增 **DSH 0.2.2-rc.1** 安装兼容声明（`0.2.2-rc.1 || 0.2.2-rc.5`），不再在安装阶段拦截 `0.2.2-rc.1` 宿主。
- 首次启动默认跟随**系统语言**，不再自动覆盖或写入未选语言；用户显式切换的中英文偏好继续优先保留，修复首次切语言可能触发冲突的问题。
- 增强 DSH 宿主适配层与设置持久化健壮性：补齐原生桥与前端请求超时、取消提交保护、损坏配置文件自动隔离备份、视图与设置写入队列分离及重连退避。

感谢社区贡献者 [@zeki520](https://github.com/zeki520) 在 PR #34 / #35 中提供的兼容性验证与适配层健壮性改进思路。

## 安装与升级

适用环境：**Windows 11 x64、DSH 0.2.2-rc.1 / 0.2.2-rc.5**（本机完整桌面验收宿主为 `0.2.2-rc.5`；`0.2.2-rc.1` 已完成安装与控制面适配验证）。插件包号为 **0.2.1**，包内产品和助手版本为 **0.6.12**。

从本页下载 `dsh-convenient-window-0.2.1.tgz`，从托盘退出 DSH，在下载目录打开 PowerShell：

```powershell
$pkg = (Resolve-Path -LiteralPath '.\dsh-convenient-window-0.2.1.tgz').Path
dsh plugin --profile desktop add "file:$pkg" --ignore-scripts
```

使用原来的 `desktop` profile，直接覆盖安装同名插件（从 `0.2.0` 或 `0.2.0-beta.3` 升级均保留已有设置）。重开 DSH 后检查设置与功能总开关。日常安装保持联网，其他插件的依赖可能需要核对，不添加 `--offline`。

npm 提供本版后，也可固定安装：

```powershell
dsh plugin --profile desktop add dsh-convenient-window@0.2.1 --ignore-scripts --registry=https://registry.npmjs.org/
```

## 校验与使用边界

- 下载包的字节数、SHA-256 和构建来源见本页附件 `release-manifest.json` 与 `SHA256SUMS`。助手四件套固定到 0.6.12 正式资产，不会运行时追随远端最新版。
- 与桌面版、uTools 共用窗口引擎单实例边界；先在原宿主关闭助手，再启用 DSH 插件。
- 配置按 DSH profile 独立保存。首次安装总开关关闭；升级保留已有配置，不自动同步其他宿主。
- 真实 UAC/登录、多屏/DPI、OCR 语言包和任务栏效果仍需在使用环境验证。程序尚未代码签名。

[本版源码](https://github.com/ximizhou/convenient_window_free/tree/dsh-v0.2.1/apps/dsh-plugin) · [安装与维护指南](https://github.com/ximizhou/convenient_window_free/blob/dsh-v0.2.1/apps/dsh-plugin/README.md) · [桌面 0.6.12](https://github.com/ximizhou/convenient_window_free/releases/tag/v0.6.12)
