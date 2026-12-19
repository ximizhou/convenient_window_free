import { afterEach, describe, expect, it, vi } from "vitest";
import { createUsageHistoryController } from "../../../shared/usage-history-controller";

async function flush() {
  await Promise.resolve();
}

function fixture() {
  vi.useFakeTimers();
  vi.setSystemTime(new Date(2026, 11, 19, 10));
  const model = { setHistory: vi.fn(), setStatus: vi.fn(), setToday: vi.fn(), setRetry: vi.fn() };
  const requestHistory = vi.fn(async (): Promise<unknown> => ({ days: [] }));
  const requestToday = vi.fn();
  const controller = createUsageHistoryController(model, requestHistory, requestToday);
  const retry = () => model.setRetry.mock.calls[0][0]();
  return { model, requestHistory, requestToday, controller, retry };
}

function snapshot(count: number) {
  return { today: "2026-12-19", todayActions: count, totalActions: count, lastRecordedAt: count, todayByAction: { shortcut: count } };
}

afterEach(() => {
  vi.clearAllTimers();
  vi.useRealTimers();
});

describe("usage history connection", () => {
  it("loads on entry and batches action updates only while the dashboard is visible", async () => {
    const { controller, model, requestHistory, requestToday } = fixture();
    controller.helperReady(true, snapshot(1));
    controller.updateToday(snapshot(2));
    await vi.advanceTimersByTimeAsync(2_000);
    expect(requestHistory).not.toHaveBeenCalled();
    expect(requestToday).not.toHaveBeenCalled();

    controller.setPage("usage");
    await flush();
    expect(requestHistory).toHaveBeenCalledTimes(1);
    expect(model.setHistory).toHaveBeenCalledWith({ days: [] });

    controller.updateToday(snapshot(3));
    controller.updateToday(snapshot(3));
    controller.updateToday(snapshot(4));
    expect(model.setToday).toHaveBeenCalledTimes(4);
    expect(requestHistory).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(1_500);
    expect(requestHistory).toHaveBeenCalledTimes(2);
    controller.updateToday(snapshot(5));
    controller.setPage(null);
    await vi.advanceTimersByTimeAsync(1_500);
    expect(requestHistory).toHaveBeenCalledTimes(2);
  });

  it("refreshes a completed preview even when the trigger count and timestamp stay the same", async () => {
    const { controller, requestHistory, model } = fixture();
    const active = { ...snapshot(1), todayByAction: { "floating-stash.view": 1 }, floatingViewMs: 0 };
    controller.helperReady(true, active);
    controller.setPage("usage");
    await flush();
    const finished = { ...active, floatingViewMs: 12_400 };
    requestHistory.mockResolvedValueOnce(finished);
    controller.updateToday(finished);
    controller.updateToday(finished);
    await vi.advanceTimersByTimeAsync(3_000);
    expect(requestHistory).toHaveBeenCalledTimes(2);
    expect(model.setHistory).toHaveBeenLastCalledWith(finished);
  });

  it("reports offline and older helpers, then refreshes on reconnect and at midnight", async () => {
    const { controller, model, requestHistory } = fixture();
    controller.setPage("usage");
    expect(model.setStatus).toHaveBeenLastCalledWith("offline");
    controller.setConnection("connected");
    expect(model.setStatus).toHaveBeenLastCalledWith("loading");
    controller.helperReady(false, snapshot(1));
    expect(model.setStatus).toHaveBeenLastCalledWith("unsupported");
    expect(model.setToday).toHaveBeenLastCalledWith(snapshot(1));
    expect(requestHistory).not.toHaveBeenCalled();

    controller.setConnection("disconnected");
    controller.setConnection("connected");
    controller.helperReady(true, snapshot(1));
    expect(requestHistory).toHaveBeenCalledTimes(1);
    await flush();
    vi.setSystemTime(new Date(2026, 11, 20, 0, 0));
    controller.checkDate();
    await vi.advanceTimersByTimeAsync(1_500);
    expect(requestHistory).toHaveBeenCalledTimes(2);
  });

  it("ignores obsolete replies and makes history failures retryable", async () => {
    const { controller, model, requestHistory, retry } = fixture();
    let resolveHistory!: (value: unknown) => void;
    controller.helperReady(true, snapshot(1));
    requestHistory.mockImplementationOnce(() => new Promise((resolve) => { resolveHistory = resolve; }));
    controller.setPage("usage");
    controller.setConnection("disconnected");
    resolveHistory({ stale: true });
    await flush();
    expect(model.setHistory).not.toHaveBeenCalled();
    expect(model.setStatus).toHaveBeenLastCalledWith("offline");

    requestHistory.mockRejectedValueOnce(new Error("timeout"));
    controller.setConnection("connected");
    controller.helperReady(true, snapshot(1));
    await flush();
    expect(model.setStatus).toHaveBeenLastCalledWith("error");
    retry();
    await flush();
    expect(model.setHistory).toHaveBeenLastCalledWith({ days: [] });
  });
});
