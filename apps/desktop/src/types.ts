export type HotzoneId =
  | "top-left"
  | "top"
  | "top-right"
  | "right"
  | "bottom-right"
  | "bottom"
  | "bottom-left"
  | "left";

export type TriggerKind =
  | "hover"
  | "left-click"
  | "right-click"
  | "wheel-up"
  | "wheel-down"
  | "slide-forward"
  | "slide-backward";

export type KnownActionKind =
  | "none"
  | "shortcut"
  | "show-desktop"
  | "toggle-window-topmost"
  | "toggle-floating-stash"
  | "lock-screen"
  | "volume-adjust"
  | "brightness-adjust"
  | "open-command";

export type ActionKind = KnownActionKind | (string & {});

export type Edge = "left" | "top" | "right" | "bottom";
export type ModifierKey = "ctrl" | "alt" | "shift" | "win";
export type MouseButton = "left" | "right" | "middle" | "x1" | "x2";
export type OcrLanguage = "auto" | "zh-Hans" | "en";
export type ScreenshotResultMode = "pin" | "copy-text" | "pin-and-copy";

export interface HotzoneAction {
  kind: ActionKind;
  value?: string;
}

export interface ModifierAction {
  modifiers: ModifierKey[];
  action: HotzoneAction;
}

export type HotzoneGeometry =
  | { kind: "corner"; width: number; height: number; linked: boolean }
  | { kind: "edge"; thickness: number; lengthPercent: number };

export interface HotzoneSetting {
  id: HotzoneId;
  enabled: boolean;
  geometry?: HotzoneGeometry;
  actions: TriggerAction[];
}

export interface TriggerAction {
  trigger: TriggerKind;
  action: HotzoneAction;
  modifierActions?: ModifierAction[];
  cooldownMs?: number;
  hoverDelayMs?: number;
}

export interface MonitorProfile {
  monitorId: string;
  hotzones: HotzoneSetting[];
}

export interface DisplayInfo {
  id: string;
  legacyId?: string;
  primary: boolean;
  bounds: { left: number; top: number; right: number; bottom: number };
  workArea: { left: number; top: number; right: number; bottom: number };
}

export interface AppSettings {
  schemaVersion: number;
  enabled: boolean;
  hotzonesEnabled: boolean;
  showHotzoneHint: boolean;
  edgeSize: number;
  hoverDelayMs: number;
  pollIntervalMs: number;
  actionCooldownMs: number;
  pausedApps: string[];
  hotzones: HotzoneSetting[];
  monitorProfiles: MonitorProfile[];
  edgeHide: EdgeHideSettings;
  floatingStash: import("../../../shared/floating-stash").FloatingStashSettings;
  mouseGestures: MouseGestureSettings;
  windowDrag: WindowDragSettings;
  topmostPin: TopmostPinSettings;
  ocr: OcrSettings;
  taskbarAppearance: TaskbarAppearanceSettings;
}

export type TaskbarAppearanceMode = "transparent" | "acrylic" | "solid";

export interface TaskbarAppearanceStatus {
  state: string;
  errorCode?: string;
  backgrounds?: number;
  available?: boolean;
  backend?: "classic" | "xaml";
  /** The helper will not retry this state until the user changes the revision. */
  terminal?: boolean;
  /** The existing Apply/Retry action may clear the terminal latch. */
  retryable?: boolean;
  materials?: TaskbarAppearanceMode[];
}

export interface TaskbarAppearanceSettings {
  enabled: boolean;
  mode: TaskbarAppearanceMode;
  opacity: number;
  tint: string;
  showBorder: boolean;
}

export type GestureTriggerButton = "right" | "middle" | "x1" | "x2";
export type GestureMode = "action" | "region-screenshot";

export interface GesturePoint {
  x: number;
  y: number;
}

export interface GestureTemplate {
  id: string;
  name?: string;
  enabled: boolean;
  builtin: boolean;
  mode: GestureMode;
  action: HotzoneAction;
  modifierActions?: ModifierAction[];
  samples: GesturePoint[][];
}

export interface MouseGestureSettings {
  enabled: boolean;
  triggerButton: GestureTriggerButton;
  minDistance: number;
  sensitivity: number;
  showTrail: boolean;
  fullscreenPause: boolean;
  pausedApps: string[];
  gestures: GestureTemplate[];
}

export interface EdgeHideSettings {
  enabled: boolean;
  animationEnabled: boolean;
  animationDurationMs: number;
  topTriggerDistance: number;
  topHoverDelayMs: number;
  showPreview: boolean;
  showRestoreHint: boolean;
  keepExpandedWhenForeground: boolean;
  edges: Edge[];
  monitorProfiles: EdgeHideMonitorProfile[];
  stripSize: number;
  triggerDistance: number;
  distanceTriggerEnabled: boolean;
  ratioTriggerEnabled: boolean;
  triggerRatio: number;
  collapseDelayMs: number;
  restoreDelayMs: number;
  excludedApps: string[];
}

export interface EdgeHideMonitorProfile {
  monitorId: string;
  edges: Edge[];
}

export interface WindowDragSettings {
  enabled: boolean;
  updateHz: number;
  moveModifiers: ModifierKey[];
  resizeModifiers: ModifierKey[];
  moveButton: MouseButton;
  resizeButton: MouseButton;
  /** 命中这些程序时完全不接管拖拽/缩放，把 Alt + 鼠标的组合键留给目标软件。 */
  pausedApps: string[];
}

export interface TopmostPinSettings {
  enabled: boolean;
  /** Preference migration marker; the helper ignores this host-only field. */
  defaultsVersion?: number;
}

export interface OcrSettings {
  language: OcrLanguage;
  screenshotResult: ScreenshotResultMode;
  pinOffset: boolean;
}

export interface HelperMessage<T = unknown> {
  id: string;
  type: string;
  time: number;
  data: T;
}

export interface PlatformCapabilities {
  globalInput: boolean;
  windowControl: boolean;
  windowLayouts?: boolean;
  windowTopmost: boolean;
  screenCapture: boolean;
  ocr: boolean;
  audio: boolean;
  systemActions: boolean;
  edgeHide: boolean;
  floatingStash?: boolean;
}

export interface HelperPlatformInfo {
  system: string;
  architecture: string;
  session?: string | null;
  capabilities: PlatformCapabilities;
}

export type HelperStatus = "disconnected" | "connecting" | "connected";
