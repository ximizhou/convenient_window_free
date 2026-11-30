# Changelog

本文件记录 [zeki520/convenient_window_free](https://github.com/zeki520/convenient_window_free) 维护的第三方 DSH 适配版本。原作者和上游为 [ximizhou/convenient_window_free](https://github.com/ximizhou/convenient_window_free)，原作者署名及许可证保留。每个版本的上游基线、资产和验证结果分别记录。

## 0.2.0-adapt.3 — 2026-11-30

- 更新到上游正式标签 `dsh-v0.2.0` / `e3c783dbdbfd637f6ded8d2ede024b142d83a95b`；产品与助手为 `0.6.12`。
- `engines.dsh` 收紧为精确的 `0.2.2-rc.1 || 0.2.2-rc.5`，其他版本不在声明中；rc.5 只有上游声明，本地未执行。
- 无已存语言时首次显示中文，忽略英文浏览器/宿主 hint；显式存储的英文继续生效。中文回落仅存在于会话，无持久化视图时 CAS previous 保持 `null`。
- 保留 adapt.2 的 CAS/队列恢复、请求期限、取消提交、损坏文件隔离、原生生命周期和精确复用门禁等修复。
- 复用上游 0.6.12 exe 与内嵌 HUD，更新本地复用输入和生成 HUD pin；未重编原生二进制，原生源码相对标签仅增加 build.rs rerun 声明。
- 收紧 notices 复用门禁：实际文件哈希须同时等于 sidecar identity.notices 和不可变 pin.notices；新增回归先 RED（3 项、2 通过、1 失败），修复后 GREEN 3/3。
- `runtime-assets.json` 保持上游 0.6.12 原件及 sourceCommit `3f8e4f7a2106e05b8438ade12ef392aecfc4e315`；适配 fork 与上游身份分别标明。

前序完整 `npm test` 退出 0，60/60 通过（前端语言回归 26/26）；中文修复前 57/52/5 仅为中间 RED。共享桌面端重跑为 38 文件、380/380，Svelte 0 错误/0 警告，prepack 的 build/pin/check 门禁通过。adapt.3 候选包已生成并完成 rc.1 隔离安装与 HTTP 检查，安装树 30 个文件；后续只读定向回归 36/36、资产门禁及 12 项源码/安装指纹核对通过。文档回填后已重新打包，最终 tarball 哈希与发布记录见仓库 Release 说明；rc.1 隔离 profile 安装与静态/控制面断言通过。live desktop 仍为 adapt.2，本次不含原生桌面验收。

## 0.2.0-beta.3-adapt.2 — 2026-11-30

历史版本：基于 `dsh-v0.2.0-beta.3` / `9021bdc9ed346492f9bbfdd1ea23e3e823173d96`，产品/助手 `0.6.11`。本节描述当时的修复及验证，不代表 adapt.3 结果。

- 修复首次切换语言时将会话 hint 当作已持久化 previous，引发 CAS 冲突的问题。
- 修复连续视图写入失败后沿用乐观值、后续写入持续冲突的问题。
- 前端普通/交互请求分别使用 15 秒/135 秒期限，已取消的调用立即结束。
- 原生桥启用普通 10 秒、交互 120 秒默认期限，释放 pending 并在超时后终止对应会话；保存确认后检查取消再提交。
- 损坏设置和视图使用唯一名称 rename 隔离；重复读取只保留一份备份，隔离失败不静默覆盖。
- 原生复用门禁收紧为明确的源树指纹和 HUD 构建指纹，未来漂移明确报错。
- 增加执行真实 globals 源码的 VM 回归测试、原生 pending/超时测试及输入漂移测试。
- 更正旧报告统计、权限退出码解释与证据不足的漏洞结论；清楚区分运行验证、版本判定和待验证假设。
- package repository 指向适配 fork，另保留 upstream 元数据；插件安装指南显示原作者及独立适配身份。

## 0.2.0-beta.3-adapt.1 — 本地中间版本

- `engines.dsh` 从精确 `0.2.2-rc.5` 放宽为 `>=0.2.2-rc.1 <0.3.0`，本机运行验证为 rc.1。
- 增加独立版本、上游发布物 pin、出处及打包必备文件检查。
- 适配层加入错误码统一、响应序列化、异常认证处理、资源缓存、环境变量筛选与子进程清理。
- 加入磁盘重读、导入结构验证、DOM 文件控件清理、流重试、请求期限及保存/视图队列分离。
- native/build.rs 增加外部 Rust 源文件依赖，Cargo.lock 名称替换使用 replaceAll。
- 该中间版本的请求超时与损坏隔离实现仍有缺口，由 adapt.2 的测试和修复补全。

各适配版本均保留对应上游原生发布字节、未重新编译；本次 0.6.12 的身份和限制见 [ADAPTATION.md](ADAPTATION.md)，正式复审见 [AUDIT-REPORT.md](AUDIT-REPORT.md)。
