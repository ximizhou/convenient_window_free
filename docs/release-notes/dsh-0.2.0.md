# 便捷窗口 DSH 插件 · 0.2.0

在 DeepSeek Harness 侧栏管理窗口，内置窗口引擎同步至 **0.6.12**。

本页对应 GitHub 预发行候选，等待用户确认 DSH 实际使用体验。npm 与市场正式发布分别进行；GitHub 有附件不代表市场已经提供本版更新。

## 本次更新

- 同步 0.6.12 的拖拽与空载性能优化，置顶图钉在窗口静止时自动降频。
- 更新共享设置页的中英文文案、单复数和交互细节；切换语言时，OCR 与连接测试等状态提示同步更新。
- 复用 0.6.12 的原生宿主模块与退出处理，保留 DSH 独立的配置、登录项和进程所有权。

## 安装与升级

适用环境：**Windows 11 x64、DSH 0.2.2-rc.5**。插件包号为 **0.2.0**，包内产品和助手版本为 **0.6.12**。其他宿主版本需另行验收。

从本页下载 `dsh-convenient-window-0.2.0.tgz`，从托盘退出 DSH，在下载目录打开 PowerShell：

```powershell
$pkg = (Resolve-Path -LiteralPath '.\dsh-convenient-window-0.2.0.tgz').Path
dsh plugin --profile desktop add "file:$pkg" --ignore-scripts
```

使用原来的 `desktop` profile，直接覆盖安装同名插件。重开 DSH 后检查设置与功能总开关。日常安装保持联网，其他插件的依赖可能需要核对，不添加 `--offline`。

npm 提供本版后，也可固定安装：

```powershell
dsh plugin --profile desktop add dsh-convenient-window@0.2.0 --ignore-scripts --registry=https://registry.npmjs.org/
```

npm 尚未提供本版时，使用上面的 GitHub 附件。不要依赖 `latest` 或 `beta` 猜测当前安装目标。

## 校验与使用边界

- 下载包的字节数、SHA-256 和构建来源见本页附件 `release-manifest.json` 与 `SHA256SUMS`。助手四件套固定到 0.6.12 正式资产，不会运行时追随远端最新版。
- 与桌面版、uTools 共用窗口引擎单实例边界；先在原宿主关闭助手，再启用 DSH 插件。
- 配置按 DSH profile 独立保存。首次安装总开关关闭；升级保留已有配置，不自动同步其他宿主。
- 真实 UAC/登录、多屏/DPI、OCR 语言包和任务栏效果仍需在使用环境验证。程序尚未代码签名。

[本版源码](https://github.com/ximizhou/convenient_window_free/tree/dsh-v0.2.0/apps/dsh-plugin) · [安装与维护指南](https://github.com/ximizhou/convenient_window_free/blob/dsh-v0.2.0/apps/dsh-plugin/README.md) · [桌面 0.6.12](https://github.com/ximizhou/convenient_window_free/releases/tag/v0.6.12)
