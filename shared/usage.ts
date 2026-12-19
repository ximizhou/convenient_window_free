export const usageActions = [
  "window-drag.commit",
  "floating-stash.view",
  "toggle-window-topmost",
  "edge-hide.view",
  "mouse-gesture",
  "shortcut",
  "window-layout.restore",
] as const;

export const usagePeriods = [7, 30, 90] as const;
export const usageRatesStorageKey = "usageEstimateRates";

export type UsageAction = typeof usageActions[number];
export type UsagePeriod = typeof usagePeriods[number];
export type UsageMetric = "count" | "time";
const legacyViews = {
  "floating-stash.view": "toggle-floating-stash",
  "edge-hide.view": "edge-hide.restore",
} as const;
type ViewAction = keyof typeof legacyViews;
type LegacyViewAction = typeof legacyViews[ViewAction];
export type UsageCounts = Record<UsageAction | LegacyViewAction, number>;
export type UsageRates = Record<UsageAction, number | null>;
type UsageStatus = "loading" | "offline" | "unsupported" | "error" | "ready";

interface UsageDay {
  date: string;
  counts: UsageCounts;
}

export interface UsageHistory {
  today: string;
  firstDay: string | null;
  counts: UsageCounts;
  days: UsageDay[];
  firstRecordedAt: number;
  lastRecordedAt: number;
  floatingViewMs: number | null;
}

interface UsageState {
  status: UsageStatus;
  history: UsageHistory | null;
  today: UsageDay | null;
  updatedAt: number | null;
  period: UsagePeriod;
  metric: UsageMetric;
  sort: UsageMetric;
  selected: UsageAction | null;
  rates: UsageRates;
  showEstimate: boolean;
}

export const defaultUsageRates: Readonly<UsageRates> = Object.freeze({
  "window-drag.commit": 1.5,
  "floating-stash.view": 2,
  "toggle-window-topmost": 2,
  "edge-hide.view": 1,
  "mouse-gesture": 1,
  shortcut: null,
  "window-layout.restore": 5,
});

function record(value: unknown): Record<string, unknown> | null {
  return value && typeof value === "object" && !Array.isArray(value)
    ? value as Record<string, unknown>
    : null;
}

function count(value: unknown): number {
  return typeof value === "number" && Number.isSafeInteger(value) && value > 0 ? value : 0;
}

function readCounts(source: Record<string, unknown> | null): UsageCounts {
  return {
    "window-drag.commit": count(source?.["window-drag.commit"]),
    "floating-stash.view": count(source?.["floating-stash.view"]),
    "toggle-floating-stash": count(source?.["toggle-floating-stash"]),
    "toggle-window-topmost": count(source?.["toggle-window-topmost"]),
    "edge-hide.view": count(source?.["edge-hide.view"]),
    "edge-hide.restore": count(source?.["edge-hide.restore"]),
    "mouse-gesture": count(source?.["mouse-gesture"]),
    shortcut: count(source?.shortcut),
    "window-layout.restore": count(source?.["window-layout.restore"]),
  };
}

const noActions = readCounts(null);

export function canEstimateUsageAction(action: UsageAction): boolean {
  return defaultUsageRates[action] !== null;
}

function readRates(value: unknown): UsageRates {
  const source = record(value);
  const rates = { ...defaultUsageRates };
  for (const action of usageActions) {
    if (!canEstimateUsageAction(action)) continue;
    let rate = source?.[action];
    if (rate === undefined && action === "floating-stash.view") {
      // The earlier app saved its 3-second default as an ordinary value.
      // A saved null or 0 opts out. A different valid number is a custom rate.
      const legacyRate = source?.["toggle-floating-stash"];
      if (legacyRate !== 3) rate = legacyRate;
    }
    if (rate === null || rate === 0) rates[action] = null;
    if (typeof rate === "number" && Number.isFinite(rate) && rate >= 0.1 && rate <= 60) {
      rates[action] = Math.round(rate * 10) / 10;
    }
  }
  return rates;
}

function isoDate(value: unknown): value is string {
  if (typeof value !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(value)) return false;
  const date = new Date(value);
  return Number.isFinite(date.valueOf()) && date.toISOString().slice(0, 10) === value;
}

function localDate(timestamp: number): string | null {
  const date = new Date(timestamp);
  if (!timestamp || !Number.isFinite(date.valueOf())) return null;
  const year = String(date.getFullYear()).padStart(4, "0");
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return year + "-" + month + "-" + day;
}

export function shiftUsageDate(date: string, days: number): string {
  const shifted = new Date(date);
  shifted.setUTCDate(shifted.getUTCDate() + days);
  return shifted.toISOString().slice(0, 10);
}

export function legacyUsageCount(counts: UsageCounts, action: UsageAction): number {
  if (action === "floating-stash.view" || action === "edge-hide.view") return counts[legacyViews[action]];
  return 0;
}

export function usageCount(counts: UsageCounts, selected: UsageAction | null = null): number {
  return selected
    ? counts[selected] + legacyUsageCount(counts, selected)
    : usageActions.reduce((total, action) => total + counts[action] + legacyUsageCount(counts, action), 0);
}

export function usageSavings(counts: UsageCounts, rates: UsageRates, selected: UsageAction | null = null) {
  let covered = 0;
  let seconds = 0;
  for (const action of selected ? [selected] : usageActions) {
    const rate = rates[action];
    if (rate && canEstimateUsageAction(action)) {
      covered += counts[action];
      seconds += counts[action] * rate;
    }
  }
  return { covered, seconds: covered ? seconds : null };
}

function readHistory(value: unknown): UsageHistory | null {
  const data = record(value);
  const allTime = record(data?.byAction);
  if (!data || !allTime || !isoDate(data.today) || !Array.isArray(data.days)) return null;

  const today = data.today;
  const earliestRetained = shiftUsageDate(today, -179);
  const byDate = new Map<string, UsageDay>();
  for (const entry of data.days) {
    const day = record(entry);
    const counts = record(day?.byAction);
    if (day && counts && isoDate(day.date) && day.date >= earliestRetained && day.date <= today) {
      byDate.set(day.date, { date: day.date, counts: readCounts(counts) });
    }
  }
  const days = Array.from(byDate.values()).sort((a, b) => a.date.localeCompare(b.date));
  const firstRecordedAt = count(data.firstRecordedAt);
  const firstFromTimestamp = localDate(firstRecordedAt);
  const firstFromHistory = days[0]?.date;
  const firstDay = firstFromTimestamp && firstFromTimestamp <= today
    ? firstFromHistory && firstFromHistory < firstFromTimestamp ? firstFromHistory : firstFromTimestamp
    : firstFromHistory ?? null;

  return {
    today,
    counts: readCounts(allTime),
    days,
    firstDay,
    firstRecordedAt,
    lastRecordedAt: count(data.lastRecordedAt),
    floatingViewMs: typeof data.floatingViewMs === "number" && Number.isSafeInteger(data.floatingViewMs) && data.floatingViewMs >= 0
      ? data.floatingViewMs
      : null,
  };
}

export function usageTrend(history: UsageHistory, period: UsagePeriod, rates: UsageRates, selected: UsageAction | null, metric: UsageMetric) {
  const byDate = new Map(history.days.map(day => [day.date, day.counts]));
  const asTime = metric === "time";
  const series = Array.from({ length: 2 * period }, (_, index) => {
    const date = shiftUsageDate(history.today, index + 1 - 2 * period);
    if (!history.firstDay || date < history.firstDay) return { date, value: null };
    const counts = byDate.get(date) ?? noActions;
    return {
      date,
      value: asTime ? usageSavings(counts, rates, selected).seconds ?? 0 : usageCount(counts, selected),
    };
  });

  return { previous: series.slice(0, period), current: series.slice(period) };
}

export function canPlotUsageTime(rates: UsageRates, action: UsageAction | null): boolean {
  return action ? canEstimateUsageAction(action) && Boolean(rates[action])
    : usageActions.some(key => canEstimateUsageAction(key) && rates[key]);
}

export function createUsageModel() {
  const subscribers = new Set<(state: UsageState) => void>();
  let retry = () => {};
  let rateSaver = (_rates: UsageRates) => {};
  let state: UsageState = {
    status: "loading",
    history: null,
    today: null,
    updatedAt: null,
    period: 7,
    metric: "count",
    sort: "count",
    selected: null,
    rates: { ...defaultUsageRates },
    showEstimate: false,
  };

  function update(change: Partial<UsageState>) {
    state = { ...state, ...change };
    const next = state;
    for (const subscriber of subscribers) subscriber(next);
  }

  return {
    subscribe(run: (value: UsageState) => void) {
      subscribers.add(run);
      run(state);
      return () => { subscribers.delete(run); };
    },
    setHistory(value: unknown) {
      const history = readHistory(value);
      if (!history) {
        update({ status: "error" });
        return;
      }
      const today = history.days.find(day => day.date === history.today) ?? { date: history.today, counts: noActions };
      update({
        history,
        today: state.today && state.today.date > today.date ? state.today : today,
        status: "ready",
        updatedAt: Date.now(),
      });
    },
    setToday(value: unknown) {
      const data = record(value);
      const counts = record(data?.todayByAction);
      if (data && counts && isoDate(data.today) && (!state.today || state.today.date <= data.today)) {
        update({ today: { date: data.today, counts: readCounts(counts) } });
      }
    },
    setStatus(status: Exclude<UsageStatus, "ready">) {
      if (status !== state.status) update({ status });
    },
    setRetry(callback: () => void) { retry = callback; },
    retry() { retry(); },
    setPeriod(period: UsagePeriod) { update({ period }); },
    setMetric(metric: UsageMetric) { update({ metric }); },
    setSort(sort: UsageMetric) { update({ sort }); },
    clearFilter() { update({ selected: null }); },
    toggleAction(action: UsageAction) {
      const selected = state.selected === action ? null : action;
      update({
        selected,
        metric: state.sort === "time" && canPlotUsageTime(state.rates, selected) ? "time" : "count",
      });
    },
    setEstimateOpen(showEstimate: boolean) { update({ showEstimate }); },
    setRateSaver(callback: (rates: UsageRates) => void) { rateSaver = callback; },
    loadRates(value: unknown) {
      const nextRates = readRates(value);
      update({ rates: nextRates, metric: canPlotUsageTime(nextRates, state.selected) ? state.metric : "count" });
    },
    setRates(rates: UsageRates) {
      const nextRates = readRates(rates);
      update({ rates: nextRates, metric: canPlotUsageTime(nextRates, state.selected) ? state.metric : "count" });
      rateSaver(nextRates);
    },
  };
}

export type UsageModel = ReturnType<typeof createUsageModel>;
