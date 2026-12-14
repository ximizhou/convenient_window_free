import { afterEach, describe, expect, it, vi } from "vitest";
import { afterUiPaint } from "../../../shared/ui-paint";

afterEach(() => { vi.unstubAllGlobals(); vi.useRealTimers(); });

describe("visible lifecycle feedback", () => {
  it("waits for a paint opportunity before starting host work and cancels its fallback", async () => {
    vi.useFakeTimers();
    const frames: FrameRequestCallback[] = [];
    vi.stubGlobal("document", { visibilityState: "visible" });
    vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => frames.push(callback));
    vi.stubGlobal("cancelAnimationFrame", vi.fn());
    const work = vi.fn();
    const pending = afterUiPaint().then(work);
    await Promise.resolve();
    expect(work).not.toHaveBeenCalled();
    frames.shift()!(0);
    await Promise.resolve();
    expect(work).not.toHaveBeenCalled();
    frames.shift()!(16);
    await pending;
    expect(work).toHaveBeenCalledOnce();
    expect(vi.getTimerCount()).toBe(0);
  });

  it("does not wait for suspended frames in a hidden webview", async () => {
    vi.useFakeTimers();
    vi.stubGlobal("document", { visibilityState: "hidden" });
    const request = vi.fn();
    vi.stubGlobal("requestAnimationFrame", request);
    vi.stubGlobal("cancelAnimationFrame", vi.fn());
    const work = vi.fn();
    const pending = afterUiPaint().then(work);
    await vi.runAllTimersAsync();
    await pending;
    expect(request).not.toHaveBeenCalled();
    expect(work).toHaveBeenCalledOnce();
  });

  it("makes bounded progress if an embedded visible webview stops delivering frames", async () => {
    vi.useFakeTimers();
    vi.stubGlobal("document", { visibilityState: "visible" });
    vi.stubGlobal("requestAnimationFrame", () => 42);
    const cancel = vi.fn();
    vi.stubGlobal("cancelAnimationFrame", cancel);
    const work = vi.fn();
    const pending = afterUiPaint().then(work);
    await vi.advanceTimersByTimeAsync(99);
    expect(work).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    await pending;
    expect(work).toHaveBeenCalledOnce();
    expect(cancel).toHaveBeenCalledWith(42);
  });
});
