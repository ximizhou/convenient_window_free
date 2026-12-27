# dsh-convenient-window · 便捷窗口

在 DeepSeek Harness 侧栏集中管理 Windows 窗口：把暂时不用的窗口藏到屏幕边缘，鼠标移近即可唤回；为屏幕边角设置快捷动作，用鼠标手势执行常用操作，并保存和恢复窗口布局。还支持窗口置顶、拖拽缩放、区域截图、截图贴图与文字识别。

[**0.3.8 候选版**](https://github.com/ximizhou/convenient_window_free/releases) 新增对 DSH `0.4.0-rc.1` 的支持，内置 0.6.17 窗口引擎，并让配置导出、导入和本地备份包含窗口布局。升级时沿用原有的 `desktop` 配置，无需卸载或添加版本豁免。

**0.3.6** 新增「使用统计」。在「设置 → 功能入口」点击备用入口查看，常用时可将它固定到底栏。记录按本机的 DSH 配置保存。[更新与安装说明](../../docs/release-notes/dsh-0.3.6.md)

**0.3.4** 使用 0.6.15 窗口引擎。拖拽缩放有了独立设置页；等待 WebDAV 同步时，仍可查看状态、开启或关闭窗口助手。

**0.3.3 兼容性更新**：支持 DSH `0.3.0-rc.2`，保留原有三个宿主版本。已使用 0.3.2 的用户可直接升级，无需卸载或重新配置。窗口引擎仍为 0.6.14。

**0.3.2 更新**：同一应用的悬浮图标有了编号，重叠达到 70% 时默认自动避让。导入或重置前可核对变更，误删手势和布局后 8 秒内可撤销。录制布局快捷键时会暂停原绑定，遇到冲突可选择替换或取消。参见[完整说明](https://github.com/ximizhou/convenient_window_free/blob/main/docs/release-notes/dsh-0.3.2.md)。

**0.3.1 兼容性更新**：适配 DSH `0.3.0-rc.1` 的路由认证，侧栏资源与控制请求只接受宿主已认证的本机所有者。保留旧版 DSH 的认证方式，沿用窗口引擎 0.6.13。

**0.3.0 两项新功能**：在「悬浮收纳」里绑定手势，把窗口收成可单击或悬停展开的图标；在「设置 → WebDAV 云同步」连接自己的服务器，同步通用设置。参见[0.3.0 更新](../../docs/release-notes/dsh-0.3.0.md#本次更新)。

## 功能预览

### 贴边隐藏：需要时展开，不用时收起

![在 DSH 侧栏设置窗口贴边隐藏](https://raw.githubusercontent.com/ximizhou/convenient_window_free/main/docs/images/dsh-panel.png)

### 触发角：把屏幕边角变成快捷操作入口

![触发角与屏幕边缘动作设置](https://raw.githubusercontent.com/ximizhou/convenient_window_free/main/docs/images/hot-zones.png)

### 鼠标手势：画出轨迹，执行常用操作

![鼠标手势与动作设置](https://raw.githubusercontent.com/ximizhou/convenient_window_free/main/docs/images/mouse-gestures.png)

首图为 DSH 实际页签；后两图复用桌面版共享设置页的浅色截图，具体排版以当前插件为准。

## 版本与使用环境

设置页直接复用独立桌面版，Windows 助手已装在插件包里，无需再下载一次。

| 插件 | 内置窗口引擎 | Windows x64 上声明兼容的 DSH 版本 |
| --- | --- | --- |
| 0.3.6（二转） | 0.6.16 | 0.3.0-rc.4、0.3.0-rc.3、0.3.0-rc.2、0.3.0-rc.1、0.2.2-rc.5、0.2.2-rc.1 |
| **0.3.8 候选** | **0.6.17** | **0.4.0-rc.1**、0.3.0-rc.5、0.3.0-rc.4、0.3.0-rc.3、0.3.0-rc.2、0.3.0-rc.1、0.2.2-rc.5、0.2.2-rc.1 |
| 0.3.7 | 0.6.16 | 0.3.0-rc.5、0.3.0-rc.4、0.3.0-rc.3、0.3.0-rc.2、0.3.0-rc.1、0.2.2-rc.5、0.2.2-rc.1 |
| **0.3.6** | **0.6.16** | **0.3.0-rc.4**、**0.3.0-rc.3**、0.3.0-rc.2、0.3.0-rc.1、0.2.2-rc.5、0.2.2-rc.1 |
| 0.3.4 | 0.6.15 | 0.3.0-rc.2、0.3.0-rc.1、0.2.2-rc.5、0.2.2-rc.1 |
| 0.3.3 | 0.6.14 | **0.3.0-rc.2**、**0.3.0-rc.1**、**0.2.2-rc.5**、**0.2.2-rc.1** |
| 0.3.2 | 0.6.14 | **0.3.0-rc.1**、**0.2.2-rc.5**、**0.2.2-rc.1** |
| **0.3.1** | **0.6.13** | **0.3.0-rc.1**、**0.2.2-rc.5**、**0.2.2-rc.1** |
| **0.3.0** | **0.6.13** | **0.2.2-rc.1**、**0.2.2-rc.5**；声明范围不等于两个版本均完成新版实装验收 |
| [0.2.1（历史版）](https://github.com/ximizhou/convenient_window_free/releases/tag/dsh-v0.2.1) | 0.6.12 | 0.2.2-rc.5（Windows 11 x64 已验收）、0.2.2-rc.1（社区适配验证） |

[已发布版本](https://github.com/ximizhou/convenient_window_free/releases) · [项目首页](https://github.com/ximizhou/convenient_window_free/blob/main/README.zh-CN.md) · [反馈问题](https://github.com/ximizhou/convenient_window_free/issues/new/choose)

## 安装

使用 DSH `0.4.0-rc.1` 时，请安装插件 **0.3.8**。其他已支持的 DSH 版本继续使用对应的稳定插件版本。

首次安装先打开一次 DSH，让它创建 `desktop` 配置。安装或升级前，从系统托盘**退出 DSH**。

### 从本地安装包安装或升级

从 [GitHub 下载 dsh-convenient-window-0.3.8.tgz](https://github.com/ximizhou/convenient_window_free/releases)，在下载目录打开 PowerShell，执行以下命令。

```powershell
$pkg = (Resolve-Path -LiteralPath '.\dsh-convenient-window-0.3.8.tgz').Path
dsh plugin --profile desktop add "file:$pkg" --ignore-scripts
```

### 从 npm 安装或升级

```powershell
dsh plugin --profile desktop add dsh-convenient-window@0.3.8 --ignore-scripts --registry=https://registry.npmjs.org/
```

[npm 0.3.8](https://www.npmjs.com/package/dsh-convenient-window/v/0.3.8) 发布后不依赖社区市场的索引刷新。

各版本的来源与校验值见[发布记录](../../docs/release.md#dsh-plugin-releases)。安装时保持联网，不加 `--offline`，因为 DSH 可能还需核对其他插件的依赖。

**安装后**，重新打开 DSH，点击左侧的 **dsh-convenient-window**。首次安装默认关闭功能总开关，按需开启。

**已安装新版，为什么仍显示旧的 DSH 兼容范围？** 社区市场的兼容标签可能来自尚未同步的目录，和卡片顶部显示的已安装版本不同。请先对照上面的版本表；如果侧栏能正常打开，不必重装。若另有「启动时没能加载」，请展开「为什么未生效？」并在 DSH 自带的插件页确认该插件已启用。这是独立的加载状态，不能当成目录延迟处理。

<details>
<summary><strong>PowerShell 提示找不到 dsh，怎么办？</strong></summary>

找到 DSH 的安装目录，再打开其中的 `resources\runtime\cli\bin` 文件夹，找到 `dsh.cmd`。在 PowerShell 中用其完整路径替换命令开头的 `dsh`。下面的路径是占位示例，需要换成你自己的安装位置：

```powershell
$pkg = (Resolve-Path -LiteralPath '.\dsh-convenient-window-0.3.8.tgz').Path
& "你的 DSH 安装目录\resources\runtime\cli\bin\dsh.cmd" plugin --profile desktop add "file:$pkg" --ignore-scripts
```

</details>

## 升级、旧名称迁移和卸载

**已经是新名称：** 安装前退出 DSH，再执行目标版本的安装命令；使用同一个 profile 保留设置。先阅读目标版本的兼容与迁移说明。

**安装被回滚：** 如果看到 `installation rejected` 和 `restored package.json`，即使前面显示已添加新版，也应以回滚后的版本为准。检查日志中触发拒绝的插件，更新到与当前 DSH 兼容的版本后再试。其他插件的兼容警告不一定会触发回滚。

**装过旧名 `dsh-plugin-convenient-window`：**

1. 如果开过旧插件的登录自启，先在旧页签运行中心关闭它。
2. 从托盘退出 DSH，再移除旧包：

   ```powershell
   dsh plugin --profile desktop remove dsh-plugin-convenient-window
   ```

3. 确认移除成功，再按上面的 npm 或 GitHub 方式安装新名称。
4. 重开后检查设置，并按需重新开启登录自启。最早的 `0.1.0-beta.1` 迁移时，总开关默认关闭。

旧名和新名共用当前 profile 的 `convenient-window/` 数据目录；配置、窗口布局与界面偏好在更名验收中保留。配置导出可作为额外备份，但不等于完整备份窗口布局和所有宿主偏好。

**卸载：** 先在插件里关闭登录自启（如果开启），从托盘退出 DSH，然后运行：

```powershell
dsh plugin --profile desktop remove dsh-convenient-window
```

卸载保留 profile 中的设置。回退到保存的旧版包时，先移除当前包，再安装旧包；旧版本未必能读取将来的配置格式，不把回退当成无条件兼容。

## 常见问题

- **安装成功但没有页签：** 确认安装到正在使用的 `desktop` profile，并从托盘完全退出后重开 DSH。
- **助手被占用：** 桌面版、uTools 和 DSH 共用单实例窗口引擎。先在原宿主正常关闭助手，再启用这里的总开关。
- **DSH 升级后不兼容：** 按上表核对宿主和插件的完整版本号，包括 `-rc.N` 后缀。遇到未列出的版本请记录两边版本并反馈，不要通过删除兼容限制强行启用。
- **部分功能入口没显示：** 底部最多显示 6 个页签，运行中心固定。打开右上角齿轮 → 功能入口，可直接点击备用入口，或将常用项拖入上排。已满时先拖下一项。“拖拽缩放”已从“贴边隐藏”独立出来，默认在备用入口。
- **切页后还能工作吗：** 开启后，切换页签和最小化不停止助手；退出 DSH 会停止本插件拥有的进程。
- **能和桌面版互相同步吗：** 两边配置独立保存，不自动同步。
- **没有找到市场条目：** npm 发布、目录审核和市场可搜索是不同状态。未查到时可先用本页固定版本命令，不要安装名称相近的包。


## 功能范围

| 桌面功能 | DSH 本版 |
| --- | --- |
| 悬浮收纳 | 绑定手势或触发角；单击展开，可选悬停预览。窗口和图标一起移动，贴边后隐藏一半 |
| 使用统计 | 查看操作次数、趋势和按动作估算的节省时间。统计保存在本机当前 DSH 配置内 |
| WebDAV 云同步 | 同步功能设置、手势、主题与语言。显示器及窗口布局、总开关、启动和权限留在当前设备 |
| 显示器预览、屏幕选择、可拖动分栏、深浅主题、中英切换、功能入口编排 | 直接编译桌面版的 Svelte 组件和样式；不重画 |
| 触发角及各边热区、按键与修饰键、贴边收纳、拖拽缩放、置顶图钉 | 使用同一配置模型和 Windows 助手。默认以普通权限运行，电源页可切换助手权限 |
| 鼠标手势、截图贴图、OCR、音量/亮度、任务栏外观 | 同一设置页和运行引擎；OCR 取决于系统语言包，任务栏效果取决于系统与其他美化工具。音量和亮度使用桌面版的全局提示窗，切走页签后仍可显示 |
| 窗口布局记录/恢复、布局快捷键与排除名单 | 走实际助手；页签关闭时，插件宿主仍处理已登记的布局快捷键 |
| 导入/导出、诊断、布局和界面偏好 | JSON 通过本机文件选择/保存；诊断来自本插件助手，设置与布局按 DSH profile 保存 |
| Windows 启动项管理 | 同一套列表、筛选、查看命令、启停和添加程序。添加时使用 Windows 文件选择器，修改前显示相应程序的确认框 |
| 登录自启与管理员模式 | 电源页管理 `Convenient Window (DSH)` 登录项。可以为本次会话或登录时的助手请求 Windows 授权，DSH 本身保持普通权限 |
| 自定义「运行命令」 | 编辑完成后按 Enter、移开焦点或确认修改，再列出完整的新命令供确认；输入法组词期间保留草稿。触发已配置的动作时由桌面版的普通权限代理执行 |

插件的设置窗口、最小化和托盘入口由 DSH 提供。日常操作都在左侧 `dsh-convenient-window` 页签内完成。安装和升级时从托盘退出整个 DSH。

底部放不下的入口在右上齿轮的功能入口设置里。贴边体验请用未最大化的普通窗口；多屏 DPI、手势手感、截图/OCR 和任务栏实际效果需在目标机器分别体验，自动化的“设置已应用”不能代替真人验收。

## 维护者

```text
DSH 侧栏 → 独立文档内的桌面 App.svelte + styles.css（同一份源文件）
              ├─ DSH HostBridge：设置、偏好、文件、诊断
              └─ 桌面 HelperClient → 本机适配层 → 同一个正式 Rust 助手
                                 └─ DSH 原生宿主复用桌面监管、权限、命令、启动项与全局提示窗
```

- `src/client.js` 只注册 DSH 插槽；隔离文档避免桌面样式、事件和主题污染 DSH。`src/panel.ts` 接宿主功能；`src/globals.js` 仅对本次构建注入传输和偏好适配，不替换 DSH 的全局对象。构建检查桌面组件确实进入成品，拒绝打入 Tauri 渲染 API。
- `host/panel-controller.js` 复用构建自桌面源码的模型，对写入核对 session/revision，确认回执才显示已应用。同一 Node 进程中、规范化路径相同的 profile 共用写入队列；命令确认后重新读取磁盘 revision，卸载后的异步续体在提交前终止。这不是跨进程锁，外部不协作写入者在最终检查与 rename 之间仍有竞争窗口；已经发起的系统 rename 也没有取消语义。明确损坏的现行或旧配置会尝试隔离，并停止正在运行的助手；停止失败时保留真实运行态与故障信息。旧设置仅用于首次迁移。不向页面发助手 token，不开放计算任意命令或访问任意文件的接口。DSH 与桌面版共用 Rust 窗口引擎；仅更新适配包无需重发桌面版或 uTools。
- DSH 插件 **0.3.8** 需要产品/助手 **0.6.17**；声明兼容 Windows x64 上的 DSH **`0.2.2-rc.1 || 0.2.2-rc.5 || 0.3.0-rc.1 || 0.3.0-rc.2 || 0.3.0-rc.3 || 0.3.0-rc.4 || 0.3.0-rc.5 || 0.4.0-rc.1`**。适配包独立版本化，不覆盖已发布的包、标签或资产。
- 原生常规操作保持单线程 FIFO，WebDAV 使用独立的单线程队列（最多 4 个等待请求）；队列满立即返回 busy，不阻塞路由。Node 侧同时限制 4 个在途同步，保留常规操作容量。响应按请求 ID 对应，取消只作用于指定同步；退出丢弃排队工作并取消、回收在途短进程。已启动的云端写入被取消时仍报告写入结果不确定，不能承诺远端未改变。
- **每次更新、转测和发布前**在本目录运行 `npm run check:compat`，对照 [DSH Releases](https://github.com/deepseek-ai/deepseek-harness/releases)（包括 RC）。CI 和 `prepack` 在线核对 Windows x64 稳定更新源、`@deepseek-ai/dsh` 的 `latest` 和存在的 `next`，不可只看本机或 npm `latest`。来源不可用或缺少版本即停止。先验证新宿主，再同步 `engines.dsh`、锁文件、兼容测试、版本表和发布说明；不得用通配范围代替适配。
- 在 `apps/dsh-plugin` 按锁文件准备依赖并运行 `npm test`。按 `runtime-assets.json` 准备固定助手后执行 `npm run stage:helper -- <解压目录>`。需要重建原生宿主时，执行 `npm run build:native -- <与桌面 Cargo.lock 对应的 THIRD-PARTY-NOTICES.txt>`；复用已验收原生宿主时，仍须验证当前输入、二进制和 notices 的哈希。执行 `npm pack` 生成单包，不跳过 `prepack`。运行 `node --test scripts/ci-package.test.mjs`，将最终 TGZ 安装到隔离目录（禁用安装脚本），再用 `node scripts/ci-package.mjs verify <TGZ> <已安装包目录> <产物目录>` 生成校验与来源证据。
- 先检查 `127.0.0.1:56873`。端口空闲时才执行 `npm run test:native` 和 `npm run test:desktop -- "<DSH.exe>" "<新版.tgz>" ["<已验收的旧版.tgz>" ["<原宿主.exe>"]]`。若旧包不支持新版宿主，传入原宿主，在隔离配置中用它安装旧包并保存设置，再由新宿主升级和验证。端口占用时不停止用户进程。测试不替用户修改登录设置、操作真实窗口布局或自动发布。
- `node scripts/test-sync-responsiveness.mjs [旧版已安装包目录]` 使用本地限时阻塞的 HTTP 服务、真实原生宿主与短时助手，验证同步等待不阻塞控制、队列容量、按请求取消及退出回收；不启动窗口引擎。可用 `CW_TEST_TMP` 和 `CW_TEST_OUTPUT` 指定隔离目录与证据目录。旧版参数仅用于同口径控制响应对照，不修改旧包。
- **当前 Windows 稳定通道必须实测**：核对测试日志里的宿主版本与 `check:compat` 的 `hosts.windows`，分别验证全新安装和上版升级、启用、重启及侧栏加载。旧宿主回归和命令行安装成功不能替代这一步。

Windows 包门禁位于 `.github/workflows/dsh-plugin.yml`：PR 运行不依赖原生二进制的 JS 生命周期测试；相关分支推送及手动运行另外构建原生宿主、验证固定助手资产、生成许可证说明，再打包并以禁用安装脚本的方式试装。手动输入 `package_version` 仅修改 CI 临时工作树，空值保留源码版本；工作流上传 TGZ、校验和与来源清单，不自动发布 Release 或 npm。

CI 原生探针明确区分 `status-smoke` 和 `elevated-token-guard`：提升令牌环境只有在真实进程以 78 退出、没有强杀且会话清理完成时记录后者。管理员守卫通过不等于普通权限运行通过；安装验收仍需在普通权限的目标宿主执行状态和生命周期测试。

## 发布与市场收录

为已验收的插件提交创建 `dsh-v<插件版本>` Tag，并将实装验收通过的 `.tgz` 附在 GitHub Pre-release 中。桌面和 DSH 插件共用[产品 Releases 入口](https://github.com/ximizhou/convenient_window_free/releases)。

GitHub 转为正式版后，在 `main` 手动运行 [npm 发布工作流](../../.github/workflows/publish-dsh.yml)，填写插件版本（不含 `dsh-v`）及验收原包的 SHA-256。先选 `verify`，核对构建提交和宿主，再以相同参数选 `publish`。工作流通过 `production` 环境的 npm Trusted Publisher 发布同一份 TGZ 至 `latest`，不重新打包，也不更改 `beta`。宿主声明缺失时，先适配和实测，再准备新候选。

发布后核对 npm 版本、标签和来源证明，匿名下载 npm 和 GitHub 两边的包，核对大小及 SHA-256，再在全新的 DSH `desktop` 配置按上面的命令试装。遇到超时先查注册表并运行 `verify`。详情见[发布流程](../../docs/release.md#dsh-plugin-releases)。

**已收录包升级**：社区[定时构建](https://github.com/awesome-dsh-plugin/awesome-dsh-plugin/blob/main/.github/workflows/build-site.yml)按北京时间每天 10:23 排队，实际开始和完成时间可能延后。[采集脚本](https://github.com/awesome-dsh-plugin/awesome-dsh-plugin/blob/main/scripts/probe-npm.mjs)读取 npm `latest` 对应版本和 `engines.dsh`。发布普通版本无需重复申请收录，也不能靠改 GitHub Release 正文刷新兼容标签。

1. 确认 `latest` 后立刻运行 `npm run check:market -- <正式插件版本>`，例如 `npm run check:market -- 0.3.7`。版本必须匹配线上 `latest`。核对网站 `plugins.json` 和 `index.json`、jsDelivr 的 `index.json`，以及校验 SHA-512 后从 npm `dsh-plugin-catalog` 原包读取的这两份文件（需 `tar`）。`hostError` 表示宿主兼容检查失败，与市场采集进度分别处理。
2. 仅在发布插件新版或转正式版当次核对，不安排定时复查。预发布未更改 npm `latest` 时，以当前正式版为市场基准，另验预发布 TGZ。未齐时标记「市场待同步」，保留固定版本安装方法，不重复发包。报告的 `next` 区分等待采集、构建异常、登记异常和分发延迟。
3. `request-targeted-refresh` 表示发布时间之后启动的定时任务已成功，但五处仍不匹配。先确认 `latest` 在该轮采集前已生效，稍后重查排除缓存；仍然异常再用报告的 `maintainerRequest` 请求维护者按完整子目录 URL 定向刷新。脚本不会发送请求。
4. `verify-ui` 仅表示数据一致。另用隔离环境验证发现页、已安装卡片的兼容标签、一键安装和重启后的侧栏加载。

要进入社区 `dshmarket` 搜索列表，先确认下方条目的 `main/apps/dsh-plugin` 链接可访问，给公开仓库添加 `dsh-plugin` topic，再向 `awesome-dsh-plugin` 提交子目录条目。填写带具体标签的 GitHub Release 附件地址，审核合并后在市场搜索并试装。[市场投稿说明](https://github.com/dsh-market/dsh-market/blob/main/README.zh.md) · [子目录与条目格式](https://github.com/awesome-dsh-plugin/awesome-dsh-plugin/blob/main/contributing.md)。

使用 DSH 自带「插件 → 发现」的用户可以在「索引源」中添加社区目录 `https://cdn.jsdelivr.net/npm/dsh-plugin-catalog/index.json`。目录收录并更新后，可以搜索英文包名或中文描述中的「便捷窗口」。[DSH 发现页与索引说明](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/packages/boot/plugin-market/README.zh.md)。

本项目对应的投稿文件为 `data/plugins/ximizhou__convenient_window_free--apps-dsh-plugin.yml`。发布附件后可使用以下内容。

```yaml
url: https://github.com/ximizhou/convenient_window_free/tree/main/apps/dsh-plugin
name: ximizhou/convenient_window_free#dsh-convenient-window
category: tools
description:
  en: Manage Windows windows from the DeepSeek Harness sidebar with edge hiding and hover-to-reveal, hot corners and screen-edge actions, mouse gestures, saved window layouts, window pinning, dragging and resizing, region screenshots, pinned images and OCR.
  zh: 在 DeepSeek Harness 侧栏集中管理 Windows 窗口：将窗口贴边收起、鼠标移近唤回，为屏幕边角设置快捷动作，用鼠标手势执行常用操作，保存并恢复窗口布局；还支持窗口置顶、拖拽缩放、区域截图、截图贴图与文字识别。
icon: https://raw.githubusercontent.com/ximizhou/convenient_window_free/main/docs/images/app-icon.png
tarball: https://github.com/ximizhou/convenient_window_free/releases/download/dsh-v0.3.6/dsh-convenient-window-0.3.6.tgz
```

另一个 [2BingLing/dsh-market](https://github.com/2BingLing/dsh-market/blob/master/CONTRIBUTING.md) 支持 topic 扫描及插件申请 Issue。填写源码子目录、插件类型 `cordis-plugin`、已验收宿主版本、固定安装包和带版本的安装命令；收录后检查它生成的命令是否错误地指向仓库根目录或无版本 npm 包。

上面的目录条目示例固定到 0.3.6 附件，不代表市场已同步。登记地址、简介或固定备用附件有变化时，按目录规范单独更新条目；核对最终安装目标，不以收录代替安装验证。npm 页面中的 README 来自发布包，仓库文档更新不会回写已发布 npm 包；只改介绍时不重打同版本包。[0.2.1 版本说明](../../docs/release-notes/dsh-0.2.1.md)保留作历史记录。

市场截图通过本目录的 `screenshots.json` 声明，按顺序展示 DSH 页签、触发角和鼠标手势。复用仓库已有浅色图的 GitHub HTTPS 地址，不复制图片，不用越出插件目录的相对路径。声明合入默认分支后等待目录采集；简介改动则更新上面的社区 YAML 条目并提交 PR。展示资料更新无需发布新的插件包。
