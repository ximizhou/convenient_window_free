# 便捷窗口 DSH 插件 · 0.3.2 正式版

本次更新把 **0.6.14 窗口引擎**的改进带到 DeepSeek Harness 侧栏。

## 本次更新

### 悬浮收纳：多个窗口更容易分辨

- 同一应用收纳多个窗口时，图标会显示编号；悬停可查看窗口标题。
- 「自动避让」默认开启。两个图标的重叠面积达到较小图标面积的 70% 时，只移动新收纳或刚拖动的图标，原有图标留在原位。想自行叠放时，可以关闭此选项。
- 贴边图标平时半藏在屏幕边缘，并淡至设定的不透明度；鼠标移上去时会显露出来。收纳图标的右键菜单跟随 DSH 面板语言。

### 设置：先预览，再覆盖

- 导入设置、恢复默认或恢复本地备份时，先查看哪些设置类别会变更。确认覆盖前会备份当前设置；如果备份失败，就不会覆盖。备份保存在当前 DSH 配置中，保留最近 3 份。
- 面板会区分「已保存」和「已应用」。删除手势或清空手势样本后，可在 8 秒内撤销。
- 从「WebDAV 云同步」恢复本机备份不会改动云端副本。自动同步会暂停，重启后仍保持暂停，直到你重新启用。

### 窗口布局快捷键：冲突可见，替换可撤销

- 录到已绑定的组合键时，会显示占用它的布局，你可以取消或确认替换；Windows 常用组合键会提示可能有冲突。旧配置中重复绑定的组合键在解决冲突前不会触发。替换绑定或删除布局后，可在 8 秒内撤销。
- 在 DSH 面板录制时，已有的布局快捷键会暂时停用，避免误触发。结束录制后恢复；如果录制页签意外断开，后台快捷键也会自动恢复。只要助手仍在运行，关闭面板不影响已生效的布局快捷键。

## 支持范围

适用于 Windows x64。声明兼容 DeepSeek Harness `0.2.2-rc.1`、`0.2.2-rc.5`、`0.3.0-rc.1`。本轮已在 `0.3.0-rc.1` 的隔离配置中验证全新安装、从插件 `0.3.1` 升级、重启加载与卸载。另两个宿主版本本轮未实装复测。请一次只在一个宿主中启用窗口助手。

---

# Convenient Window for DSH · 0.3.2

This release brings the **0.6.14 window engine** improvements to the DeepSeek Harness sidebar.

## What's new

### Floating Stash: tell windows apart

- Stash multiple windows from the same app and their icons show numbers. Hover over an icon to see its window title.
- **Avoid overlap** is on by default. When two icons overlap by at least 70% of the smaller icon's area, only the newly stashed or dragged icon moves. Turn it off if you prefer to stack icons yourself.
- Docked icons tuck halfway behind the screen edge and fade to your chosen opacity. Move the pointer over one to reveal it. The icon's right-click menu follows the DSH panel language.

### Settings: preview before replacing

- Importing settings, resetting to defaults, or restoring a local backup first shows which setting groups will change. Confirming the replacement backs up your current settings first. If the backup fails, nothing is replaced. Your DSH profile keeps the three most recent backups.
- The panel distinguishes **Saved** from **Applied**. You have eight seconds to undo deleting a gesture or clearing its samples.
- Restoring a local backup from **WebDAV cloud sync** leaves the cloud copy untouched. Automatic sync stays paused, even after restart, until you turn it back on.

### Window layout shortcuts: review conflicts and undo changes

- If a shortcut is already assigned, you can see which layout uses it and choose whether to cancel or replace the binding. Common Windows shortcuts show a warning. Duplicate bindings from older settings stay inactive until resolved. You have eight seconds to undo replacing a binding or deleting a layout.
- DSH pauses existing layout shortcuts while you record a new one, so they don't fire by accident. They resume when recording ends, including after an unexpected tab disconnect. Active layout shortcuts still work after you close the panel, as long as the helper is running.

## Compatibility

For Windows x64. Declared DeepSeek Harness compatibility: `0.2.2-rc.1`, `0.2.2-rc.5`, and `0.3.0-rc.1`. We verified a clean install, an upgrade from plugin `0.3.1`, restart and removal in an isolated `0.3.0-rc.1` profile. The other two host versions were not retested for this release. Enable the window helper in only one host at a time.
