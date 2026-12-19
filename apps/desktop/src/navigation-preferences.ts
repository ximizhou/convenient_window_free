import { loadHostValue, saveHostValue } from "./host-storage";

export const NAVIGATION_KEY = "convenient-window-navigation";

export const NAVIGATION_FEATURES = [
  "power",
  "hotzones",
  "edge-hide",
  "gestures",
  "beautification",
  "floating-stash",
  "window-layouts",
  "startup",
  "window-drag",
  "usage"
] as const;

export const MAX_BOTTOM_TABS = 6;
export const MAX_ACTIVE_NAVIGATION = MAX_BOTTOM_TABS - 1; // 运行中心固定显示

export type NavigationFeatureId = typeof NAVIGATION_FEATURES[number];

export interface NavigationPreferences {
  order: NavigationFeatureId[];
  visible: NavigationFeatureId[];
}

const DEFAULT_ORDER: NavigationFeatureId[] = [...NAVIGATION_FEATURES];
const DEFAULT_VISIBLE: NavigationFeatureId[] = [
  "power",
  "hotzones",
  "edge-hide",
  "gestures",
  "beautification",
  "floating-stash"
];

export function defaultNavigationPreferences(): NavigationPreferences {
  return { order: [...DEFAULT_ORDER], visible: [...DEFAULT_VISIBLE] };
}

export function normalizeNavigationPreferences(value: unknown): NavigationPreferences {
  const source = value && typeof value === "object" ? value as Record<string, unknown> : {};
  const order = normalizeList(source.order, DEFAULT_ORDER, true);
  const rawVisible = normalizeList(source.visible, DEFAULT_VISIBLE, false);
  // 只在旧版入口首次迁移时使用新增的空位。用户随后隐藏收纳时，order 仍会保留它。
  if (Array.isArray(source.order) && !source.order.includes("floating-stash") && !rawVisible.includes("floating-stash")) {
    rawVisible.push("floating-stash");
  }
  const visible: NavigationFeatureId[] = ["power"];
  for (const id of rawVisible) {
    if (id === "power") continue;
    if (visible.length - 1 >= MAX_ACTIVE_NAVIGATION) break;
    visible.push(id);
  }
  return { order, visible };
}

export function loadNavigationPreferences(): NavigationPreferences {
  return normalizeNavigationPreferences(loadHostValue<unknown>(NAVIGATION_KEY));
}

export function saveNavigationPreferences(value: NavigationPreferences): void {
  saveHostValue(NAVIGATION_KEY, normalizeNavigationPreferences(value));
}

function normalizeList(value: unknown, fallback: NavigationFeatureId[], appendMissing: boolean): NavigationFeatureId[] {
  const source = Array.isArray(value) ? value : fallback;
  const result: NavigationFeatureId[] = [];
  for (const item of source) {
    if (typeof item !== "string" || !isNavigationFeatureId(item)) continue;
    if (!result.includes(item)) result.push(item);
  }
  if (appendMissing) for (const item of fallback) if (!result.includes(item)) result.push(item);
  return result;
}

function isNavigationFeatureId(value: string): value is NavigationFeatureId {
  return (NAVIGATION_FEATURES as readonly string[]).includes(value);
}
