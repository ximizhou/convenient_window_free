use anyhow::{Context, Result};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tokio::sync::{oneshot, Notify};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct RestoreSummary {
    pub restored: usize,
    pub skipped: usize,
}

type Reply = oneshot::Sender<RestoreSummary>;
static RESTORE_REQUESTS: Mutex<Option<Vec<Reply>>> = Mutex::new(None);
static WAKE: OnceLock<Notify> = OnceLock::new();

pub(crate) fn wake() -> &'static Notify {
    WAKE.get_or_init(Notify::new)
}

pub(crate) fn start_session() {
    *RESTORE_REQUESTS.lock().unwrap_or_else(|e| e.into_inner()) = Some(Vec::new());
}

pub(crate) fn stop_session() {
    *RESTORE_REQUESTS.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

pub(crate) async fn restore_all() -> Result<RestoreSummary> {
    let (reply, response) = oneshot::channel();
    {
        let mut queue = RESTORE_REQUESTS.lock().unwrap_or_else(|e| e.into_inner());
        let pending = queue
            .as_mut()
            .context("floating stash engine is not running")?;
        anyhow::ensure!(pending.len() < 8, "too many floating stash requests");
        pending.push(reply);
    }
    wake().notify_one();
    tokio::time::timeout(Duration::from_secs(4), response)
        .await
        .context("floating stash restore timed out")?
        .context("floating stash engine stopped during restore")
}

pub(crate) fn take_restore_requests() -> Vec<Reply> {
    RESTORE_REQUESTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_mut()
        .map(std::mem::take)
        .unwrap_or_default()
        .into_iter()
        .filter(|reply| !reply.is_closed())
        .collect()
}
