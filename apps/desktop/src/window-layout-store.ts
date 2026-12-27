import { loadHostValue, saveHostValue } from "./host-storage";
import { indexLayoutShortcuts, normalizeLayoutShortcut } from "./layout-hotkey-utils";

export interface WindowLayoutRect {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export interface WindowLayoutPlacement {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** 贴边收纳（edge-hide）状态，由 helper 在记录布局时附带。 */
export interface WindowLayoutEdgeHidden {
  edge: "left" | "top" | "right" | "bottom";
  restoreRect: WindowLayoutRect;
  hiddenRect: WindowLayoutRect;
}

export interface WindowLayoutWindow {
  title: string;
  processName: string;
  className: string;
  occurrence?: number;
  rect: WindowLayoutRect;
  placementRect?: WindowLayoutPlacement;
  minimized: boolean;
  maximized: boolean;
  topmost: boolean;
  monitorId?: string;
  /** 抓取时的 z-order，0 表示最顶层；旧快照没有该字段时视为未记录。 */
  zIndex?: number;
  /** 记录时窗口正被贴边收纳；恢复后 helper 会重新收纳到同一边。 */
  edgeHidden?: WindowLayoutEdgeHidden;
}

export interface WindowLayoutSnapshot {
  id: string;
  name: string;
  capturedAt: number;
  /** 布局全局快捷键，形如 "Ctrl+Alt+1"；未设置时不写入。 */
  shortcut?: string;
  windows: WindowLayoutWindow[];
}

export interface WindowLayoutCapture {
  windows: WindowLayoutWindow[];
  capturedAt?: number;
}

export interface WindowLayoutRestoreResult {
  restored: number;
  skipped: number;
  errors: string[];
}

const WINDOW_LAYOUTS_KEY = "convenient-window-layouts";
const MAX_LAYOUTS = 24;
const MAX_WINDOWS_PER_LAYOUT = 64;
const listeners = new Set<(layouts: WindowLayoutSnapshot[]) => void>();

export function onWindowLayoutsChanged(listener: (layouts: WindowLayoutSnapshot[]) => void): () => void {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}

export function loadWindowLayouts(): WindowLayoutSnapshot[] {
  const stored = loadHostValue<unknown>(WINDOW_LAYOUTS_KEY);
  return normalizeWindowLayouts(stored);
}

export function saveWindowLayouts(value: WindowLayoutSnapshot[]): void {
  const normalized = normalizeWindowLayouts(value);
  saveHostValue(WINDOW_LAYOUTS_KEY, normalized);
  // Some host stores swallow a failed write. Do not offer undo for a write that did not stick.
  if (JSON.stringify(loadWindowLayouts()) !== JSON.stringify(normalized)) throw new Error("Window layouts were not saved");
  listeners.forEach((listener) => listener(normalized));
}

/** Normalize local or imported layout data with the same storage limits. */
export function normalizeWindowLayouts(value: unknown): WindowLayoutSnapshot[] {
  if (!Array.isArray(value)) return [];
  return value
    .map((item, index) => normalizeSnapshot(item, index))
    .filter((item): item is WindowLayoutSnapshot => item !== null)
    .slice(0, MAX_LAYOUTS);
}

export interface LayoutUndo {
  undo: () => boolean;
  expire: () => void;
}

function layoutUndo(matchesWrite: (latest: WindowLayoutSnapshot[]) => boolean, restore: (latest: WindowLayoutSnapshot[]) => boolean): LayoutUndo {
  let active = true;
  const expire = () => { active = false; unsubscribe(); };
  const unsubscribe = onWindowLayoutsChanged((latest) => {
    if (!matchesWrite(latest)) expire();
  });
  return {
    undo() {
      if (!active) return false;
      expire();
      const latest = loadWindowLayouts();
      return matchesWrite(latest) && restore(latest);
    },
    expire
  };
}

/** Undo may restore a pre-existing conflict, but never claim a binding from a new owner. */
function hasNewShortcutOwner(before: Map<string, WindowLayoutSnapshot[]>, item: WindowLayoutSnapshot): boolean {
  return !!item.shortcut && !before.get(item.shortcut)?.some((owner) => owner.id === item.id && owner.capturedAt === item.capturedAt);
}

export function deleteWindowLayout(id: string): LayoutUndo | null {
  const before = loadWindowLayouts();
  const index = before.findIndex((item) => item.id === id);
  if (index < 0) return null;
  const removed = before[index];
  const originalOwners = indexLayoutShortcuts(before);
  saveWindowLayouts(before.filter((_, position) => position !== index));
  return layoutUndo((latest) => !latest.some((item) => item.id === id), (current) => {
    if (current.length >= MAX_LAYOUTS) return false;
    if (removed.shortcut && current.some((item) => item.shortcut === removed.shortcut && hasNewShortcutOwner(originalOwners, item))) return false;
    const nextId = before[index + 1]?.id;
    const previousId = before[index - 1]?.id;
    const next = current.findIndex((item) => item.id === nextId);
    const previous = current.findIndex((item) => item.id === previousId);
    current.splice(next >= 0 ? next : previous >= 0 ? previous + 1 : Math.min(index, current.length), 0, removed);
    saveWindowLayouts(current);
    return true;
  });
}

function withShortcut(layout: WindowLayoutSnapshot, shortcut: string | undefined): WindowLayoutSnapshot {
  const next = { ...layout };
  if (shortcut) next.shortcut = shortcut;
  else delete next.shortcut;
  return next;
}

/** Results are based on fresh storage, not on the card captured when recording began. */
export function assignLayoutShortcut(
  targetId: string, shortcut: string, expectedShortcut: string | undefined, confirmedOwners: readonly string[] = []
): { kind: "stale" | "unchanged" } | { kind: "saved"; undo?: LayoutUndo } {
  const current = loadWindowLayouts();
  const target = current.find((item) => item.id === targetId);
  const canonical = normalizeLayoutShortcut(shortcut) ?? undefined;
  if (!target || (shortcut && !canonical) || target.shortcut !== expectedShortcut) return { kind: "stale" };
  const owners = canonical ? (indexLayoutShortcuts(current).get(canonical) ?? []).filter((item) => item.id !== targetId) : [];
  if (owners.length !== confirmedOwners.length || owners.some(({ id }) => !confirmedOwners.includes(id))) return { kind: "stale" };
  if (target.shortcut === canonical && !owners.length) return { kind: "unchanged" };

  const affected = [target, ...owners];
  const original = new Map(affected.map(({ id, shortcut }) => [id, shortcut]));
  const originalOwners = indexLayoutShortcuts(current);
  const written = (id: string) => id === targetId ? canonical : undefined;
  saveWindowLayouts(current.map((item) => original.has(item.id) ? withShortcut(item, written(item.id)) : item));
  if (!owners.length && (!target.shortcut || !canonical)) return { kind: "saved" };

  const restoring = new Set(affected.map((item) => item.shortcut).filter(Boolean));
  return { kind: "saved", undo: layoutUndo((latest) => affected.every(({ id, capturedAt }) => latest.some((item) =>
    item.id === id && item.capturedAt === capturedAt && item.shortcut === written(id))), (latest) => {
    if (latest.some((item) => !original.has(item.id) && restoring.has(item.shortcut) && hasNewShortcutOwner(originalOwners, item))) return false;
    saveWindowLayouts(latest.map((item) => original.has(item.id) ? withShortcut(item, original.get(item.id)) : item));
    return true;
  }) };
}

export function createWindowLayoutId(): string {
  try { return crypto.randomUUID(); } catch { return `layout-${Date.now()}-${Math.random().toString(16).slice(2)}`; }
}

function normalizeSnapshot(value: unknown, index: number): WindowLayoutSnapshot | null {
  if (!value || typeof value !== "object") return null;
  const source = value as Record<string, unknown>;
  const windows = Array.isArray(source.windows)
    ? source.windows.map(normalizeWindow).filter((item): item is WindowLayoutWindow => item !== null).slice(0, MAX_WINDOWS_PER_LAYOUT)
    : [];
  const shortcut = normalizeLayoutShortcut(source.shortcut);
  return {
    id: typeof source.id === "string" && source.id.trim() ? source.id : `layout-${index + 1}`,
    name: typeof source.name === "string" && source.name.trim() ? source.name.trim().slice(0, 80) : `Layout ${index + 1}`,
    capturedAt: typeof source.capturedAt === "number" && Number.isFinite(source.capturedAt) ? source.capturedAt : Date.now(),
    ...(shortcut ? { shortcut } : {}),
    windows
  };
}

function normalizeWindow(value: unknown): WindowLayoutWindow | null {
  if (!value || typeof value !== "object") return null;
  const source = value as Record<string, unknown>;
  const rect = source.rect;
  if (!rect || typeof rect !== "object") return null;
  const rawRect = rect as Record<string, unknown>;
  const values = [rawRect.left, rawRect.top, rawRect.right, rawRect.bottom];
  if (!values.every((item) => typeof item === "number" && Number.isFinite(item))) return null;
  const edgeHidden = normalizeEdgeHidden(source.edgeHidden);
  return {
    title: stringValue(source.title),
    processName: stringValue(source.processName),
    className: stringValue(source.className),
    ...(typeof source.occurrence === "number" && Number.isFinite(source.occurrence) ? { occurrence: Math.max(0, Math.floor(source.occurrence)) } : {}),
    rect: { left: rawRect.left as number, top: rawRect.top as number, right: rawRect.right as number, bottom: rawRect.bottom as number },
    ...(normalizeRect(source.placementRect) ? { placementRect: normalizeRect(source.placementRect)! } : {}),
    minimized: source.minimized === true,
    maximized: source.maximized === true,
    topmost: source.topmost === true,
    ...(typeof source.monitorId === "string" && source.monitorId.trim() ? { monitorId: source.monitorId.trim() } : {}),
    ...(typeof source.zIndex === "number" && Number.isInteger(source.zIndex) && source.zIndex >= 0 ? { zIndex: source.zIndex } : {}),
    ...(edgeHidden ? { edgeHidden } : {})
  };
}

const EDGE_HIDDEN_EDGES = ["left", "top", "right", "bottom"] as const;

/** 只保留 helper 协议里的合法收纳状态；非法值（未知边、坏矩形）整段丢弃。 */
function normalizeEdgeHidden(value: unknown): WindowLayoutEdgeHidden | null {
  if (!value || typeof value !== "object") return null;
  const source = value as Record<string, unknown>;
  const edge = source.edge;
  if (typeof edge !== "string" || !(EDGE_HIDDEN_EDGES as readonly string[]).includes(edge)) return null;
  const restoreRect = normalizeRect(source.restoreRect);
  const hiddenRect = normalizeRect(source.hiddenRect);
  if (!restoreRect || !hiddenRect) return null;
  return { edge: edge as WindowLayoutEdgeHidden["edge"], restoreRect, hiddenRect };
}

function normalizeRect(value: unknown): WindowLayoutPlacement | null {
  if (!value || typeof value !== "object") return null;
  const source = value as Record<string, unknown>;
  const values = [source.left, source.top, source.right, source.bottom];
  if (!values.every((item) => typeof item === "number" && Number.isFinite(item))) return null;
  return { left: source.left as number, top: source.top as number, right: source.right as number, bottom: source.bottom as number };
}

function stringValue(value: unknown): string { return typeof value === "string" ? value.trim().slice(0, 120) : ""; }
