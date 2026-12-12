import type { UiKey } from "./i18n";
import type { GestureTemplate } from "./types";

export const builtinGestureKeys = {
  "gesture-up": "gestureUp",
  "gesture-down": "gestureDown",
  "gesture-l": "gestureL",
  "gesture-circle": "gestureCircle",
  "gesture-rectangle": "gestureRectangle"
} satisfies Record<string, UiKey>;

// Only these historical defaults are removed during migration. User overrides survive.
const legacyNames: Record<string, readonly string[]> = {
  "gesture-up": ["向上 · 复制", "Up · Copy"],
  "gesture-down": ["向下 · 粘贴", "Down · Paste"],
  "gesture-l": ["L 型 · 关闭窗口", "L · Close"],
  "gesture-circle": ["圆圈 · 切换窗口置顶", "圆圈 · 显示桌面", "Circle · Topmost"],
  "gesture-rectangle": ["矩形截图", "Region capture"]
};

export function isBuiltinGesture(id: string): id is keyof typeof builtinGestureKeys {
  return Object.hasOwn(builtinGestureKeys, id);
}

export function migrateGestureName(id: string, name: string | undefined, schema: number): string | undefined {
  return schema < 8 && Object.hasOwn(legacyNames, id) && legacyNames[id].includes(name ?? "") ? undefined : name;
}

export function gestureDisplayName(gesture: Pick<GestureTemplate, "id" | "name">, ui: (key: UiKey) => string): string {
  return gesture.name || (isBuiltinGesture(gesture.id) ? ui(builtinGestureKeys[gesture.id]) : ui("customGesture"));
}

export function gestureLabels(gestures: GestureTemplate[], ui: (key: UiKey) => string): Record<string, string> {
  const labels = Object.fromEntries(gestures.map(gesture => [gesture.id, gestureDisplayName(gesture, ui)]));
  if (gestures.some(g => g.action.kind === "toggle-floating-stash" || g.modifierActions?.some(v => v.action.kind === "toggle-floating-stash"))) {
    labels["toggle-floating-stash"] = ui("floatingStash");
  }
  return labels;
}
