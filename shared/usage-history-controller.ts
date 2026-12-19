type UsageState = "loading" | "offline" | "unsupported" | "error";
type Connection = "connecting" | "connected" | "disconnected";

interface UsageHistoryTarget {
  setStatus(state: UsageState): void;
  setHistory(data: unknown): void;
  setToday(snapshot: unknown): void;
  setRetry(retry: () => void): void;
}

const REFRESH_INTERVAL = 1_500;
const CHECK_DATE_INTERVAL = 30_000;
const HANDSHAKE_TIMEOUT = 8_000;

function todayKey(now: Date): string {
  return [now.getFullYear(), now.getMonth() + 1, now.getDate()]
    .map((part) => String(part).padStart(2, "0")).join("-");
}

export function createUsageHistoryController(
  target: UsageHistoryTarget,
  requestHistory: () => Promise<unknown>,
  requestToday: () => void,
  setCurrentDay: (day: string) => void,
) {
  let page: "usage" | "power" | null = null;
  let connection: Connection = "disconnected";
  let supported: boolean | null = null;
  let day = "";
  let lastSnapshotKey = "";
  let generation = 0;
  let refreshing = false;
  let dirty = false;
  let historyTimer: ReturnType<typeof setTimeout> | undefined;
  let handshakeTimer: ReturnType<typeof setTimeout> | undefined;
  let dateTimer: ReturnType<typeof setInterval> | undefined;

  function resetRefresh(): void {
    generation += 1;
    refreshing = false;
    dirty = false;
    clearTimeout(historyTimer);
    clearTimeout(handshakeTimer);
    historyTimer = undefined;
    handshakeTimer = undefined;
  }

  function scheduleRefresh(): void {
    if (page !== "usage" || !supported) return;
    dirty = true;
    if (refreshing || historyTimer !== undefined) return;
    historyTimer = setTimeout(() => {
      historyTimer = undefined;
      void refresh();
    }, REFRESH_INTERVAL);
  }

  async function refresh(showLoading = false): Promise<void> {
    if (page !== "usage" || refreshing) return;
    if (connection !== "connected") {
      target.setStatus(connection === "connecting" ? "loading" : "offline");
      return;
    }
    if (supported === false) {
      target.setStatus("unsupported");
      return;
    }
    if (supported === null) {
      target.setStatus("loading");
      clearTimeout(handshakeTimer);
      handshakeTimer = setTimeout(() => target.setStatus("error"), HANDSHAKE_TIMEOUT);
      return;
    }

    clearTimeout(historyTimer);
    historyTimer = undefined;
    dirty = false;
    refreshing = true;
    const requestGeneration = generation;
    if (showLoading) target.setStatus("loading");
    try {
      const history = await requestHistory();
      if (requestGeneration === generation) target.setHistory(history);
    } catch {
      if (requestGeneration === generation) target.setStatus("error");
    } finally {
      if (requestGeneration === generation) {
        refreshing = false;
        if (dirty) scheduleRefresh();
      }
    }
  }

  function checkDate(): void {
    if (page === null) return;
    const currentDay = todayKey(new Date());
    if (currentDay === day) return;
    day = currentDay;
    lastSnapshotKey = "";
    setCurrentDay(day);
    if (connection === "connected") requestToday();
    scheduleRefresh();
  }

  function setPage(next: typeof page): void {
    if (page === next) return;
    resetRefresh();
    clearInterval(dateTimer);
    page = next;
    if (page === null) return;
    const changedDay = day !== todayKey(new Date());
    checkDate();
    dateTimer = setInterval(checkDate, CHECK_DATE_INTERVAL);
    if (page === "usage") void refresh(true);
    else if (!changedDay && connection === "connected") requestToday();
  }

  function setConnection(status: Connection): void {
    connection = status;
    supported = null;
    lastSnapshotKey = "";
    resetRefresh();
    if (page === "usage") void refresh(true);
  }

  function helperReady(hasHistory: boolean, snapshot: unknown): void {
    // The handshake can arrive after the page has already started waiting.
    const alreadyReady = supported !== null;
    if (alreadyReady && supported === hasHistory) {
      updateToday(snapshot);
      return;
    }
    resetRefresh();
    connection = "connected";
    updateToday(snapshot);
    supported = hasHistory;
    if (page === "usage") void refresh(true);
  }

  function updateToday(raw: unknown): void {
    if (!raw || typeof raw !== "object") return;
    const snapshot = raw as Record<string, unknown>;
    const { today, todayActions, totalActions, lastRecordedAt, floatingViewMs } = snapshot;
    if (typeof today !== "string" || (!snapshot.todayByAction || typeof snapshot.todayByAction !== "object")) return;
    // A preview can finish after its view has already been counted.
    const key = JSON.stringify([today, todayActions, totalActions, lastRecordedAt, floatingViewMs]);
    if (key === lastSnapshotKey) return;
    lastSnapshotKey = key;
    target.setToday(raw);
    scheduleRefresh();
  }

  target.setRetry(() => {
    if (page !== "usage") return;
    if (connection === "connected") requestToday();
    void refresh(true);
  });
  return { setPage, setConnection, helperReady, updateToday, checkDate, dispose: () => setPage(null) };
}
