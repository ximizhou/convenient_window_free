// @vitest-environment happy-dom
import { beforeEach, describe, expect, it } from "vitest";
import { MAX_ACTIVE_NAVIGATION, defaultNavigationPreferences, loadNavigationPreferences, normalizeNavigationPreferences, saveNavigationPreferences } from "./navigation-preferences";

describe("navigation preferences", () => {
  beforeEach(() => {
    localStorage.clear();
    Reflect.deleteProperty(window, "utools");
  });

  it("keeps the runtime center visible while accepting custom order and visibility", () => {
    const value = normalizeNavigationPreferences({ order: ["window-layouts", "power", "power", "unknown"], visible: ["window-layouts"] });
    expect(value.order).toEqual(["window-layouts", "power", "hotzones", "edge-hide", "gestures", "beautification", "floating-stash", "startup", "window-drag", "usage"]);
    expect(value.visible).toEqual(["power", "window-layouts", "floating-stash"]);
    expect(normalizeNavigationPreferences({ ...value, visible: ["power", "window-layouts"] }).visible).toEqual(["power", "window-layouts"]);
  });

  it("trims migrated entries that exceed the active-row capacity", () => {
    const value = normalizeNavigationPreferences({ visible: ["window-layouts", "beautification", "gestures", "edge-hide", "hotzones", "startup", "power"] });
    expect(value.visible).toEqual(["power", "window-layouts", "beautification", "gestures", "edge-hide", "hotzones"]);
  });

  it("uses the default six bottom entries for a missing preference", () => {
    expect(normalizeNavigationPreferences(null)).toEqual(defaultNavigationPreferences());
  });

  it("keeps five configurable entries active and window layouts in the secondary row by default", () => {
    const value = defaultNavigationPreferences();
    expect(value.visible).toEqual(["power", "hotzones", "edge-hide", "gestures", "beautification", "floating-stash"]);
    expect(value.order.filter((id) => !value.visible.includes(id))).toEqual(["window-layouts", "startup", "window-drag", "usage"]);
  });

  it("keeps old custom rows intact and lets drag replace a favorite without adding a seventh tab", () => {
    const order = ["power", "startup", "hotzones", "window-layouts", "gestures", "edge-hide", "floating-stash", "beautification"];
    const old = normalizeNavigationPreferences({ order, visible: order.slice(0, 6) });
    expect(old.visible).toEqual(order.slice(0, 6));
    expect(old.order).toEqual([...order, "window-drag", "usage"]);
    const next = normalizeNavigationPreferences({ order: ["window-drag", ...order], visible: ["window-drag", ...order] });
    expect(next.visible).toEqual(["power", "window-drag", "startup", "hotzones", "window-layouts", "gestures"]);
    saveNavigationPreferences(next);
    expect(loadNavigationPreferences()).toEqual(next);
  });

  it("keeps usage available while preserving saved tabs and persists it when selected", () => {
    const order = ["power", "startup", "hotzones", "gestures", "beautification", "floating-stash"] as const;
    const migrated = normalizeNavigationPreferences({ order, visible: order });
    expect(migrated.order.slice(0, order.length)).toEqual(order);
    expect(migrated.order.at(-1)).toBe("usage");
    expect(migrated.visible).toEqual(order);
    const pinned = normalizeNavigationPreferences({ ...migrated, visible: [...order.slice(0, -1), "usage"] });
    saveNavigationPreferences(pinned);
    expect(loadNavigationPreferences().visible).toEqual([...order.slice(0, -1), "usage"]);
  });

  it("preserves a previously saved fifth entry instead of displacing it", () => {
    const value = normalizeNavigationPreferences({
      order: ["power", "hotzones", "edge-hide", "gestures", "beautification", "window-layouts"],
      visible: ["power", "hotzones", "edge-hide", "gestures", "beautification", "window-layouts"]
    });
    expect(value.visible).toEqual(["power", "hotzones", "edge-hide", "gestures", "beautification", "window-layouts"]);
    expect(value.visible.length - 1).toBe(MAX_ACTIVE_NAVIGATION);
    expect(value.order).toContain("window-layouts");
  });

  it("persists through localStorage when the host database is unavailable", () => {
    const value = normalizeNavigationPreferences({ visible: ["power", "window-layouts"] });
    saveNavigationPreferences(value);
    expect(loadNavigationPreferences()).toEqual(value);
  });
});
