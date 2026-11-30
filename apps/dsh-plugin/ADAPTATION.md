# 第三方适配说明

本分支由 **zeki520** 维护，适配包为 **dsh-convenient-window@0.2.0-adapt.3**。原作者、桌面产品和助手来自 [ximizhou/convenient_window_free](https://github.com/ximizhou/convenient_window_free)，适配 fork 为 [zeki520/convenient_window_free](https://github.com/zeki520/convenient_window_free)。保留原作者署名和原许可证。

## 本次上游基线

| 来源项 | adapt.3 对应值 |
| --- | --- |
| 上游正式标签 | `dsh-v0.2.0` |
| 插件基线提交 | `e3c783dbdbfd637f6ded8d2ede024b142d83a95b` |
| 上游插件包 | `dsh-convenient-window@0.2.0` |
| 产品和助手 | `0.6.12` |
| 原生发布物 | [上游 v0.6.12](https://github.com/ximizhou/convenient-window-helper-releases/releases/tag/v0.6.12) |
| 适配包 | `dsh-convenient-window@0.2.0-adapt.3` |

历史 adapt.2 基于 `dsh-v0.2.0-beta.3` / `9021bdc9ed346492f9bbfdd1ea23e3e823173d96`，产品和助手为 `0.6.11`。该旧基线及其测试结果仅作历史记录，不代表 adapt.3 已完成验证。

## 宿主版本与语言规则

`engines.dsh` 精确为 `0.2.2-rc.1 || 0.2.2-rc.5`，只包含这两个版本。历史 adapt.1/adapt.2 的 `>=0.2.2-rc.1 <0.3.0` 宽范围不再用于本次发布。rc.1 的隔离 profile 无豁免安装与静态/控制面 HTTP 断言已完成；rc.5 仅为上游声明环境，本地未执行。

首次使用且没有有效的已存语言时，界面显示中文；英文浏览器语言或英文宿主 hint 均不覆盖这一默认值。显式存储的英文偏好继续生效。默认中文只属于当前会话，不自动持久化；无持久化视图时 CAS previous 仍为 `null`，后续显式保存以 committed 快照为准。

## 保留的 adapt.2 修复

- 宿主响应先序列化后写头；鉴权异常时关闭请求，保留 loopback、宿主会话认证与请求头限制。
- 设置与视图重读磁盘；坏文件以唯一名称 rename 隔离，隔离失败显式返回错误。
- 原生桥筛选环境变量并处理 spawn/exit、readline 和 pending；普通请求默认 10 秒、交互请求 120 秒，超时结束对应原生会话。
- 保存等待原生确认后、落盘前检查取消信号，避免迟到提交；前端普通/交互期限分别为 15 秒/135 秒，保存与视图写入使用独立队列。
- committed 视图与显示 prefs 分离；冲突后刷新快照，排队写入使用最新 committed；会话语言不充当持久化 CAS 基线。
- 导入校验 schemaVersion/enabled/hotzones；文件控件进入 DOM 后使用并清理；观察流有限退避，卸载时取消。
- Storage removeItem/clear 只影响本地会话；iframe 根路径与 sandbox 保留，同源且允许脚本的 sandbox 不构成独立权限隔离边界。

## 原生发布物复用

本次复用上游 0.6.12 原生二进制，未重新编译；本机没有 cargo/rustc。与本次上游标签相比，原生源码差异仅为 `native/build.rs` 的 rerun 构建依赖声明，不涉及原生行为修改。

| 身份项 | 字节数 | SHA-256 |
| --- | --- | --- |
| 上游原生 exe | 9,771,520 | `92880e1fe2fedeed9fd4c323158b940da280060bd47366d9ce372990d3410d42` |
| exe 内嵌 HUD | 159,410 | `5ad6710b3ed8cf764dccfb48868aa3ff0663323989bd2746f0b6e7d24d772ca9` |
| 本地生成 HUD | 未单列 | `9c0a59d74c6462d07da8faf64e430edb224344585d6fce4f1fc9e7ce3ddd1ff4` |
| 本地复用输入 reuseInputs | 不适用 | `79617c3427a6fde99e29bab7ec97979d6cd11265b3afe7836c1d90c1c22f7ca4` |
| 上游 identity.inputs | 不适用 | `85a0f3b902c14149b1513690a07696b52fc3e4520c3bf7663788fe672146e2fc` |

`runtime-assets.json` 保持上游原件：版本 `0.6.12`，sourceCommit 为 `3f8e4f7a2106e05b8438ade12ef392aecfc4e315`。这是资产元数据的来源标识，与插件基线提交分别记录。

复用门禁分别检查 exe 哈希与大小、notices、内嵌 HUD、生成 HUD 和明确复核的本地输入；notices 实际哈希须同时等于 identity.notices 和不可变 pin.notices；生成结果仅在匹配复核指纹时恢复上游内嵌字节，未来漂移应报错。上游 identity.inputs 的准确生成树未复现，工具链缺失本身不解释输入哈希差异。这些 pin 证明资产身份与复核快照一致，不证明本地源码到 exe 可复现。

## 验证状态与交付边界

- adapt.3 插件完整回归 `npm test` 已退出 0，60/60 通过；其中前端语言回归 26/26。中文修复前 57 项、52 通过、5 失败仅为中间 RED。
- 本次共享桌面端 `npm ci`、`npm test` 与 Svelte 检查均退出 0：38 文件、380/380，Svelte 0 错误、0 警告；共享及根源码未改。此为本次重跑结果，与 adapt.2 历史记录分开。
- 本次 `npm run prepack` 与 `npm pack` 均退出 0，build、pin、check-package 门禁通过，最终包 30 个文件、无安装钩子或运行依赖；tarball 自身哈希记录在发布说明，不写入包内。rc.1 隔离 profile 无豁免安装成功，静态面与控制面断言通过。adapt.2 的 51/51 与旧 HTTP 断言仅作历史证据。
- 当前 live desktop 仍为 adapt.2；本次仅在隔离 cwtest profile 安装验证，正式 desktop 安装留待后续明确执行。
- 本次没有截图或真实原生桌面体验验收结论；热区、多屏 DPI、手势、UAC、登录自启和文件对话框仍待验证。
- exit 78 表示宿主已提权或权限检查失败；历史 CW_DSH_DATA 提权链及双 canonicalize 失败绕过仍是未证实候选。

安装与构建见 [README.md](README.md)，版本变化见 [CHANGELOG.md](CHANGELOG.md)，分层证据与待补项见 [AUDIT-REPORT.md](AUDIT-REPORT.md)。
