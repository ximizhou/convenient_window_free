import { afterEach, describe, expect, it, vi } from "vitest";
import { ContinuousSettingsScheduler } from "../../../shared/continuous-settings";
import { SettingsApplyController } from "./settings-persistence";
import { defaultSettings, normalizeSettings } from "./settings-store";
import { prepareSettingsUpdate } from "./settings-sync";
import type { AppSettings } from "./types";

afterEach(() => vi.useRealTimers());

describe("continuous settings input", () => {
  it("prepares and saves the final snapshot once for 60 input frames, then applies only after durable persistence", async () => {
    vi.useFakeTimers();
    let settings = normalizeSettings(defaultSettings);
    const prepare = vi.fn(() => prepareSettingsUpdate(settings));
    let release!: () => void;
    const durable = new Promise<void>(resolve => { release = resolve; });
    let stored: AppSettings | undefined;
    const write = vi.fn(async (value: AppSettings) => { await durable; stored = structuredClone(value); });
    const apply = vi.fn((value: AppSettings) => { expect(value).toEqual(stored); return true; });
    const controller = new SettingsApplyController(write, apply, 260);
    let completion: Promise<unknown> | undefined;
    const input = new ContinuousSettingsScheduler(() => {
      const prepared = prepare();
      settings = prepared.editable;
      completion = controller.schedule(prepared.normalized, () => {});
    });
    for (let index = 0; index < 60; index++) {
      settings.mouseGestures.sensitivity = 35 + index;
      input.schedule();
      await vi.advanceTimersByTimeAsync(16);
    }
    expect(input.pending).toBe(true);
    expect(prepare).not.toHaveBeenCalled();
    expect(write).not.toHaveBeenCalled();
    input.flush(); // Pointer release/change/blur must persist without waiting for debounce.
    expect(prepare).toHaveBeenCalledTimes(1);
    expect(write).toHaveBeenCalledTimes(1);
    expect(write.mock.calls[0][0].mouseGestures.sensitivity).toBe(94);
    expect(apply).not.toHaveBeenCalled();
    release();
    await completion;
    await vi.advanceTimersByTimeAsync(260);
    expect(apply).toHaveBeenCalledTimes(1);
    expect(stored?.mouseGestures.sensitivity).toBe(94);
    expect(input.pending).toBe(false);
    input.dispose(); controller.dispose();
  });

  it("flushes keyboard input after a quiet interval and bounds unsaved work during a long drag", async () => {
    vi.useFakeTimers();
    const save = vi.fn();
    const input = new ContinuousSettingsScheduler(save, 260, 1000);
    input.schedule();
    await vi.advanceTimersByTimeAsync(259);
    expect(save).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(save).toHaveBeenCalledTimes(1);
    for (let frame = 0; frame < 125; frame++) {
      input.schedule();
      await vi.advanceTimersByTimeAsync(16);
    }
    expect(save).toHaveBeenCalledTimes(2);
    input.flush();
    expect(save).toHaveBeenCalledTimes(3);
    await vi.runAllTimersAsync();
    expect(save).toHaveBeenCalledTimes(3);
  });

  it("cancels stale draft work before immediate imports, resets and power changes", async () => {
    vi.useFakeTimers();
    const writes: string[] = [];
    let draft = "slider draft";
    const input = new ContinuousSettingsScheduler(() => writes.push(draft));
    input.schedule();
    input.cancel();
    draft = "imported snapshot";
    writes.push(draft);
    await vi.runAllTimersAsync();
    expect(writes).toEqual(["imported snapshot"]);
    expect(input.pending).toBe(false);
  });

  it("does not apply an older in-flight save after a newer input invalidates it", async () => {
    vi.useFakeTimers();
    let finishFirst!: () => void;
    const first = new Promise<void>(resolve => { finishFirst = resolve; });
    const write = vi.fn().mockReturnValueOnce(first).mockResolvedValue(undefined);
    const apply = vi.fn(() => true);
    const applied = vi.fn();
    const controller = new SettingsApplyController<number>(write, apply, 260);
    const old = controller.schedule(1, applied);
    let latest: Promise<unknown> | undefined;
    const input = new ContinuousSettingsScheduler(() => { latest = controller.schedule(2, applied); });
    // The App invalidates at input time, not only when the buffered save begins.
    controller.invalidate(); input.schedule();
    finishFirst();
    await expect(old).resolves.toMatchObject({ ok: true, latest: false });
    await vi.advanceTimersByTimeAsync(200);
    expect(apply).not.toHaveBeenCalled();
    input.flush(); await latest;
    await vi.advanceTimersByTimeAsync(260);
    expect(apply).toHaveBeenCalledTimes(1);
    expect(apply).toHaveBeenCalledWith(2);
    input.dispose(); controller.dispose();
  });

  it("flushes once on disposal, supports reentrant cancellation and cannot schedule after disposal", async () => {
    vi.useFakeTimers();
    let input: ContinuousSettingsScheduler;
    const save = vi.fn(() => input.cancel());
    input = new ContinuousSettingsScheduler(save);
    input.schedule(); input.schedule();
    input.dispose(); input.dispose(); input.schedule(); input.flush();
    await vi.runAllTimersAsync();
    expect(save).toHaveBeenCalledTimes(1);
    expect(input.pending).toBe(false);
  });

  it("does not hide write failures and clears pending timers before invoking storage", async () => {
    vi.useFakeTimers();
    const failure = new Error("storage unavailable");
    const input = new ContinuousSettingsScheduler(() => { throw failure; });
    input.schedule();
    expect(() => input.flush()).toThrow(failure);
    expect(input.pending).toBe(false);
    await vi.runAllTimersAsync();
  });
});
