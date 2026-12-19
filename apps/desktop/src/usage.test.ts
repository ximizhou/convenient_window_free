import { describe, expect, it, vi } from "vitest";
import {
  createUsageModel, defaultUsageRates, shiftUsageDate,
  usageCount, usageSavings, usageTrend,
  type UsageModel,
} from "../../../shared/usage";

function stateOf(model: UsageModel) {
  let state!: Parameters<Parameters<typeof model.subscribe>[0]>[0];
  const unsubscribe = model.subscribe(value => { state = value; });
  unsubscribe();
  return state;
}

const today = "2026-12-19";

function history(): {
  today: string;
  firstRecordedAt: number;
  lastRecordedAt: number;
  totalActions: number;
  byAction: Record<string, number>;
  days: Array<{ date: string; actions: number; byAction: Record<string, number> }>;
} {
  return {
    today,
    firstRecordedAt: new Date(2026, 11, 16, 12).valueOf(),
    lastRecordedAt: new Date(2026, 11, 19, 12).valueOf(),
    totalActions: 227,
    byAction: {
      "window-drag.commit": 100,
      "toggle-floating-stash": 2,
      "edge-hide.restore": 5,
      shortcut: 3,
      "window-drag.cancel": 90,
      "edge-hide.cleanup": 12,
      "host-action": 10,
      unknown: 5,
    },
    days: [
      { date: "2026-12-16", actions: 3, byAction: { "window-drag.commit": 1, "window-drag.cancel": 2 } },
      { date: today, actions: 5, byAction: { "window-drag.commit": 2, "toggle-floating-stash": 1, "edge-hide.restore": 1, shortcut: 1 } },
    ],
  };
}

describe("usage statistics", () => {
  it("uses filtered all-time counts and excludes count-only actions from estimates", () => {
    const model = createUsageModel();
    model.setHistory(history());
    const state = stateOf(model);
    expect(usageCount(state.history!.counts)).toBe(110);
    expect(usageCount(state.today!.counts)).toBe(5);
    expect(usageSavings(state.history!.counts, state.rates)).toEqual({ seconds: 156, covered: 102 });
    model.setPeriod(90);
    expect(usageCount(stateOf(model).history!.counts)).toBe(110);
    expect(usageSavings(stateOf(model).history!.counts, stateOf(model).rates).seconds).toBe(156);
  });

  it("keeps missing recorded days at zero and earlier dates blank", () => {
    const model = createUsageModel();
    model.setHistory(history());
    const { previous, current } = usageTrend(stateOf(model).history!, 7, { ...defaultUsageRates }, null, "count");
    expect(previous.every(day => day.value === null)).toBe(true);
    expect(current.map(day => day.value)).toEqual([null, null, null, 1, 0, 0, 5]);
    expect(current.map(day => day.date)).toEqual([
      "2026-12-13", "2026-12-14", "2026-12-15", "2026-12-16", "2026-12-17", "2026-12-18", today,
    ]);
  });

  it("aligns the comparison against the immediately preceding calendar period", () => {
    const model = createUsageModel();
    const payload = history();
    payload.firstRecordedAt = new Date(2026, 5, 20, 12).valueOf();
    payload.days.push({ date: "2026-06-23", actions: 1, byAction: { "window-drag.commit": 1 } });
    model.setHistory(payload);
    const trend = usageTrend(stateOf(model).history!, 90, { ...defaultUsageRates }, "window-drag.commit", "time");
    expect(trend.previous[0]).toEqual({ date: "2026-06-23", value: 1.5 });
    expect(trend.previous[89].date).toBe(shiftUsageDate(trend.current[0].date, -1));
    expect(trend.current[89]).toEqual({ date: today, value: 3 });
    expect(shiftUsageDate("2024-03-01", -1)).toBe("2024-02-29");
  });

  it("keeps the last successful history when the assistant goes offline", () => {
    const model = createUsageModel();
    const retry = vi.fn();
    model.setRetry(retry);
    model.setHistory(history());
    const prior = stateOf(model);
    model.setStatus("offline");
    expect(stateOf(model)).toMatchObject({ status: "offline", history: prior.history, updatedAt: prior.updatedAt });
    model.retry();
    expect(retry).toHaveBeenCalledOnce();
    model.setHistory({ today, todayActions: 55, todayByAction: {} });
    expect(stateOf(model)).toMatchObject({ status: "error", history: prior.history });
  });

  it("can expose trustworthy today-only data with an older assistant", () => {
    const model = createUsageModel();
    model.setToday({ today, todayActions: 4, todayByAction: { shortcut: 1, "window-drag.cancel": 3 } });
    model.setStatus("unsupported");
    const state = stateOf(model);
    expect(state.history).toBeNull();
    expect(usageCount(state.today!.counts)).toBe(1);
    model.setToday({ today: "2026-12-20", todayByAction: {} });
    model.setHistory(history());
    expect(stateOf(model).today?.date).toBe("2026-12-20");
  });

  it("restores saved rates, preserves explicit exclusions and never estimates count-only actions", () => {
    const model = createUsageModel();
    const save = vi.fn();
    model.setRateSaver(save);
    model.loadRates({ "window-drag.commit": null, "toggle-floating-stash": 1.24, "lock-screen": 80, shortcut: 7 });
    expect(save).not.toHaveBeenCalled();
    expect(stateOf(model).rates).toEqual({
      ...defaultUsageRates, "window-drag.commit": null, "toggle-floating-stash": 1.2,
    });
    model.setSort("time");
    model.toggleAction("edge-hide.restore");
    expect(stateOf(model).metric).toBe("count");
    model.setRates({ ...defaultUsageRates, "show-desktop": 0, "edge-hide.restore": 10 });
    expect(save).toHaveBeenCalledWith({ ...defaultUsageRates, "show-desktop": null });
  });
});
