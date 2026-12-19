use crate::ipc::messages::{timestamp_ms, HelperMessage};
use crate::{logging, paths, storage};
use anyhow::{Context, Result};
use chrono::{Days, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::broadcast;

const USAGE_SCHEMA_VERSION: u32 = 1;
const RETAIN_DAYS: usize = 400;
const HISTORY_DAYS: u64 = 180;
const FLUSH_INTERVAL: Duration = Duration::from_secs(12);
const VIEW_STATUS_INTERVAL: Duration = Duration::from_secs(1);

// Publish only the fixed categories used by the statistics page.
const HISTORY_ACTIONS: [&str; 9] = [
    "window-drag.commit",
    "edge-hide.restore",
    "toggle-window-topmost",
    "toggle-floating-stash",
    "shortcut",
    "floating-stash.view",
    "edge-hide.view",
    "mouse-gesture",
    "window-layout.restore",
];

#[derive(Clone, Copy)]
pub(crate) enum CompletedAction {
    MouseGesture,
    WindowLayoutRestore,
}

#[derive(Clone, Copy)]
pub(crate) enum WindowView {
    FloatingStash,
    EdgeHide,
}

impl WindowView {
    fn action(self) -> &'static str {
        match self {
            Self::FloatingStash => "floating-stash.view",
            Self::EdgeHide => "edge-hide.view",
        }
    }
}

#[derive(Clone)]
pub struct UsageTracker {
    inner: Arc<Mutex<UsageInner>>,
    event_tx: broadcast::Sender<HelperMessage>,
}

struct UsageInner {
    stats: UsageStats,
    path: PathBuf,
    dirty: bool,
    pending_view_status: bool,
    floating_view_remainder: Duration,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct UsageStats {
    schema_version: u32,
    total_actions: u64,
    first_recorded_at: u64,
    last_recorded_at: u64,
    by_action: BTreeMap<String, u64>,
    days: Vec<UsageDay>,
    #[serde(default)]
    floating_view_ms: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct UsageDay {
    date: String,
    actions: u64,
    by_action: BTreeMap<String, u64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageSnapshot {
    pub today: String,
    pub today_actions: u64,
    pub total_actions: u64,
    pub first_recorded_at: u64,
    pub last_recorded_at: u64,
    pub today_by_action: BTreeMap<String, u64>,
    pub floating_view_ms: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UsageHistory {
    today: String,
    first_recorded_at: u64,
    last_recorded_at: u64,
    total_actions: u64,
    by_action: BTreeMap<String, u64>,
    days: Vec<UsageDay>,
    floating_view_ms: u64,
}

impl Default for UsageStats {
    fn default() -> Self {
        Self {
            schema_version: USAGE_SCHEMA_VERSION,
            total_actions: 0,
            first_recorded_at: 0,
            last_recorded_at: 0,
            by_action: BTreeMap::new(),
            days: Vec::new(),
            floating_view_ms: 0,
        }
    }
}

impl UsageStats {
    fn normalized(mut self) -> Self {
        self.schema_version = USAGE_SCHEMA_VERSION;
        self.days.sort_by(|left, right| left.date.cmp(&right.date));
        if self.days.len() > RETAIN_DAYS {
            self.days.drain(0..self.days.len() - RETAIN_DAYS);
        }
        self
    }

    #[cfg(test)]
    fn record(&mut self, date: &str, action: &str, now_ms: u64) {
        self.record_count(date, action, now_ms, 1);
    }

    fn record_count(&mut self, date: &str, action: &str, now_ms: u64, count: u64) {
        let action = normalize_action_key(action);
        self.total_actions = self.total_actions.saturating_add(count);
        let total = self.by_action.entry(action.clone()).or_default();
        *total = total.saturating_add(count);
        if self.first_recorded_at == 0 {
            self.first_recorded_at = now_ms;
        }
        self.last_recorded_at = now_ms;

        let day = match self
            .days
            .binary_search_by(|day| day.date.as_str().cmp(date))
        {
            Ok(index) => &mut self.days[index],
            Err(index) => {
                self.days.insert(
                    index,
                    UsageDay {
                        date: date.to_string(),
                        actions: 0,
                        by_action: BTreeMap::new(),
                    },
                );
                &mut self.days[index]
            }
        };
        day.actions = day.actions.saturating_add(count);
        let daily_total = day.by_action.entry(action).or_default();
        *daily_total = daily_total.saturating_add(count);

        if self.days.len() > RETAIN_DAYS {
            self.days.drain(0..self.days.len() - RETAIN_DAYS);
        }
    }

    fn snapshot(&self, today: &str) -> UsageSnapshot {
        let day = self.days.iter().find(|day| day.date == today);
        let mut today_by_action = day.map(|day| day.by_action.clone()).unwrap_or_default();
        let removed_today = ["show-desktop", "lock-screen"]
            .into_iter()
            .map(|action| today_by_action.remove(action).unwrap_or_default())
            .fold(0_u64, u64::saturating_add);
        let removed_total = ["show-desktop", "lock-screen"]
            .into_iter()
            .map(|action| self.by_action.get(action).copied().unwrap_or_default())
            .fold(0_u64, u64::saturating_add);
        UsageSnapshot {
            today: today.to_string(),
            today_actions: day.map_or(0, |day| day.actions.saturating_sub(removed_today)),
            total_actions: self.total_actions.saturating_sub(removed_total),
            first_recorded_at: self.first_recorded_at,
            last_recorded_at: self.last_recorded_at,
            today_by_action,
            floating_view_ms: self.floating_view_ms,
        }
    }

    fn history(&self, today: NaiveDate) -> UsageHistory {
        let start = today
            .checked_sub_days(Days::new(HISTORY_DAYS - 1))
            .unwrap_or(NaiveDate::MIN);
        let mut daily_counts = BTreeMap::<NaiveDate, BTreeMap<String, u64>>::new();
        for day in &self.days {
            let Ok(date) = NaiveDate::parse_from_str(&day.date, "%Y-%m-%d") else {
                continue;
            };
            if (start..=today).contains(&date) {
                for (action, count) in history_counts(&day.by_action) {
                    let total = daily_counts
                        .entry(date)
                        .or_default()
                        .entry(action)
                        .or_default();
                    *total = total.saturating_add(count);
                }
            }
        }
        let days = daily_counts
            .into_iter()
            .map(|(date, by_action)| UsageDay {
                date: date.to_string(),
                actions: total_count(&by_action),
                by_action,
            })
            .collect();
        let by_action = history_counts(&self.by_action);
        UsageHistory {
            today: today.to_string(),
            first_recorded_at: self.first_recorded_at,
            last_recorded_at: self.last_recorded_at,
            total_actions: total_count(&by_action),
            by_action,
            days,
            floating_view_ms: self.floating_view_ms,
        }
    }
}

fn history_counts(counts: &BTreeMap<String, u64>) -> BTreeMap<String, u64> {
    HISTORY_ACTIONS
        .iter()
        .filter_map(|&action| match counts.get(action) {
            Some(&count) if count > 0 => Some((action.to_owned(), count)),
            _ => None,
        })
        .collect()
}

fn total_count(counts: &BTreeMap<String, u64>) -> u64 {
    counts.values().copied().fold(0, u64::saturating_add)
}

impl UsageTracker {
    pub fn load(event_tx: broadcast::Sender<HelperMessage>) -> Result<Self> {
        let path =
            paths::data_file("usage-stats.json").context("helper data directory is unavailable")?;
        let stats = match storage::read_json_with_backup::<UsageStats>(&path) {
            Ok(Some((stats, recovered))) => {
                if recovered {
                    logging::write_line("usage: recovered statistics from backup");
                }
                stats.normalized()
            }
            Ok(None) => UsageStats::default(),
            Err(error) => {
                logging::write_line(format!("usage: could not load statistics: {error:#}"));
                UsageStats::default()
            }
        };
        Ok(Self {
            inner: Arc::new(Mutex::new(UsageInner {
                stats,
                path,
                dirty: false,
                pending_view_status: false,
                floating_view_remainder: Duration::ZERO,
            })),
            event_tx,
        })
    }

    pub fn snapshot(&self) -> UsageSnapshot {
        let today = local_date();
        self.inner
            .lock()
            .map(|inner| inner.stats.snapshot(&today))
            .unwrap_or_else(|_| UsageStats::default().snapshot(&today))
    }

    pub fn message(&self) -> HelperMessage {
        HelperMessage::new("usage.status", json!(self.snapshot()))
    }

    pub fn history_message(&self, request_id: &str) -> HelperMessage {
        let today = Local::now().date_naive();
        let history = self
            .inner
            .lock()
            .map(|inner| inner.stats.history(today))
            .unwrap_or_else(|_| UsageStats::default().history(today));
        let mut data = json!(history);
        data["requestId"] = json!(request_id);
        HelperMessage::new("usage.history", data)
    }

    pub async fn run(
        &self,
        mut event_rx: broadcast::Receiver<HelperMessage>,
        mut shutdown_rx: broadcast::Receiver<()>,
    ) -> Result<()> {
        let mut flush_interval = tokio::time::interval(FLUSH_INTERVAL);
        flush_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut view_status_interval = tokio::time::interval(VIEW_STATUS_INTERVAL);
        view_status_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut pending_write = None;
        loop {
            tokio::select! {
                event = event_rx.recv() => {
                    match event {
                        Ok(message) => self.record_action_event(&message),
                        Err(broadcast::error::RecvError::Lagged(skipped)) => {
                            logging::write_line(format!("usage: event stream lagged by {skipped}"));
                        }
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
                _ = flush_interval.tick(), if pending_write.is_none() => {
                    pending_write = self.start_write()?;
                }
                _ = view_status_interval.tick() => self.publish_view_status(),
                result = async { pending_write.as_mut().unwrap().await }, if pending_write.is_some() => {
                    pending_write = None;
                    self.report_periodic_write(result);
                }
                _ = shutdown_rx.recv() => break,
            }
        }
        // Main stops the action producers before requesting a final save.
        loop {
            match event_rx.try_recv() {
                Ok(message) => self.record_action_event(&message),
                Err(broadcast::error::TryRecvError::Lagged(skipped)) => {
                    logging::write_line(format!("usage: event stream lagged by {skipped}"));
                }
                Err(_) => break,
            }
        }
        if let Some(write) = pending_write {
            self.report_periodic_write(write.await);
        }
        if let Some(write) = self.start_write()? {
            write.await.context("usage final write task")??;
        }
        Ok(())
    }

    fn report_periodic_write(
        &self,
        result: std::result::Result<Result<()>, tokio::task::JoinError>,
    ) {
        if let Err(error) = result.context("usage write task").and_then(|result| result) {
            if let Ok(mut inner) = self.inner.lock() {
                inner.dirty = true;
            }
            logging::write_line(format!("usage: save failed: {error:#}"));
        }
    }

    fn record_action_event(&self, message: &HelperMessage) {
        if message.kind != "action.triggered" {
            return;
        }
        if message
            .data
            .get("source")
            .and_then(|source| source.as_str())
            .is_some_and(|source| source.starts_with("gesture/"))
        {
            return;
        }
        let action = normalize_action_key(action_key(message));
        if matches!(
            action.as_str(),
            "toggle-floating-stash"
                | "edge-hide.restore"
                | "edge-hide.collapse"
                | "floating-stash.view"
                | "edge-hide.view"
                | "show-desktop"
                | "lock-screen"
                | "mouse-gesture"
                | "window-layout.restore"
        ) {
            return;
        }
        self.record_completed_actions(&action, 1);
    }

    pub(crate) fn record_completion(&self, action: CompletedAction, count: u64) {
        let key = match action {
            CompletedAction::MouseGesture => "mouse-gesture",
            CompletedAction::WindowLayoutRestore => "window-layout.restore",
        };
        self.record_completed_actions(key, count);
    }

    fn record_completed_actions(&self, action: &str, count: u64) {
        if count == 0 {
            return;
        }
        let today = local_date();
        let now_ms = timestamp_ms();
        let snapshot = match self.inner.lock() {
            Ok(mut inner) => {
                inner.stats.record_count(&today, action, now_ms, count);
                inner.dirty = true;
                inner.stats.snapshot(&today)
            }
            Err(_) => return,
        };
        let _ = self
            .event_tx
            .send(HelperMessage::new("usage.status", json!(snapshot)));
    }

    pub(crate) fn record_window_view(&self, view: WindowView, count: u64, duration: Duration) {
        if count == 0 && duration.is_zero() {
            return;
        }
        let today = local_date();
        let now_ms = timestamp_ms();
        let snapshot = {
            let Ok(mut inner) = self.inner.lock() else {
                return;
            };
            if count > 0 {
                inner
                    .stats
                    .record_count(&today, view.action(), now_ms, count);
            }
            if matches!(view, WindowView::FloatingStash) && !duration.is_zero() {
                let duration = inner.floating_view_remainder + duration;
                let millis = u64::try_from(duration.as_millis()).unwrap_or(u64::MAX);
                inner.floating_view_remainder = duration - Duration::from_millis(millis);
                inner.stats.floating_view_ms = inner.stats.floating_view_ms.saturating_add(millis);
            }
            inner.dirty = true;
            inner.pending_view_status = count == 0;
            (count > 0).then(|| inner.stats.snapshot(&today))
        };
        if let Some(snapshot) = snapshot {
            let _ = self
                .event_tx
                .send(HelperMessage::new("usage.status", json!(snapshot)));
        }
    }

    fn publish_view_status(&self) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        if !std::mem::take(&mut inner.pending_view_status) {
            return;
        }
        let snapshot = inner.stats.snapshot(&local_date());
        drop(inner);
        let _ = self
            .event_tx
            .send(HelperMessage::new("usage.status", json!(snapshot)));
    }

    fn start_write(&self) -> Result<Option<tokio::task::JoinHandle<Result<()>>>> {
        let (path, stats) = {
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| anyhow::anyhow!("usage lock is poisoned"))?;
            if !inner.dirty {
                return Ok(None);
            }
            inner.dirty = false;
            (inner.path.clone(), inner.stats.clone())
        };

        Ok(Some(tokio::task::spawn_blocking(move || {
            storage::write_json_with_backup(&path, &stats)
                .with_context(|| format!("write {}", path.display()))
        })))
    }
}

fn local_date() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

fn action_key(message: &HelperMessage) -> &str {
    message
        .data
        .get("kind")
        .and_then(|value| value.as_str())
        .or_else(|| message.data.get("source").and_then(|value| value.as_str()))
        .unwrap_or("unknown")
}

fn normalize_action_key(value: &str) -> String {
    let normalized = value.trim().to_ascii_lowercase();
    if normalized.is_empty() || normalized.len() > 64 {
        "unknown".to_string()
    } else {
        normalized
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn shutdown_drains_queued_actions_and_waits_for_the_final_write() {
        let directory =
            std::env::temp_dir().join(format!("magic-corners-usage-{}", uuid::Uuid::new_v4()));
        let path = directory.join("usage-stats.json");
        let (event_tx, event_rx) = broadcast::channel(8);
        let (shutdown_tx, shutdown_rx) = broadcast::channel(1);
        let tracker = UsageTracker {
            inner: Arc::new(Mutex::new(UsageInner {
                stats: UsageStats::default(),
                path: path.clone(),
                dirty: false,
                pending_view_status: false,
                floating_view_remainder: Duration::ZERO,
            })),
            event_tx: event_tx.clone(),
        };
        for source in ["window-drag.commit", "shortcut"] {
            event_tx
                .send(HelperMessage::new(
                    "action.triggered",
                    json!({ "source": source }),
                ))
                .unwrap();
        }
        shutdown_tx.send(()).unwrap();

        tracker.run(event_rx, shutdown_rx).await.unwrap();

        let stats = storage::read_json_with_backup::<UsageStats>(&path)
            .unwrap()
            .unwrap()
            .0;
        assert_eq!(stats.total_actions, 2);
        assert_eq!(stats.by_action.get("window-drag.commit"), Some(&1));
        assert_eq!(stats.by_action.get("shortcut"), Some(&1));
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn records_daily_totals_and_action_breakdown() {
        let mut stats = UsageStats::default();
        stats.record("2026-07-14", "shortcut", 100);
        stats.record("2026-07-14", "shortcut", 200);
        stats.record("2026-07-14", "edge-hide.collapse", 300);

        let snapshot = stats.snapshot("2026-07-14");
        assert_eq!(snapshot.today_actions, 3);
        assert_eq!(snapshot.total_actions, 3);
        assert_eq!(snapshot.today_by_action.get("shortcut"), Some(&2));
        assert_eq!(snapshot.first_recorded_at, 100);
        assert_eq!(snapshot.last_recorded_at, 300);
    }

    #[test]
    fn new_day_resets_today_without_resetting_lifetime_total() {
        let mut stats = UsageStats::default();
        stats.record("2026-07-14", "shortcut", 100);
        stats.record("2026-07-15", "shortcut", 200);

        let snapshot = stats.snapshot("2026-07-15");
        assert_eq!(snapshot.today_actions, 1);
        assert_eq!(snapshot.total_actions, 2);
    }

    #[test]
    fn history_is_bounded_but_lifetime_total_is_preserved() {
        let mut stats = UsageStats::default();
        let today = NaiveDate::from_ymd_opt(2026, 7, 15).unwrap();
        let recorded_days = (RETAIN_DAYS + 5) as u64;
        for offset in (0..recorded_days).rev() {
            let date = today - Days::new(offset);
            stats.record(&date.to_string(), "shortcut", recorded_days - offset);
        }

        assert_eq!(stats.days.len(), RETAIN_DAYS);
        let history = stats.history(today);
        assert_eq!(history.days.len(), HISTORY_DAYS as usize);
        assert_eq!(history.days[0].date, "2026-01-17");
        assert_eq!(history.days.last().unwrap().date, "2026-07-15");
        assert_eq!(history.total_actions, recorded_days);
        assert_eq!(history.by_action["shortcut"], recorded_days);
        assert_eq!(history.first_recorded_at, 1);
        assert_eq!(history.last_recorded_at, recorded_days);
    }

    #[test]
    fn history_skips_gaps_old_and_future_days_across_calendar_boundaries() {
        let mut stats = UsageStats::default();
        for (date, action) in [
            ("2023-12-30", "shortcut"),
            ("2024-02-29", "toggle-floating-stash"),
            ("2024-06-27", "toggle-window-topmost"),
            ("2024-06-28", "shortcut"),
            ("bad-date", "shortcut"),
        ] {
            stats.record(date, action, 1);
        }

        let history = stats.history(NaiveDate::from_ymd_opt(2024, 6, 27).unwrap());
        assert_eq!(
            history
                .days
                .iter()
                .map(|day| day.date.as_str())
                .collect::<Vec<_>>(),
            ["2024-02-29", "2024-06-27"]
        );
        assert_eq!(history.total_actions, 5);
        assert_eq!(history.today, "2024-06-27");
    }

    #[test]
    fn history_projects_only_supported_actions_from_existing_statistics() {
        // Include a legacy aggregate whose raw count includes cancelled and delegated actions.
        let stats: UsageStats = serde_json::from_value(json!({
            "schemaVersion": 1,
            "totalActions": 18,
            "firstRecordedAt": 100,
            "lastRecordedAt": 200,
            "byAction": {
                "window-drag.commit": 3,
                "window-drag.cancel": 4,
                "edge-hide.collapse": 2,
                "host-action": 1,
                "open-command": 2,
                "volume-adjust": 3,
                "unknown": 1,
                "private-command --arg": 2,
                "shortcut": 0
            },
            "days": [
                {
                    "date": "2026-07-14",
                    "actions": 5,
                    "byAction": {"window-drag.cancel": 4, "host-action": 1}
                },
                {
                    "date": "2026-07-15",
                    "actions": 13,
                    "byAction": {"window-drag.commit": 3, "private-command --arg": 2}
                },
                {
                    "date": "private-text",
                    "actions": 1,
                    "byAction": {"shortcut": 1}
                }
            ]
        }))
        .unwrap();
        let expected = json!({
            "today": "2026-07-15",
            "firstRecordedAt": 100,
            "lastRecordedAt": 200,
            "totalActions": 3,
            "floatingViewMs": 0,
            "byAction": {"window-drag.commit": 3},
            "days": [{"date": "2026-07-15", "actions": 3, "byAction": {"window-drag.commit": 3}}]
        });

        let snapshot = stats.snapshot("2026-07-15");
        assert_eq!(snapshot.total_actions, 18);
        assert_eq!(snapshot.today_actions, 13);
        assert_eq!(
            json!(stats.history(NaiveDate::from_ymd_opt(2026, 7, 15).unwrap())),
            expected
        );
    }

    #[test]
    fn history_message_correlates_empty_results_with_the_request() {
        let (event_tx, _) = broadcast::channel(1);
        let tracker = UsageTracker {
            inner: Arc::new(Mutex::new(UsageInner {
                stats: UsageStats::default(),
                path: PathBuf::new(),
                dirty: false,
                pending_view_status: false,
                floating_view_remainder: Duration::ZERO,
            })),
            event_tx,
        };
        let response = tracker.history_message("usage-request");

        assert_eq!(response.kind, "usage.history");
        assert_eq!(response.data["requestId"], "usage-request");
        assert_eq!(response.data["totalActions"], 0);
        assert_eq!(response.data["firstRecordedAt"], 0);
        assert_eq!(response.data["lastRecordedAt"], 0);
        assert_eq!(response.data["byAction"], json!({}));
        assert_eq!(response.data["days"], json!([]));
    }

    #[test]
    fn completed_gestures_and_layouts_replace_neither_legacy_counts_nor_other_actions() {
        let (event_tx, _) = broadcast::channel(8);
        let mut stats = UsageStats::default();
        let today = local_date();
        stats.record(&today, "show-desktop", 1);
        stats.record(&today, "lock-screen", 2);
        let tracker = UsageTracker {
            inner: Arc::new(Mutex::new(UsageInner {
                stats,
                path: PathBuf::new(),
                dirty: false,
                pending_view_status: false,
                floating_view_remainder: Duration::ZERO,
            })),
            event_tx,
        };
        for (source, kind) in [
            ("gesture/private-label", "toggle-window-topmost"),
            ("hotzone/test", "show-desktop"),
            ("hotzone/test", "lock-screen"),
            ("hotzone/test", "shortcut"),
        ] {
            tracker.record_action_event(&HelperMessage::new(
                "action.triggered",
                json!({ "source": source, "kind": kind }),
            ));
        }
        tracker.record_completion(CompletedAction::MouseGesture, 1);
        tracker.record_completion(CompletedAction::WindowLayoutRestore, 1);
        tracker.record_completion(CompletedAction::WindowLayoutRestore, 0);
        let expected = json!({"mouse-gesture": 1, "window-layout.restore": 1, "shortcut": 1});
        let history = tracker.history_message("request").data;
        assert_eq!(history["totalActions"], 3);
        assert_eq!(history["byAction"], expected);
        assert_eq!(history["days"][0]["byAction"], expected);
        assert_eq!(tracker.message().data["todayByAction"], expected);
        assert_eq!(tracker.message().data["totalActions"], 3);
        let raw = &tracker.inner.lock().unwrap().stats.by_action;
        assert_eq!(raw["show-desktop"], 1);
        assert_eq!(raw["lock-screen"], 1);
    }

    #[tokio::test]
    async fn verified_views_keep_legacy_counts_and_save_duration_without_duplicate_counts() {
        let directory =
            std::env::temp_dir().join(format!("magic-corners-views-{}", uuid::Uuid::new_v4()));
        let path = directory.join("usage-stats.json");
        let (event_tx, mut events) = broadcast::channel(8);
        let mut stats = UsageStats::default();
        let today = local_date();
        stats.record(&today, "toggle-floating-stash", 1);
        stats.record(&today, "edge-hide.restore", 2);
        let tracker = UsageTracker {
            inner: Arc::new(Mutex::new(UsageInner {
                stats,
                path: path.clone(),
                dirty: false,
                pending_view_status: false,
                floating_view_remainder: Duration::ZERO,
            })),
            event_tx,
        };
        for source in [
            "toggle-floating-stash",
            "edge-hide.restore",
            "edge-hide.collapse",
        ] {
            tracker.record_action_event(&HelperMessage::new(
                "action.triggered",
                json!({"source": source}),
            ));
        }
        assert!(events.try_recv().is_err());
        tracker.record_window_view(WindowView::FloatingStash, 1, Duration::from_millis(500));
        tracker.record_window_view(WindowView::EdgeHide, 1, Duration::ZERO);
        assert_eq!(events.try_recv().unwrap().data["floatingViewMs"], 500);
        assert_eq!(events.try_recv().unwrap().data["floatingViewMs"], 500);
        for _ in 0..2 {
            tracker.record_window_view(WindowView::FloatingStash, 0, Duration::from_micros(750));
        }
        assert!(events.try_recv().is_err());
        tracker.publish_view_status();
        assert_eq!(events.try_recv().unwrap().data["floatingViewMs"], 501);
        tracker.publish_view_status();
        assert!(events.try_recv().is_err());
        assert_eq!(tracker.message().data["todayByAction"]["edge-hide.view"], 1);
        tracker
            .start_write()
            .unwrap()
            .unwrap()
            .await
            .unwrap()
            .unwrap();
        let saved = storage::read_json_with_backup::<UsageStats>(&path)
            .unwrap()
            .unwrap()
            .0;
        let history = saved.history(Local::now().date_naive());
        assert_eq!(history.total_actions, 4);
        assert_eq!(history.by_action["toggle-floating-stash"], 1);
        assert_eq!(history.by_action["edge-hide.restore"], 1);
        assert_eq!(history.by_action["floating-stash.view"], 1);
        assert_eq!(history.by_action["edge-hide.view"], 1);
        assert_eq!(history.floating_view_ms, 501);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(directory).unwrap();
    }
}
