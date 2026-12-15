use super::*;
use serde_json::json;
use std::future::Future;
use std::pin::Pin;
use std::sync::mpsc;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};
use tauri::async_runtime::block_on;
use tauri::test::{mock_builder, mock_context, noop_assets, MockRuntime};

struct Fixture {
    app: tauri::App<MockRuntime>,
    root: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("cw-command-io-{}", uuid::Uuid::new_v4()));
        let paths = DesktopPaths::from_roots(root.clone(), root.join("payload")).unwrap();
        let app = mock_builder()
            .manage(DesktopState {
                paths,
                helper: Arc::new(Mutex::new(HelperProcess::default())),
                settings_write_lock: Arc::new(AsyncMutex::new(())),
                shutdown_started: AtomicBool::new(false),
                login_start_pending: AtomicBool::new(false),
                startup_lock: Arc::new(Mutex::new(())),
                config_sync_lock: Arc::new(AsyncMutex::new(())),
            })
            .invoke_handler(tauri::generate_handler![
                load_config,
                save_config,
                sync_read,
                sync_commit,
                sync_restore,
                read_config_file,
                write_config_file,
                diagnostics
            ])
            .build(mock_context(noop_assets()))
            .unwrap();
        Self { app, root }
    }

    fn state(&self) -> State<'_, DesktopState> {
        self.app.state()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).unwrap();
    }
}

fn poll_once<T>(future: Pin<&mut impl Future<Output = T>>) -> Poll<T> {
    future.poll(&mut Context::from_waker(Waker::noop()))
}

fn settings(label: &str) -> Value {
    json!({"schemaVersion":9,"enabled":false,"label":label,"monitorProfiles":[],"edgeHide":{"monitorProfiles":[]}})
}

#[test]
fn settings_commands_yield_while_busy_and_preserve_fifo_writes_and_reads() {
    let fixture = Fixture::new();
    let state = fixture.state();
    let guard = block_on(Arc::clone(&state.settings_write_lock).lock_owned());
    let mut saves: Vec<_> = (0..12)
        .map(|i| {
            Some(Box::pin(save_config(
                settings(&i.to_string()),
                state.clone(),
            )))
        })
        .collect();
    let start = Instant::now();
    for future in &mut saves {
        assert!(poll_once(future.as_mut().unwrap().as_mut()).is_pending());
    }
    let mut load = Box::pin(load_config(state.clone()));
    let mut sync = Box::pin(sync_read(state));
    assert!(poll_once(load.as_mut()).is_pending());
    assert!(poll_once(sync.as_mut()).is_pending());
    let pending_us = start.elapsed().as_micros();
    assert!(!fixture.root.join("desktop-settings.json").exists());
    drop(guard);
    // Deliberately poll completion in reverse order. FIFO admission, rather
    // than the worker pool's scheduling order, must choose the final snapshot.
    block_on(std::future::poll_fn(|cx| {
        for future in saves.iter_mut().rev() {
            if let Some(pending) = future {
                if let Poll::Ready(result) = pending.as_mut().poll(cx) {
                    result.unwrap();
                    *future = None;
                }
            }
        }
        if saves.iter().all(Option::is_none) {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }));
    assert_eq!(block_on(load).unwrap().unwrap()["label"], "11");
    assert_eq!(block_on(sync).unwrap()["settings"]["label"], "11");
    eprintln!("desktop-io: 14 commands returned Pending while write queue was held in {pending_us} us; FIFO final label=11");
}

#[test]
fn dropping_a_caller_keeps_its_running_write_exclusive() {
    let fixture = Fixture::new();
    let state = fixture.state();
    let queue = Arc::clone(&state.settings_write_lock);
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let path = state.paths.settings_path.clone();
    let mut first = Box::pin(settings_io(Arc::clone(&queue), move || {
        started_tx.send(()).unwrap();
        release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        storage::write_json_with_backup(&path, &settings("first"))
    }));
    assert!(poll_once(first.as_mut()).is_pending());
    started_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    drop(first);
    assert!(Arc::clone(&queue).try_lock_owned().is_err());
    let mut second = Box::pin(save_config(settings("second"), state.clone()));
    assert!(poll_once(second.as_mut()).is_pending());
    release_tx.send(()).unwrap();
    block_on(second).unwrap();
    assert_eq!(
        block_on(load_config(state)).unwrap().unwrap()["label"],
        "second"
    );
}

#[test]
fn sync_commands_keep_revision_checks_restore_fields_and_backup_failures() {
    let fixture = Fixture::new();
    let state = fixture.state();
    block_on(save_config(settings("original"), state.clone())).unwrap();
    let before = block_on(sync_read(state.clone())).unwrap();
    let revision = before["revision"].as_str().unwrap().to_string();
    assert_eq!(
        block_on(sync_restore(revision.clone(), state.clone())).unwrap_err(),
        "noBackup"
    );
    assert_eq!(
        block_on(sync_commit(
            settings("remote"),
            "stale".into(),
            json!({}),
            Value::Null,
            state.clone()
        ))
        .unwrap_err(),
        "localChanged"
    );
    assert_eq!(
        block_on(sync_commit(
            json!({"enabled":true}),
            revision.clone(),
            json!({}),
            Value::Null,
            state.clone()
        ))
        .unwrap_err(),
        "invalidSnapshot"
    );
    let backup = fixture.root.join("webdav-import-backup.json");
    std::fs::create_dir(&backup).unwrap();
    assert_eq!(
        block_on(sync_commit(
            settings("remote"),
            revision.clone(),
            json!({}),
            Value::Null,
            state.clone()
        ))
        .unwrap_err(),
        "storageFailed"
    );
    assert_eq!(
        block_on(load_config(state.clone())).unwrap().unwrap()["label"],
        "original"
    );
    std::fs::remove_dir(&backup).unwrap();
    let imported = block_on(sync_commit(
        settings("remote"),
        revision.clone(),
        json!({"theme":"dark"}),
        Value::Null,
        state.clone(),
    ))
    .unwrap();
    let mut changed = settings("local edit");
    changed["enabled"] = json!(true);
    changed["monitorProfiles"] = json!([{"monitorId":"local"}]);
    changed["edgeHide"]["monitorProfiles"] = json!([{"monitorId":"edge"}]);
    block_on(save_config(changed.clone(), state.clone())).unwrap();
    assert_eq!(
        block_on(sync_restore(
            imported["revision"].as_str().unwrap().into(),
            state.clone()
        ))
        .unwrap_err(),
        "localChanged"
    );
    let current = block_on(sync_read(state.clone())).unwrap();
    let restored = block_on(sync_restore(
        current["revision"].as_str().unwrap().into(),
        state.clone(),
    ))
    .unwrap();
    assert_eq!(restored["settings"]["label"], "original");
    assert_eq!(restored["settings"]["enabled"], true);
    assert_eq!(
        restored["settings"]["monitorProfiles"],
        changed["monitorProfiles"]
    );
    assert_eq!(
        restored["settings"]["edgeHide"]["monitorProfiles"],
        changed["edgeHide"]["monitorProfiles"]
    );
    assert_eq!(restored["preferences"], json!({"theme":"dark"}));
    assert!(block_on(save_config(json!([]), state.clone())).is_err());
    assert_eq!(
        block_on(load_config(state)).unwrap().unwrap()["label"],
        "original"
    );
}

#[test]
fn export_import_keep_validation_and_load_recovers_the_previous_snapshot() {
    let fixture = Fixture::new();
    let state = fixture.state();
    let export = fixture
        .root
        .join("export.json")
        .to_string_lossy()
        .into_owned();
    block_on(write_config_file(
        export.clone(),
        settings("export").to_string(),
        state.clone(),
    ))
    .unwrap();
    let content = block_on(read_config_file(export.clone(), state.clone())).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&content).unwrap()["label"],
        "export"
    );
    assert_eq!(
        block_on(write_config_file(
            export.clone(),
            "[]".into(),
            state.clone()
        ))
        .unwrap_err(),
        "configuration root must be a JSON object"
    );
    assert_eq!(
        block_on(read_config_file(
            fixture
                .root
                .join("wrong.txt")
                .to_string_lossy()
                .into_owned(),
            state.clone()
        ))
        .unwrap_err(),
        "only .json configuration files are allowed"
    );
    assert!(
        block_on(write_config_file(export, "{".into(), state.clone()))
            .unwrap_err()
            .starts_with("invalid JSON configuration:")
    );
    block_on(save_config(settings("previous"), state.clone())).unwrap();
    block_on(save_config(settings("newest"), state.clone())).unwrap();
    std::fs::write(&state.paths.settings_path, "{broken").unwrap();
    assert_eq!(
        block_on(load_config(state)).unwrap().unwrap()["label"],
        "previous"
    );
}

#[test]
fn diagnostics_yield_during_helper_contention_without_blocking_settings() {
    let fixture = Fixture::new();
    let state = fixture.state();
    let helper = Arc::clone(&state.helper);
    let (held_tx, held_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let holder = std::thread::spawn(move || {
        let _guard = helper.lock().unwrap();
        held_tx.send(()).unwrap();
        let _ = release_rx.recv_timeout(Duration::from_secs(5));
    });
    held_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let mut pending = Box::pin(diagnostics(state.clone()));
    let start = Instant::now();
    assert!(poll_once(pending.as_mut()).is_pending());
    let pending_us = start.elapsed().as_micros();
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "diagnostics waited on the caller's thread"
    );
    block_on(save_config(settings("while starting"), state.clone())).unwrap();
    assert_eq!(
        block_on(load_config(state)).unwrap().unwrap()["label"],
        "while starting"
    );
    release_tx.send(()).unwrap();
    holder.join().unwrap();
    assert!(!block_on(pending).unwrap().helper_running);
    eprintln!("desktop-io: diagnostics returned Pending in {pending_us} us under helper lock; settings completed independently");
}

#[test]
fn webdav_wait_does_not_share_startup_or_settings_queue() {
    let fixture = Fixture::new();
    let state = fixture.state();
    let network_guard = block_on(Arc::clone(&state.config_sync_lock).lock_owned());
    let mut network = Box::pin(config_sync(json!({"action":"status"}), state.clone()));
    assert!(poll_once(network.as_mut()).is_pending());
    assert!(state.startup_lock.try_lock().is_ok());
    // No payload is present: reaching its validation proves this request was
    // not queued behind WebDAV. Nothing launches and no login item is touched.
    assert_eq!(
        block_on(startup_items(json!({"action":"list"}), state.clone())).unwrap_err(),
        "needsHelper"
    );
    block_on(save_config(settings("during webdav"), state.clone())).unwrap();
    drop(network_guard);
    assert_eq!(block_on(network).unwrap_err(), "needsHelper");
    assert_eq!(
        block_on(load_config(state)).unwrap().unwrap()["label"],
        "during webdav"
    );
}

#[test]
fn existing_ipc_arguments_still_resolve_the_new_native_state() {
    let fixture = Fixture::new();
    let webview = tauri::WebviewWindowBuilder::new(&fixture.app, "main", Default::default())
        .build()
        .unwrap();
    let invoke = |cmd: &str, args: Value| {
        tauri::test::get_ipc_response(
            &webview,
            tauri::webview::InvokeRequest {
                cmd: cmd.into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: if cfg!(windows) {
                    "http://tauri.localhost"
                } else {
                    "tauri://localhost"
                }
                .parse()
                .unwrap(),
                body: tauri::ipc::InvokeBody::Json(args),
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.to_string(),
            },
        )
        .unwrap()
        .deserialize::<Value>()
        .unwrap()
    };
    invoke("save_config", json!({"settings":settings("ipc")}));
    assert_eq!(invoke("load_config", json!({}))["label"], "ipc");
    assert_eq!(invoke("sync_read", json!({}))["settings"]["label"], "ipc");
    let path = fixture.root.join("ipc.json").to_string_lossy().into_owned();
    invoke(
        "write_config_file",
        json!({"path":path,"content":settings("exported").to_string()}),
    );
    let exported = invoke("read_config_file", json!({"path":path}));
    assert_eq!(
        serde_json::from_str::<Value>(exported.as_str().unwrap()).unwrap()["label"],
        "exported"
    );
    assert_eq!(invoke("diagnostics", json!({}))["helperRunning"], false);
}
