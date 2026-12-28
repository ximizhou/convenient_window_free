<script lang="ts">
  import TaskbarAppearance from "./TaskbarAppearance.svelte";
  import FloatingStashPanel from "../../../shared/FloatingStashPanel.svelte";
  import FloatingStashPreview from "../../../shared/FloatingStashPreview.svelte";
  import WindowDragPreview from "../../../shared/WindowDragPreview.svelte";
  import { enableStashGesture, stashEditorTarget, STASH_ACTION } from "../../../shared/floating-stash";
  import ConfigSafety from '../../../shared/ConfigSafety.svelte';
  import UndoBar from '../../../shared/UndoBar.svelte';
  import { dismissUndo, offerUndo } from '../../../shared/undo';
  import { SaveFeedback, type SaveState } from '../../../shared/save-feedback';
  import WebDavPanel from '../../../shared/WebDavPanel.svelte';
  import { ConfigSync, normalizeSyncSettings } from '../../../shared/config-sync';
  import { gestureDisplayName } from "./gesture-names";
  import { runtimeErrorKey } from "./runtime-error";
  import { onMount, tick } from "svelte";
  import { afterUiPaint } from '../../../shared/ui-paint';
  import { ContinuousSettingsScheduler } from '../../../shared/continuous-settings';
  import { fade, fly } from "svelte/transition";
  import { HelperClient, isSupportedHelperProtocol, isSupportedHelperSchema, SUPPORTED_HELPER_PROTOCOL, SUPPORTED_HELPER_SCHEMA } from "./helper-client";
  import { needsHelperUpgrade } from "./helper-version";
  import { HelperRecoveryGuard } from "./helper-recovery";
  import ActionPicker from "./ActionPicker.svelte";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import MonitorStage from "./MonitorStage.svelte";
  import WorkspaceSplitter from "./WorkspaceSplitter.svelte";
  import FeatureIntroCopy from "./FeatureIntroCopy.svelte";
  import HotzoneGeometryEditor from "./HotzoneGeometryEditor.svelte";
  import GestureCanvas from "./GestureCanvas.svelte";
  import ModifierRecorder from "./ModifierRecorder.svelte";
  import ShortcutRecorder from "./ShortcutRecorder.svelte";
  import { createGestureMatcher, resampleGesture } from "./gesture-algorithm";
  import { sameDisplaySnapshot } from "./monitor-topology";
  import { migrateMonitorProfileIds } from "./monitor-profile-migration";
  import { addModifierVariant, MAX_MODIFIER_VARIANTS } from "./modifier-variants";
  import { prepareSettingsUpdate } from "./settings-sync";
  import { numberSetting } from "./number-setting";
  import { commandSetting } from "./command-setting";
  import { SettingsApplyController } from "./settings-persistence";
  import { getHostBridge, type AdminStartupState } from "./host-bridge";
  import { loadSettings, MAX_GESTURE_TEMPLATES, normalizeSettings, saveSettings } from "./settings-store";
  import { LANGUAGE_KEY, normalizeLanguage, resolveInitialLanguage, translator } from "./i18n";
  import { en, format, formatCount, zh } from "./i18n";
  import NavigationComposer from "./NavigationComposer.svelte";
  import UsageOverview from "../../../shared/UsageOverview.svelte";
  import UsageDetails from "../../../shared/UsageDetails.svelte";
  import { loadHostValue, saveHostValue } from "./host-storage";
  import { createUsageModel, usageRatesStorageKey } from "../../../shared/usage";
  import { createUsageHistoryController } from "../../../shared/usage-history-controller";
  import NavGlyph from "./NavGlyph.svelte";
  import WindowLayouts from "./WindowLayouts.svelte";
  import StartupManager from "./StartupManager.svelte";
  import DiagnosticsPanel from "./DiagnosticsPanel.svelte";
  import OfflineMonitorProfiles from "./OfflineMonitorProfiles.svelte";
  import { buildDiagnosticReport } from "./diagnostics";
  import type { StartupRequest, StartupResponse } from "./startup-manager";
  import appPackage from "../package.json";
  import { disposeLayoutHotkeys, initLayoutHotkeys } from "./layout-hotkeys";
  import { filterLayoutWindows, loadLayoutExclusions } from "./window-layout-exclusions";
  import { loadWindowLayouts, saveWindowLayouts, type WindowLayoutSnapshot } from "./window-layout-store";
  import { loadNavigationPreferences, normalizeNavigationPreferences, saveNavigationPreferences, type NavigationFeatureId, type NavigationPreferences } from "./navigation-preferences";
  import { applyPaletteAttribute, DARK_PALETTE_KEY, LIGHT_PALETTE_KEY, normalizePalette, readPalette, savePalette, type PaletteId } from "./color-palette";
  import type { Language, UiKey } from "./i18n";
  import type {
    ActionKind, AppSettings, DisplayInfo, Edge, HelperPlatformInfo, HelperStatus, HotzoneAction,
    GesturePoint, GestureTemplate, HotzoneGeometry, HotzoneId, HotzoneSetting, ModifierKey,
    OcrLanguage, TaskbarAppearanceSettings, TaskbarAppearanceStatus, TriggerAction, TriggerKind
  } from "./types";

  type Mode = NavigationFeatureId | "more";
  let reducedMotion = false;
  onMount(() => {
    const preference = window.matchMedia("(prefers-reduced-motion: reduce)");
    const update = () => { reducedMotion = preference.matches; };
    update();
    preference.addEventListener("change", update);
    return () => preference.removeEventListener("change", update);
  });
  let observedHelper: { version?: unknown; protocolVersion?: unknown; schemaVersion?: unknown } = {};
  async function saveOfflineProfileRemoval(next: AppSettings): Promise<boolean> {
    const prepared = prepareSettingsUpdate(next);
    if (!(await savePreparedSettings(prepared.normalized))) return false;
    settings = prepared.editable;
    feedback.sent(helper.sendConfig(prepared.normalized));
    return true;
  }
  async function collectDiagnostics() {
    const raw = await host.diagnostics();
    return buildDiagnosticReport({
      host: "desktop", appVersion: appPackage.version,
      expectedHelperVersion, actualHelperVersion: observedHelper.version,
      protocolVersion: observedHelper.protocolVersion, schemaVersion: observedHelper.schemaVersion,
      connection: helperStatus, phase: helperError ? "error" : starting ? "starting" : stopping ? "stopping" : recoveringHelper ? "recovering" : helperStatus === "connected" ? "running" : "idle",
      displays: displayReady && helperStatus === "connected" ? displays : [], rawDiagnostics: raw, error: helperError
    });
  }
  async function requestStartupItems(request: StartupRequest): Promise<StartupResponse> {
    const bridge = host;
    if (!bridge?.startupItems) return { ok: false, version: 1, items: [], warnings: [], error: { code: "unavailable", message: "" } };
    return bridge.startupItems(request);
  }
  async function pickStartupExecutable(): Promise<string | null> {
    const picker = host?.pickStartupExecutable;
    if (!picker) throw new Error("unavailable");
    return picker();
  }
  let taskbarStatus: TaskbarAppearanceStatus | null = null;
  function updateTaskbarAppearance(patch: Partial<TaskbarAppearanceSettings>): void {
    settings = {
      ...settings,
      taskbarAppearance: { ...settings.taskbarAppearance, ...patch }
    };
    if (Object.keys(patch).every(key => key === "opacity" || key === "tint")) persistContinuous();
    else persist();
  }
  type ConnectionTestState = "idle" | "testing" | "success" | "failed";
  type ActionPreset = { label: string; labelEn: string; group: string; groupEn: string; kind: ActionKind; value?: string };
  type FeatureTutorial = "edge-hide";
  const host = getHostBridge();
  const helper = new HelperClient("ws://127.0.0.1:56873", () => host.getHelperToken(), () => language);
  const fallbackDisplay: DisplayInfo = {
    id: "display:0:0:1920:1080", primary: true,
    bounds: { left: 0, top: 0, right: 1920, bottom: 1080 },
    workArea: { left: 0, top: 0, right: 1920, bottom: 1040 }
  };
  const zoneLabels: Record<HotzoneId, string> = {
    "top-left": "左上角", top: "上边缘", "top-right": "右上角", right: "右边缘",
    "bottom-right": "右下角", bottom: "下边缘", "bottom-left": "左下角", left: "左边缘"
  };
  const zoneLabelsEn: Record<HotzoneId, string> = {
    "top-left": "Top-left corner", top: "Top edge", "top-right": "Top-right corner", right: "Right edge",
    "bottom-right": "Bottom-right corner", bottom: "Bottom edge", "bottom-left": "Bottom-left corner", left: "Left edge"
  };
  const triggerLabels: Record<TriggerKind, string> = {
    hover: "悬停", "left-click": "左键", "right-click": "右键", "wheel-up": "滚轮上",
    "wheel-down": "滚轮下", "slide-forward": "向下滑动", "slide-backward": "向上滑动"
  };
  const triggerLabelsEn: Record<TriggerKind, string> = {
    hover: "Hover", "left-click": "Left click", "right-click": "Right click", "wheel-up": "Wheel up",
    "wheel-down": "Wheel down", "slide-forward": "Slide down", "slide-backward": "Slide up"
  };
  const triggerGroups: { label: string; labelEn: string; items: TriggerKind[] }[] = [
    { label: "悬停", labelEn: "Hover", items: ["hover"] }, { label: "左键", labelEn: "Left", items: ["left-click"] },
    { label: "右键", labelEn: "Right", items: ["right-click"] }, { label: "滚轮", labelEn: "Wheel", items: ["wheel-up", "wheel-down"] },
    { label: "滑动", labelEn: "Slide", items: ["slide-forward", "slide-backward"] }
  ];
  const actionPresets: ActionPreset[] = [
    { label: "不执行", labelEn: "None", group: "基础", groupEn: "Basic", kind: "none" },
    { label: "显示桌面", labelEn: "Show desktop", group: "桌面与窗口", groupEn: "Desktop & windows", kind: "show-desktop" },
    { label: "切换窗口置顶", labelEn: "Toggle always on top", group: "桌面与窗口", groupEn: "Desktop & windows", kind: "toggle-window-topmost" },
    { label: "切换悬浮收纳", labelEn: "Toggle floating stash", group: "桌面与窗口", groupEn: "Desktop & windows", kind: STASH_ACTION },
    { label: "任务视图", labelEn: "Task view", group: "桌面与窗口", groupEn: "Desktop & windows", kind: "shortcut", value: "Win+Tab" },
    { label: "文件资源管理器", labelEn: "File Explorer", group: "桌面与窗口", groupEn: "Desktop & windows", kind: "shortcut", value: "Win+E" },
    { label: "Windows 搜索", labelEn: "Windows Search", group: "桌面与窗口", groupEn: "Desktop & windows", kind: "shortcut", value: "Win+S" },
    { label: "锁定屏幕", labelEn: "Lock screen", group: "桌面与窗口", groupEn: "Desktop & windows", kind: "lock-screen" },
    { label: "最小化窗口", labelEn: "Minimize window", group: "桌面与窗口", groupEn: "Desktop & windows", kind: "shortcut", value: "Win+Down" },
    { label: "最大化窗口", labelEn: "Maximize window", group: "桌面与窗口", groupEn: "Desktop & windows", kind: "shortcut", value: "Win+Up" },
    { label: "关闭窗口", labelEn: "Close window", group: "桌面与窗口", groupEn: "Desktop & windows", kind: "shortcut", value: "Alt+F4" },
    { label: "上一个窗口", labelEn: "Previous window", group: "切换与导航", groupEn: "Switch & navigate", kind: "shortcut", value: "Alt+Shift+Tab" },
    { label: "下一个窗口", labelEn: "Next window", group: "切换与导航", groupEn: "Switch & navigate", kind: "shortcut", value: "Alt+Tab" },
    { label: "上一个标签页", labelEn: "Previous tab", group: "切换与导航", groupEn: "Switch & navigate", kind: "shortcut", value: "Ctrl+Shift+Tab" },
    { label: "下一个标签页", labelEn: "Next tab", group: "切换与导航", groupEn: "Switch & navigate", kind: "shortcut", value: "Ctrl+Tab" },
    { label: "上一个虚拟桌面", labelEn: "Previous desktop", group: "切换与导航", groupEn: "Switch & navigate", kind: "shortcut", value: "Win+Ctrl+Left" },
    { label: "下一个虚拟桌面", labelEn: "Next desktop", group: "切换与导航", groupEn: "Switch & navigate", kind: "shortcut", value: "Win+Ctrl+Right" },
    { label: "亮度增大", labelEn: "Brightness up", group: "屏幕", groupEn: "Screen", kind: "brightness-adjust", value: "0.05" },
    { label: "亮度减小", labelEn: "Brightness down", group: "屏幕", groupEn: "Screen", kind: "brightness-adjust", value: "-0.05" },
    { label: "音量增大", labelEn: "Volume up", group: "声音与媒体", groupEn: "Sound & media", kind: "volume-adjust", value: "0.02" },
    { label: "音量减小", labelEn: "Volume down", group: "声音与媒体", groupEn: "Sound & media", kind: "volume-adjust", value: "-0.02" },
    { label: "静音", labelEn: "Mute", group: "声音与媒体", groupEn: "Sound & media", kind: "shortcut", value: "VolumeMute" },
    { label: "播放 / 暂停", labelEn: "Play / pause", group: "声音与媒体", groupEn: "Sound & media", kind: "shortcut", value: "MediaPlayPause" },
    { label: "复制", labelEn: "Copy", group: "编辑", groupEn: "Edit", kind: "shortcut", value: "Ctrl+C" },
    { label: "粘贴", labelEn: "Paste", group: "编辑", groupEn: "Edit", kind: "shortcut", value: "Ctrl+V" },
    { label: "自定义快捷键", labelEn: "Custom shortcut", group: "高级", groupEn: "Advanced", kind: "shortcut" },
    { label: "运行命令", labelEn: "Run command", group: "高级", groupEn: "Advanced", kind: "open-command" }
  ];
  const CONFIG_APPLY_DEBOUNCE_MS = 260;
  const HELPER_STABILITY_MS = 60_000;
  const capabilityLabels: Record<keyof HelperPlatformInfo["capabilities"], [string, string]> = {
    globalInput: ["全局输入", "global input"],
    windowControl: ["窗口控制", "window control"],
    windowLayouts: ["窗口布局", "window layouts"],
    windowTopmost: ["窗口置顶", "window topmost"],
    screenCapture: ["屏幕截图", "screen capture"],
    ocr: ["文字识别", "OCR"],
    audio: ["音量控制", "audio"],
    systemActions: ["系统动作", "system actions"],
    floatingStash: ["悬浮收纳", "floating stash"],
    edgeHide: ["贴边隐藏", "edge hide"]
  };

  // 语言切换时必须重算：模板里直接调用读取 `english`/`ui` 的普通函数会被 Svelte
  // 旧模式整体 untrack，切语言后标签不刷新（中英混排复发的根因）。模板会调用的
  // 这类函数一律写成响应式箭头函数，让函数引用随语言变化，触发模板与子组件 prop 重算。
  $: unavailableCapabilityText = (platform: HelperPlatformInfo): string => {
    const unavailable = Object.entries(platform.capabilities)
      .filter(([, enabled]) => !enabled)
      .map(([name]) => capabilityLabels[name as keyof HelperPlatformInfo["capabilities"]]?.[english ? 1 : 0] ?? name);
    return unavailable.length > 0
      ? format(ui("capabilityUnavailable"), { items: unavailable.join(ui("capabilityListSep")) })
      : ui("capabilityAllAvailable");
  };

  let settings: AppSettings = loadSettings();
  let mounted = false;
  let pendingSettingsSave: Promise<unknown> = Promise.resolve();
  let settingsSaveFailed = false;
  let settingsEditRevision = 0;
  let continuousRelease: (() => void) | null = null;
  const continuousSettings = new ContinuousSettingsScheduler(() => persist());
  function trackSettingsSave<T>(operation: Promise<T>): Promise<T> {
    settingsEditRevision++;
    pendingSettingsSave = Promise.all([pendingSettingsSave, operation]).then(() => undefined);
    return operation;
  }
  function cancelContinuousSettings(): (() => void) | null {
    continuousSettings.cancel();
    const release = continuousRelease;
    continuousRelease = null;
    return release;
  }
  function flushContinuousSettings(): void { continuousSettings.flush(); }
  function persistContinuous(): void {
    settingsEditRevision++;
    settingsApply.invalidate();
    continuousRelease ??= configSync?.hold() ?? null;
    feedback.begin();
    continuousSettings.schedule();
  }
  async function readSavedSettings<T>(read: () => Promise<T>): Promise<T> {
    for (;;) {
      flushContinuousSettings();
      const pending = pendingSettingsSave;
      const revision = settingsEditRevision;
      await pending;
      if (continuousSettings.pending || pending !== pendingSettingsSave || revision !== settingsEditRevision) continue;
      if (settingsSaveFailed) throw new Error('storageFailed');
      const snapshot = await read();
      if (continuousSettings.pending || pending !== pendingSettingsSave || revision !== settingsEditRevision) continue;
      return snapshot;
    }
  }
  function flushHiddenSettings(): void {
    if (document.visibilityState === 'hidden') flushContinuousSettings();
  }
  onMount(() => {
    mounted = true;
    document.addEventListener('focusout', flushContinuousSettings);
    document.addEventListener('change', flushContinuousSettings);
    document.addEventListener('visibilitychange', flushHiddenSettings);
    window.addEventListener('pagehide', flushContinuousSettings);
    return () => {
      mounted = false;
      continuousSettings.dispose();
      document.removeEventListener('focusout', flushContinuousSettings);
      document.removeEventListener('change', flushContinuousSettings);
      document.removeEventListener('visibilitychange', flushHiddenSettings);
      window.removeEventListener('pagehide', flushContinuousSettings);
    };
  });
  const syncHost = host.configSyncHost;
  const configSync = syncHost ? new ConfigSync({ ...syncHost, read: () => readSavedSettings(() => syncHost.read()) }, saved => {
    cancelContinuousSettings()?.();
    settingsSaveFailed = false;
    settingsApply.invalidate();
    dismissUndo();
    settings = normalizeSyncSettings(saved.settings);
    initTheme(); initLanguage();
    refreshEditors();
    feedback.sent(helper.sendConfig(settings));
  }) : null;
  onMount(() => { void configSync?.initialize().catch(() => {}); return () => configSync?.dispose(); });
  let navigation: NavigationPreferences = loadNavigationPreferences();
  $: visibleNavigation = navigation.order.filter((id) => navigation.visible.includes(id));
  let mode: Mode | null = null;
  let usageDocumentVisible = typeof document === "undefined" || !document.hidden;
  const usageModel = createUsageModel();
  usageModel.loadRates(loadHostValue(usageRatesStorageKey));
  usageModel.setRateSaver((rates) => saveHostValue(usageRatesStorageKey, rates));
  const usageHistory = createUsageHistoryController(
    usageModel,
    () => helper.requestUsageHistory(),
    () => helper.requestUsage(),
  );
  $: usageHistory.setPage(usageDocumentVisible && mode === "usage" ? mode : null);

  function updateUsageVisibility(): void { usageDocumentVisible = !document.hidden; }
  let helperStatus: HelperStatus = "disconnected";
  const administratorModeSupported = host.getPrivilegeSupport?.().supported
    ?? host.getPrivilegeState?.().supported
    ?? false;
  let helperElevated: boolean | null = null;
  let switchingPrivilege = false;
  let privilegeNotice = "";
  let adminStartup: AdminStartupState = { enabled: null };
  let changingAdminStartup = false;
  let startupNotice = "";
  let startup: { enabled: boolean | null; error?: string } = { enabled: null };
  let changingStartup = false;
  let startupRefreshVersion = 0;
  let startupRefreshDisposed = false;

  async function refreshAdminStartup(): Promise<void> {
    if (startupRefreshDisposed || changingAdminStartup || changingStartup) return;
    const version = ++startupRefreshVersion;
    const [nextStartup, nextAdminStartup] = await Promise.all([
      host.getStartup ? host.getStartup() : startup,
      administratorModeSupported && host.getAdminStartup ? host.getAdminStartup() : adminStartup
    ]);
    // Publish one complete snapshot only if no later refresh, write, or unmount superseded it.
    if (startupRefreshDisposed || version !== startupRefreshVersion || changingAdminStartup || changingStartup) return;
    startup = nextStartup;
    adminStartup = nextAdminStartup;
  }

  async function setStartup(enabled: boolean): Promise<void> {
    if (!host.setStartup || changingStartup || changingAdminStartup) return;
    ++startupRefreshVersion;
    changingStartup = true;
    startupNotice = "";
    try {
      startup = await host.setStartup(enabled);
      startupNotice = startup.error ?? "";
      if (administratorModeSupported && host.getAdminStartup) adminStartup = await host.getAdminStartup();
    } finally { changingStartup = false; }
  }

  async function setAdminStartup(enabled: boolean): Promise<void> {
    if (!host.setAdminStartup || changingAdminStartup || changingStartup) return;
    ++startupRefreshVersion;
    changingAdminStartup = true;
    startupNotice = "";
    try {
      adminStartup = await host.setAdminStartup(enabled);
      startupNotice = adminStartup.error ?? "";
      if (host.getStartup) startup = await host.getStartup();
    } finally { changingAdminStartup = false; }
  }

  onMount(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void refreshAdminStartup();
    void host.onStartupChanged?.((error?: string) => {
      if (disposed || changingAdminStartup || changingStartup) return;
      // Native error events can be followed immediately by focus. Keep their notice
      // independent of refresh ordering; a newer query must not silently discard it.
      startupNotice = error ?? "";
      void refreshAdminStartup();
    }).then(stop => {
      if (disposed) stop(); else unlisten = stop;
    }).catch(() => {});
    const onFocus = () => { void refreshAdminStartup(); };
    window.addEventListener("focus", onFocus);
    return () => {
      disposed = true;
      startupRefreshDisposed = true;
      ++startupRefreshVersion;
      unlisten?.();
      window.removeEventListener("focus", onFocus);
    };
  });
  let helperPlatform: HelperPlatformInfo | null = null;
  let displays: DisplayInfo[] = [fallbackDisplay];
  let displayReady = false;
  let selectedDisplayId = fallbackDisplay.id;
  let selectedZone: HotzoneId = "right";
  let activeTrigger: TriggerKind = "hover";
  let selectedHotzoneModifiers: ModifierKey[] = [];
  let hotzoneModifierDraft: ModifierKey[] | null = null;
  let hotzoneModifierError = "";
  let shortcutError = "";
  // 录制结果的响应式镜像：currentAction() 返回的对象不保证被 Svelte 追踪，
  // 直接读它的 .value 在录制后不会刷新界面，用独立状态驱动显示。
  let shortcutDraft = "";
  let activeFeatureTutorial: FeatureTutorial | null = null;
  let rejectedDragBinding = false;
  $: windowDragBindingConflict = rejectedDragBinding || settings.windowDrag.moveButton === settings.windowDrag.resizeButton
    && sameModifiers(settings.windowDrag.moveModifiers, settings.windowDrag.resizeModifiers);
  function changeDragBinding(update: Partial<AppSettings['windowDrag']>, input?: HTMLSelectElement) {
    const next = { ...settings.windowDrag, ...update };
    rejectedDragBinding = next.moveButton === next.resizeButton && sameModifiers(next.moveModifiers, next.resizeModifiers);
    if (rejectedDragBinding) {
      if (input) input.value = 'moveButton' in update ? settings.windowDrag.moveButton : settings.windowDrag.resizeButton;
      return;
    }
    settings.windowDrag = next;
    persist();
  }
  let actionEditorRevision = 0;
  let actionEditorOverrideKey = "";
  let actionEditorOverride: HotzoneAction | null = null;
  $: currentDisplayHotzones = settings.monitorProfiles.find(
    (profile) => profile.monitorId === selectedDisplayId
  )?.hotzones ?? settings.hotzones;
  $: currentDisplayEdgeHideEdges = settings.edgeHide.monitorProfiles.find(
    (profile) => profile.monitorId === selectedDisplayId
  )?.edges ?? settings.edgeHide.edges;
  $: currentHotzoneModifierActions = currentDisplayHotzones
    .find((zone) => zone.id === selectedZone)?.actions
    .find((slot) => slot.trigger === activeTrigger)?.modifierActions ?? [];
  let selectedGestureId = settings.mouseGestures.gestures[0]?.id ?? "";
  let selectedGestureModifiers: ModifierKey[] = [];
  let gestureModifierDraft: ModifierKey[] | null = null;
  let gestureModifierError = "";
  // 手势动作对象不是响应式：原地改 kind/value 界面读不到。用 draft 驱动编辑区显示。
  // 只在「切换手势」和「设置动作」两处赋值；不要用 $: 同步 ——
  // 录制结果写回 action 后 $: 会拿旧依赖值把 draft 覆盖回去。
  let gestureActionDraft: HotzoneAction = { kind: "none" };
  // 与快捷键录制器同理：手势动作的当前对象不保证被 Svelte 追踪，
  // 用独立状态驱动显示，避免「值写进去但界面不刷新」。
  let gestureShortcutDraft = "";
  let gestureShortcutError = "";
  let availableOcrLanguages: OcrLanguage[] | null = null;
  $: activeGesture = settings.mouseGestures.gestures.find((gesture) => gesture.id === selectedGestureId)
    ?? settings.mouseGestures.gestures[0];
  let gestureConflict = "";
  let foregroundApp = "";
  let lastAction = "";
  let lastMessage: UiStatusKey | string = "waiting";
  let helperError = "";
  let helperInstallState: HelperInstallState = host.getHelperState();
  const settingsApply = new SettingsApplyController<AppSettings>(
    (value) => saveSettings(value),
    (value) => helper.sendConfig(value),
    CONFIG_APPLY_DEBOUNCE_MS
  );
  let stopping = false;
  let starting = false;
  let upgradingHelper = false;
  let helperUpgradeAttempts = 0;
  let helperUpgradeTimer: ReturnType<typeof setTimeout> | null = null;
  const helperRecovery = new HelperRecoveryGuard();
  let helperWasReady = false;
  let recoveringHelper = false;
  let helperRecoveryFailed = false;
  let helperRecoveryTimer: ReturnType<typeof setTimeout> | null = null;
  let helperStabilityTimer: ReturnType<typeof setTimeout> | null = null;
  let connectionTestState: ConnectionTestState = "idle";
  let connectionTestStartedAt = 0;
  let connectionTestTimer: ReturnType<typeof setTimeout> | null = null;
  let connectionTestResetTimer: ReturnType<typeof setTimeout> | null = null;
  const expectedHelperVersion = helperInstallState.development || helperInstallState.version === "unknown"
    ? undefined
    : helperInstallState.version;

  type Theme = "dark" | "light";
  const THEME_KEY = "convenient-window-theme";
  let theme: Theme = "dark";
  let lightPalette: PaletteId = "classic";
  let darkPalette: PaletteId = "classic";
  function applyTheme(value: Theme, persistChoice = true): void {
    theme = value;
    document.documentElement.dataset.theme = value;
    applyPaletteAttribute(value, lightPalette, darkPalette);
    if (persistChoice) { try { localStorage.setItem(THEME_KEY, value); configSync?.saved(); } catch { /* 忽略隐私模式写入失败 */ } }
  }
  function initPalettes(): void {
    lightPalette = readPalette(LIGHT_PALETTE_KEY);
    darkPalette = readPalette(DARK_PALETTE_KEY);
    applyPaletteAttribute(theme, lightPalette, darkPalette);
  }
  function setPalette(kind: "light" | "dark", event: Event): void {
    const value = normalizePalette((event.currentTarget as HTMLSelectElement).value);
    if (kind === "light") {
      lightPalette = value;
      savePalette(LIGHT_PALETTE_KEY, value);
    } else {
      darkPalette = value;
      savePalette(DARK_PALETTE_KEY, value);
    }
    applyPaletteAttribute(theme, lightPalette, darkPalette);
  }
  function initTheme(): void {
    let stored: string | null = null;
    try { stored = localStorage.getItem(THEME_KEY); } catch { /* 忽略读取失败 */ }
    const initial: Theme = stored === "light" || stored === "dark"
      ? stored
      : window.matchMedia?.("(prefers-color-scheme: light)").matches ? "light" : "dark";
    applyTheme(initial, false);
  }
  function toggleTheme(): void { applyTheme(theme === "dark" ? "light" : "dark"); }

  let language: Language = "zh-CN";
  $: english = language === "en-US";
  let ui = translator("zh-CN");
  $: ui = translator(language);
  $: void host.setLanguage?.(language).catch(error => console.error("Native language update failed", error));
  $: if (typeof document !== "undefined") document.documentElement.lang = language;
  function initLanguage(): void {
    let stored: string | null = null;
    try { stored = localStorage.getItem(LANGUAGE_KEY); } catch { /* 忽略读取失败 */ }
    // 没有保存过选择时跟随系统语言：zh* 用简中，其余一律英文。
    language = resolveInitialLanguage(stored, typeof navigator === "undefined" ? undefined : navigator.language);
  }
  function setLanguage(event: Event): void {
    language = normalizeLanguage((event.currentTarget as HTMLSelectElement).value);
    try { localStorage.setItem(LANGUAGE_KEY, language); } catch { /* Ignore unavailable storage. */ }
    configSync?.saved();
    helper.refreshConfig();
  }

  // 状态栏文案与 uTools 插件保持同一套字典键和同一套映射写法。
  type UiStatusKey = "waiting" | "helperSync" | "helperStopped" | "configApplied" | "configAdjusted" | "displaysDetected" | "runtimeUpdated" | "actionTriggered" | "ocrCopied" | "helperResponse" | "masterOff" | "helperInstallNeeded" | "checking" | "requestNotSent" | "testTimeout" | "savedApplying" | "configSavedApplying" | "configSent" | "savedWaiting" | "foregroundMissing" | "gestureLimit" | "helperRecovering" | "helperRecoveringConnection" | "helperRecoveryStopped" | "helperRecoveryFailed" | "helperRestarting" | "helperStarting" | "helperStartedConnecting" | "helperStopping" | "helperStartFailed" | "helperUpgradeFailed" | "helperUpgradeStarted" | "helperUpgradeStartFailed" | "helperErrorTitle" | "helperRecovered" | "connectionLost" | "bridgeMissingDesktop" | "runtimeIdle" | "noAction" | "configResetSent" | "configResetDone" | "configExported" | "configExportCancelled" | "configImported" | "configImportCancelled" | "configInvalid" | "diagnosticsCopied" | "displaysMigrated" | "gestureCreated" | "gestureDuplicateCreated" | "gestureDeleted" | "gestureSamplesUpdated" | "gestureSamplesCleared" | "gestureVariantAdded" | "gestureVariantDeleted" | "variantAdded" | "variantDeleted" | "edgeUpdated";
  const statusKeys: Record<UiStatusKey, UiKey> = {
    waiting: "statusWaiting", helperSync: "statusHelperSync", helperStopped: "statusHelperStopped",
    configApplied: "statusConfigApplied", configAdjusted: "statusConfigAdjusted", displaysDetected: "statusDisplaysDetected", runtimeUpdated: "statusRuntimeUpdated",
    actionTriggered: "statusActionTriggered", ocrCopied: "statusOcrCopied", helperResponse: "statusHelperResponse",
    masterOff: "statusMasterOff", helperInstallNeeded: "statusHelperInstallNeeded",
    checking: "statusChecking", requestNotSent: "statusRequestNotSent", testTimeout: "statusTestTimeout",
    savedApplying: "statusSavedApplying", configSavedApplying: "configSavedApplying", configSent: "statusConfigSent", savedWaiting: "statusSavedWaiting", foregroundMissing: "statusForegroundMissing",
    gestureLimit: "statusGestureLimit", helperRecovering: "statusHelperRecovering", helperRecoveringConnection: "statusHelperRecoveringConnection", helperRecoveryStopped: "statusHelperRecoveryStopped", helperRecoveryFailed: "helperRecoveryFailed",
    helperRestarting: "statusHelperRestarting", helperStarting: "statusHelperStarting", helperStartedConnecting: "helperStartedConnecting", helperStopping: "statusHelperStopping", helperStartFailed: "statusHelperStartFailed",
    helperUpgradeFailed: "helperUpgradeFailed", helperUpgradeStarted: "helperUpgradeStarted", helperUpgradeStartFailed: "helperUpgradeStartFailed", helperErrorTitle: "helperErrorTitle", helperRecovered: "helperRecovered",
    connectionLost: "statusConnectionLost", bridgeMissingDesktop: "bridgeMissingDesktop", runtimeIdle: "statusRuntimeIdle", noAction: "statusNoAction",
    configResetSent: "defaultConfigSent", configResetDone: "configResetDone", configExported: "configExported", configExportCancelled: "configExportCancelled",
    configImported: "configImported", configImportCancelled: "configImportCancelled", configInvalid: "configInvalid", diagnosticsCopied: "diagnosticsCopied", displaysMigrated: "displaysMigrated",
    gestureCreated: "gestureCreated", gestureDuplicateCreated: "gestureDuplicateCreated", gestureDeleted: "gestureDeleted", gestureSamplesUpdated: "gestureSamplesUpdated", gestureSamplesCleared: "gestureSamplesCleared",
    gestureVariantAdded: "gestureVariantAdded", gestureVariantDeleted: "gestureVariantDeleted", variantAdded: "variantAdded", variantDeleted: "variantDeleted", edgeUpdated: "edgeUpdated"
  };
  let lastMessageValues: Record<string, string | number> = {};
  function statusText(status: UiStatusKey | string, useEnglish = english, values: Record<string, string | number> = lastMessageValues): string {
    const key = statusKeys[status as UiStatusKey] ?? (Object.hasOwn(zh, status) ? status as UiKey : undefined);
    const text = key ? format((useEnglish ? en : zh)[key], { schema: SUPPORTED_HELPER_SCHEMA, ...values }) : status;
    // 后端（Rust / helper / preload）的诊断文案很多是中文；英文界面只显示通用提示，
    // 原始错误留给“复制诊断”，避免英文界面出现中文。
    return useEnglish && /[\u4e00-\u9fff]/.test(text) ? en.statusTechnicalError : text;
  }
  function setStatus(message: UiStatusKey | string, values: Record<string, string | number> = {}): void {
    lastMessage = message;
    lastMessageValues = values;
  }
  function formatHelperStartError(error: string): string {
    if (!/os error 5|access is denied|拒绝访问/i.test(error)) return error;
    return format(ui("helperAccessDenied"), { error });
  }
  $: renderedLastMessage = statusText(lastMessage, english, lastMessageValues);
  // Lifecycle intent follows the saved switch/socket, not an error or unknown permission label.
  $: runtimePowerActive = settings.enabled || helperStatus !== "disconnected";
  let runtimeLabelKey: UiKey = "runtimeOff";
  // Distinguish a disconnected helper from an active start; never paint an error green.
  $: runtimeState = !helperInstallState.installed ? "missing" : helperError ? "error"
    : stopping ? "stopping" : switchingPrivilege ? "switching"
    : settings.enabled && helperStatus === "connected" ? "running"
    : settings.enabled && (starting || recoveringHelper || helperStatus === "connecting") ? "starting"
    : settings.enabled ? "disconnected" : "off";
  $: runtimeLabelKey = runtimeState === "missing" ? "runtimeMissing" : runtimeState === "error" ? "runtimeError"
    : runtimeState === "stopping" ? "runtimeStopping" : runtimeState === "switching" ? "runtimeSwitching"
    : runtimeState === "running" ? "runtimeRunning" : runtimeState === "starting" ? "runtimeStarting"
    : runtimeState === "disconnected" ? "runtimeDisconnected" : "runtimeOff";
  $: connectionLabel = runtimeState === "running" ? ui("connected")
    : runtimeState === "starting" ? ui("connecting") : ui(runtimeLabelKey);
  $: detectingDisplays = runtimeState === "running" && !displayReady;

  onMount(() => {
    initPalettes();
    initTheme();
    initLanguage();
    // 冷启动补一次 draft 同步：selectedGestureId 初值指向 gestures[0]（默认"向上 · 复制"，
    // 动作是快捷键 Ctrl+C），而 gestureActionDraft 初值是 {kind:"none"}，两者不一致会让
    // 用户首次打开手势面板就看到"不执行"（已用 E2E 复现）。syncGestureActionDraft 原本
    // 只在 selectGesture 里调用，于是"不点卡片直接进面板"这条默认路径漏了同步。
    syncGestureActionDraft();
    const offStatus = helper.onStatus((status) => {
      helperStatus = status;
      usageHistory.setConnection(status);
      if (status !== "connected") observedHelper = {};
      if (status !== "connected") helperElevated = null;
      if (status === "connected") lastMessage = "helperSync";
      if (status === "disconnected" && connectionTestState === "testing") finishConnectionTest(false, "statusConnectionLost");
      if (status === "disconnected") {
        helperElevated = null;
        displayReady = false;
        helperPlatform = null;
        taskbarStatus = null;
        const wasReady = helperWasReady;
        helperWasReady = false;
        if (!switchingPrivilege && !stopping && !upgradingHelper && settings.enabled && !helperError) {
          helperError = "helperRecoveringConnection";
        }
        if (switchingPrivilege) return;
        if (upgradingHelper) scheduleHelperUpgradeRestart();
        else if (stopping) { stopping = false; lastMessage = "helperStopped"; }
        else if (!helperRecoveryFailed && settings.enabled && (wasReady || recoveringHelper)) scheduleHelperRecovery();
      }
    });
    const offMessage = helper.onMessage((message) => {
      if (message.type === "helper.ready") {
        const data = message.data as { version?: unknown; protocolVersion?: unknown; schemaVersion?: unknown; ocrLanguages?: unknown; platform?: HelperPlatformInfo; elevated?: unknown; usage?: unknown } | null;
        usageHistory.helperReady(helper.supportsUsageHistory, data?.usage);
        observedHelper = { version: data?.version, protocolVersion: data?.protocolVersion, schemaVersion: data?.schemaVersion };
        helperPlatform = helper.platformInfo ?? (data?.platform ?? null);
        availableOcrLanguages = Array.isArray(data?.ocrLanguages)
          ? data.ocrLanguages.filter((language): language is OcrLanguage => language === "auto" || language === "zh-Hans" || language === "en")
          : null;
        if (!isSupportedHelperProtocol(data?.protocolVersion)) {
          lastMessage = format(ui("statusHelperProtocol"), { min: SUPPORTED_HELPER_PROTOCOL, max: SUPPORTED_HELPER_PROTOCOL });
          helperError = lastMessage;
          helperRecoveryFailed = true;
          helper.stop();
        } else if (!isSupportedHelperSchema(data?.schemaVersion)) {
          lastMessage = "statusHelperSchema";
          helperError = "statusHelperSchema";
          helperRecoveryFailed = true;
          displayReady = false;
          helper.stop();
        } else if (needsHelperUpgrade(expectedHelperVersion, data?.version)) {
          requestHelperUpgrade(data?.version);
        } else {
          helperUpgradeAttempts = 0;
          helperElevated = typeof data?.elevated === "boolean" ? data.elevated : null;
          helperError = "";
          markHelperReady();
        }
      } else if (message.type === "usage.status") {
        usageHistory.updateToday(message.data);
      } else if (message.type === "taskbar.status") {
        taskbarStatus = message.data as typeof taskbarStatus;
      } else if (message.type === "config.applied") {
        const data = message.data as { revision?: unknown; adjusted?: unknown } | null;
        if (feedback.applied(helper.isLatestConfigRevision(data?.revision))) {
          lastMessage = data?.adjusted ? "configAdjusted" : "configApplied";
        }
      } else if (message.type === "runtime.status") {
        const data = message.data as { displays?: DisplayInfo[]; foreground?: string; message?: string };
        if (!helperRecoveryFailed && Array.isArray(data.displays) && data.displays.length) {
          const topologyChanged = !displayReady || !sameDisplaySnapshot(displays, data.displays);
          displayReady = true;
          if (topologyChanged) {
            displays = data.displays;
            const selectedDisplay = displays.find((display) =>
              display.id === selectedDisplayId || display.legacyId === selectedDisplayId
            );
            if (selectedDisplay) selectedDisplayId = selectedDisplay.id;
            if (migrateMonitorProfileIds(settings, displays)) persist("displaysMigrated");
            if (!displays.some((display) => display.id === selectedDisplayId)) {
              selectedDisplayId = displays.find((display) => display.primary)?.id ?? displays[0].id;
            }
            syncHotzoneEditor();
          }
        }
        if (data.foreground) foregroundApp = data.foreground;
        const status = message.data as { code?: string; params?: { title?: string; topmost?: boolean } };
        if (status.code === "gesture_not_recognized") lastMessage = "gestureNotRecognized";
        if (status.code === "window_topmost_changed") {
          lastMessage = format(ui(status.params?.topmost ? "windowPinned" : "windowUnpinned"), { title: status.params?.title || ui("unnamedWindow") });
        }
      } else if (message.type === "action.triggered") {
        const data = message.data as { source?: string; kind?: string };
        lastAction = data.kind === STASH_ACTION ? ui("floatingStash") : [data.source, data.kind].filter(Boolean).join(" · ") || "actionTriggered";
      } else if (message.type === "gesture.recognized") {
        const data = message.data as { id?: string; name?: string; actionKind?: string; capturePath?: unknown };
        const recognized = settings.mouseGestures.gestures.find(gesture => gesture.id === data.id);
        const name = data.actionKind === STASH_ACTION ? ui("floatingStash") : gestureName(recognized ?? { id: data.id ?? "", name: data.name } as GestureTemplate);
        lastAction = typeof data.capturePath === "string" && data.capturePath.length
          ? `${name} · ${data.capturePath}`
          : name;
      } else if (message.type === "ocr.completed") {
        const data = message.data as { characters?: number };
        lastAction = "ocrCopiedShort";
        const count = Math.max(0, Number(data.characters) || 0);
        setStatus(count === 1 ? "statusOcrCopiedOne" : "statusOcrCopiedCount", { count });
      } else if (message.type === "runtime.error") {
        lastMessage = runtimeErrorKey(message.data);
        helperError = lastMessage;
      } else if (message.type === "helper.pong") {
        if (connectionTestState === "testing") {
          const elapsedMs = Math.max(1, Math.round(performance.now() - connectionTestStartedAt));
          finishConnectionTest(true, "connectionTestSucceeded", { elapsedMs });
        } else if (connectionTestState === "idle") {
          lastMessage = "helperResponse";
        }
      }
    });
    helper.sendConfig(settings);
    if (hasSecureBridge() && helperInstallState.installed && settings.enabled) void startHelper();
    else if (hasSecureBridge() && helperInstallState.installed) lastMessage = "masterOff";
    else if (hasSecureBridge()) lastMessage = "helperInstallNeeded";
    else lastMessage = "bridgeMissingDesktop";
    return () => { settingsApply.dispose(); if (helperUpgradeTimer) clearTimeout(helperUpgradeTimer); clearHelperRecoveryTimers(); clearConnectionTestTimers(); offStatus(); offMessage(); usageHistory.dispose(); helper.disconnect(); };
  });

  // 布局全局快捷键跟随主窗口生命周期：挂载时把已保存布局同步给 helper，
  // 卸载时把空列表同步回去，避免快捷键残留在系统里。
  onMount(() => {
    void initLayoutHotkeys(helper, async (layout) => {
      // 与面板里的复位一致：快捷键触发时也跳过布局排除的应用（名单实时读取）。
      try { await helper.restoreWindowLayout(filterLayoutWindows(layout.windows, loadLayoutExclusions())); } catch { /* 后台触发无 UI 面，静默失败 */ }
    });
    return () => { disposeLayoutHotkeys(); };
  });

  function runConnectionTest(): void {
    clearConnectionTestTimers();
    connectionTestState = "testing";
    connectionTestStartedAt = performance.now();
    lastMessage = "checking";
    if (!helper.ping()) {
      finishConnectionTest(false, "statusRequestNotSent");
      return;
    }
    connectionTestTimer = setTimeout(() => finishConnectionTest(false, "statusTestTimeout"), 3000);
  }

  function finishConnectionTest(success: boolean, message: UiKey, values: Record<string, string | number> = {}): void {
    if (connectionTestTimer) clearTimeout(connectionTestTimer);
    connectionTestTimer = null;
    connectionTestState = success ? "success" : "failed";
    setStatus(message, values);
    if (success) helperError = "";
    else helperError = message;
    connectionTestResetTimer = setTimeout(() => {
      connectionTestResetTimer = null;
      connectionTestState = "idle";
    }, 2400);
  }

  function clearConnectionTestTimers(): void {
    if (connectionTestTimer) clearTimeout(connectionTestTimer);
    if (connectionTestResetTimer) clearTimeout(connectionTestResetTimer);
    connectionTestTimer = null;
    connectionTestResetTimer = null;
  }

  function persist(message: UiStatusKey | string = "savedApplying"): void {
    const release = cancelContinuousSettings();
    feedback.begin();
    const prepared = prepareSettingsUpdate(settings);
    settings = prepared.editable;
    lastMessage = "configSavedApplying";
    void trackSettingsSave(persistPreparedSettings(prepared.normalized, message)).finally(() => release?.());
  }

  async function persistPreparedSettings(value: AppSettings, message: UiStatusKey | string): Promise<void> {
    const result = await settingsApply.schedule(value, (sent) => {
      feedback.sent(sent);
      lastMessage = sent ? "configSent" : "savedWaiting";
    });
    if (!handleSettingsCommit(result)) return;
    feedback.saved();
    lastMessage = message;
  }

  async function savePreparedSettings(value: AppSettings): Promise<boolean> {
    feedback.begin();
    const release = cancelContinuousSettings();
    const result = await trackSettingsSave(settingsApply.commit(value));
    release?.();
    const saved = handleSettingsCommit(result, false);
    if (saved) feedback.saved();
    return saved;
  }

  function handleSettingsCommit(result: { latest: boolean; ok: boolean; error?: unknown }, retryable = true): boolean {
    if (!result.latest) return false;
    settingsSaveFailed = !result.ok;
    if (!result.ok) {
      feedback.failed(retryable);
      lastMessage = result.error instanceof Error
        ? format(ui("statusConfigSaveFailed"), { error: result.error.message })
        : format(ui("statusConfigSaveFailed"), { error: String(result.error) });
      return false;
    }
    configSync?.saved();
    return true;
  }

  function currentHotzones(): HotzoneSetting[] {
    return currentDisplayHotzones;
  }

  function ensureProfile(): HotzoneSetting[] {
    let profile = settings.monitorProfiles.find((item) => item.monitorId === selectedDisplayId);
    if (!profile) {
      profile = { monitorId: selectedDisplayId, hotzones: cloneHotzones(settings.hotzones) };
      settings.monitorProfiles = [...settings.monitorProfiles, profile];
    }
    currentDisplayHotzones = profile.hotzones;
    return profile.hotzones;
  }

  function setHotzoneGeometry(geometry: HotzoneGeometry): void {
    if (!displayReady || !displays.some((display) => display.id === selectedDisplayId)) return;
    const zone = ensureProfile().find((item) => item.id === selectedZone);
    if (!zone) return;
    zone.geometry = { ...geometry };
    settings = { ...settings };
    persist();
  }

  function resetHotzoneGeometry(): void {
    if (!displayReady || !displays.some((display) => display.id === selectedDisplayId)) return;
    const zone = ensureProfile().find((item) => item.id === selectedZone);
    if (!zone) return;
    delete zone.geometry;
    settings = { ...settings };
    persist();
  }

  function currentZone(): HotzoneSetting {
    return currentHotzones().find((zone) => zone.id === selectedZone) ?? currentHotzones()[0];
  }

  function modifierId(modifiers: ModifierKey[]): string {
    return modifiers.join("+");
  }

  $: modifierLabel = (modifiers: ModifierKey[]): string => {
    if (!modifiers.length) return ui("direct");
    const labels: Record<ModifierKey, string> = { ctrl: "Ctrl", alt: "Alt", shift: "Shift", win: "Win" };
    return modifiers.map((key) => labels[key]).join("+");
  };

  function modifierVariantError(code: "variantNeedsModifier" | "variantDuplicate" | "variantLimit"): string {
    return code === "variantLimit" ? format(ui("statusVariantLimit"), { max: MAX_MODIFIER_VARIANTS }) : ui(code);
  }

  function sameModifiers(left: ModifierKey[], right: ModifierKey[]): boolean {
    return modifierId(left) === modifierId(right);
  }

  function showFeatureTutorial(id: FeatureTutorial): void {
    activeFeatureTutorial = id;
  }

  function hideFeatureTutorial(id: FeatureTutorial): void {
    if (activeFeatureTutorial === id) activeFeatureTutorial = null;
  }

  function handleFeatureTutorialMouseLeave(id: FeatureTutorial, event: MouseEvent): void {
    const currentTarget = event.currentTarget;
    if (currentTarget instanceof HTMLElement && currentTarget.contains(document.activeElement)) return;
    hideFeatureTutorial(id);
  }

  function handleFeatureTutorialFocusOut(id: FeatureTutorial, event: FocusEvent): void {
    const currentTarget = event.currentTarget;
    const nextTarget = event.relatedTarget;
    if (currentTarget instanceof HTMLElement && nextTarget instanceof Node && currentTarget.contains(nextTarget)) return;
    hideFeatureTutorial(id);
  }

  function actionForModifiers(slot: TriggerAction, modifiers: ModifierKey[]): HotzoneAction {
    if (!modifiers.length) return slot.action;
    return (slot.modifierActions ?? []).find((item) => sameModifiers(item.modifiers, modifiers))?.action
      ?? { kind: "none" };
  }

  function currentAction(): HotzoneAction {
    const editorKey = `${selectedDisplayId}:${selectedZone}:${activeTrigger}:${modifierId(selectedHotzoneModifiers)}`;
    if (actionEditorOverrideKey === editorKey && actionEditorOverride) return actionEditorOverride;
    return actionForModifiers(currentTriggerSlot(), selectedHotzoneModifiers);
  }

  function currentTriggerSlot(): TriggerAction {
    return currentZone().actions.find((item) => item.trigger === activeTrigger)
      ?? { trigger: activeTrigger, action: { kind: "none" }, modifierActions: [], cooldownMs: settings.actionCooldownMs, hoverDelayMs: settings.hoverDelayMs };
  }

  function ensureHotzoneActionTarget(): { slot: TriggerAction; action: HotzoneAction } {
    const slot = ensureProfile().find((zone) => zone.id === selectedZone)!.actions.find((item) => item.trigger === activeTrigger)!;
    slot.modifierActions ??= [];
    if (!selectedHotzoneModifiers.length) return { slot, action: slot.action };
    const variant = slot.modifierActions.find((item) => sameModifiers(item.modifiers, selectedHotzoneModifiers));
    if (!variant) {
      selectedHotzoneModifiers = [];
      return { slot, action: slot.action };
    }
    return { slot, action: variant.action };
  }

  function beginHotzoneVariant(): void {
    const variants = currentTriggerSlot().modifierActions ?? [];
    if (variants.length >= MAX_MODIFIER_VARIANTS) {
      hotzoneModifierError = format(ui("statusVariantLimit"), { max: MAX_MODIFIER_VARIANTS });
      return;
    }
    hotzoneModifierDraft = [];
    hotzoneModifierError = "";
  }

  function commitHotzoneVariant(modifiers: ModifierKey[]): void {
    hotzoneModifierDraft = [...modifiers];
    if (!modifiers.length) {
      hotzoneModifierError = "";
      return;
    }
    const slot = ensureProfile().find((zone) => zone.id === selectedZone)!.actions.find((item) => item.trigger === activeTrigger)!;
    const result = addModifierVariant(slot.modifierActions, modifiers);
    if (!result.ok) {
      hotzoneModifierError = modifierVariantError(result.error);
      return;
    }
    slot.modifierActions = result.variants;
    currentDisplayHotzones = [...ensureProfile()];
    selectedHotzoneModifiers = result.modifiers;
    hotzoneModifierDraft = null;
    hotzoneModifierError = "";
    actionEditorRevision += 1;
    settings = { ...settings };
    syncHotzoneEditor();
    persist("variantAdded");
  }

  function cancelHotzoneVariant(): void {
    hotzoneModifierDraft = null;
    hotzoneModifierError = "";
  }

  function selectHotzoneVariant(modifiers: ModifierKey[]): void {
    selectedHotzoneModifiers = [...modifiers];
    cancelHotzoneVariant();
    actionEditorRevision += 1;
    syncHotzoneEditor();
  }

  function removeHotzoneVariant(modifiers: ModifierKey[]): void {
    const slot = ensureProfile().find((zone) => zone.id === selectedZone)!.actions.find((item) => item.trigger === activeTrigger)!;
    slot.modifierActions = (slot.modifierActions ?? []).filter((item) => !sameModifiers(item.modifiers, modifiers));
    currentDisplayHotzones = [...ensureProfile()];
    selectedHotzoneModifiers = [];
    actionEditorRevision += 1;
    syncHotzoneEditor();
    persist("variantDeleted");
  }

  function syncHotzoneEditor(): void {
    actionEditorOverrideKey = "";
    actionEditorOverride = null;
    const zones = settings.monitorProfiles.find(profile => profile.monitorId === selectedDisplayId)?.hotzones ?? settings.hotzones;
    const slot = zones.find(zone => zone.id === selectedZone)?.actions.find(slot => slot.trigger === activeTrigger);
    const action: HotzoneAction = slot ? actionForModifiers(slot, selectedHotzoneModifiers) : { kind: "none" };
    shortcutDraft = action.kind === "shortcut" ? (action.value ?? "") : "";
    shortcutError = "";
  }

  function selectZone(zone: HotzoneId): void {
    flushContinuousSettings();
    selectedZone = zone;
    selectedHotzoneModifiers = [];
    cancelHotzoneVariant();
    mode = "hotzones";
    if (!["top", "right", "bottom", "left"].includes(zone) && activeTrigger.startsWith("slide")) activeTrigger = "hover";
    syncHotzoneEditor();
  }

  let workspaceElement: HTMLElement | null = null;
  let drawerElement: HTMLElement | null = null;
  let focusBeforeDrawer: HTMLElement | null = null;
  let pendingGestureDelete = false;
  let pendingHelperRemoval = false;
  let saveFeedback: SaveState = 'idle';
  const feedback = new SaveFeedback(state => saveFeedback = state);
  const saveKeys: Record<SaveState, UiKey | null> = {
    idle: null, saving: 'saveStateApplying', saved: 'saveStateSaved', waiting: 'saveStateWaiting',
    applied: 'saveStateApplied', error: 'saveStateError', rejected: 'saveStateError'
  };
  $: saveFeedbackKey = saveKeys[saveFeedback];
  onMount(() => () => feedback.dispose());

  async function focusDrawer(restoreFocus: HTMLElement | null = null): Promise<void> {
    await tick();
    if (!mode && restoreFocus?.isConnected) restoreFocus.focus({ preventScroll: true });
    else if (mode && !(drawerElement?.contains(document.activeElement) ?? false)) drawerElement?.querySelector<HTMLElement>(".close-drawer")?.focus({ preventScroll: true });
  }

  function handleDrawerKeydown(event: KeyboardEvent): void {
    if (event.defaultPrevented || event.key !== "Escape" || !mode || pendingGestureDelete || pendingHelperRemoval) return;
    const target = event.target;
    if (target instanceof HTMLElement && target.closest("input, textarea, select, [contenteditable='true'], .shortcut-recorder, .modifier-recorder, .layout-shortcut.recording")) return;
    event.preventDefault();
    closeMode();
  }

  function handleTabKeydown(event: KeyboardEvent): void {
    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
    const tabs = Array.from((event.currentTarget as HTMLElement).querySelectorAll<HTMLButtonElement>("[role='tab']:not(:disabled)"));
    const current = tabs.indexOf(event.target as HTMLButtonElement);
    if (current < 0 || !tabs.length) return;
    event.preventDefault();
    const next = event.key === "Home" ? 0 : event.key === "End" ? tabs.length - 1 : (current + (event.key === "ArrowRight" ? 1 : -1) + tabs.length) % tabs.length;
    tabs[next].focus();
    tabs[next].click();
  }

  function toggleMode(nextMode: Mode): void {
    flushContinuousSettings();
    if (mode === nextMode) {
      closeMode();
      return;
    }
    if (!mode && document.activeElement instanceof HTMLElement) focusBeforeDrawer = document.activeElement;
    if (mode === "hotzones") cancelHotzoneVariant();
    if (mode === "gestures") cancelGestureVariant();
    mode = nextMode;
    void focusDrawer();
  }

  function bindStashGesture(): void {
    settings.mouseGestures = enableStashGesture(settings.mouseGestures);
    settings.floatingStash.enabled = true;
    syncGestureActionDraft();
    persist();
  }

  function editStashGesture(): void {
    const { id, modifiers } = stashEditorTarget(settings.mouseGestures);
    toggleMode("gestures");
    selectGesture(id);
    selectedGestureModifiers = modifiers;
    syncGestureActionDraft();
  }

  function openNavigationFeature(id: NavigationFeatureId): void {
    toggleMode(id as Mode);
  }
  // 模板里调用读取 `ui`/`english` 的普通函数时，Svelte 旧模式会把它整体 untrack，
  // 语言切换后标签不会重算（0.6.6/0.6.7 两次中英混排的根因）。这里把函数本身做成
  // 响应式变量：语言变化 → 函数引用变化 → 模板表达式与子组件 prop 都重新求值。
  const navigationLabelKeys: Record<NavigationFeatureId, UiKey> = { power: "power", hotzones: "hotzones", "edge-hide": "edgeHide", "window-drag": "dragTitle", "floating-stash": "floatingStash", gestures: "gestures", beautification: "beautification", "window-layouts": "windowLayouts", startup: "startupTitle", usage: "usageTitle" };
  const navigationDescriptionKeys: Record<NavigationFeatureId, UiKey> = { power: "navigationTipPower", hotzones: "navigationTipHotzones", "edge-hide": "navigationTipEdgeHide", "window-drag": "dragSummary", "floating-stash": "navigationTipFloating", gestures: "navigationTipGestures", beautification: "navigationTipBeautification", "window-layouts": "navigationTipWindowLayouts", startup: "startupDescription", usage: "navigationTipUsage" };
  $: navigationLabel = (id: NavigationFeatureId): string => ui(navigationLabelKeys[id]);
  $: navigationDescription = (id: NavigationFeatureId): string => ui(navigationDescriptionKeys[id]);
  // 底部页签用一词短标签，保证抽屉挤窄场景也不溢出；完整名称保留在 aria-label/title 和功能入口气泡里。
  const navigationTabLabelKeys: Record<NavigationFeatureId, UiKey> = { power: "navTabPower", hotzones: "navTabHotzones", "edge-hide": "navTabEdgeHide", "window-drag": "navTabDrag", "floating-stash": "navTabFloating", gestures: "navTabGestures", beautification: "navTabBeautification", "window-layouts": "navTabWindowLayouts", startup: "startupTab", usage: "navTabUsage" };
  $: navigationTabLabel = (id: NavigationFeatureId): string => ui(navigationTabLabelKeys[id]);
  function applyNavigationPreferences(value: NavigationPreferences): void {
    navigation = normalizeNavigationPreferences(value);
    saveNavigationPreferences(navigation);
  }

  function closeMode(): void {
    flushContinuousSettings();
    if (mode === "hotzones") cancelHotzoneVariant();
    if (mode === "gestures") cancelGestureVariant();
    mode = null;
    const target = focusBeforeDrawer;
    focusBeforeDrawer = null;
    void focusDrawer(target);
  }

  function selectDisplay(id: string): void {
    selectedDisplayId = id;
    selectedHotzoneModifiers = [];
    cancelHotzoneVariant();
    syncHotzoneEditor();
  }

  function setActionPreset(index: number): void {
    const preset = actionPresets[index] ?? actionPresets[0];
    const { slot, action } = ensureHotzoneActionTarget();
    action.kind = preset.kind;
    action.value = preset.value;
    if (preset.kind === "volume-adjust" || preset.kind === "brightness-adjust") {
      slot.cooldownMs = Math.min(slot.cooldownMs ?? settings.actionCooldownMs, 32);
    }
    shortcutDraft = preset.kind === "shortcut" ? (preset.value ?? "") : "";
    actionEditorOverrideKey = `${selectedDisplayId}:${selectedZone}:${activeTrigger}:${modifierId(selectedHotzoneModifiers)}`;
    actionEditorOverride = action;
    actionEditorRevision += 1;
    settings = { ...settings };
    persist();
  }

  function setActionValue(value: string): void {
    ensureHotzoneActionTarget().action.value = value;
    persist();
  }

  function setActionShortcut(value: string): void {
    const { action: slotAction } = ensureHotzoneActionTarget();
    const targets = [slotAction];
    actionEditorOverrideKey = `${selectedDisplayId}:${selectedZone}:${activeTrigger}:${modifierId(selectedHotzoneModifiers)}`;
    actionEditorOverride = slotAction;
    if (!value) {
      for (const item of targets) { item.kind = "none"; delete item.value; }
      shortcutDraft = "";
      shortcutError = "";
      // 动作编辑区被 {#key actionEditorRevision} 包住，块内表达式会被编译器整体 untrack，
      // 只有 key 变化才会重建。若不递增 revision，清空后下拉框仍显示"自定义快捷键"、
      // 录制器也仍然存在，与实际已清空的配置矛盾（已由 E2E 复现）。
      actionEditorRevision += 1;
      settings = { ...settings };
      persist();
      return;
    }
    // Output actions can be reused across independent regions.
    shortcutError = "";
    for (const item of targets) { item.kind = "shortcut"; item.value = value; }
    // currentAction() 返回的对象不是响应式的，改它的属性界面读不到；
    // shortcutDraft 才是驱动录制器显示的状态。
    shortcutDraft = value;
    settings = { ...settings };
    persist();
  }

  function setTriggerTiming(field: "cooldownMs" | "hoverDelayMs", value: number): void {
    if (!displayReady) return;
    const slot = ensureProfile().find((zone) => zone.id === selectedZone)!.actions.find((item) => item.trigger === activeTrigger)!;
    slot[field] = value;
    persist();
  }

  $: triggerLabel = (trigger: TriggerKind): string => {
    if (trigger === "slide-forward") return ["left", "right"].includes(selectedZone) ? ui("triggerSlideDown") : ui("triggerSlideRight");
    if (trigger === "slide-backward") return ["left", "right"].includes(selectedZone) ? ui("triggerSlideUp") : ui("triggerSlideLeft");
    return english ? triggerLabelsEn[trigger] : triggerLabels[trigger];
  };

  $: triggerGroupLabel = (group: typeof triggerGroups[number]): string => (english ? group.labelEn : group.label);

  $: zoneLabel = (zone: HotzoneId): string => (english ? zoneLabelsEn[zone] : zoneLabels[zone]);

  $: actionOptions = (): { label: string; group: string }[] =>
    actionPresets.map((item) => ({ label: english ? item.labelEn : item.label, group: english ? item.groupEn : item.group }));

  $: actionLabel = (action: HotzoneAction): string => {
    const preset = actionPresets[presetIndex(action)];
    return preset ? (english ? preset.labelEn : preset.label) : ui("customAction");
  };

  $: gestureName = (gesture: GestureTemplate): string => gestureDisplayName(gesture, ui);

  function presetIndex(action: HotzoneAction): number {
    const exact = actionPresets.findIndex((item) => item.kind === action.kind && item.value === action.value);
    if (exact >= 0) return exact;
    const custom = actionPresets.findIndex((item) => item.kind === action.kind && item.value === undefined);
    return Math.max(0, custom);
  }

  function toggleEdge(edge: Edge): void {
    const profile = settings.edgeHide.monitorProfiles.find((item) => item.monitorId === selectedDisplayId);
    const current = profile?.edges ?? settings.edgeHide.edges;
    const edges = current.includes(edge) ? current.filter((item) => item !== edge) : [...current, edge];
    settings = {
      ...settings,
      edgeHide: {
        ...settings.edgeHide,
        monitorProfiles: profile
          ? settings.edgeHide.monitorProfiles.map((item) => item.monitorId === selectedDisplayId ? { ...item, edges } : item)
          : [...settings.edgeHide.monitorProfiles, { monitorId: selectedDisplayId, edges }]
      }
    };
    persist("edgeUpdated");
  }

  function addForeground(target: "hotzones" | "edge" | "gestures" | "drag"): void {
    if (!foregroundApp) { lastMessage = "foregroundMissing"; return; }
    const list = target === "hotzones" ? settings.pausedApps
      : target === "edge" ? settings.edgeHide.excludedApps
      : target === "drag" ? settings.windowDrag.pausedApps
      : settings.mouseGestures.pausedApps;
    if (!list.some((item) => item.toLowerCase() === foregroundApp.toLowerCase())) list.push(foregroundApp);
    persist(format(ui("statusAppAdded"), { app: foregroundApp }));
  }

  function removeApp(target: "hotzones" | "edge" | "gestures" | "drag", app: string): void {
    if (target === "hotzones") settings.pausedApps = settings.pausedApps.filter((item) => item !== app);
    else if (target === "edge") settings.edgeHide.excludedApps = settings.edgeHide.excludedApps.filter((item) => item !== app);
    else if (target === "drag") settings.windowDrag.pausedApps = settings.windowDrag.pausedApps.filter((item) => item !== app);
    else settings.mouseGestures.pausedApps = settings.mouseGestures.pausedApps.filter((item) => item !== app);
    persist();
  }

  function currentGesture(): GestureTemplate {
    return settings.mouseGestures.gestures.find((gesture) => gesture.id === selectedGestureId)
      ?? settings.mouseGestures.gestures[0];
  }

  function currentGestureAction(): HotzoneAction {
    const gesture = currentGesture();
    if (!selectedGestureModifiers.length) return gesture.action;
    return (gesture.modifierActions ?? []).find((item) => sameModifiers(item.modifiers, selectedGestureModifiers))?.action
      ?? { kind: "none" };
  }

  function ensureGestureActionTarget(): HotzoneAction {
    const gesture = currentGesture();
    gesture.modifierActions ??= [];
    if (!selectedGestureModifiers.length) return gesture.action;
    const variant = gesture.modifierActions.find((item) => sameModifiers(item.modifiers, selectedGestureModifiers));
    if (!variant) {
      selectedGestureModifiers = [];
      return gesture.action;
    }
    return variant.action;
  }

  function beginGestureVariant(): void {
    const variants = currentGesture().modifierActions ?? [];
    if (variants.length >= MAX_MODIFIER_VARIANTS) {
      gestureModifierError = format(ui("statusVariantLimit"), { max: MAX_MODIFIER_VARIANTS });
      return;
    }
    gestureModifierDraft = [];
    gestureModifierError = "";
  }

  function commitGestureVariant(modifiers: ModifierKey[]): void {
    gestureModifierDraft = [...modifiers];
    if (!modifiers.length) {
      gestureModifierError = "";
      return;
    }
    const gesture = currentGesture();
    const result = addModifierVariant(gesture.modifierActions, modifiers);
    if (!result.ok) {
      gestureModifierError = modifierVariantError(result.error);
      return;
    }
    gesture.modifierActions = result.variants;
    selectedGestureModifiers = result.modifiers;
    gestureModifierDraft = null;
    gestureModifierError = "";
    settings = { ...settings };
    syncGestureActionDraft();
    persist("gestureVariantAdded");
  }

  function cancelGestureVariant(): void {
    gestureModifierDraft = null;
    gestureModifierError = "";
  }

  function removeGestureVariant(modifiers: ModifierKey[]): void {
    const gesture = currentGesture();
    gesture.modifierActions = (gesture.modifierActions ?? []).filter((item) => !sameModifiers(item.modifiers, modifiers));
    selectedGestureModifiers = [];
    syncGestureActionDraft();
    persist("gestureVariantDeleted");
  }

  function createGesture(): void {
    if (settings.mouseGestures.gestures.length >= MAX_GESTURE_TEMPLATES) {
      lastMessage = format(ui("statusGestureLimitCount"), { max: MAX_GESTURE_TEMPLATES });
      return;
    }
    const gesture: GestureTemplate = {
      id: `gesture-${globalThis.crypto?.randomUUID?.() ?? Date.now()}`,
      name: ui("newGesture"),
      enabled: true,
      builtin: false,
      mode: "action",
      action: { kind: "none" },
      modifierActions: [],
      samples: []
    };
    settings.mouseGestures.gestures = [...settings.mouseGestures.gestures, gesture];
    selectGesture(gesture.id);
    gestureConflict = "";
    persist("gestureCreated");
  }

  function selectGesture(id: string): void {
    flushContinuousSettings();
    selectedGestureId = id;
    selectedGestureModifiers = [];
    cancelGestureVariant();
    gestureConflict = findGestureConflict(currentGesture());
    // 切换手势时同步对应动作的编辑区草稿。
    syncGestureActionDraft();
  }

  function syncGestureActionDraft(): void {
    const action = currentGestureAction();
    gestureActionDraft = { ...action };
    gestureShortcutDraft = action.kind === "shortcut" ? (action.value ?? "") : "";
    gestureShortcutError = "";
  }

  function recordGesture(sample: GesturePoint[]): void {
    const gesture = currentGesture();
    const normalized = resampleGesture(sample);
    if (!normalized.length) { gestureConflict = ui("gestureTooShort"); return; }
    gesture.samples = [...gesture.samples.slice(-7), normalized];
    gestureConflict = findGestureConflict(gesture);
    persist(gesture.samples.length < 3 ? format(ui("statusGestureSampleSaved"), { count: gesture.samples.length }) : "gestureSamplesUpdated");
  }

  function renameGesture(event: Event): void {
    const name = Array.from((event.currentTarget as HTMLInputElement).value.trim()).slice(0, 40).join("");
    const gesture = currentGesture();
    if (!name && !gesture.builtin) return;
    gesture.name = name || undefined;
    persistContinuous();
  }

  function duplicateGesture(): void {
    const source = currentGesture();
    const copy: GestureTemplate = {
      ...source,
      id: `gesture-${globalThis.crypto?.randomUUID?.() ?? Date.now()}`,
      name: format(ui("gestureCopyName"), { name: gestureName(source) }).slice(0, 40),
      builtin: false,
      action: { ...source.action },
      modifierActions: (source.modifierActions ?? []).map((item) => ({ modifiers: [...item.modifiers], action: { ...item.action } })),
      samples: source.samples.map((sample) => sample.map((point) => ({ ...point })))
    };
    settings.mouseGestures.gestures = [...settings.mouseGestures.gestures, copy];
    selectGesture(copy.id);
    persist("gestureDuplicateCreated");
  }

  function deleteGesture(): void {
    if (!currentGesture().builtin) pendingGestureDelete = true;
  }

  function confirmGestureDelete(): void {
    const gesture = currentGesture();
    pendingGestureDelete = false;
    if (gesture.builtin) return;
    const index = settings.mouseGestures.gestures.indexOf(gesture);
    const removed = structuredClone(gesture);
    offerUndo({ zh: '已删除手势', en: 'Gesture deleted', undo: async () => {
      const list = settings.mouseGestures.gestures;
      if (list.length >= MAX_GESTURE_TEMPLATES || list.some(g => g.id === removed.id)) return false;
      const next = structuredClone(settings);
      next.mouseGestures.gestures.splice(index, 0, removed);
      return restoreGesture(next, removed.id);
    } });
    settings.mouseGestures.gestures = settings.mouseGestures.gestures.filter((item) => item.id !== gesture.id);
    selectGesture(settings.mouseGestures.gestures[0]?.id ?? "");
    gestureConflict = "";
    persist("gestureDeleted");
  }

  function clearGestureSamples(): void {
    const gesture = currentGesture();
    if (!gesture.samples.length) return;
    const samples = structuredClone(gesture.samples);
    offerUndo({ zh: '已清空手势样本', en: 'Gesture samples cleared', undo: async () => {
      const next = structuredClone(settings);
      const target = next.mouseGestures.gestures.find(g => g.id === gesture.id);
      if (!target || target.samples.length) return false;
      target.samples = samples;
      return restoreGesture(next, target.id);
    } });
    gesture.samples = [];
    gestureConflict = "";
    persist("gestureSamplesCleared");
  }

  async function restoreGesture(next: AppSettings, id: string): Promise<boolean> {
    const prepared = prepareSettingsUpdate(next);
    if (!(await savePreparedSettings(prepared.normalized))) return false;
    settings = prepared.editable;
    selectGesture(id);
    feedback.sent(helper.sendConfig(prepared.normalized));
    return true;
  }

  function toggleGestureEnabled(event: Event): void {
    currentGesture().enabled = (event.currentTarget as HTMLInputElement).checked;
    persist();
  }

  function setGestureActionPreset(index: number): void {
    const preset = actionPresets[index] ?? actionPresets[0];
    const action = ensureGestureActionTarget();
    action.kind = preset.kind;
    action.value = preset.value;
    gestureActionDraft = { kind: preset.kind, value: preset.value };
    gestureShortcutDraft = preset.kind === "shortcut" ? (preset.value ?? "") : "";
    gestureShortcutError = "";
    settings = { ...settings };
    persist();
  }

  function setGestureActionValue(value: string): void {
    ensureGestureActionTarget().value = value;
    gestureActionDraft = { ...gestureActionDraft, value };
    persist();
  }

  // 与触发角对齐：手势的自定义快捷键同样用录制器，而不是手输文本。
  function setGestureActionShortcut(value: string): void {
    const action = ensureGestureActionTarget();
    gestureShortcutError = "";
    if (!value) {
      action.kind = "none";
      delete action.value;
      gestureShortcutDraft = "";
      gestureActionDraft = { kind: "none" };
    } else {
      action.kind = "shortcut";
      action.value = value;
      gestureShortcutDraft = value;
      gestureActionDraft = { kind: "shortcut", value };
    }
    settings = { ...settings };
    persist();
  }

  function gesturePath(points: GesturePoint[]): string {
    return points.map((point, index) => `${index ? "L" : "M"} ${point.x * 100} ${point.y * 100}`).join(" ");
  }

  function findGestureConflict(target: GestureTemplate): string {
    const sample = target.samples.at(-1);
    if (!sample) return "";
    const similarity = createGestureMatcher(sample);
    let best: { name: string; score: number } | null = null;
    for (const gesture of settings.mouseGestures.gestures) {
      if (gesture.id === target.id || !gesture.enabled) continue;
      for (const other of gesture.samples) {
        const score = similarity(other);
        if (!best || score > best.score) best = { name: gestureName(gesture), score };
      }
    }
    return best && best.score >= 0.88 ? format(ui("gestureSimilarity"), { name: best.name, score: Math.round(best.score * 100) }) : "";
  }

  function markHelperReady(): void {
    helperError = "";
    helperWasReady = true;
    helperRecoveryFailed = false;
    if (recoveringHelper) {
      recoveringHelper = false;
      lastMessage = "helperRecovered";
    }
    if (helperStabilityTimer) clearTimeout(helperStabilityTimer);
    helperStabilityTimer = setTimeout(() => {
      helperStabilityTimer = null;
      if (helperWasReady && helperStatus === "connected") helperRecovery.markStable();
    }, HELPER_STABILITY_MS);
  }

  function scheduleHelperRecovery(): void {
    if (switchingPrivilege || helperRecoveryTimer || helperRecoveryFailed || stopping || upgradingHelper) return;
    if (helperRecovery.requestRecovery() === "fail") {
      failHelperRecovery("helperRecoveryStopped");
      return;
    }
    recoveringHelper = true;
    lastMessage = "helperRecovering";
    helperRecoveryTimer = setTimeout(async () => {
      helperRecoveryTimer = null;
      try {
        const result = await host.startHelper();
        if (!result.ok) {
          failHelperRecovery(result.error ?? "helperRecoveryFailed");
          return;
        }
        lastMessage = "helperRestarting";
        helper.connect();
      } catch (error) {
        failHelperRecovery(format(ui("helperRecoveryFailedDetail"), { error: error instanceof Error ? error.message : String(error) }));
      }
    }, 500);
  }

  function failHelperRecovery(message: string): void {
    recoveringHelper = false;
    helperRecoveryFailed = true;
    helper.disconnect();
    const rendered = formatHelperStartError(message);
    helperError = rendered;
    lastMessage = rendered;
  }

  function resetHelperRecovery(): void {
    clearHelperRecoveryTimers();
    helperRecovery.reset();
    helperWasReady = false;
    recoveringHelper = false;
    helperRecoveryFailed = false;
    helperError = "";
  }

  function clearHelperRecoveryTimers(): void {
    if (helperRecoveryTimer) clearTimeout(helperRecoveryTimer);
    if (helperStabilityTimer) clearTimeout(helperStabilityTimer);
    helperRecoveryTimer = null;
    helperStabilityTimer = null;
  }

  async function startHelper(): Promise<boolean> {
    const result = await host.startHelper();
    privilegeNotice = result.warning ?? "";
    lastMessage = result.ok
      ? result.alreadyRunning ? "helperStarting" : "helperStartedConnecting"
      : result.error ? formatHelperStartError(result.error) : "helperStartFailed";
    if (result.ok) helper.connect();
    else helperError = lastMessage;
    return result.ok;
  }
  async function switchHelperPrivilege(): Promise<void> {
    if (!host.setHelperElevation || switchingPrivilege || starting || stopping || upgradingHelper || recoveringHelper || !settings.enabled || helperStatus !== "connected" || helperElevated === null) return;
    const desired = !helperElevated;
    switchingPrivilege = true;
    privilegeNotice = "";
    try {
      // Persist before invalidating the current connection/recovery state.
      if (!(await applyNow())) return;
      resetHelperRecovery();
      helper.disconnect();
      const result = await host.setHelperElevation(desired);
      helperElevated = typeof result.elevated === "boolean" ? result.elevated : null;
      if (result.ok) {
        privilegeNotice = result.warning ?? "";
        helper.sendConfig(settings);
        helper.connect();
      } else {
        helperError = result.error ?? "adminSwitchFailed";
        // A failed replacement can leave the previous helper alive; recover its actual ready state.
        if (helperElevated !== null) {
          helper.sendConfig(settings);
          helper.connect();
        }
      }
    } catch (error) {
      helperError = error instanceof Error ? error.message : String(error);
    } finally { switchingPrivilege = false; }
  }
  function openHelperPage(target: "repository" | "release"): void {
    const url = helperInstallState[target];
    if (url) host.openExternal(url);
  }
  function stopHelper(): void {
    stopping = true;
    resetHelperRecovery();
    helper.stop();
    lastMessage = "helperStopping";
  }
  async function setPowerEnabled(enabled: boolean): Promise<void> {
    if (switchingPrivilege || starting || stopping || upgradingHelper) return;
    const previousEnabled = settings.enabled;
    settings = { ...settings, enabled };
    if (enabled) {
      starting = true;
      lastMessage = "helperStarting";
    } else {
      stopping = true;
      lastMessage = "helperStopping";
    }
    // Flush the DOM, then let the browser paint before storage/native work.
    // Persist before launch and never permit duplicate starts.
    await tick();
    await afterUiPaint();
    if (!mounted) { settings = { ...settings, enabled: previousEnabled }; starting = false; stopping = false; return; }
    if (!(await applyNow())) {
      settings = { ...settings, enabled: previousEnabled };
      starting = false;
      stopping = false;
      return;
    }
    if (enabled) {
      resetHelperRecovery();
      try {
        if (!(await startHelper())) {
          settings = { ...settings, enabled: false };
          await savePreparedSettings(normalizeSettings(settings));
        }
      } finally {
        starting = false;
      }
    } else {
      stopHelper();
    }
  }
  function togglePower(event: Event): void {
    void setPowerEnabled((event.currentTarget as HTMLInputElement).checked);
  }
  function requestHelperUpgrade(actualVersion: unknown): void {
    if (upgradingHelper) return;
    if (helperUpgradeAttempts >= 4) {
      lastMessage = "helperUpgradeFailed";
      return;
    }
    helperUpgradeAttempts += 1;
    helperRecovery.reset();
    upgradingHelper = true;
    const current = typeof actualVersion === "string" ? actualVersion : ui("helperVersionLegacy");
    lastMessage = format(ui("helperUpgradeProgress"), { current, expected: expectedHelperVersion ?? "" });
    helper.stop();
  }
  function scheduleHelperUpgradeRestart(): void {
    if (!upgradingHelper || helperUpgradeTimer) return;
    helperUpgradeTimer = setTimeout(async () => {
      helperUpgradeTimer = null;
      const result = await host.startHelper();
      upgradingHelper = false;
      if (result.ok) {
        lastMessage = "helperUpgradeStarted";
        helper.connect();
      } else {
        lastMessage = result.error ?? "helperUpgradeStartFailed";
      }
    }, 500);
  }
  async function applyNow(): Promise<boolean> {
    const release = cancelContinuousSettings();
    feedback.begin();
    const prepared = prepareSettingsUpdate(settings);
    settings = prepared.editable;
    const result = await trackSettingsSave(settingsApply.applyNow(prepared.normalized));
    release?.();
    if (!handleSettingsCommit(result)) return false;
    feedback.sent(!!result.sent);
    lastMessage = result.sent ? "configSent" : "savedWaiting";
    return true;
  }
  let configSafety: ConfigSafety | undefined;
  function resetSettings() { void configSafety?.previewReset(); }
  function refreshEditors() {
    rejectedDragBinding = false;
    selectedHotzoneModifiers = [];
    cancelHotzoneVariant();
    syncHotzoneEditor();
    selectGesture(settings.mouseGestures.gestures[0]?.id ?? '');
  }
  async function applyReplacement(next: AppSettings, importedLayouts?: WindowLayoutSnapshot[]): Promise<boolean> {
    const release = configSync?.hold();
    const previousLayouts = importedLayouts === undefined ? undefined : loadWindowLayouts();
    try {
      if (importedLayouts !== undefined) saveWindowLayouts(importedLayouts);
      if (!(await savePreparedSettings(next))) {
        if (previousLayouts !== undefined) {
          try { saveWindowLayouts(previousLayouts); } catch { /* Keep the current storage if rollback is unavailable. */ }
        }
        return false;
      }
      dismissUndo();
      settings = next;
      refreshEditors();
      feedback.sent(helper.sendConfig(next));
      if (importedLayouts !== undefined) lastMessage = "configImportedWithLayouts";
      return true;
    } catch (error) {
      if (previousLayouts !== undefined) {
        try { saveWindowLayouts(previousLayouts); } catch { /* Keep the applied settings if storage cannot roll back. */ }
      }
      throw error;
    } finally { release?.(); }
  }
  async function exportSettings(): Promise<void> {
    flushContinuousSettings();
    try {
      const bundle = { ...normalizeSettings(settings), windowLayouts: loadWindowLayouts() };
      lastMessage = await host.exportSettings(bundle) ? "configExported" : "configExportCancelled";
    } catch (error) {
      lastMessage = format(ui("configExportFailed"), { error: error instanceof Error ? error.message : String(error) });
    }
  }
  async function importSettings(): Promise<void> {
    try {
      const imported = await host.importSettings();
      if (!imported) { lastMessage = "configImportCancelled"; return; }
      await configSafety?.previewImport(imported);
    } catch (error) {
      lastMessage = format(ui("configImportFailed"), { error: error instanceof Error ? error.message : ui("configInvalid") });
    }
  }
  async function copyDiagnostics(): Promise<void> {
    try {
      await navigator.clipboard.writeText(JSON.stringify(await collectDiagnostics(), null, 2));
      lastMessage = "diagnosticsCopied";
    } catch (error) {
      lastMessage = format(ui("diagnosticsFailed"), { error: error instanceof Error ? error.message : String(error) });
    }
  }
  function cloneHotzones(zones: HotzoneSetting[]): HotzoneSetting[] { return zones.map((zone) => ({ ...zone, ...(zone.geometry ? { geometry: { ...zone.geometry } } : {}), actions: zone.actions.map((item) => ({ trigger: item.trigger, action: { ...item.action }, modifierActions: (item.modifierActions ?? []).map((variant) => ({ modifiers: [...variant.modifiers], action: { ...variant.action } })), cooldownMs: item.cooldownMs, hoverDelayMs: item.hoverDelayMs })) })); }
  function hasSecureBridge(): boolean { return host.kind === "desktop"; }
</script>

{#snippet topmostPinOption()}
  <div class="setting-title topmost-pin-option">
    <div><h2>{ui("pinTooltip")}</h2><p>{ui("pinTooltipDescription")}</p></div>
    <label class="mini-switch"><input aria-label={ui("enablePin")} bind:checked={settings.topmostPin.enabled} on:change={() => persist()} type="checkbox" /><span></span></label>
  </div>
{/snippet}

<svelte:window on:keydown={handleDrawerKeydown} on:focus={usageHistory.checkDate} />
<svelte:document on:visibilitychange={updateUsageVisibility} />

<div class:app-disabled={!settings.enabled} class="app-shell">
  <header class="topbar">
    <div class="brand"><img src="app-icon.png" alt="" /><strong>{ui("brandName")}</strong></div>
    <div class:connected={runtimeState === "running"} class="connection"><i></i>{connectionLabel}</div>
    <label class="master" class:busy={starting || stopping || switchingPrivilege || runtimeState === "starting"} aria-busy={starting || stopping || switchingPrivilege || runtimeState === "starting"}><small class="master-status" aria-live="polite" role="status">{switchingPrivilege ? ui("adminSwitching") : stopping ? ui("runtimeStopping") : starting || runtimeState === "starting" ? ui("runtimeStarting") : ""}</small>{ui("masterState")} <input aria-label={ui("masterState")} checked={settings.enabled} disabled={starting || stopping || switchingPrivilege} on:change={togglePower} type="checkbox" /><span><i aria-hidden="true"></i></span></label>
    <button aria-label={ui("settingsLabel")} title={ui("settingsLabel")} class="theme-toggle settings-toggle" class:active={mode === "more"} aria-expanded={mode === "more"} on:click={() => toggleMode("more")} type="button">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8"><path d="m9.4 3-.5 2.1-1.8 1-2.1-.6-2.2 3.8 1.6 1.5v2.2l-1.6 1.5L5 18.3l2.1-.6 1.8 1 .5 2.1h4.4l.5-2.1 1.8-1 2.1.6 2.2-3.8-1.6-1.5v-2.2l1.6-1.5-2.2-3.8-2.1.6-1.8-1-.5-2.1z"/><circle cx="11.6" cy="12" r="3.1"/></svg>
    </button>
    <button aria-label={theme === "dark" ? ui("themeLight") : ui("themeDark")} class="theme-toggle" on:click={toggleTheme} title={theme === "dark" ? ui("themeLight") : ui("themeDark")} type="button">
      <svg class="icon-sun" fill="none" stroke="currentColor" stroke-linecap="round" stroke-width="1.8" viewBox="0 0 24 24"><circle cx="12" cy="12" r="4.2" /><path d="M12 2.5v2.4M12 19.1v2.4M2.5 12h2.4M19.1 12h2.4M5 5l1.7 1.7M17.3 17.3 19 19M19 5l-1.7 1.7M6.7 17.3 5 19" /></svg>
      <svg class="icon-moon" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" viewBox="0 0 24 24"><path d="M20.4 13.2A8.4 8.4 0 1 1 10.8 3.6a6.8 6.8 0 0 0 9.6 9.6z" /></svg>
    </button>
  </header>

  <main bind:this={workspaceElement} class:usage-open={mode === "usage"} class:drawer-open={mode !== null} class:startup-open={mode === "startup"} class:gesture-open={mode === "gestures"} class="workspace">
    <section id="workspace-preview" class="scene" aria-label={mode === "usage" ? ui("usageTitle") : ui("displayAndPreview")}>
      {#if mode === "usage"}
        <div class="usage-scene"><UsageOverview model={usageModel} {english} /></div>
      {:else}
      <div class="scene-tools">
        <div class:ready={displayReady} class:pending={detectingDisplays} class="display-picker" role="status">
          <i aria-hidden="true" class:ready={displayReady} class:pending={detectingDisplays}></i>
          <span class="display-status">{displayReady ? formatCount(ui, displays.length, "displayCountOne", "displayCountMany") : detectingDisplays ? ui("detectingDisplays") : ui("displayPreview")}</span>
        </div>
        {#if mode === "hotzones"}<p>{ui("chooseArea")}</p>{:else if mode === "edge-hide"}<p>{ui("chooseEdge")}</p>{:else if mode === "gestures"}<p>{ui("drawGesture")}</p>{:else if mode === null}<p>{ui("chooseFeature")}</p>{/if}
      </div>

      {#if mode === "floating-stash"}
        <FloatingStashPreview {english} config={settings.floatingStash} />
      {:else if mode === "window-drag"}
        <WindowDragPreview {english} config={settings.windowDrag} />
      {:else}
      <MonitorStage
        {english}
        {displays}
        {mode}
        {selectedDisplayId}
        {selectedZone}
        displayReady={displayReady}
        edgeHideEnabled={settings.edgeHide.enabled}
        edgeHideEdges={currentDisplayEdgeHideEdges}
        hotzonesEnabled={settings.hotzonesEnabled}
        hotzones={currentDisplayHotzones}
        edgeSize={settings.edgeSize}
        onSelectDisplay={selectDisplay}
        onSelectZone={selectZone}
        onToggleEdge={toggleEdge}
      />

      {/if}

      {/if}

      <nav class="mode-nav" aria-label={ui("featureNavigation")}>
        {#each visibleNavigation as item (item)}
          <button aria-current={mode === item ? "page" : undefined} aria-label={navigationLabel(item)} title={navigationLabel(item)} data-feature-id={item} class:active={mode === item} on:click={() => openNavigationFeature(item)} type="button">
            <NavGlyph id={item} />
            <b>{navigationTabLabel(item)}</b>
          </button>
        {/each}
      </nav>
    </section>

    <WorkspaceSplitter workspace={workspaceElement} {mode} controls="workspace-preview" label={ui("resizePanes")} resetLabel={ui("resetPaneWidth")} />

    {#if mode !== null}
      <aside aria-label={mode === "usage" ? ui("usageDetailsTitle") : mode === "more" ? ui("settingsLabel") : navigationLabel(mode)} bind:this={drawerElement} class:gesture-drawer={mode === "gestures"} class="drawer" in:fly={{ x: 16, duration: reducedMotion ? 0 : 180 }}>
        <header class="drawer-head">
          <div class="drawer-heading"><h2 class="drawer-title">{mode === "usage" ? ui("usageDetailsTitle") : mode === "more" ? ui("settingsLabel") : mode === "hotzones" ? ui("hotzoneTitle") : mode === "gestures" ? ui("gestureHeading") : navigationLabel(mode)}</h2>
            {#if mode !== "usage" && saveFeedbackKey}
              <div class="save-feedback" class:error={saveFeedback === 'error' || saveFeedback === 'rejected'} class:applied={saveFeedback === 'applied'} role="status">
                {ui(saveFeedbackKey)}
                {#if saveFeedback === 'error'}<button type="button" on:click={() => persist()}>{ui('saveRetry')}</button>{/if}
              </div>
            {:else}{#if mode !== "edge-hide" && mode !== "window-drag" && mode !== "floating-stash" && mode !== "usage"}<p>{mode === "hotzones" ? `${zoneLabel(selectedZone)} · S${Math.max(0, displays.findIndex((item) => item.id === selectedDisplayId)) + 1}` : mode === "gestures" ? ui("gestureSubtitle") : mode === "more" ? ui("moreSubtitle") : mode === "beautification" ? ui("beautificationSubtitle") : mode === "window-layouts" ? ui("windowLayoutsSubtitle") : mode === "startup" ? ui("startupDescription") : ui("powerSubtitle")}</p>{/if}{/if}
          </div>
          <div class="drawer-head-actions">
            {#if mode === "edge-hide"}
              <label class="mini-switch feature-header-toggle"><input aria-label={ui("enableEdge")} bind:checked={settings.edgeHide.enabled} on:change={() => persist()} type="checkbox" /><span></span></label>
            {:else if mode === "window-drag"}
              <label class="mini-switch feature-header-toggle"><input aria-label={ui("enableDrag")} bind:checked={settings.windowDrag.enabled} on:change={() => persist()} type="checkbox" /><span></span></label>
            {:else if mode === "hotzones"}
              <label class="mini-switch feature-header-toggle"><input aria-label={ui("enableHotzones")} bind:checked={settings.hotzonesEnabled} on:change={() => persist()} type="checkbox" /><span></span></label>
            {:else if mode === "floating-stash"}
              <label class="mini-switch feature-header-toggle"><input aria-label={ui("enableFloating")} bind:checked={settings.floatingStash.enabled} on:change={() => persist()} type="checkbox" /><span></span></label>
            {:else if mode === "gestures"}
              <label class="mini-switch feature-header-toggle gesture-master-toggle"><input aria-label={ui("enableGesture")} bind:checked={settings.mouseGestures.enabled} on:change={() => persist()} type="checkbox" /><span></span></label>
            {/if}
            <button aria-label={ui("close")} class="close-drawer" on:click={closeMode} type="button">×</button>
          </div>
        </header>

        {#key mode}
          <div class="drawer-body" in:fade={{ duration: reducedMotion ? 0 : 140 }}>
            {#if mode === "hotzones"}
              <div class="feature-intro hotzone-master-intro">
                <FeatureIntroCopy summary={ui("hotzoneSummary")} description={ui("hotzoneDescription")} detailsLabel={ui("featureDetails")} />
              </div>

              <div class="feature-settings-body" class:off={!settings.hotzonesEnabled}>
                {#if !displayReady}
                  <p class="empty hotzone-connection-note" class:error={Boolean(helperError)} role={helperError ? "alert" : "status"}>{helperError ? statusText(helperError, english) : ui("waitingForDisplays")}</p>
                {/if}
                <div class="monitor-hotzone-settings" inert={!displayReady}>
                <div aria-label={ui("hotzones")} class="trigger-tabs" on:keydown={handleTabKeydown} role="tablist" tabindex="-1">
                  {#each triggerGroups as group}
                    <button aria-selected={group.items.includes(activeTrigger)} class:active={group.items.includes(activeTrigger)} role="tab" tabindex={group.items.includes(activeTrigger) ? 0 : -1} disabled={group.items.includes("slide-forward") && !["top", "right", "bottom", "left"].includes(selectedZone)} on:click={() => { activeTrigger = group.items[0]; selectedHotzoneModifiers = []; cancelHotzoneVariant(); syncHotzoneEditor(); }} type="button">{triggerGroupLabel(group)}</button>
                  {/each}
                </div>
                {#if activeTrigger.startsWith("wheel") || activeTrigger.startsWith("slide")}
                  <div aria-label={triggerLabel(activeTrigger)} class="direction-tabs" on:keydown={handleTabKeydown} role="tablist" tabindex="-1">
                    {#each triggerGroups.find((group) => group.items.includes(activeTrigger))?.items ?? [] as trigger}
                      <button aria-selected={activeTrigger === trigger} class:active={activeTrigger === trigger} role="tab" tabindex={activeTrigger === trigger ? 0 : -1} on:click={() => { activeTrigger = trigger; selectedHotzoneModifiers = []; cancelHotzoneVariant(); syncHotzoneEditor(); }} type="button">{triggerLabel(trigger)}</button>
                    {/each}
                  </div>
                {/if}
                <div class="modifier-variants">
                  <div class="variant-tabs">
                    <button class:active={!selectedHotzoneModifiers.length && hotzoneModifierDraft === null} on:click={() => selectHotzoneVariant([])} type="button">{ui("direct")}</button>
                    {#each currentHotzoneModifierActions as variant}
                      <button class:active={hotzoneModifierDraft === null && sameModifiers(selectedHotzoneModifiers, variant.modifiers)} on:click={() => selectHotzoneVariant(variant.modifiers)} type="button">{modifierLabel(variant.modifiers)}</button>
                    {/each}
                    <span class="variant-spacer"></span>
                    <button aria-label={ui("addHotzoneVariant")} class="variant-add" disabled={currentHotzoneModifierActions.length >= MAX_MODIFIER_VARIANTS} on:click={beginHotzoneVariant} title={ui("newVariant")} type="button">＋</button>
                    {#if selectedHotzoneModifiers.length && hotzoneModifierDraft === null}<button aria-label={ui("deleteVariant")} class="variant-delete" on:click={() => removeHotzoneVariant(selectedHotzoneModifiers)} title={ui("deleteHotzoneVariant")} type="button">×</button>{/if}
                  </div>
                  {#if hotzoneModifierDraft !== null}
                    <div class="modifier-draft"><ModifierRecorder english={english} label={ui("recordHotzoneVariant")} value={hotzoneModifierDraft} onChange={commitHotzoneVariant} /><button aria-label={ui("cancelHotzoneVariant")} class="variant-delete" on:click={cancelHotzoneVariant} title={ui("cancel")} type="button">×</button></div>
                  {/if}
                  {#if hotzoneModifierError}<p class="modifier-error" role="alert">{hotzoneModifierError}</p>{/if}
                </div>
                {#if hotzoneModifierDraft === null}
                {#key `${selectedDisplayId}:${selectedZone}:${activeTrigger}:${modifierId(selectedHotzoneModifiers)}:${actionEditorRevision}`}
                <div class="action-editor">
                  <label><span>{ui("action")}</span><ActionPicker options={actionOptions()} value={presetIndex(currentAction())} onSelect={setActionPreset} /></label>
                  {#if currentAction().kind === "toggle-window-topmost"}{@render topmostPinOption()}{/if}
                  {#if currentAction().kind === "open-command" || (currentAction().kind === "shortcut" && !actionPresets.some((item) => item.kind === "shortcut" && item.value !== undefined && item.value === currentAction().value))}
                    <label><span>{currentAction().kind === "shortcut" ? ui("shortcut") : ui("command")}</span>{#if currentAction().kind === "shortcut"}<ShortcutRecorder {helper} english={english} label={ui("recordShortcut")} value={shortcutDraft} onChange={setActionShortcut} />{#if shortcutError}<p class="modifier-error" role="alert">{shortcutError}</p>{/if}{:else}<input use:commandSetting={{ key: `${displayReady}:${selectedDisplayId}:${selectedZone}:${activeTrigger}:${modifierId(selectedHotzoneModifiers)}`, value: currentAction().value ?? "", onChange: setActionValue }} placeholder={ui("enterValue")} />{/if}</label>
                  {/if}
                  <div class="action-state"><i class:enabled={currentAction().kind !== "none"}></i><div><strong>{triggerLabel(activeTrigger)}</strong><p>{currentAction().kind === "none" ? ui("noAction") : actionLabel(currentAction())}</p></div></div>
                </div>
                {/key}
                {/if}
                <div class:single={activeTrigger !== "hover"} class="timing">{#if activeTrigger === "hover"}<label><span>{ui("hoverDelay")}</span><div><input use:numberSetting={{ key: `${displayReady}:${selectedDisplayId}:${selectedZone}:${activeTrigger}`, value: currentTriggerSlot().hoverDelayMs ?? settings.hoverDelayMs, onChange: (value) => setTriggerTiming("hoverDelayMs", value) }} min="0" max="3000" type="number" /><em>ms</em></div></label>{/if}<label><span>{ui("cooldown")}</span><div><input use:numberSetting={{ key: `${displayReady}:${selectedDisplayId}:${selectedZone}:${activeTrigger}`, value: currentTriggerSlot().cooldownMs ?? settings.actionCooldownMs, onChange: (value) => setTriggerTiming("cooldownMs", value) }} min="10" max="5000" type="number" /><em>ms</em></div></label></div>
                </div>
                <div class="subhead" style="margin-top:18px"><div><h2>{ui("hotzoneParameters")}</h2><p>{ui("hotzoneParametersDescription")}</p></div></div>
                <div class="setting-title hotzone-hint-setting"><div><h2>{ui("showHotzoneHint")}</h2><p>{ui("hotzoneHintDescription")}</p></div><label class="mini-switch"><input aria-label={ui("showHotzoneHint")} bind:checked={settings.showHotzoneHint} on:change={() => persist()} type="checkbox" /><span></span></label></div>
                <HotzoneGeometryEditor
                  zone={currentDisplayHotzones.find((zone) => zone.id === selectedZone) ?? currentDisplayHotzones[0]}
                  display={displayReady ? displays.find((display) => display.id === selectedDisplayId) : undefined}
                  monitorId={selectedDisplayId}
                  edgeSize={settings.edgeSize}
                  ready={displayReady}
                  {language}
                  onChange={setHotzoneGeometry}
                  onReset={resetHotzoneGeometry}
                  onSelectZone={selectZone}
                />
                <div class="list-section"><div class="subhead"><div><h2>{ui("pausedApps")}</h2><p>{ui("foreground")}{foregroundApp || ui("noForeground")}</p></div><button class="quiet" on:click={() => addForeground("hotzones")} type="button">+ {ui("addCurrentApp")}</button></div><div class="app-list">{#each settings.pausedApps as app}<div><span>{app}</span><button aria-label={format(ui("removeApp"), { app })} on:click={() => removeApp("hotzones", app)} type="button">×</button></div>{:else}<p class="empty">{ui("noPausedApps")}</p>{/each}</div></div>
              </div>
            {:else if mode === "floating-stash"}
              <FloatingStashPanel {english} {saveFeedback} config={settings.floatingStash} mouse={settings.mouseGestures}
                master={settings.enabled} supported={helperPlatform ? helperPlatform.capabilities.floatingStash === true : null}
                connected={runtimeState === "running"} onChange={(config) => { settings.floatingStash = config; persist(); }}
                onBind={bindStashGesture} onEdit={editStashGesture} onHotzones={() => toggleMode("hotzones")}
                onRestore={() => helper.restoreFloatingStash()} />
            {:else if mode === "edge-hide"}
                <div class="feature-intro edge-master-intro" on:mouseleave={(event) => handleFeatureTutorialMouseLeave("edge-hide", event)} on:focusout={(event) => handleFeatureTutorialFocusOut("edge-hide", event)} role="group">
                  <FeatureIntroCopy summary={ui("edgeSummary")} description={ui("edgeDescription")} detailsLabel={ui("featureDetails")}><div class="feature-help" on:mouseenter={() => showFeatureTutorial("edge-hide")} on:focusin={() => showFeatureTutorial("edge-hide")} role="group"><button aria-controls="edge-hide-tutorial" aria-describedby={activeFeatureTutorial === "edge-hide" ? "edge-hide-tutorial" : undefined} aria-expanded={activeFeatureTutorial === "edge-hide"} aria-label={ui("viewEdgeHideTutorial")} class="feature-help-button" on:click={() => showFeatureTutorial("edge-hide")} type="button">?</button>{#if activeFeatureTutorial === "edge-hide"}<section class="feature-help-card" id="edge-hide-tutorial" role="tooltip"><strong>{ui("edgeHideTutorial")}</strong><div aria-hidden="true" class="tutorial-demo"><div class="tutorial-screen"><div class="tutorial-edge-window"><i></i><span></span></div><div class="tutorial-cursor"><i></i></div></div></div><p>{ui("edgeHideTutorialBody")}</p></section>{/if}</div></FeatureIntroCopy>
                </div>

              <div class="feature-settings-body" class:off={!settings.edgeHide.enabled} data-feature-disabled={!settings.edgeHide.enabled}>
                <section class="window-options">
                <div class="setting-title edge-preview-setting"><div><h2>{ui("snapHint")}</h2><p>{ui("snapHintDescription")}</p></div><label class="mini-switch"><input aria-label={ui("snapHint")} bind:checked={settings.edgeHide.showPreview} on:change={() => persist()} type="checkbox" /><span></span></label></div>
                <div class="setting-title edge-restore-hint-setting"><div><h2>{ui("expansionOutline")}</h2><p>{ui("expansionOutlineDescription")}</p></div><label class="mini-switch"><input aria-label={ui("expansionOutline")} bind:checked={settings.edgeHide.showRestoreHint} on:change={() => persist()} type="checkbox" /><span></span></label></div>
                <div class="setting-title edge-foreground-setting"><div><h2>{ui("keepExpandedWhenForeground")}</h2><p>{ui("keepExpandedWhenForegroundDescription")}</p></div><label class="mini-switch"><input aria-label={ui("keepExpandedWhenForeground")} bind:checked={settings.edgeHide.keepExpandedWhenForeground} on:change={() => persist()} type="checkbox" /><span></span></label></div>
                <div class="setting-title edge-animation-setting"><div><h2>{ui("edgeAnimation")}</h2><p>{ui("edgeAnimationDetail")}</p></div><label class="mini-switch"><input aria-label={ui("edgeAnimation")} bind:checked={settings.edgeHide.animationEnabled} on:change={() => persist()} type="checkbox" /><span></span></label></div>
                </section>
                <div class="edge-trigger-heading"><h2>{ui("collapseTriggers")}</h2><p>{ui("sideTriggerHint")}</p></div>
                <div class="edge-trigger-methods">
                <section class:off={!settings.edgeHide.distanceTriggerEnabled} class="edge-trigger-method">
                <div class="setting-title"><div><h3>{ui("nearEdge")}</h3><p>{ui("nearEdgeDescription")}</p></div><label class="mini-switch"><input aria-label={ui("enableNearEdge")} bind:checked={settings.edgeHide.distanceTriggerEnabled} on:change={() => persist()} type="checkbox" /><span></span></label></div>
                </section>
                <section class:off={!settings.edgeHide.ratioTriggerEnabled} class="edge-trigger-method">
                <div class="setting-title"><div><h3>{ui("moveOutRatio")}</h3><p>{ui("moveOutRatioDescription")}</p></div><label class="mini-switch"><input aria-label={ui("enableMoveOutRatio")} bind:checked={settings.edgeHide.ratioTriggerEnabled} on:change={() => persist()} type="checkbox" /><span></span></label></div>
                </section>
                </div>
                <div class="list-section"><div class="subhead"><div><h2>{ui("excludedApps")}</h2><p>{ui("foreground")}{foregroundApp || ui("noForeground")}</p></div><button class="quiet" on:click={() => addForeground("edge")} type="button">+ {ui("addCurrentApp")}</button></div><div class="app-list">{#each settings.edgeHide.excludedApps as app}<div><span>{app}</span><button aria-label={format(ui("removeApp"), { app })} on:click={() => removeApp("edge", app)} type="button">×</button></div>{:else}<p class="empty">{ui("noExcludedApps")}</p>{/each}</div></div>
                <details class="advanced-settings"><summary><span>{ui("advancedSettings")}</span><small>{ui("advancedSettingsDescription")}</small></summary><div class="advanced-settings-body"><section class="window-tuning edge-tuning" aria-label={ui("windowTuning")}>
                <div class="tuning-heading"><h2>{ui("windowTuning")}</h2><p>{ui("windowTuningHint")}</p></div>
                <section class="tuning-section edge-motion-settings"><div class="tuning-heading"><h3>{ui("animationSpeed")}</h3><p>{ui("edgeAnimationDurationHint")}</p></div>
                <div class="motion-presets"><button class:active={settings.edgeHide.animationDurationMs === 160} aria-pressed={settings.edgeHide.animationDurationMs === 160} disabled={!settings.edgeHide.animationEnabled} on:click={() => { settings.edgeHide.animationDurationMs = 160; persist(); }} type="button"><strong>{ui("animationCurrent")}</strong><small>160 ms</small></button><button class:active={settings.edgeHide.animationDurationMs === 260} aria-pressed={settings.edgeHide.animationDurationMs === 260} disabled={!settings.edgeHide.animationEnabled} on:click={() => { settings.edgeHide.animationDurationMs = 260; persist(); }} type="button"><strong>{ui("animationGentle")}</strong><small>260 ms</small></button><button class:active={settings.edgeHide.animationDurationMs === 400} aria-pressed={settings.edgeHide.animationDurationMs === 400} disabled={!settings.edgeHide.animationEnabled} on:click={() => { settings.edgeHide.animationDurationMs = 400; persist(); }} type="button"><strong>{ui("animationSlow")}</strong><small>400 ms</small></button></div>
                <div class="form-grid single"><label><span>{ui("customDuration")}</span><div><input aria-label={ui("edgeAnimationDuration")} use:numberSetting={{ value: settings.edgeHide.animationDurationMs, onChange: (value) => { settings.edgeHide.animationDurationMs = value; persist(); } }} disabled={!settings.edgeHide.animationEnabled} min="80" max="800" type="number" /><em>ms</em></div></label></div>
                </section>
                <div class="tuning-section top-edge-intent"><div class="tuning-heading"><div><h3>{ui("topEdgeIntent")}</h3><p>{ui("topEdgeIntentHint")}</p></div></div><div class="form-grid"><label><span>{ui("topEdgeDistance")}</span><div><input aria-label={ui("topEdgeDistance")} use:numberSetting={{ value: settings.edgeHide.topTriggerDistance, onChange: (value) => { settings.edgeHide.topTriggerDistance = value; persist(); } }} min="8" max="128" type="number" /><em>px</em></div></label><label><span>{ui("topEdgeDwell")}</span><div><input aria-label={ui("topEdgeDwell")} use:numberSetting={{ value: settings.edgeHide.topHoverDelayMs, onChange: (value) => { settings.edgeHide.topHoverDelayMs = value; persist(); } }} min="200" max="2000" type="number" /><em>ms</em></div></label></div></div>
                <section class="tuning-section side-edge-tuning"><div class="tuning-heading"><h3>{ui("sideEdgeTuning")}</h3><p>{ui("sideTriggerHint")}</p></div><div class="form-grid">
                <label ><span>{ui("edgeDistance")}</span><div><input use:numberSetting={{ value: settings.edgeHide.triggerDistance, onChange: (value) => { settings.edgeHide.triggerDistance = value; persist(); } }} disabled={!settings.edgeHide.distanceTriggerEnabled} min="4" max="96" type="number" /><em>px</em></div></label>
                <label ><span>{ui("windowRatio")}</span><div><input use:numberSetting={{ value: settings.edgeHide.triggerRatio, onChange: (value) => { settings.edgeHide.triggerRatio = value; persist(); } }} disabled={!settings.edgeHide.ratioTriggerEnabled} min="1" max="100" type="number" /><em>%</em></div></label>
                </div></section>
                <section class="tuning-section restore-tuning"><div class="tuning-heading"><h3>{ui("restoreTuning")}</h3></div>
                <div class="form-grid"><label><span>{ui("stripSize")}</span><div><input use:numberSetting={{ value: settings.edgeHide.stripSize, onChange: (value) => { settings.edgeHide.stripSize = value; persist(); } }} min="0" max="64" type="number" /><em>px</em></div></label><label><span>{ui("collapseDelay")}</span><div><input use:numberSetting={{ value: settings.edgeHide.collapseDelayMs, onChange: (value) => { settings.edgeHide.collapseDelayMs = value; persist(); } }} min="0" max="5000" type="number" /><em>ms</em></div></label><label><span>{ui("restoreDelay")}</span><div><input use:numberSetting={{ value: settings.edgeHide.restoreDelayMs, onChange: (value) => { settings.edgeHide.restoreDelayMs = value; persist(); } }} min="0" max="5000" type="number" /><em>ms</em></div></label></div>
                </section>
                </section></div></details>
                </div>
              {#if !navigation.visible.includes("window-drag")}
                <button type="button" class="drag-entry" on:click={() => openNavigationFeature("window-drag")}>
                  <NavGlyph id="window-drag" />{ui("dragTitle")}<span aria-hidden="true">›</span>
                </button>
              {/if}
            {:else if mode === "window-drag"}
                <div class="feature-intro drag-master-intro">
                  <FeatureIntroCopy summary={ui("dragSummary")} description={ui("dragDescription")} detailsLabel={ui("featureDetails")} />
                </div>

              <div class="drag-inline-preview"><WindowDragPreview {english} config={settings.windowDrag} compact /></div>
              <div class="feature-settings-body" class:off={!settings.windowDrag.enabled}>
                <div class="drag-bindings">
                  <div><span><b>{ui("moveWindow")}</b><small>{ui("defaultAltLeft")}</small></span><ModifierRecorder english={english} label={ui("recordMoveModifiers")} value={settings.windowDrag.moveModifiers} onChange={(value) => changeDragBinding({ moveModifiers: value })} /><select aria-label={ui("moveWindowButton")} value={settings.windowDrag.moveButton} on:change={event => changeDragBinding({ moveButton: event.currentTarget.value as AppSettings["windowDrag"]["moveButton"] }, event.currentTarget)}><option value="left">{ui("leftButton")}</option><option value="right">{ui("rightButton")}</option><option value="middle">{ui("middleButton")}</option><option value="x1">{ui("sideButton1")}</option><option value="x2">{ui("sideButton2")}</option></select></div>
                  <div><span><b>{ui("resizeWindow")}</b><small>{ui("defaultAltRight")}</small></span><ModifierRecorder english={english} label={ui("recordResizeModifiers")} value={settings.windowDrag.resizeModifiers} onChange={(value) => changeDragBinding({ resizeModifiers: value })} /><select aria-label={ui("resizeWindowButton")} value={settings.windowDrag.resizeButton} on:change={event => changeDragBinding({ resizeButton: event.currentTarget.value as AppSettings["windowDrag"]["resizeButton"] }, event.currentTarget)}><option value="left">{ui("leftButton")}</option><option value="right">{ui("rightButton")}</option><option value="middle">{ui("middleButton")}</option><option value="x1">{ui("sideButton1")}</option><option value="x2">{ui("sideButton2")}</option></select></div>
                </div>
                {#if windowDragBindingConflict}<p class="gesture-warning">{ui("moveResizeConflict")}</p>{/if}
                <div class="list-section drag-paused-apps"><div class="subhead"><div><h2>{ui("pausedDragApps")}</h2><p>{ui("foreground")}{foregroundApp || ui("noForeground")}</p></div><button class="quiet" on:click={() => addForeground("drag")} type="button">+ {ui("addCurrentApp")}</button></div><div class="app-list">{#each settings.windowDrag.pausedApps as app}<div><span>{app}</span><button aria-label={format(ui("removeApp"), { app })} on:click={() => removeApp("drag", app)} type="button">×</button></div>{:else}<p class="empty">{ui("noPausedDragApps")}</p>{/each}</div></div>
                <details class="advanced-settings"><summary><span>{ui("advancedSettings")}</span><small>{ui("dragAdvancedDescription")}</small></summary><div class="advanced-settings-body"><section class="window-tuning drag-update-settings" aria-label={ui("dragUpdateRate")}>
                <div class="tuning-heading"><h2>{ui("dragUpdateRate")}</h2><p>{ui("dragUpdateRateHint")}</p></div>
                <div class="motion-presets">{#each [60, 120, 240] as hz}<button class:active={settings.windowDrag.updateHz === hz} aria-pressed={settings.windowDrag.updateHz === hz} on:click={() => { settings.windowDrag.updateHz = hz; persist(); }} type="button"><strong>{ui(hz === 60 ? "dragRateEconomy" : hz === 120 ? "dragRateBalanced" : "dragRateSmooth")}</strong><small>{hz} Hz</small></button>{/each}</div>
                <div class="form-grid single"><label><span>{ui("customUpdateRate")}</span><div><input aria-label={ui("dragUpdateRate")} use:numberSetting={{ value: settings.windowDrag.updateHz, onChange: (value) => { settings.windowDrag.updateHz = value; persist(); } }} min="30" max="240" type="number" /><em>Hz</em></div></label></div>
                </section></div></details>
                </div>
            {:else if mode === "gestures"}
              <div class="gesture-intro">
                <FeatureIntroCopy summary={ui("gestureSummary")} description={ui("gestureDescription")} detailsLabel={ui("featureDetails")} />
              </div>

              <div class="gesture-workbench" class:off={!settings.mouseGestures.enabled}>
                <section class="gesture-catalog">
                  <div class="gesture-section-head"><div><span>{ui("gestureLibrary")}</span><strong>{settings.mouseGestures.gestures.length} / {MAX_GESTURE_TEMPLATES}</strong></div><button disabled={settings.mouseGestures.gestures.length >= MAX_GESTURE_TEMPLATES} on:click={createGesture} type="button">{ui("createNew")}</button></div>
                  <p class="gesture-section-copy">{ui("gestureLibraryHint")}</p>
                  <div class="gesture-library" aria-label={ui("allGestures")}>
                    {#each settings.mouseGestures.gestures as gesture}
                      <button class:active={gesture.id === activeGesture.id} class:screenshot={gesture.mode === "region-screenshot"} on:click={() => selectGesture(gesture.id)} type="button">
                        <svg viewBox="0 0 100 100" aria-hidden="true">{#if gesture.samples.at(-1)?.length}<path d={gesturePath(gesture.samples.at(-1) ?? [])} />{/if}</svg>
                        <span><b>{gestureName(gesture)}</b><small>{gesture.mode === "region-screenshot" ? ui("regionScreenshot") : gesture.builtin ? ui("builtinGestures") : formatCount(ui, gesture.samples.length, "sampleCountOne", "sampleCountMany")}</small></span>
                        <i class:off={!gesture.enabled} title={gesture.enabled ? ui("enabledState") : ui("disabledState")}></i>
                      </button>
                    {/each}
                  </div>
                </section>

                <section class:screenshot-editor={activeGesture.mode === "region-screenshot"} class="gesture-editor">
                  <div class="gesture-paper-head">
                    <label><span>{ui("currentGesture")}</span><input aria-label={ui("gestureNameLabel")} value={gestureName(activeGesture)} on:input={renameGesture} /></label>
                    <span class:special={activeGesture.mode === "region-screenshot"} class="gesture-kind">{activeGesture.mode === "region-screenshot" ? ui("screenshotMode") : formatCount(ui, activeGesture.samples.length, "sampleCountOne", "sampleCountMany")}</span>
                  </div>
                  {#if activeGesture.mode === "region-screenshot"}
                    <div class="screenshot-panel">
                      <div><span>{ui("screenshotOutput")}</span><strong>{ui("pinAndOcr")}</strong></div>
                      <div class="result-modes"><button class:active={settings.ocr.screenshotResult === "pin"} on:click={() => { settings.ocr.screenshotResult = "pin"; persist(); }} type="button">{ui("pin")}</button><button class:active={settings.ocr.screenshotResult === "copy-text"} on:click={() => { settings.ocr.screenshotResult = "copy-text"; persist(); }} type="button">{ui("recognizeCopy")}</button><button class:active={settings.ocr.screenshotResult === "pin-and-copy"} on:click={() => { settings.ocr.screenshotResult = "pin-and-copy"; persist(); }} type="button">{ui("pinRecognize")}</button></div>
                      <label class="ocr-language"><span>{ui("ocrLanguage")}</span><select bind:value={settings.ocr.language} on:change={() => persist()}><option value="auto" disabled={availableOcrLanguages !== null && !availableOcrLanguages.includes("auto")}>{ui("auto")}{availableOcrLanguages !== null && !availableOcrLanguages.includes("auto") ? ui("unavailable") : ""}</option><option value="zh-Hans" disabled={availableOcrLanguages !== null && !availableOcrLanguages.includes("zh-Hans")}>{ui("simplifiedChinese")}{availableOcrLanguages !== null && !availableOcrLanguages.includes("zh-Hans") ? ui("notInstalled") : ""}</option><option value="en" disabled={availableOcrLanguages !== null && !availableOcrLanguages.includes("en")}>{ui("englishLanguage")}{availableOcrLanguages !== null && !availableOcrLanguages.includes("en") ? ui("notInstalled") : ""}</option></select></label>
                      <div class="result-modes pin-offset-option"><button class:active={settings.ocr.pinOffset} aria-pressed={settings.ocr.pinOffset} disabled={settings.ocr.screenshotResult === "copy-text"} title={ui("pinOffsetHint")} on:click={() => { settings.ocr.pinOffset = !settings.ocr.pinOffset; persist(); }} type="button">{ui("pinOffset")}</button></div>
                      <dl><div><dt>{ui("move")}</dt><dd>{ui("dragImage")}</dd></div><div><dt>{ui("resize")}</dt><dd>{ui("dragEdges")}</dd></div><div><dt>{ui("opacity")}</dt><dd>{ui("scrollWheel")}</dd></div><div><dt>{ui("textRecognition")}</dt><dd>{ui("rightClickOcr")}</dd></div></dl>
                    </div>
                  {/if}
                  <div class="gesture-canvas-wrap"><GestureCanvas english={english} sample={activeGesture.samples.at(-1) ?? []} onRecord={recordGesture} /></div>
                  <div class="gesture-canvas-foot"><span>{ui("holdLeft")}</span><strong>{activeGesture.samples.length < 2 ? ui("recommendTwo") : activeGesture.samples.length < 3 ? ui("recordOneMore") : ui("enoughSamples")}</strong></div>
                  {#if gestureConflict}<p class="gesture-warning">{gestureConflict}</p>{/if}
                  <div class="gesture-toolbar">
                    <button class="quiet" on:click={duplicateGesture} type="button">{ui("duplicate")}</button>
                    <button class="quiet" on:click={clearGestureSamples} type="button">{ui("rerecord")}</button>
                    <button class="quiet danger" disabled={activeGesture.builtin} on:click={deleteGesture} type="button">{ui("delete")}</button>
                    <label class="gesture-enable"><span>{activeGesture.enabled ? ui("enabledState") : ui("disabledState")}</span><span class="mini-switch"><input aria-label={ui("enableCurrentGesture")} checked={activeGesture.enabled} on:change={toggleGestureEnabled} type="checkbox" /><i></i></span></label>
                  </div>
                  {#if activeGesture.mode === "action"}
                    <div class="action-editor gesture-action">
                      <div class="variant-tabs gesture-variants">
                        <button class:active={!selectedGestureModifiers.length && gestureModifierDraft === null} on:click={() => { selectedGestureModifiers = []; cancelGestureVariant(); syncGestureActionDraft(); }} type="button">{ui("direct")}</button>
                        {#each activeGesture.modifierActions ?? [] as variant}
                          <button class:active={gestureModifierDraft === null && sameModifiers(selectedGestureModifiers, variant.modifiers)} on:click={() => { selectedGestureModifiers = [...variant.modifiers]; cancelGestureVariant(); syncGestureActionDraft(); }} type="button">{modifierLabel(variant.modifiers)}</button>
                        {/each}
                        <span class="variant-spacer"></span>
                        <button aria-label={ui("addGestureVariant")} class="variant-add" disabled={(activeGesture.modifierActions ?? []).length >= MAX_MODIFIER_VARIANTS} on:click={beginGestureVariant} title={ui("newVariant")} type="button">＋</button>
                        {#if selectedGestureModifiers.length && gestureModifierDraft === null}<button aria-label={ui("deleteGestureVariant")} class="variant-delete" on:click={() => removeGestureVariant(selectedGestureModifiers)} title={ui("deleteHotzoneVariant")} type="button">×</button>{/if}
                      </div>
                      {#if gestureModifierDraft !== null}
                        <div class="modifier-draft"><ModifierRecorder english={english} label={ui("recordGestureVariant")} emptyHint={ui("gestureVariantRecording")} value={gestureModifierDraft} onChange={commitGestureVariant} /><button aria-label={ui("cancelGestureVariant")} class="variant-delete" on:click={cancelGestureVariant} title={ui("cancel")} type="button">×</button></div>
                      {/if}
                      {#if gestureModifierError}<p class="modifier-error" role="alert">{gestureModifierError}</p>{/if}
                      {#if gestureModifierDraft === null}
                        <label><span>{ui("recognizeThen")}</span><ActionPicker options={actionOptions()} value={presetIndex(gestureActionDraft)} onSelect={setGestureActionPreset} /></label>
                        {#if gestureActionDraft.kind === "toggle-window-topmost"}{@render topmostPinOption()}{/if}
                        {#if gestureActionDraft.kind === "open-command" || (gestureActionDraft.kind === "shortcut" && !actionPresets.some((item) => item.kind === "shortcut" && item.value !== undefined && item.value === gestureActionDraft.value))}
                          <label><span>{gestureActionDraft.kind === "shortcut" ? ui("shortcut") : ui("command")}</span>{#if gestureActionDraft.kind === "shortcut"}<ShortcutRecorder {helper} english={english} label={ui("recordShortcut")} value={gestureShortcutDraft} onChange={setGestureActionShortcut} />{#if gestureShortcutError}<p class="modifier-error" role="alert">{gestureShortcutError}</p>{/if}{:else}<input use:commandSetting={{ key: `${selectedGestureId}:${modifierId(selectedGestureModifiers)}`, value: gestureActionDraft.value ?? "", onChange: setGestureActionValue }} placeholder={ui("enterValue")} />{/if}</label>
                        {/if}
                      {/if}
                    </div>
                  {/if}
                </section>
              </div>

              <details class="advanced-settings gesture-advanced" class:off={!settings.mouseGestures.enabled}><summary><span>{ui("gestureGlobal")}</span><small>{ui("advancedSettingsDescription")}</small></summary><div class="advanced-settings-body"><section class="gesture-global-settings">
                <div class="gesture-section-head"><div><strong>{ui("allGestures")}</strong></div></div>
                <div class="gesture-controls">
                  <label><span>{ui("triggerMouseButton")}</span><select bind:value={settings.mouseGestures.triggerButton} on:change={() => persist()}><option value="right">{ui("rightButton")}</option><option value="middle">{ui("middleButton")}</option><option value="x1">{ui("sideButton1")}</option><option value="x2">{ui("sideButton2")}</option></select></label>
                  <label><span>{ui("minDistance")} <b>{settings.mouseGestures.minDistance}px</b></span><input bind:value={settings.mouseGestures.minDistance} min="12" max="240" on:input={persistContinuous} type="range" /></label>
                  <label><span>{ui("sensitivity")} <b>{settings.mouseGestures.sensitivity}</b></span><input bind:value={settings.mouseGestures.sensitivity} min="35" max="95" on:input={persistContinuous} type="range" /></label>
                </div>
                <div class="gesture-options"><label><input bind:checked={settings.mouseGestures.showTrail} on:change={() => persist()} type="checkbox" /><span><b>{ui("showTrail")}</b><small>{ui("showTrailDescription")}</small></span></label><label><input bind:checked={settings.mouseGestures.fullscreenPause} on:change={() => persist()} type="checkbox" /><span><b>{ui("fullscreenPause")}</b><small>{ui("fullscreenPauseDescription")}</small></span></label></div>
              </section></div></details>
              <div class="list-section gesture-paused-apps" class:off={!settings.mouseGestures.enabled}><div class="subhead"><div><h2>{ui("pausedGestureApps")}</h2><p>{ui("foreground")}{foregroundApp || ui("noForeground")}</p></div><button class="quiet" on:click={() => addForeground("gestures")} type="button">+ {ui("addCurrentApp")}</button></div><div class="app-list">{#each settings.mouseGestures.pausedApps as app}<div><span>{app}</span><button aria-label={format(ui("removeApp"), { app })} on:click={() => removeApp("gestures", app)} type="button">×</button></div>{:else}<p class="empty">{ui("noPausedGestureApps")}</p>{/each}</div></div>
            {:else if mode === "usage"}
              <UsageDetails model={usageModel} {english} />
            {:else if mode === "power"}
              {#if !helperInstallState.installed}
                <section class="helper-install-card">
                  <div class="helper-install-copy">
                    <h2>{ui("helperFilesMissing")}</h2>
                    <p>{ui("helperNotRunnable")}</p>
                  </div>
                </section>
              {/if}
              <div class="power-summary" data-state={runtimeState}>
                <div class="power-orb" class:on={runtimeState === "running"} class:warning={runtimeState === "missing" || runtimeState === "disconnected"} class:error={runtimeState === "error"} aria-hidden="true"><span></span></div>
                <h2 aria-live="polite">{ui(runtimeLabelKey)}</h2>
              </div>
              <dl class="power-facts" aria-label={ui("currentState")}>
                <div class="runtime-card"><dt>{ui("masterState")}</dt><dd><strong class:on={settings.enabled}>{settings.enabled ? ui("masterOn") : ui("masterOffState")}</strong><p>{ui("runtimeRulesBrief")}</p></dd></div>
                <div class="runtime-card"><dt>{ui("helperSection")}</dt><dd><strong class:on={helperStatus === "connected"} class:warning={!helperInstallState.installed || (settings.enabled && helperStatus === "disconnected")}>{!helperInstallState.installed ? ui("runtimeHelperNotInstalled") : helperStatus === "connected" ? ui("connected") : helperStatus === "connecting" ? ui("connecting") : ui("disconnected")}</strong><p>{ui("runtimeHelperBrief")}</p></dd></div>
              </dl>
              {#if administratorModeSupported && helperElevated === null && settings.enabled}<p class="runtime-notice warning runtime-permission-warning" role="status">{ui("runtimePermissionUnknownHint")}</p>{/if}
              {#if privilegeNotice}<p class="runtime-notice" role="status">{statusText(privilegeNotice, english)}</p>{/if}
              {#if helperError}<div class="runtime-notice error" role="alert">{statusText(helperError, english)}</div>{:else if runtimeState === "disconnected"}<p class="runtime-notice warning" role="status">{ui("runtimeReconnectHint")}</p>{/if}
              <div class="power-actions runtime-actions"><button class="apply" data-action={runtimePowerActive ? "stop" : "start"} disabled={switchingPrivilege || starting || stopping || (!runtimePowerActive && !helperInstallState.installed)} on:click={() => setPowerEnabled(!runtimePowerActive)} type="button">{runtimePowerActive ? ui("closeFeature") : ui("openFeature")}</button><button aria-live="polite" class:failed={connectionTestState === "failed"} class:success={connectionTestState === "success"} class:testing={connectionTestState === "testing"} class="quiet connection-test" disabled={helperStatus !== "connected" || connectionTestState === "testing"} on:click={runConnectionTest} type="button"><i aria-hidden="true"></i><span>{connectionTestState === "testing" ? ui("connectionTesting") : connectionTestState === "success" ? ui("connectionOk") : connectionTestState === "failed" ? ui("connectionFailed") : ui("connectionTest")}</span></button></div>
              <details class="runtime-details">
                <summary>{ui("runtimeDetails")}</summary>
                <div class="runtime-details-body">
                  {#if helperPlatform}<div class="runtime-platform"><span>{ui("runtimePlatform")}</span><p>{helperPlatform.system} · {helperPlatform.architecture}{helperPlatform.session ? ` · ${helperPlatform.session}` : ""}</p><p>{unavailableCapabilityText(helperPlatform)}</p></div>{/if}
                  <div class="helper-meta"><span>{format(ui("helperVersion"), { version: helperInstallState.version })}</span><button on:click={() => openHelperPage("repository")} type="button">{ui("publicDownload")}</button><code>{helperInstallState.installDir ?? ui("helperInstallDirUnknown")}</code></div>
                  <div class:error={Boolean(helperError)} class="status-rail"><div><span>{ui("recentAction")}</span><strong>{statusText(lastAction || "noAction", english)}</strong></div><div><span>{ui("currentState")}</span><strong aria-live="polite">{statusText(helperError, english) || renderedLastMessage}</strong></div></div>
                  <button class="quiet" on:click={copyDiagnostics} type="button">{ui("diagnostics")}</button>
                </div>
              </details>
              <DiagnosticsPanel {english} collect={collectDiagnostics} saveReport={host?.saveDiagnosticReport} />
            {:else if mode === "startup"}
              <StartupManager {english} request={requestStartupItems} pickExecutable={pickStartupExecutable} />
            {:else if mode === "window-layouts"}
              <WindowLayouts {helper} english={english} foregroundApp={foregroundApp} connected={helperStatus === "connected"} supported={helperPlatform?.capabilities.windowLayouts === true} platformSupportsWindowControl={helperPlatform?.capabilities.windowControl === true} />
            {:else if mode === "beautification"}
              <TaskbarAppearance {english} appearance={settings.taskbarAppearance} connected={helperStatus === "connected"} masterEnabled={settings.enabled} status={taskbarStatus} onChange={updateTaskbarAppearance} />
            {:else}
              <NavigationComposer preferences={navigation} label={navigationLabel} description={navigationDescription} {ui} onChange={applyNavigationPreferences} onOpen={openNavigationFeature} />
              <div class="global-settings">
                <div class="language-setting"><h2>{ui("language")}</h2><select aria-label={ui("language")} bind:value={language} on:change={setLanguage}><option value="zh-CN">{ui("chinese")}</option><option value="en-US">{ui("english")}</option></select></div>
                <section class="palette-setting" aria-label={ui("colorPalette")}>
                  <div class="palette-setting-heading"><div><h2>{ui("colorPalette")}</h2><p>{ui("colorPaletteDescription")}</p></div></div>
                  <div class="palette-setting-grid">
                    <label><span>{ui("dayPalette")}</span><select aria-label={ui("dayPalette")} value={lightPalette} on:change={(event) => setPalette("light", event)}><option value="classic">{ui("paletteOriginal")}</option><option value="mist">{ui("paletteMist")}</option><option value="silver">{ui("paletteSilver")}</option><option value="warm">{ui("paletteWarm")}</option></select></label>
                    <label><span>{ui("nightPalette")}</span><select aria-label={ui("nightPalette")} value={darkPalette} on:change={(event) => setPalette("dark", event)}><option value="classic">{ui("paletteOriginal")}</option><option value="mist">{ui("paletteNightMist")}</option><option value="silver">{ui("paletteDeepTeal")}</option><option value="warm">{ui("paletteDeepPlum")}</option></select></label>
                  </div>
                </section>
                <section class="permission-settings" aria-label={ui("runtimePermission")}>
                  {#if host.getStartup}
                    <label class="permission-toggle login-toggle">
                      <span>{ui("trayAutostart")}</span>
                      <span class="mini-switch">
                        <input type="checkbox" role="switch" aria-label={ui("trayAutostart")} checked={startup.enabled === true} disabled={startup.enabled === null || changingStartup || changingAdminStartup} on:change={(event) => { event.currentTarget.checked = startup.enabled === true; void setStartup(!startup.enabled); }} />
                        <span aria-hidden="true"></span>
                      </span>
                    </label>
                  {/if}
                  <div class="permission-heading"><h2>{ui("adminMode")}</h2>
                    {#if administratorModeSupported}
                      <label class="permission-toggle" title={ui("adminModeDetail")}>{#if switchingPrivilege || helperElevated === null}<span class="permission-state" class:warning={helperElevated === null} aria-live="polite">{switchingPrivilege ? ui("adminSwitching") : ui("adminStateUnknown")}</span>{/if}<span class="mini-switch"><input type="checkbox" role="switch" aria-label={ui("adminMode")} aria-describedby="helper-permission-description" checked={helperElevated === true} disabled={helperElevated === null || switchingPrivilege || starting || stopping || upgradingHelper || recoveringHelper || !settings.enabled || helperStatus !== "connected"} on:change={(event) => { event.currentTarget.checked = helperElevated === true; void switchHelperPrivilege(); }} /><span aria-hidden="true"></span></span></label>
                    {:else}<span class="permission-state">{ui("runtimeUnavailable")}</span>{/if}
                  </div>
                  <p id="helper-permission-description">{ui("adminModeDetail")}</p>
                  {#if administratorModeSupported}
                    <div class="permission-startup">
                      <label class="permission-toggle" title={ui("adminStartupDetail")}>
                        <span>{ui("adminStartup")}</span>
                        {#if changingAdminStartup}<small>{ui("adminSwitching")}</small>{/if}
                        <span class="mini-switch">
                          <input type="checkbox" role="switch" aria-label={ui("adminStartup")} aria-describedby="admin-startup-description" checked={adminStartup.enabled === true} disabled={adminStartup.enabled === null || changingAdminStartup || changingStartup} on:change={(event) => { event.currentTarget.checked = adminStartup.enabled === true; void setAdminStartup(!adminStartup.enabled); }} />
                          <span></span>
                        </span>
                      </label>
                    </div>
                    <p id="admin-startup-description">{ui("adminStartupDetail")}</p>
                  {/if}
                  {#if startupNotice || startup.error || adminStartup.error}<p role="status">{statusText(startupNotice || startup.error || adminStartup.error || "", english)}</p>{/if}
                  {#if privilegeNotice}<p class="runtime-notice" role="status">{statusText(privilegeNotice, english)}</p>{/if}
                  {#if helperError}<div class="runtime-notice error" role="alert">{statusText(helperError, english)}</div>{/if}
                </section>
                <details class="advanced-settings global-advanced"><summary><span>{ui("advancedSettings")}</span><small>{ui("advancedSettingsDescription")}</small></summary><div class="advanced-settings-body"><div class="timing single"><label><span>{ui("pollInterval")}</span><div><input use:numberSetting={{ value: settings.pollIntervalMs, onChange: (value) => { settings.pollIntervalMs = value; persist(); } }} min="10" max="250" type="number" /><em>ms</em></div></label></div></div></details>
                <OfflineMonitorProfiles {settings} {displays} ready={helperStatus === "connected" && displayReady} {english} onRemove={saveOfflineProfileRemoval} />
              <div class="config-section"><h2>{ui("config")}</h2><div class="config-actions"><button class="quiet" on:click={exportSettings} type="button">{ui("export")}</button><button class="quiet" on:click={importSettings} type="button">{ui("import")}</button><button class="danger" on:click={resetSettings} type="button">{ui("reset")}</button></div></div>
              <ConfigSafety bind:this={configSafety} {english} current={settings} onApply={applyReplacement} />
              {#if configSync}<WebDavPanel client={configSync} {english} />{/if}
              </div>
            {/if}
          </div>
        {/key}
      </aside>
    {/if}
  </main>
  <UndoBar {english} hold={() => configSync?.hold()} />
</div>

{#if pendingGestureDelete}
  <ConfirmDialog title={ui("confirmGestureDeleteTitle")} description={format(ui("gestureDeleteConfirm"), { name: gestureName(currentGesture()) })} confirmLabel={ui("remove")} cancelLabel={ui("cancel")} onCancel={() => { pendingGestureDelete = false; }} onConfirm={confirmGestureDelete} />
{/if}
