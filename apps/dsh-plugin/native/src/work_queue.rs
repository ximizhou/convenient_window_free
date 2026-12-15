use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, SyncSender},
    Arc,
};
use std::thread::{self, JoinHandle};

// A lane has one worker and bounded admission. Callers use try_send so a full
// network lane never blocks the stdin router or another lane's admission.
pub fn lane<T: Send + 'static>(
    capacity: usize,
    stopped: Arc<AtomicBool>,
    run: impl Fn(T) + Send + 'static,
) -> (SyncSender<T>, JoinHandle<()>) {
    let (tx, rx) = mpsc::sync_channel(capacity);
    let worker = thread::spawn(move || {
        while let Ok(item) = rx.recv() {
            if stopped.load(Ordering::Acquire) {
                break;
            }
            run(item);
        }
    });
    (tx, worker)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn blocked_sync_work_keeps_control_responsive_and_sync_fifo_bounded() {
        let stopped = Arc::new(AtomicBool::new(false));
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let sync_done = done_tx.clone();
        let (sync, sync_worker) = lane(2, stopped.clone(), move |id| {
            if id == 1 {
                entered_tx.send(()).unwrap();
                release_rx.recv().unwrap();
            }
            sync_done.send(id).unwrap();
        });
        let (control, control_worker) = lane(2, stopped, move |id| {
            done_tx.send(id).unwrap();
        });
        sync.try_send(1).unwrap();
        entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        sync.try_send(2).unwrap();
        sync.try_send(3).unwrap();
        assert!(matches!(sync.try_send(4), Err(mpsc::TrySendError::Full(4))));
        control.try_send(10).unwrap();
        assert_eq!(done_rx.recv_timeout(Duration::from_secs(2)).unwrap(), 10);
        release_tx.send(()).unwrap();
        for id in [1, 2, 3] {
            assert_eq!(done_rx.recv_timeout(Duration::from_secs(2)).unwrap(), id);
        }
        drop(sync);
        drop(control);
        sync_worker.join().unwrap();
        control_worker.join().unwrap();
    }

    #[test]
    fn shutdown_discards_queued_work_after_the_active_request_finishes() {
        let stopped = Arc::new(AtomicBool::new(false));
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let (queue, worker) = lane(2, stopped.clone(), move |id| {
            entered_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            done_tx.send(id).unwrap();
        });
        queue.try_send(1).unwrap();
        entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        queue.try_send(2).unwrap();
        stopped.store(true, Ordering::Release);
        release_tx.send(()).unwrap();
        drop(queue);
        worker.join().unwrap();
        assert_eq!(done_rx.try_iter().collect::<Vec<_>>(), [1]);
    }
}
