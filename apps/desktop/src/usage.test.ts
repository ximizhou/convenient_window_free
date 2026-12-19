import { describe, expect, it, vi } from "vitest";
import {
  createUsageModel, defaultUsageRates, shiftUsageDate,
  legacyUsageCount, usageCount, usageSavings, usageTrend,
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
  floatingViewMs?: number;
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
    expect(usageSavings(state.history!.counts, state.rates)).toEqual({ seconds: 150, covered: 100 });
    expect(state.history!.floatingViewMs).toBeNull();
    model.setPeriod(90);
    expect(usageCount(stateOf(model).history!.counts)).toBe(110);
    expect(usageSavings(stateOf(model).history!.counts, stateOf(model).rates).seconds).toBe(150);
  });

  it("groups legacy and qualifying views for counts and uses only qualifying views for estimates", () => {
    const model = createUsageModel();
    const payload = history();
    payload.floatingViewMs = 303_500;
    payload.byAction["floating-stash.view"] = 4;
    payload.byAction["edge-hide.view"] = 3;
    payload.days[1].byAction["floating-stash.view"] = 2;
    payload.days[1].byAction["edge-hide.view"] = 1;
    model.setHistory(payload);

    const { history: result, rates } = stateOf(model);
    expect(result!.floatingViewMs).toBe(303_500);
    expect(usageCount(result!.counts)).toBe(117);
    expect(usageCount(result!.counts, "floating-stash.view")).toBe(6);
    expect(legacyUsageCount(result!.counts, "floating-stash.view")).toBe(2);
    expect(usageSavings(result!.counts, rates)).toEqual({ seconds: 161, covered: 107 });
    expect(usageSavings(result!.counts, rates, "floating-stash.view")).toEqual({ seconds: 8, covered: 4 });
    expect(usageSavings(result!.counts, rates, "edge-hide.view")).toEqual({ seconds: 3, covered: 3 });
    expect(usageTrend(result!, 7, rates, "floating-stash.view", "count").current.at(-1)?.value).toBe(3);
    expect(usageTrend(result!, 7, rates, "floating-stash.view", "time").current.at(-1)?.value).toBe(4);
    expect(usageTrend(result!, 7, rates, "edge-hide.view", "count").current.at(-1)?.value).toBe(2);
    expect(usageTrend(result!, 7, rates, "edge-hide.view", "time").current.at(-1)?.value).toBe(1);
    expect(usageCount(stateOf(model).today!.counts)).toBe(8);
  });

  it("distinguishes a new assistant with zero view time from a history without the field", () => {
    const model = createUsageModel();
    model.setHistory({ today, byAction: {}, days: [], floatingViewMs: 0 });
    expect(stateOf(model).history!.floatingViewMs).toBe(0);
    expect(usageSavings(stateOf(model).history!.counts, stateOf(model).rates)).toEqual({ seconds: null, covered: 0 });
    model.setHistory({ today, byAction: {}, days: [], floatingViewMs: -50 });
    expect(stateOf(model).history!.floatingViewMs).toBeNull();
  });

  it("counts qualifying gestures and layouts while ignoring legacy show desktop and lock screen", () => {
    const model = createUsageModel();
    const counts = { "mouse-gesture": 3, "window-layout.restore": 2, "show-desktop": 50, "lock-screen": 40 };
    model.setHistory({ today, byAction: counts, days: [{ date: today, byAction: counts }] });
    model.loadRates({ "show-desktop": 12, "lock-screen": null });
    const { history: result, rates, today: snapshot } = stateOf(model);
    expect(usageCount(result!.counts)).toBe(5);
    expect(usageCount(snapshot!.counts)).toBe(5);
    expect(usageSavings(result!.counts, rates)).toEqual({ seconds: 13, covered: 5 });
    expect(usageTrend(result!, 7, rates, "mouse-gesture", "time").current.at(-1)?.value).toBe(3);
    expect(usageTrend(result!, 7, rates, "window-layout.restore", "time").current.at(-1)?.value).toBe(10);
    model.setToday({ today, todayByAction: counts });
    expect(usageCount(stateOf(model).today!.counts)).toBe(5);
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

  it("reads qualifying view keys from the live today-only snapshot", () => {
    const model = createUsageModel();
    model.setToday({ today, todayActions: 7, todayByAction: {
      "floating-stash.view": 2, "edge-hide.view": 3, "edge-hide.restore": 1, "toggle-floating-stash": 1,
    } });
    expect(usageCount(stateOf(model).today!.counts)).toBe(7);
    expect(usageCount(stateOf(model).today!.counts, "edge-hide.view")).toBe(4);
  });

  it("restores saved rates, preserves explicit exclusions and never estimates count-only actions", () => {
    const model = createUsageModel();
    const save = vi.fn();
    model.setRateSaver(save);
    model.loadRates({ "window-drag.commit": null, "toggle-floating-stash": 1.24, "lock-screen": 80, shortcut: 7 });
    expect(save).not.toHaveBeenCalled();
    expect(stateOf(model).rates).toEqual({
      ...defaultUsageRates, "window-drag.commit": null, "floating-stash.view": 1.2,
    });
    model.setSort("time");
    model.toggleAction("shortcut");
    expect(stateOf(model).metric).toBe("count");
    model.setRates({ ...defaultUsageRates, "mouse-gesture": 0, "window-layout.restore": 6, "edge-hide.view": 0, shortcut: 10 });
    expect(save).toHaveBeenCalledWith({ ...defaultUsageRates, "mouse-gesture": null, "window-layout.restore": 6, "edge-hide.view": null });
  });

  it("migrates the former floating default and persists opt-outs and new explicit rates", () => {
    const model = createUsageModel();
    model.loadRates({ "toggle-floating-stash": 3, "edge-hide.restore": null });
    expect(stateOf(model).rates["floating-stash.view"]).toBe(2);
    expect(stateOf(model).rates["edge-hide.view"]).toBe(1);
    model.loadRates({ "toggle-floating-stash": null });
    expect(stateOf(model).rates["floating-stash.view"]).toBeNull();
    model.loadRates({ "toggle-floating-stash": 0 });
    expect(stateOf(model).rates["floating-stash.view"]).toBeNull();
    model.loadRates({ "floating-stash.view": 3, "toggle-floating-stash": null, "edge-hide.view": null });
    expect(stateOf(model).rates["floating-stash.view"]).toBe(3);
    expect(stateOf(model).rates["edge-hide.view"]).toBeNull();
  });
});
