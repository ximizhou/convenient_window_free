// @vitest-environment happy-dom
import { beforeEach, describe, expect, it } from "vitest";
import { assignLayoutShortcut, deleteWindowLayout, loadWindowLayouts, normalizeWindowLayouts, onWindowLayoutsChanged, saveWindowLayouts, type WindowLayoutSnapshot } from "./window-layout-store";

function layout(id: string, shortcut?: string): WindowLayoutSnapshot {
  return { id, name: id, capturedAt: 123, shortcut, windows: [] };
}

describe("layout transactions", () => {
  beforeEach(() => localStorage.clear());

  it("normalizes imported layout arrays with the same limits as local storage", () => {
    const imported = normalizeWindowLayouts([
      { id: "valid", name: " Imported ", capturedAt: 4, windows: [] },
      { id: "invalid", name: "Ignored", capturedAt: 5, windows: [{ rect: null }] },
      null,
      "bad"
    ]);
    expect(imported).toHaveLength(2);
    expect(imported[0]).toMatchObject({ id: "valid", name: "Imported", capturedAt: 4, windows: [] });
    expect(imported[1]).toMatchObject({ id: "invalid", name: "Ignored", capturedAt: 5, windows: [] });
    expect(normalizeWindowLayouts({ layouts: [] })).toEqual([]);
  });

  it("requires explicit consent for all current owners, including canonical aliases", () => {
    saveWindowLayouts([layout("a", "Alt+Control+1"), layout("b", "Ctrl+Alt+1"), layout("c")]);
    const before = loadWindowLayouts();
    expect(assignLayoutShortcut("c", "Ctrl+Alt+1", undefined)).toEqual({ kind: "stale" });
    expect(assignLayoutShortcut("c", "Ctrl+Alt+1", undefined, ["a"])).toEqual({ kind: "stale" });
    expect(loadWindowLayouts()).toEqual(before);
    const result = assignLayoutShortcut("c", "Ctrl+Alt+1", undefined, ["a", "b"]);
    expect(loadWindowLayouts().map((item) => item.shortcut)).toEqual([undefined, undefined, "Ctrl+Alt+1"]);
    expect(result.kind === "saved" && result.undo?.undo()).toBe(true);
    expect(loadWindowLayouts()).toEqual(before);
  });

  it("reverts only the replaced shortcuts and refreshes a new subscriber", () => {
    saveWindowLayouts([layout("a", "Ctrl+1"), layout("b", "Ctrl+2"), layout("c")]);
    const result = assignLayoutShortcut("b", "Ctrl+1", "Ctrl+2", ["a"]);
    saveWindowLayouts(loadWindowLayouts().map((item) => ({ ...item, name: `${item.id}!` })).concat(layout("d", "Ctrl+3")));
    let mounted: WindowLayoutSnapshot[] = [];
    const unsubscribe = onWindowLayoutsChanged(() => { mounted = loadWindowLayouts(); });
    try {
      expect(result.kind === "saved" && result.undo?.undo()).toBe(true);
      expect(mounted.map(({ name, shortcut }) => [name, shortcut])).toEqual([
        ["a!", "Ctrl+1"], ["b!", "Ctrl+2"], ["c!", undefined], ["d", "Ctrl+3"]
      ]);
      expect(result.kind === "saved" && result.undo?.undo()).toBe(false);
    } finally { unsubscribe(); }
  });

  it.each(["affected layout changed", "new owner", "affected layout removed", "shortcut changed and changed back"])("refuses shortcut undo: %s", (change) => {
    saveWindowLayouts([layout("a", "Ctrl+1"), layout("b", "Ctrl+2"), layout("c")]);
    const result = assignLayoutShortcut("b", "Ctrl+1", "Ctrl+2", ["a"]);
    if (change === "shortcut changed and changed back") {
      assignLayoutShortcut("b", "", "Ctrl+1");
      assignLayoutShortcut("b", "Ctrl+1", undefined);
    }
    const current = loadWindowLayouts().flatMap((item) => {
      if (change === "affected layout changed" && item.id === "a") return [{ ...item, shortcut: "Ctrl+3" }];
      if (change === "new owner" && item.id === "c") return [{ ...item, shortcut: "Ctrl+2" }];
      if (change === "affected layout removed" && item.id === "a") return [];
      return [item];
    });
    saveWindowLayouts(current);
    expect(result.kind === "saved" && result.undo?.undo()).toBe(false);
    expect(loadWindowLayouts()).toEqual(current);
  });

  it("undoes a deletion at its old position without rolling back other entries", () => {
    saveWindowLayouts([layout("a"), layout("b", "Ctrl+2"), layout("c")]);
    const removal = deleteWindowLayout("b");
    saveWindowLayouts([layout("new"), ...loadWindowLayouts().map((item) => ({ ...item, name: `${item.id}!` }))]);
    expect(removal?.undo()).toBe(true);
    expect(loadWindowLayouts().map(({ name, shortcut }) => [name, shortcut])).toEqual([
      ["new", undefined], ["a!", undefined], ["b", "Ctrl+2"], ["c!", undefined]
    ]);
  });

  it.each(["slot full", "id reused", "shortcut reused", "expired"])("refuses deletion undo: %s", (change) => {
    saveWindowLayouts([layout("a", "Ctrl+1")]);
    const removal = deleteWindowLayout("a");
    if (change === "slot full") saveWindowLayouts(Array.from({ length: 24 }, (_, index) => layout(String(index))));
    if (change === "id reused") saveWindowLayouts([layout("a")]);
    if (change === "shortcut reused") saveWindowLayouts([layout("b", "Ctrl+1")]);
    if (change === "expired") removal?.expire();
    const expected = loadWindowLayouts();
    expect(removal?.undo()).toBe(false);
    expect(loadWindowLayouts()).toEqual(expected);
  });
});

describe("window layout store", () => {
  beforeEach(() => localStorage.clear());

  it("round-trips snapshots and removes malformed window entries", () => {
    const snapshot: WindowLayoutSnapshot = {
      id: "layout-1", name: "工作台", capturedAt: 123,
      windows: [{ title: "Editor", processName: "code.exe", className: "Chrome_WidgetWin_1", occurrence: 1, rect: { left: 0, top: 0, right: 800, bottom: 600 }, minimized: false, maximized: false, topmost: true }]
    };
    saveWindowLayouts([snapshot, { ...snapshot, id: "bad", windows: [{ title: "bad", processName: "", className: "", rect: null as never, minimized: false, maximized: false, topmost: false }] }]);
    expect(loadWindowLayouts()).toEqual([snapshot, { ...snapshot, id: "bad", windows: [] }]);
  });

  it("caps persisted snapshots and windows", () => {
    const window = { title: "Editor", processName: "code.exe", className: "Chrome_WidgetWin_1", rect: { left: 0, top: 0, right: 800, bottom: 600 }, minimized: false, maximized: false, topmost: false };
    const layouts = Array.from({ length: 26 }, (_, index) => ({ id: `layout-${index}`, name: `Layout ${index}`, capturedAt: index, windows: Array.from({ length: 70 }, () => window) }));
    saveWindowLayouts(layouts);
    const loaded = loadWindowLayouts();
    expect(loaded).toHaveLength(24);
    expect(loaded[0].windows).toHaveLength(64);
  });

  it("preserves minimized state and native placement while defaulting old snapshots to normal", () => {
    const stored: WindowLayoutSnapshot[] = [{
      id: "layout-1", name: "Layout", capturedAt: 1,
      windows: [{ title: "Editor", processName: "code.exe", className: "Code", rect: { left: 10, top: 20, right: 810, bottom: 620 }, placementRect: { left: 8, top: 10, right: 808, bottom: 610 }, minimized: true, maximized: false, topmost: false }]
    }, {
      id: "layout-2", name: "Legacy", capturedAt: 2,
      windows: [{ title: "Browser", processName: "msedge.exe", className: "Chrome_WidgetWin_1", rect: { left: 0, top: 0, right: 800, bottom: 600 }, minimized: false, maximized: false, topmost: false }]
    }];
    localStorage.setItem("convenient-window-layouts", JSON.stringify(stored));

    const loaded = loadWindowLayouts();
    expect(loaded[0].windows[0]).toMatchObject({ minimized: true, placementRect: stored[0].windows[0].placementRect });
    expect(loaded[1].windows[0]).toMatchObject({ minimized: false });
  });

  it("round-trips shortcut and zIndex while dropping invalid values", () => {
    const window = { title: "Editor", processName: "code.exe", className: "Code", rect: { left: 0, top: 0, right: 800, bottom: 600 }, minimized: false, maximized: false, topmost: false };
    saveWindowLayouts([{
      id: "layout-1", name: "Layout", capturedAt: 1, shortcut: "alt+ctrl+f5",
      windows: [{ ...window, zIndex: 0 }, { ...window, zIndex: 3 }, { ...window, zIndex: -1 as never }, { ...window, zIndex: 1.5 as never }]
    }]);
    const loaded = loadWindowLayouts();
    expect(loaded[0].shortcut).toBe("Ctrl+Alt+F5");
    expect(loaded[0].windows.map((item) => item.zIndex)).toEqual([0, 3, undefined, undefined]);
  });

  it("drops malformed shortcuts both when saving and when loading", () => {
    const window = { title: "Editor", processName: "code.exe", className: "Code", rect: { left: 0, top: 0, right: 800, bottom: 600 }, minimized: false, maximized: false, topmost: false };
    saveWindowLayouts([
      { id: "layout-1", name: "Layout", capturedAt: 1, shortcut: "Ctrl+Space", windows: [window] },
      { id: "layout-2", name: "Layout", capturedAt: 2, shortcut: "win+shift+2", windows: [window] }
    ]);
    const saved = loadWindowLayouts();
    expect("shortcut" in saved[0]).toBe(false);
    expect(saved[1].shortcut).toBe("Shift+Win+2");

    localStorage.setItem("convenient-window-layouts", JSON.stringify([
      { id: "raw-1", name: "Raw", capturedAt: 4, shortcut: "ctrl+alt+9", windows: [] },
      { id: "raw-2", name: "Raw", capturedAt: 5, shortcut: "Ctrl+1+2", windows: [] }
    ]));
    const loaded = loadWindowLayouts();
    expect(loaded[0].shortcut).toBe("Ctrl+Alt+9");
    expect("shortcut" in loaded[1]).toBe(false);
  });

  it("keeps edge-hide state so a restore can re-collapse the window", () => {
    const window = { title: "Editor", processName: "code.exe", className: "Code", rect: { left: 0, top: 120, right: 600, bottom: 700 }, minimized: false, maximized: false, topmost: false };
    const restoreRect = { left: 0, top: 120, right: 600, bottom: 700 };
    const hiddenRect = { left: -584, top: 120, right: 16, bottom: 700 };
    saveWindowLayouts([{
      id: "layout-1", name: "Layout", capturedAt: 1,
      windows: [
        { ...window, edgeHidden: { edge: "left", restoreRect, hiddenRect } },
        { ...window, title: "Bad Edge", edgeHidden: { edge: "diagonal", restoreRect, hiddenRect } as never },
        { ...window, title: "Bad Rect", edgeHidden: { edge: "left", restoreRect: null, hiddenRect } as never }
      ]
    }]);

    const loaded = loadWindowLayouts();
    expect(loaded[0].windows[0].edgeHidden).toEqual({ edge: "left", restoreRect, hiddenRect });
    expect(loaded[0].windows[1].edgeHidden).toBeUndefined();
    expect(loaded[0].windows[2].edgeHidden).toBeUndefined();

    // 旧快照没有 edgeHidden 时不能凭空生成字段，保持原有恢复行为。
    localStorage.setItem("convenient-window-layouts", JSON.stringify([
      { id: "legacy", name: "Legacy", capturedAt: 2, windows: [window] }
    ]));
    expect(loadWindowLayouts()[0].windows[0].edgeHidden).toBeUndefined();
  });
});
