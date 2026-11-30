# 复审与适配报告 · 0.2.0-adapt.3

记录日期：2026-11-30。第三方适配维护者与 fork：[zeki520/convenient_window_free](https://github.com/zeki520/convenient_window_free)。原项目、产品与助手作者：[ximizhou/convenient_window_free](https://github.com/ximizhou/convenient_window_free)。原作者署名和许可证保留。

## 1. 本次发布范围与结论状态

adapt.3 基于上游正式标签 `dsh-v0.2.0` / `e3c783dbdbfd637f6ded8d2ede024b142d83a95b`，产品/助手为 `0.6.12`。本报告分开记录本次发布状态和 adapt.2 历史证据。本次插件回归 60/60、共享桌面端 380/380、Svelte 与 prepack 门禁通过，最终打包为 30 个文件，rc.1 隔离安装与静态/控制面断言通过；rc.5 运行与原生桌面体验仍不在本次证据内。

本次 `engines.dsh` 精确为 `0.2.2-rc.1 || 0.2.2-rc.5`，只声明这两个版本。rc.1 的隔离 profile 无豁免安装与 HTTP 断言已完成；rc.5 仅上游声明，本地未执行。历史宽范围 `>=0.2.2-rc.1 <0.3.0` 不再用于本次发布。

首次使用且没有有效的已存语言时显示中文，英文浏览器和宿主 hint 不改变该默认值；显式存储的英文偏好保留。默认中文仅属于会话，不自动写入持久化视图，无已存视图时 CAS previous 为 `null`。adapt.2 全部可靠性修复继续保留，历史修复明细见第 4 节。

当前 live desktop 仍为 adapt.2。本次仅准备发布产物，不包含安装 adapt.3、原生桌面体验或截图验收，也未重编原生二进制。

## 2. adapt.3 验证状态

| 验证层 | 已知证据 | 当前状态与待补项 |
| --- | --- | --- |
| 插件完整回归 | 本次 `npm test` exit 0，60/60 | adapter 24、前端 26（含嵌套）、reuse 3、native 7；前端语言回归 26/26；修复前 57/52/5 仅为中间 RED |
| 共享桌面端 | 本次 `apps/desktop` 的 `npm ci` 与 `npm test` exit 0 | 38 文件、380/380；共享及根源码未修改；与第 6 节旧结果分别记录 |
| Svelte 静态检查 | 本次 `svelte-check` exit 0 | 0 错误、0 警告 |
| 构建及复用门禁 | 本次 `npm run prepack` exit 0 | build、pin、check-package 通过；复核输入指纹获接受，无安装钩子或运行依赖；资产身份见第 3 节 |
| 打包 | 本次 `npm pack` exit 0 | 30 个文件；tarball 自身哈希记录在发布说明，不嵌入包内 |
| rc.1 宿主 HTTP | 隔离 profile 无豁免安装后执行断言 | 静态面与控制面断言通过；具体状态码不在此重复，历史 adapt.2 状态码见第 6 节 |
| rc.5 | 仅上游声明 | 本地未执行；版本声明不等于本机运行验证 |
| 截图/原生桌面 | 本次未验收 | 不作 UI、热区或原生功能通过声明 |

上表仅记录已交接的本次状态。第 6 节的 51/51、380/380、Svelte 0 错误/0 警告、30 文件和 HTTP 状态码属于 adapt.2；adapt.3 的对应行以本次记录为准，两者不互相替代；历史 Standards/Spec 收口结论不自动延用。

## 3. 本次原生资产与复用边界

复用上游 0.6.12 exe：**9,771,520 字节**；内嵌 HUD：**159,410 字节**。本机没有 cargo/rustc。原生源码相对 `dsh-v0.2.0` 仅 `native/build.rs` 的 rerun 声明不同；exe 保持上游发布字节。

```text
nativeExeSha256: 92880e1fe2fedeed9fd4c323158b940da280060bd47366d9ce372990d3410d42
embeddedHudSha256: 5ad6710b3ed8cf764dccfb48868aa3ff0663323989bd2746f0b6e7d24d772ca9
generatedHudSha256: 9c0a59d74c6462d07da8faf64e430edb224344585d6fce4f1fc9e7ce3ddd1ff4
reuseInputs: 79617c3427a6fde99e29bab7ec97979d6cd11265b3afe7836c1d90c1c22f7ca4
identity.inputs: 85a0f3b902c14149b1513690a07696b52fc3e4520c3bf7663788fe672146e2fc
```

`runtime-assets.json` 保持上游原件，版本 `0.6.12`，sourceCommit `3f8e4f7a2106e05b8438ade12ef392aecfc4e315`；该资产来源标识与插件基线提交分别记录。exe、notices、内嵌 HUD、生成 HUD 和复核输入分别受 pin 约束；本次 notices 门禁补充实际哈希与 identity.notices、不可变 pin.notices 三方一致检查，新增回归先 RED（3 项、2 通过、1 失败），修复后 GREEN 3/3。随后生成结果匹配后才恢复上游内嵌字节，未来输入漂移应终止复用。

上游 identity.inputs 的准确生成树未复现；缺少 Rust 工具链本身不解释输入哈希差异。资产身份检查不证明从本地源码到 exe 可复现，原生行为改动需重新编译并发布匹配资产。本次没有新增原生 UI 验收证据。

## 4. adapt.2 历史修复（本次保留）

本节及第 5、6 节描述旧版本的复现、修复和测试，不是本次重新执行的证据。旧基线为 `dsh-v0.2.0-beta.3` / `9021bdc9ed346492f9bbfdd1ea23e3e823173d96`，产品/助手 `0.6.11`。历史环境为 DSH rc.1 / Windows x64 / Node v24.22.1。

| 编号 | 已复现的问题 | adapt.2 修复和验证 |
| --- | --- | --- |
| R-1 | URL 语言 hint 被当作持久化 CAS previous，首次切换冲突 | committedView 与 prefs 分离；首次 previous 为 null；生产源码 VM 回归 |
| R-2 | 连续乐观写失败后 previous/回滚沿用未落盘值，后续持续 stale | 队列执行时取 committed；失败先 GET 对账；Symbol 保护较新写；覆盖两个失败及 GET 失败 |
| R-3 | 15 秒统一前端期限早于原生交互；预取消信号未即时传递 | 普通 15 秒，save/start/elevation 及交互 native 135 秒；测试精确时间边界与 preabort |
| R-4 | 原生 call/send 默认 0，生产调用未启用期限 | 普通 10 秒、交互 120 秒；超时清所有 pending/timer/reader 并终止会话；测试实际调度 |
| R-5 | 坏设置仅复制，原件保留，连续请求生成重复备份 | rename 唯一名称隔离；重复读只一份；同时间戳新坏件另存；非 ENOENT 错误显式返回 |
| R-6 | 保存等待原生确认时取消，迟到确认仍可能提交 | 入队、加载后及保存提交前检查 abort；受控确认回归证明无迟到写入 |
| R-7 | 原生源树任意漂移仍可能通过复用例外 | identity、完整本地源树及生成 HUD 精确指纹检查；输入改变测试报错 |

另修正 NUMBER_OF_PROCESSORS 环境变量拼写，并删除重复的 native 操作白名单。所有交互期限不是无限等待，超时可能关闭尚未完成的原生提示窗口；实际模态体验留待桌面验收。

## 5. 旧发现的历史判定

保留旧编号以便追踪；这些条目包含缺陷、健壮性改进、优化与误判，不作独立漏洞总数。needs-validation 候选继续待验证。

| 旧编号 | adapt.2 历史判定 | 当时的证据与处置 |
| --- | --- | --- |
| H-1 | 排除 | rc.1 profileContext 明确包含 dir；路由运行证据相符 |
| H-2 | 已处理，限定范围 | 每次请求重读；同 controller 串行 CAS 回归通过；跨进程写竞争尚未证明完全解决 |
| H-3 | 已修复 | 坏设置/视图 rename 隔离，R-5 回归覆盖 |
| H-4 | 健壮性改进 | JSON 序列化先于 writeHead；未证实正常快照必然触发循环引用 |
| H-5 | 已修复 | errors.js 集中识别 apply-busy，避免退化成 host-failed |
| H-6 | 健壮性改进 | 缺 socket 或宿主鉴权异常时关闭请求；不等同已证实认证绕过 |
| H-7 | 加固 | 子进程环境采用 20 项 allowlist 加专用 CW 变量；原全环境传递不单独定性泄密漏洞 |
| H-8 | 非新增修复 | dshExecutable 向 resources 上溯逻辑上游已存在；撤回本分支首创的说法 |
| H-9 | 已处理 | spawn/close 处理与 reader/pending 清理，生命周期回归通过 |
| H-10 | adapt.2 补全 | 默认 deadline 真实接入 call/send，见 R-4 |
| H-11 | 优化 | adapt.2 的 9,791,488 字节 exe 按 size+mtime 缓存校验；本地资产可写者的攻击边界未提升 |
| H-12 | 优化 | 静态资源首次读取后缓存；替换资源后应重载插件 |
| H-13 | 已处理并更正语义 | exit 78 映射 ordinary-host-required；来源是提权/权限检测，并非 CLI/desktop 分类 |
| P-1 | 已处理 | 导入前校验 schemaVersion/enabled/hotzones；实际浏览器文件选择未验收 |
| P-2 | adapt.2 补全 | 普通/交互期限与队列恢复见 R-2/R-3 |
| P-3 | 兼容加固 | WebSocket shim 保留参数并派发 error；不声称是原生网络 WebSocket 完整实现 |
| P-4 | 已处理 | 消息 8 秒自动清除，成功保存主动清除 |
| P-5 | adapt.2 补全 | hint 仅显示，持久 CAS 基线独立，见 R-1 |
| P-6 | 兼容改进 | 导入 input、导出 a 入 DOM 后使用并移除；真实浏览器验收仍待补 |
| P-7 | 加固 | observe 有限退避；旧“必然请求风暴”缺少负载证据，不作已确认漏洞 |
| P-8 | 有限补齐 | Storage removeItem/clear 仅影响本地会话，宿主无持久删除协议 |
| P-9 | 加固并注明边界 | 根路径 URL 与 sandbox；same-origin+scripts 不构成独立隔离边界，代理子路径需另验 |
| K-1 | 已处理 | 必备文件列表为 30 项；npm pack 实际也为 30 文件 |
| K-2 | 有限检查 | 检查 insert/id/唯一包名，尚非通用 YAML schema 验证 |
| K-3 | 构建加固 | build.rs 增加跨 crate rerun-if-changed；当时未编译验证 Rust |
| K-4 | 构建加固 | Cargo.lock 名称替换用 replaceAll；未声称已复现多处命名故障 |
| N-1 | 排除 | native 的 CW_DSH_DATA/runtime 与 host Helper 路径一致 |
| N-2 | 排除旧环境结论 | desktop/cwtest/web 的 cordis.yml 实际存在；登录自启体验尚未验收 |
| N-3 | needs-validation，无严重级别 | 环境目录可控不足以证明提权；宿主拒绝已提权运行，助手提权经过 runas/UAC，缺 ACL/高权限写入链证据 |
| N-4 | needs-validation，无严重级别 | 双 canonicalize().ok() 的 None 比较值得核对；前置 profile 检查、目录创建及用户确认使可达利用未证实 |

## 6. adapt.2 历史验证与资产

旧验证使用生产模块回归、执行真实 globals/panel 源码的 VM 测试，以及模拟 spawn 的原生生命周期测试；浏览器、网络、时钟和进程边界含桩，不替代真实原生 UI。当时的 Standards/Spec 静态收口未发现已确认阻断项，相关结论限定于旧快照。

| adapt.2 验证层 | 当时的命令或行为 | 历史结果与边界 |
| --- | --- | --- |
| 插件完整回归 | npm test | 51/51，0 失败、取消、跳过；含 build |
| 共享桌面端 | apps/desktop 下 npm test | 38 文件、380/380；源码未改 |
| Svelte 静态检查 | npx svelte-check --threshold error | 0 错误、0 警告 |
| 打包门禁 | npm run prepack / npm pack | build、pin-native、check-package 均通过；30 文件 |
| 无豁免安装 | rc.1 cwtest add adapt.2 tarball | 安装通过，旧 adapt.1 被替换 |
| 静态面 | panel.html/css/js/icon | 四路 200，正确 MIME 与 CSP |
| 控制面 | 实际 HTTP 断言脚本 | adapter adapt.2、installed true；保存/视图 200；stale/错 session 409；坏设置 400；缺头 415；DELETE 405；无 cookie 403 |
| 回归修复 | globals/native-service/adapter/native-reuse | 执行生产源码；网络、时钟、spawn 等边界为桩，不替代真实原生 UI |
| 历史持久化 | adapt.1 rc.1 宿主全重启 | 设置、rev、语言读回；adapt.2 本轮读写通过，未重做全重启链 |
| 正式 profile | desktop add adapt.2 | 安装命令成功；旧进程未重启，不声称侧栏已运行加载 |
| Lint | 项目无 ESLint 配置 | 使用现有检查，不捏造 ESLint 结果 |

旧 0.6.11 exe 为 9,791,488 字节，SHA-256 `9b56da897273fa691fb5a4914f3124b2f92ba1959cc20f21c3a91334b62f97a6`；旧 reuseInputs 为 `f735f776f82637f1d4340e9f3acea8f67d32f99c24e2a107d37f21076e66cea6`，生成 HUD 为 `b10a913996d27e92eec5ecfef1260c63a2332a1b325a7e19f98c7a92f2c06ec8`，内嵌 HUD 为 `737f0447859290c3a9696b75d235cb5bec4ca2c12789faef63ed9656d72d147b`。这些旧 pin 仅供历史追溯，本次 0.6.12 使用第 3 节身份。

## 7. 待补证据与交付

第 2 节的打包行与 rc.1 HTTP 行已回填，其他说明中的待补状态同步更新。本次测试、Svelte、prepack、打包与 rc.1 隔离验证均为本次记录；不把 adapt.2 51/51 或中间 RED 改写为本次通过。tarball 的最终哈希记入外部发布说明与交付回执，避免将文件自身哈希嵌入包内。

热区、多屏 DPI、手势、截图/OCR、UAC、登录自启、真实文件对话框和全重启持久化链仍需各自的运行证据。HTTP 断言不替代桌面体验，rc.5 本地运行不在本次证据内。跨进程 CAS、CW_DSH_DATA 提权链和双 canonicalize 失败绕过继续待验证；现有历史证据未证实这两个原生高危候选，exit 78 也不表示 CLI 必然不支持助手。

本次适配版本为 **0.2.0-adapt.3**，由 zeki520 fork 维护；上游正式产品/助手为 **0.6.12**，原作者 ximizhou 及原许可证保留。发布产物准备与 live desktop 安装分开记录，当前桌面安装仍为 adapt.2。安装指南见 [README.md](README.md)，来源见 [ADAPTATION.md](ADAPTATION.md)，逐版本变化见 [CHANGELOG.md](CHANGELOG.md)。
