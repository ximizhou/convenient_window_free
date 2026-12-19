#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod auth;
mod config;
#[cfg(target_os = "windows")]
mod config_sync;
mod core;
mod desktop_owner;
mod ipc;
mod logging;
mod paths;
mod platform;
mod single_instance;
mod startup_manager;
mod storage;
mod usage;
#[cfg(target_os = "windows")]
#[allow(dead_code)] // The desktop also uses this module's launch/termination helpers.
#[path = "../../shared/windows_process.rs"]
mod windows_process;

use anyhow::{Context, Result};
use config::AppConfig;
use core::engine::Engine;
use ipc::messages::HelperMessage;
use ipc::websocket::WebSocketServer;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tokio::sync::{broadcast, watch};
use tokio::task::JoinHandle;

fn config_path() -> Option<std::path::PathBuf> {
    paths::data_file("config.json")
}

fn load_config() -> Result<Option<AppConfig>> {
    let Some(path) = config_path() else {
        return Ok(None);
    };
    match storage::read_json_with_backup::<serde_json::Value>(&path) {
        Ok(Some((config, recovered))) => {
            if recovered {
                logging::write_line("main: recovered config from backup");
            }
            Ok(Some(decode_config(config)?))
        }
        Ok(None) => Ok(None),
        Err(error) => {
            logging::write_line(format!("main: config load failed: {error:#}"));
            Ok(None)
        }
    }
}

fn decode_config(value: serde_json::Value) -> Result<AppConfig> {
    let schema = value
        .get("schemaVersion")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    anyhow::ensure!(
        schema <= config::SCHEMA_VERSION as u64,
        "Unsupported settings schema {schema}"
    );
    let config: AppConfig = serde_json::from_value(value).context("Invalid stored settings")?;
    Ok(config.normalized())
}

pub fn save_config(config: &AppConfig) -> Result<()> {
    static CONFIG_WRITE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    let lock = CONFIG_WRITE_LOCK.get_or_init(|| Mutex::new(()));
    let _guard = lock
        .lock()
        .map_err(|_| anyhow::anyhow!("config write lock is poisoned"))?;
    let path = config_path().context("helper executable directory is unavailable")?;
    storage::write_json_with_backup(&path, config)
        .with_context(|| format!("write config to {}", path.display()))?;
    Ok(())
}

async fn run_until_shutdown(
    task: impl std::future::Future<Output = Result<()>>,
    mut shutdown_rx: broadcast::Receiver<()>,
) -> Result<()> {
    tokio::select! {
        biased;
        _ = shutdown_rx.recv() => Ok(()),
        result = task => result,
    }
}

async fn supervise_runtime(
    mut server_task: JoinHandle<Result<()>>,
    mut engine_task: JoinHandle<Result<()>>,
    shutdown_tx: broadcast::Sender<()>,
) -> Result<()> {
    tokio::select! {
        server = &mut server_task => {
            let server = completed_task("websocket server", server);
            match &server {
                Ok(()) => logging::write_line("main: websocket server stopped"),
                Err(error) => logging::write_line(format!("main: websocket server task failed: {error:#}")),
            }
            let _ = shutdown_tx.send(());
            let engine = wait_for_task("engine", &mut engine_task).await;
            server.and(engine)
        }
        engine = &mut engine_task => {
            let engine = completed_task("engine", engine);
            match &engine {
                Ok(()) => logging::write_line("main: engine task stopped"),
                Err(error) => logging::write_line(format!("main: engine task failed: {error:#}")),
            }
            let _ = shutdown_tx.send(());
            let server = wait_for_task("websocket server", &mut server_task).await;
            match &server {
                Ok(()) => logging::write_line("main: websocket server stopped"),
                Err(error) => logging::write_line(format!("main: websocket server task failed: {error:#}")),
            }
            engine.context("engine stopped unexpectedly").and(server)
        }
    }
}

fn completed_task(
    name: &str,
    joined: std::result::Result<Result<()>, tokio::task::JoinError>,
) -> Result<()> {
    joined.with_context(|| format!("{name} task failed"))?
}

async fn wait_for_task(name: &str, task: &mut JoinHandle<Result<()>>) -> Result<()> {
    match tokio::time::timeout(Duration::from_secs(2), &mut *task).await {
        Ok(joined) => joined.with_context(|| format!("{name} task failed"))?,
        Err(_) => {
            logging::write_line(format!("main: {name} task did not stop in time; aborting"));
            task.abort();
            anyhow::bail!("{name} task did not stop in time")
        }
    }
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.iter().any(|arg| arg == "--config-sync") {
        anyhow::ensure!(
            args.len() == 1,
            "--config-sync cannot be combined with runtime arguments"
        );
        #[cfg(target_os = "windows")]
        return config_sync::run_cli().await;
        #[cfg(not(target_os = "windows"))]
        anyhow::bail!("Config sync requires Windows in this candidate");
    }
    if args.iter().any(|arg| arg == "--startup-manager") {
        anyhow::ensure!(
            args.len() == 1,
            "--startup-manager cannot be combined with runtime arguments"
        );
        return startup_manager::run_cli();
    }
    #[cfg(target_os = "windows")]
    unsafe {
        use windows::Win32::UI::HiDpi::{
            SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        };
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    paths::initialize()?;
    logging::write_line("main: starting");
    if let Err(error) = platform::preflight() {
        logging::write_line(format!("main: platform preflight failed: {error:#}"));
        return Err(error);
    }
    let Some(_single_instance) = single_instance::SingleInstance::acquire()? else {
        const CONFLICT: &str =
            "HELPER_INSTANCE_CONFLICT: another Convenient Window helper is already running";
        logging::write_line(format!("main: {CONFLICT}"));
        anyhow::bail!(CONFLICT);
    };

    let mut initial_config = load_config()?.unwrap_or_default();
    platform::apply_capability_limits(&mut initial_config);
    let auth_token = auth::load_or_create_token()?;
    let (config_tx, config_rx) = watch::channel(initial_config);
    let (event_tx, _) = broadcast::channel::<HelperMessage>(128);
    let (shutdown_tx, _) = broadcast::channel::<()>(4);
    let usage = usage::UsageTracker::load(event_tx.clone())?;
    let usage_runner = usage.clone();
    let usage_event_rx = event_tx.subscribe();
    let (usage_shutdown_tx, usage_shutdown_rx) = broadcast::channel(1);
    let (taskbar_status_tx, taskbar_status_rx) =
        platform::taskbar::TaskbarAppearanceStatus::channel();
    let mut engine =
        Engine::new(config_rx, event_tx.clone(), shutdown_tx.subscribe()).with_usage(usage.clone());
    let server = WebSocketServer::new(
        "127.0.0.1:56873",
        auth_token,
        config_tx,
        event_tx,
        shutdown_tx.clone(),
        usage,
        taskbar_status_rx,
    );

    // Runtime shutdown receivers must exist before the owner monitor can broadcast.
    // The server's own receiver is created in run(), so retain an outer one too.
    let server_shutdown_rx = shutdown_tx.subscribe();
    desktop_owner::initialize(shutdown_tx.clone())?;

    let usage_task =
        tokio::spawn(async move { usage_runner.run(usage_event_rx, usage_shutdown_rx).await });
    let server_task =
        tokio::spawn(async move { run_until_shutdown(server.run(), server_shutdown_rx).await });
    let engine_task = tokio::spawn(async move { engine.run(taskbar_status_tx).await });

    logging::write_line("main: supervising websocket server and engine");
    let runtime_result = supervise_runtime(server_task, engine_task, shutdown_tx.clone()).await;
    let _ = shutdown_tx.send(());

    // The engine is finished emitting actions. Drain them and await the last write.
    let _ = usage_shutdown_tx.send(());
    let usage_result = usage_task.await;
    if let Err(error) = &usage_result {
        logging::write_line(format!("main: usage task failed: {error:#}"));
    }

    #[cfg(target_os = "windows")]
    platform::reset_software_brightness();

    runtime_result?;
    usage_result?
}

#[cfg(test)]
mod runtime_tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn future_schema_is_rejected_before_deserializing_new_fields() {
        let error = decode_config(
            serde_json::json!({"schemaVersion": 10, "mouseGestures": "future format"}),
        )
        .unwrap_err();
        assert!(error.to_string().contains("Unsupported settings schema 10"));
    }

    use std::sync::atomic::{AtomicBool, Ordering};

    #[tokio::test]
    async fn owner_exit_before_spawn_is_delivered_to_all_runtime_tasks() {
        let (_config_tx, config_rx) = watch::channel(AppConfig::default());
        let (event_tx, _) = broadcast::channel(8);
        let (shutdown_tx, engine_shutdown_rx) = broadcast::channel(4);
        let mut usage_shutdown_rx = shutdown_tx.subscribe();
        let server_shutdown_rx = shutdown_tx.subscribe();
        let mut engine = Engine::new(config_rx, event_tx, engine_shutdown_rx);
        assert_eq!(shutdown_tx.receiver_count(), 3);
        // Simulate the owner exiting immediately after monitoring is enabled,
        // before either task's run future has ever been polled.
        shutdown_tx.send(()).unwrap();
        let server_polled = Arc::new(AtomicBool::new(false));
        let polled = Arc::clone(&server_polled);
        let server = tokio::spawn(async move {
            run_until_shutdown(
                async move {
                    polled.store(true, Ordering::SeqCst);
                    std::future::pending::<Result<()>>().await
                },
                server_shutdown_rx,
            )
            .await
        });
        let engine = tokio::spawn(async move {
            engine
                .run(platform::taskbar::TaskbarAppearanceStatus::channel().0)
                .await
        });
        tokio::time::timeout(
            Duration::from_millis(500),
            supervise_runtime(server, engine, shutdown_tx),
        )
        .await
        .expect("early owner exit must stop the runtime without the watchdog")
        .unwrap();
        assert!(
            !server_polled.load(Ordering::SeqCst),
            "server must not bind or accept after an early shutdown"
        );
        assert!(usage_shutdown_rx.try_recv().is_ok());
    }

    #[tokio::test]
    async fn runtime_shutdown_wrapper_preserves_server_failures() {
        let (_shutdown_tx, shutdown_rx) = broadcast::channel(4);
        let error = run_until_shutdown(async { anyhow::bail!("server failed") }, shutdown_rx)
            .await
            .unwrap_err();
        assert_eq!(error.to_string(), "server failed");
    }

    #[tokio::test]
    async fn engine_failure_stops_the_server_and_returns_an_error() {
        let (shutdown_tx, _) = broadcast::channel(4);
        let stopped = Arc::new(AtomicBool::new(false));
        let server_stopped = Arc::clone(&stopped);
        let mut shutdown_rx = shutdown_tx.subscribe();
        let server = tokio::spawn(async move {
            let _ = shutdown_rx.recv().await;
            server_stopped.store(true, Ordering::SeqCst);
            Ok(())
        });
        let engine = tokio::spawn(async { anyhow::bail!("simulated engine failure") });

        let result = supervise_runtime(server, engine, shutdown_tx).await;

        assert!(result
            .unwrap_err()
            .to_string()
            .contains("engine stopped unexpectedly"));
        assert!(stopped.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn engine_panic_still_stops_the_server() {
        let (shutdown_tx, _) = broadcast::channel(4);
        let stopped = Arc::new(AtomicBool::new(false));
        let server_stopped = Arc::clone(&stopped);
        let mut shutdown_rx = shutdown_tx.subscribe();
        let server = tokio::spawn(async move {
            let _ = shutdown_rx.recv().await;
            server_stopped.store(true, Ordering::SeqCst);
            Ok(())
        });
        let engine = tokio::spawn(async {
            panic!("simulated engine panic");
            #[allow(unreachable_code)]
            Ok(())
        });

        let result = supervise_runtime(server, engine, shutdown_tx).await;

        let error = result.unwrap_err().to_string();
        assert!(error.contains("engine stopped unexpectedly"));
        assert!(stopped.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn server_panic_still_stops_the_engine() {
        let (shutdown_tx, _) = broadcast::channel(4);
        let stopped = Arc::new(AtomicBool::new(false));
        let engine_stopped = Arc::clone(&stopped);
        let mut shutdown_rx = shutdown_tx.subscribe();
        let server = tokio::spawn(async {
            panic!("simulated server panic");
            #[allow(unreachable_code)]
            Ok(())
        });
        let engine = tokio::spawn(async move {
            let _ = shutdown_rx.recv().await;
            engine_stopped.store(true, Ordering::SeqCst);
            Ok(())
        });

        let result = supervise_runtime(server, engine, shutdown_tx).await;

        assert!(result
            .unwrap_err()
            .to_string()
            .contains("websocket server task failed"));
        assert!(stopped.load(Ordering::SeqCst));
    }
}
