import { describe, expect, it, vi } from "vitest";
import { SettingsApplyController, SettingsPersistence } from "./settings-persistence";
import { defaultSettings, normalizeSettings } from "./settings-store";
import type { AppSettings } from "./types";

function deferred(): { promise: Promise<void>; resolve(): void; reject(error: unknown): void } {
  let resolve!: () => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<void>((onResolve, onReject) => {
    resolve = onResolve;
    reject = onReject;
  });
  return { promise, resolve, reject };
}

describe("SettingsPersistence", () => {
  it("marks only the newest completed commit as current", async () => {
    const first = deferred();
    const second = deferred();
    const write = vi.fn()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const persistence = new SettingsPersistence<number>(write);

    const firstResult = persistence.commit(1);
    const secondResult = persistence.commit(2);
    first.resolve();
    second.resolve();

    await expect(firstResult).resolves.toMatchObject({ revision: 1, latest: false, ok: true });
    await expect(secondResult).resolves.toMatchObject({ revision: 2, latest: true, ok: true });
  });

  it("returns a current persistence failure instead of hiding it", async () => {
    const persistence = new SettingsPersistence<number>(async () => {
      throw new Error("disk full");
    });

    const result = await persistence.commit(1);

    expect(result).toMatchObject({ revision: 1, latest: true, ok: false });
    expect(result.error).toEqual(new Error("disk full"));
  });
});

describe("SettingsApplyController", () => {
  it("does not schedule apply or feedback after disposal during a pending commit", async () => {
    vi.useFakeTimers();
    const durable = deferred();
    const apply = vi.fn(() => true);
    const onApplied = vi.fn();
    const controller = new SettingsApplyController<number>(() => durable.promise, apply, 260);
    try {
      const pending = controller.schedule(7, onApplied);
      controller.dispose();
      durable.resolve();
      await expect(pending).resolves.toMatchObject({ ok: true, latest: false });
      await vi.advanceTimersByTimeAsync(260);
      expect(apply).not.toHaveBeenCalled();
      expect(onApplied).not.toHaveBeenCalled();
    } finally {
      controller.dispose();
      vi.useRealTimers();
    }
  });

  it("does not apply immediately after disposal during a pending commit", async () => {
    const durable = deferred();
    const apply = vi.fn(() => true);
    const controller = new SettingsApplyController<number>(() => durable.promise, apply, 260);
    const pending = controller.applyNow(7);
    controller.dispose();
    durable.resolve();
    const result = await pending;
    expect(result).toMatchObject({ ok: true, latest: false });
    expect(result.sent).toBeUndefined();
    expect(apply).not.toHaveBeenCalled();
  });

  it("applies only the newest durably saved snapshot after the debounce", async () => {
    vi.useFakeTimers();
    const first = deferred();
    const second = deferred();
    const write = vi.fn()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const apply = vi.fn(() => true);
    const onApplied = vi.fn();
    const controller = new SettingsApplyController(write, apply, 260);

    const firstResult = controller.schedule(1, onApplied);
    const secondResult = controller.schedule(2, onApplied);
    first.resolve();
    second.resolve();
    await firstResult;
    await secondResult;
    await vi.advanceTimersByTimeAsync(260);

    expect(apply).toHaveBeenCalledTimes(1);
    expect(apply).toHaveBeenCalledWith(2);
    expect(onApplied).toHaveBeenCalledWith(true);
    controller.dispose();
    vi.useRealTimers();
  });

  it("does not apply a snapshot that failed durable persistence", async () => {
    const apply = vi.fn(() => true);
    const controller = new SettingsApplyController<number>(
      async () => { throw new Error("disk full"); },
      apply,
      260
    );

    const result = await controller.applyNow(1);

    expect(result).toMatchObject({ latest: true, ok: false });
    expect(apply).not.toHaveBeenCalled();
  });

  it("cancels a scheduled apply when an immediate commit supersedes it", async () => {
    vi.useFakeTimers();
    const apply = vi.fn(() => true);
    const controller = new SettingsApplyController<number>(async () => undefined, apply, 260);
    await controller.schedule(1, vi.fn());

    const result = await controller.applyNow(2);
    await vi.advanceTimersByTimeAsync(260);

    expect(result).toMatchObject({ latest: true, ok: true, sent: true });
    expect(apply).toHaveBeenCalledTimes(1);
    expect(apply).toHaveBeenCalledWith(2);
    controller.dispose();
    vi.useRealTimers();
  });
});

it("saves and applies the same schema 9 geometry snapshot after persistence, not before", async () => {
  const settings = normalizeSettings(defaultSettings);
  settings.hotzones[0].geometry = { kind: "corner", width: 24, height: 48, linked: true };
  settings.hotzones[1].geometry = { kind: "edge", thickness: 16, lengthPercent: 100 };
  settings.monitorProfiles = [{ monitorId: "monitor:persistence", hotzones: structuredClone(settings.hotzones) }];
  const durable = deferred();
  let serialized = "";
  const write = vi.fn(async (value: AppSettings) => {
    await durable.promise;
    serialized = JSON.stringify(value);
  });
  const apply = vi.fn((value: AppSettings) => {
    expect(value).toEqual(JSON.parse(serialized));
    return true;
  });
  const controller = new SettingsApplyController<AppSettings>(write, apply, 260);
  const result = controller.applyNow(settings);
  expect(apply).not.toHaveBeenCalled();
  durable.resolve();
  await expect(result).resolves.toMatchObject({ latest: true, ok: true, sent: true });
  expect(write).toHaveBeenCalledWith(settings);
  expect(apply).toHaveBeenCalledTimes(1);
  expect(apply).toHaveBeenCalledWith(settings);
  expect(normalizeSettings(JSON.parse(serialized))).toMatchObject({
    schemaVersion: 9, hotzones: settings.hotzones, monitorProfiles: settings.monitorProfiles
  });
  controller.dispose();
});
