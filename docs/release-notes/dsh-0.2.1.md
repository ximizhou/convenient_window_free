# 便捷窗口 DSH 插件 · 0.2.1

在 DeepSeek Harness 侧栏管理窗口，内置窗口引擎保持 **0.6.12**。

## 本次更新

- 新增 **DSH 0.2.2-rc.1** 安装兼容声明（`0.2.2-rc.1 || 0.2.2-rc.5`），不再在安装阶段拦截 `0.2.2-rc.1` 宿主。
- 首次启动默认跟随**系统语言**，不再自动覆盖或写入未选语言；用户显式切换的中英文偏好继续优先保留，修复首次切语言可能触发冲突的问题。
- 增强 DSH 宿主适配层与设置持久化健壮性：补齐原生桥与前端请求超时、取消提交保护、损坏配置文件自动隔离备份、视图与设置写入队列分离及重连退避。
- 修复卸载期间的异步保存、同一配置的并发覆盖和命令确认后的旧版本写入；损坏配置恢复时停止所属助手。
- 「运行命令」使用本地草稿，按 Enter 或移开焦点后提交完整内容；支持中文输入法组合，修复手势修饰键切换时的草稿同步。
- 补齐无需原生二进制的生命周期回归测试，以及 Windows 原生构建、包完整性、离线安装与进程退出校验。

## 贡献者

感谢 [@zeki520](https://github.com/zeki520) 在 [#34](https://github.com/ximizhou/convenient_window_free/pull/34)、[#35](https://github.com/ximizhou/convenient_window_free/pull/35)、[#36](https://github.com/ximizhou/convenient_window_free/pull/36) 中贡献的 DSH rc.1 兼容修复、原生桥和设置生命周期加固、完整命令草稿与输入法处理、Windows 打包门禁及验证记录。#34 / #35 的核心改动经择取整合并保留联合作者署名；#36 保留原始作者提交。

## 安装与升级

适用环境：**Windows 11 x64、DSH 0.2.2-rc.1 / 0.2.2-rc.5**（本机完整桌面验收宿主为 `0.2.2-rc.5`；`0.2.2-rc.1` 已完成安装与控制面适配验证）。插件包号为 **0.2.1**，包内产品和助手版本为 **0.6.12**。

从本页下载 `dsh-convenient-window-0.2.1.tgz`，从托盘退出 DSH，在下载目录打开 PowerShell：

```powershell
$pkg = (Resolve-Path -LiteralPath '.\dsh-convenient-window-0.2.1.tgz').Path
dsh plugin --profile desktop add "file:$pkg" --ignore-scripts
```

使用原来的 `desktop` profile，直接覆盖安装同名插件（从 `0.2.0` 或 `0.2.0-beta.3` 升级均保留已有设置）。重开 DSH 后检查设置与功能总开关。日常安装保持联网，其他插件的依赖可能需要核对，不添加 `--offline`。

若安装过此前的 **0.2.1 预发布候选**，先执行 `dsh plugin --profile desktop remove dsh-convenient-window`，再安装本页正式附件，避免同版本缓存沿用旧包；移除插件保留 profile 设置。本次正式包为 **6,369,098 字节**，SHA-256 为 `85c2ac77f51c1378edd94f793442ec9244a9a6f42891e4fc2f911233cd891b23`，构建源码为 `00a2d80bb217f8dd5444cd0f9dc91c0f78b9ea94`。

npm 已提供本版，`latest` 指向 `0.2.1`。也可固定安装：

```powershell
dsh plugin --profile desktop add dsh-convenient-window@0.2.1 --ignore-scripts --registry=https://registry.npmjs.org/
```

## 校验与使用边界

- 下载包的字节数、SHA-256 和构建来源见本页附件 `release-manifest.json` 与 `SHA256SUMS`。助手四件套固定到 0.6.12 正式资产，不会运行时追随远端最新版。
- 与桌面版、uTools 共用窗口引擎单实例边界；先在原宿主关闭助手，再启用 DSH 插件。
- 配置按 DSH profile 独立保存。首次安装总开关关闭；升级保留已有配置，不自动同步其他宿主。
- 真实 UAC/登录、多屏/DPI、OCR 语言包和任务栏效果仍需在使用环境验证。程序尚未代码签名。

[本版源码](https://github.com/ximizhou/convenient_window_free/tree/dsh-v0.2.1/apps/dsh-plugin) · [安装与维护指南](https://github.com/ximizhou/convenient_window_free/blob/dsh-v0.2.1/apps/dsh-plugin/README.md) · [桌面 0.6.12](https://github.com/ximizhou/convenient_window_free/releases/tag/v0.6.12)
