export type PaletteId = "classic" | "mist" | "silver" | "warm";

export const LIGHT_PALETTE_KEY = "convenient-window-light-palette";
export const DARK_PALETTE_KEY = "convenient-window-dark-palette";
export const PALETTE_IDS: readonly PaletteId[] = ["classic", "mist", "silver", "warm"];
export interface PaletteStorage { getItem(key: string): string | null; setItem(key: string, value: string): void; }

export function normalizePalette(value: unknown): PaletteId {
  return value === "mist" || value === "silver" || value === "warm" ? value : "classic";
}

export function readPalette(key: string, storage?: PaletteStorage): PaletteId {
  try { return normalizePalette((storage ?? localStorage).getItem(key)); } catch { return "classic"; }
}

export function savePalette(key: string, value: PaletteId, storage?: PaletteStorage): void {
  try { (storage ?? localStorage).setItem(key, value); } catch { /* 隐私模式下仍允许当前会话切换 */ }
}

/** 只在选择了自定义配色时写入属性，classic 保持旧版 CSS 路径不变。 */
export function applyPaletteAttribute(theme: "dark" | "light", light: PaletteId, dark: PaletteId): void {
  if (typeof document === "undefined") return;
  const selected = theme === "light" ? light : dark;
  if (selected === "classic") delete document.documentElement.dataset.palette;
  else document.documentElement.dataset.palette = `${theme}-${selected}`;
}
