mod adjustment_hud;
mod command_broker;
#[path = "../../../../shared/config_sync_bridge.rs"]
mod config_sync_bridge;
#[path = "../../../../shared/config_sync_store.rs"]
mod config_sync_store;
mod startup_manager;
mod storage;
mod supervisor;
#[cfg(windows)]
mod windows_autostart;
#[cfg(windows)]
mod windows_elevation;
#[cfg(windows)]
mod windows_lifecycle;
#[cfg(windows)]
#[allow(dead_code)] // Shared with the helper's owner monitor.
#[path = "../../../../shared/windows_process.rs"]
mod windows_process;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use supervisor::{HelperProcess, StartResult, StopResult};
use tauri::async_runtime::Mutex as AsyncMutex;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};
#[cfg(not(windows))]
use tauri_plugin_autostart::ManagerExt;

const HELPER_VERSION: &str = env!("CARGO_PKG_VERSION");
const REPOSITORY_URL: &str = "https://github.com/ximizhou/convenient_window_free";
const SMOKE_EXIT_ENV: &str = "CONVENIENT_WINDOW_SMOKE_EXIT_MS";
const DATA_DIR_ENV: &str = "CONVENIENT_WINDOW_DATA_DIR";

fn isolated_candidate(app: &AppHandle) -> bool {
    matches!(
        app.config().identifier.as_str(),
        "com.ximizhou.convenientwindow.webdavqa" | "com.ximizhou.convenientwindow.floatingqa"
    )
}

#[derive(Clone)]
struct DesktopPaths {
    app_data_dir: PathBuf,
    helper_data_dir: PathBuf,
    settings_path: PathBuf,
    helper_payload_dir: PathBuf,
}

impl DesktopPaths {
    fn resolve(app: &AppHandle) -> Result<Self, String> {
        let app_data_dir = match explicit_data_dir()? {
            Some(path) => path,
            None => app
                .path()
                .app_local_data_dir()
                .map_err(|error| format!("无法定位应用数据目录：{error}"))?,
        };
        let helper_payload_dir = resolve_helper_payload_dir(app)?;
        let paths = Self::from_roots(app_data_dir, helper_payload_dir)?;
        if isolated_candidate(app) && !paths.settings_path.exists() {
            storage::write_json_with_backup(
                &paths.settings_path,
                &serde_json::json!({"schemaVersion":9,"enabled":false}),
            )?;
        }
        Ok(paths)
    }

    fn from_roots(app_data_dir: PathBuf, helper_payload_dir: PathBuf) -> Result<Self, String> {
        let helper_data_dir = app_data_dir.join("helper-data");
        let settings_path = app_data_dir.join("desktop-settings.json");
        std::fs::create_dir_all(&helper_data_dir)
            .map_err(|error| format!("无法创建应用数据目录：{error}"))?;
        migrate_legacy_desktop_settings(&settings_path, &helper_data_dir.join("config.json"))?;
        Ok(Self {
            app_data_dir,
            helper_data_dir,
            settings_path,
            helper_payload_dir,
        })
    }
}

struct DesktopState {
    paths: DesktopPaths,
    helper: Arc<Mutex<HelperProcess>>,
    settings_write_lock: Arc<AsyncMutex<()>>,
    shutdown_started: AtomicBool,
    login_start_pending: AtomicBool,
    startup_lock: Arc<Mutex<()>>,
    config_sync_lock: Arc<AsyncMutex<()>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DesktopStatus {
    data_dir: String,
    helper_path: String,
    helper_exists: bool,
    helper_running: bool,
    helper_bytes: u64,
    helper_version: &'static str,
    helper_error: Option<String>,
    repository: &'static str,
    token: Option<String>,
    helper_elevated: bool,
    administrator_mode_supported: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DesktopDiagnostics {
    app_data_dir: String,
    settings_path: String,
    helper_data_dir: String,
    helper_path: String,
    helper_running: bool,
    helper_payload_bytes: u64,
    last_exit_code: Option<i32>,
    last_error: Option<String>,
    log_tail: Vec<String>,
}

#[tauri::command]
async fn desktop_status(state: State<'_, DesktopState>) -> Result<DesktopStatus, String> {
    let paths = state.paths.clone();
    let process = Arc::clone(&state.helper);
    tauri::async_runtime::spawn_blocking(move || {
        let payload = supervisor::validate_payload(&paths.helper_payload_dir);
        let helper_path = payload.as_ref().cloned().unwrap_or_else(|_| {
            paths
                .helper_payload_dir
                .join(supervisor::helper_executable_name())
        });
        let helper_error = payload.err();
        let token = supervisor::read_valid_token(&paths.helper_data_dir.join("auth-token")).ok();
        let mut helper = process
            .lock()
            .map_err(|_| "helper 进程状态锁已损坏".to_string())?;
        let helper_running = helper.running();
        let helper_elevated = helper.elevated()?;
        Ok(DesktopStatus {
            data_dir: path_string(&paths.app_data_dir),
            helper_path: path_string(&helper_path),
            helper_exists: helper_error.is_none(),
            helper_running,
            helper_bytes: supervisor::payload_size(&paths.helper_payload_dir),
            helper_version: HELPER_VERSION,
            helper_error,
            repository: REPOSITORY_URL,
            token,
            helper_elevated,
            administrator_mode_supported: cfg!(windows),
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn start_helper(state: State<'_, DesktopState>) -> Result<StartResult, String> {
    let helper = Arc::clone(&state.helper);
    let payload_dir = state.paths.helper_payload_dir.clone();
    let data_dir = state.paths.helper_data_dir.clone();
    let at_login = state.login_start_pending.swap(false, Ordering::AcqRel);
    tauri::async_runtime::spawn_blocking(move || {
        let mut helper = helper
            .lock()
            .map_err(|_| "helper 进程状态锁已损坏".to_string())?;
        #[cfg(windows)]
        if at_login {
            return helper.switch_mode(&payload_dir, &data_dir, true);
        }
        #[cfg(not(windows))]
        let _ = at_login;
        helper.start(&payload_dir, &data_dir)
    })
    .await
    .map_err(|error| format!("helper 启动任务失败：{error}"))?
}

#[cfg(windows)]
#[tauri::command]
async fn admin_startup_status(
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<windows_autostart::AdminStartupState, String> {
    if isolated_candidate(&app) {
        return Ok(windows_autostart::AdminStartupState { enabled: false });
    }
    let startup_lock = Arc::clone(&state.startup_lock);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = startup_lock
            .lock()
            .map_err(|_| "Startup state lock is poisoned")?;
        windows_autostart::admin_request_state().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(windows)]
#[tauri::command]
async fn set_admin_startup(
    enabled: bool,
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<windows_autostart::AdminStartupState, String> {
    if isolated_candidate(&app) {
        return Err("转测候选不修改日常启动项".into());
    }
    let startup_lock = Arc::clone(&state.startup_lock);
    let result = tauri::async_runtime::spawn_blocking(move || {
        let _guard = startup_lock
            .lock()
            .map_err(|_| "Startup state lock is poisoned")?;
        windows_autostart::set_admin_request(enabled).map_err(|e| e.to_string())?;
        windows_autostart::admin_request_state().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(|result| result);
    refresh_startup_controls(&app, result.as_ref().err().map(String::as_str));
    result
}

#[tauri::command]
async fn startup_status(app: AppHandle) -> Result<bool, String> {
    let startup_lock = Arc::clone(&app.state::<DesktopState>().startup_lock);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = startup_lock
            .lock()
            .map_err(|_| "Startup state lock is poisoned")?;
        startup_enabled(&app)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn startup_enabled(app: &AppHandle) -> Result<bool, String> {
    if isolated_candidate(app) {
        return Ok(false);
    }
    #[cfg(windows)]
    {
        let _ = app;
        windows_autostart::enabled_for_current_executable().map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        app.autolaunch().is_enabled().map_err(|e| e.to_string())
    }
}

fn confirmed_startup_display(actual: Result<bool, String>, confirmed: &AtomicBool) -> bool {
    if let Ok(enabled) = actual {
        confirmed.store(enabled, Ordering::Release);
    }
    confirmed.load(Ordering::Acquire)
}

fn refresh_startup_controls(app: &AppHandle, error: Option<&str>) {
    let menu = app.state::<NativeMenu>();
    let enabled = confirmed_startup_display(startup_enabled(app), &menu.startup_confirmed);
    let _ = menu.autostart.set_checked(enabled);
    let _ = app.emit("startup-changed", error);
}

#[tauri::command]
async fn set_startup(enabled: bool, app: AppHandle) -> Result<bool, String> {
    if isolated_candidate(&app) {
        return Err("转测候选不修改日常启动项".into());
    }
    let startup_lock = Arc::clone(&app.state::<DesktopState>().startup_lock);
    let worker_app = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let _guard = startup_lock
            .lock()
            .map_err(|_| "Startup state lock is poisoned")?;
        if enabled {
            #[cfg(windows)]
            windows_autostart::enable().map_err(|e| e.to_string())?;
            #[cfg(not(windows))]
            worker_app
                .autolaunch()
                .enable()
                .map_err(|e| e.to_string())?;
        } else {
            #[cfg(windows)]
            windows_autostart::disable().map_err(|e| e.to_string())?;
            #[cfg(not(windows))]
            worker_app
                .autolaunch()
                .disable()
                .map_err(|e| e.to_string())?;
        }
        startup_enabled(&worker_app)
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(|result| result);
    refresh_startup_controls(&app, result.as_ref().err().map(String::as_str));
    result
}

#[tauri::command]
async fn set_helper_elevation(
    elevated: bool,
    state: State<'_, DesktopState>,
) -> Result<StartResult, String> {
    let helper = Arc::clone(&state.helper);
    let payload_dir = state.paths.helper_payload_dir.clone();
    let data_dir = state.paths.helper_data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        helper
            .lock()
            .map_err(|_| "Helper state lock is poisoned".to_string())?
            .switch_mode(&payload_dir, &data_dir, elevated)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn stop_helper(state: State<'_, DesktopState>) -> Result<StopResult, String> {
    let helper = Arc::clone(&state.helper);
    let data_dir = state.paths.helper_data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        helper
            .lock()
            .map_err(|_| "helper 进程状态锁已损坏".to_string())?
            .stop(&data_dir)
    })
    .await
    .map_err(|error| format!("helper 停止任务失败：{error}"))?
}

// Reserve the FIFO slot asynchronously, then keep it with the blocking job.
// Dropping a caller's future must not release the slot while its disk write runs.
async fn settings_io<T: Send + 'static>(
    queue: Arc<AsyncMutex<()>>,
    operation: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let guard = queue.lock_owned().await;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        operation()
    })
    .await
    .map_err(|_| "storageFailed".to_string())?
}

#[tauri::command]
async fn load_config(state: State<'_, DesktopState>) -> Result<Option<Value>, String> {
    let path = state.paths.settings_path.clone();
    settings_io(Arc::clone(&state.settings_write_lock), move || {
        storage::read_json_with_backup(&path)
    })
    .await
}

#[tauri::command]
async fn startup_items(request: Value, state: State<'_, DesktopState>) -> Result<Value, String> {
    let payload_dir = state.paths.helper_payload_dir.clone();
    let startup_lock = state.startup_lock.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = startup_lock.lock().map_err(|_| "busy".to_string())?;
        let helper =
            supervisor::validate_payload(&payload_dir).map_err(|_| "needsHelper".to_string())?;
        startup_manager::request(helper, request)
    })
    .await
    .map_err(|_| "unknown".to_string())?
}

#[tauri::command]
async fn save_config(settings: Value, state: State<'_, DesktopState>) -> Result<(), String> {
    let path = state.paths.settings_path.clone();
    settings_io(Arc::clone(&state.settings_write_lock), move || {
        storage::write_json_with_backup(&path, &settings)
    })
    .await
}

#[tauri::command]
async fn config_sync(request: Value, state: State<'_, DesktopState>) -> Result<Value, String> {
    let payload = state.paths.helper_payload_dir.clone();
    let profile = state.paths.app_data_dir.join("webdav");
    let guard = Arc::clone(&state.config_sync_lock).lock_owned().await;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        let helper = supervisor::validate_payload(&payload).map_err(|_| "needsHelper")?;
        config_sync_bridge::request(helper, profile, request)
    })
    .await
    .map_err(|_| "unavailable")?
}
#[tauri::command]
async fn sync_read(state: State<'_, DesktopState>) -> Result<Value, String> {
    let path = state.paths.settings_path.clone();
    settings_io(Arc::clone(&state.settings_write_lock), move || {
        config_sync_store::read(&path)
    })
    .await
}
#[tauri::command]
async fn sync_commit(
    settings: Value,
    expected: String,
    preferences: Value,
    fallback: Value,
    state: State<'_, DesktopState>,
) -> Result<Value, String> {
    let path = state.paths.settings_path.clone();
    let backup = state.paths.app_data_dir.join("webdav-import-backup.json");
    settings_io(Arc::clone(&state.settings_write_lock), move || {
        config_sync_store::commit(&path, &backup, settings, &expected, preferences, fallback)
    })
    .await
}
#[tauri::command]
async fn sync_restore(expected: String, state: State<'_, DesktopState>) -> Result<Value, String> {
    let path = state.paths.settings_path.clone();
    let backup = state.paths.app_data_dir.join("webdav-import-backup.json");
    settings_io(Arc::clone(&state.settings_write_lock), move || {
        config_sync_store::restore(&path, &backup, &expected)
    })
    .await
}

#[tauri::command]
async fn read_config_file(path: String, state: State<'_, DesktopState>) -> Result<String, String> {
    settings_io(Arc::clone(&state.settings_write_lock), move || {
        storage::read_config_file(Path::new(&path))
    })
    .await
}

#[tauri::command]
async fn write_config_file(
    path: String,
    content: String,
    state: State<'_, DesktopState>,
) -> Result<(), String> {
    settings_io(Arc::clone(&state.settings_write_lock), move || {
        storage::write_config_file(Path::new(&path), &content)
    })
    .await
}

#[tauri::command]
async fn diagnostics(state: State<'_, DesktopState>) -> Result<DesktopDiagnostics, String> {
    let paths = state.paths.clone();
    let process = Arc::clone(&state.helper);
    tauri::async_runtime::spawn_blocking(move || {
        let (running, last_exit_code, last_error) = {
            let mut helper = process
                .lock()
                .map_err(|_| "helper 进程状态锁已损坏".to_string())?;
            (
                helper.running(),
                helper.last_exit_code(),
                helper.last_error(),
            )
        };
        let helper_path = paths
            .helper_payload_dir
            .join(supervisor::helper_executable_name());
        Ok(DesktopDiagnostics {
            app_data_dir: path_string(&paths.app_data_dir),
            settings_path: path_string(&paths.settings_path),
            helper_data_dir: path_string(&paths.helper_data_dir),
            helper_path: path_string(&helper_path),
            helper_running: running,
            helper_payload_bytes: supervisor::payload_size(&paths.helper_payload_dir),
            last_exit_code,
            last_error,
            log_tail: supervisor::log_tail(
                &paths.helper_data_dir.join("magic-corners-helper.log"),
                80,
            ),
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

fn resolve_helper_payload_dir(app: &AppHandle) -> Result<PathBuf, String> {
    if let Some(explicit) = std::env::var_os("CONVENIENT_WINDOW_HELPER_DIR") {
        return Ok(PathBuf::from(explicit));
    }
    let resource_dir = app
        .path()
        .resource_dir()
        .map_err(|error| format!("无法定位应用资源目录：{error}"))?;
    let packaged = resource_dir.join("helper");
    #[cfg(debug_assertions)]
    if !packaged
        .join(supervisor::helper_executable_name())
        .is_file()
    {
        let development = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join("helper");
        if development.exists() {
            return Ok(development);
        }
    }
    Ok(packaged)
}

fn explicit_data_dir() -> Result<Option<PathBuf>, String> {
    parse_explicit_data_dir(std::env::var_os(DATA_DIR_ENV))
}

fn parse_explicit_data_dir(value: Option<std::ffi::OsString>) -> Result<Option<PathBuf>, String> {
    let Some(value) = value else {
        return Ok(None);
    };
    let path = PathBuf::from(value);
    if !path.is_absolute() {
        return Err(format!("{DATA_DIR_ENV} 必须是绝对路径"));
    }
    Ok(Some(path))
}

fn migrate_legacy_desktop_settings(
    settings_path: &Path,
    helper_config_path: &Path,
) -> Result<(), String> {
    if settings_path.exists() {
        return Ok(());
    }
    if let Some(value) = storage::read_json_with_backup(helper_config_path)? {
        storage::write_json_with_backup(settings_path, &value)?;
    }
    Ok(())
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

struct NativeMenu {
    show: MenuItem<tauri::Wry>,
    autostart: CheckMenuItem<tauri::Wry>,
    startup_confirmed: AtomicBool,
    quit: MenuItem<tauri::Wry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NativeLabels {
    title: String,
    show: String,
    autostart: String,
    quit: String,
}

#[tauri::command]
fn set_native_labels(app: AppHandle, labels: NativeLabels) -> Result<(), String> {
    let menu = app.state::<NativeMenu>();
    menu.show
        .set_text(&labels.show)
        .map_err(|error| error.to_string())?;
    menu.autostart
        .set_text(&labels.autostart)
        .map_err(|error| error.to_string())?;
    menu.quit
        .set_text(&labels.quit)
        .map_err(|error| error.to_string())?;
    if let Some(tray) = app.tray_by_id("main-tray") {
        tray.set_tooltip(Some(&labels.title))
            .map_err(|error| error.to_string())?;
    }
    if let Some(window) = app.get_webview_window("main") {
        window
            .set_title(&labels.title)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Open settings", true, None::<&str>)?;
    let autostart_enabled = startup_enabled(app).unwrap_or(false);
    let autostart = CheckMenuItem::with_id(
        app,
        "autostart",
        "Start at login",
        !isolated_candidate(app),
        autostart_enabled,
        None::<&str>,
    )?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Convenient Window", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &autostart, &separator, &quit])?;
    let autostart_menu = autostart.clone();
    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("Convenient Window")
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "autostart" => {
                let desired = autostart_menu.is_checked().unwrap_or(false);
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(error) = set_startup(desired, app.clone()).await {
                        eprintln!("Startup setting failed: {error}");
                        show_main_window(&app);
                    }
                });
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    app.manage(NativeMenu {
        show,
        autostart,
        startup_confirmed: AtomicBool::new(autostart_enabled),
        quit,
    });
    Ok(())
}

fn stop_managed_helper(app: &AppHandle) {
    let state = app.state::<DesktopState>();
    if state.shutdown_started.swap(true, Ordering::AcqRel) {
        return;
    }
    if let Ok(mut helper) = state.helper.lock() {
        let _ = helper.stop(&state.paths.helper_data_dir);
    };
}

fn schedule_smoke_exit(app: &AppHandle) {
    let value = std::env::var(SMOKE_EXIT_ENV).ok();
    let Some(delay) = parse_smoke_exit_delay(value.as_deref()) else {
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        app.exit(0);
    });
}

fn parse_smoke_exit_delay(value: Option<&str>) -> Option<std::time::Duration> {
    let milliseconds = value?.parse::<u64>().ok()?;
    (1_000..=120_000)
        .contains(&milliseconds)
        .then(|| std::time::Duration::from_millis(milliseconds))
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn login_requests_admin(args: impl IntoIterator<Item = String>) -> bool {
    let mut autostart = false;
    let mut request_admin = false;
    for arg in args {
        autostart |= arg == "--autostart";
        request_admin |= arg == "--request-admin";
    }
    autostart && request_admin
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let explicit_data_dir = explicit_data_dir().expect("invalid desktop data directory override");
    let mut context = tauri::generate_context!();
    let main_window_position = context
        .config()
        .app
        .windows
        .iter()
        .position(|window| window.label == "main")
        .expect("main window configuration is missing");
    let main_window_config = context
        .config_mut()
        .app
        .windows
        .remove(main_window_position);
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name("Convenient Window")
                .arg("--autostart")
                .build(),
        )
        .setup(move |app| {
            let paths = DesktopPaths::resolve(app.handle())
                .map_err(|error| std::io::Error::other(error))?;
            app.manage(DesktopState {
                paths,
                helper: Arc::new(Mutex::new(HelperProcess::default())),
                settings_write_lock: Arc::new(AsyncMutex::new(())),
                shutdown_started: AtomicBool::new(false),
                login_start_pending: AtomicBool::new(login_requests_admin(std::env::args())),
                startup_lock: Arc::new(Mutex::new(())),
                config_sync_lock: Arc::new(AsyncMutex::new(())),
            });
            adjustment_hud::start(app.handle())?;
            #[cfg(windows)]
            if explicit_data_dir.is_none() && !isolated_candidate(app.handle()) {
                if let Err(error) = windows_autostart::migrate_current_user() {
                    eprintln!("Startup registration migration failed: {error}");
                }
            }
            create_tray(app.handle())?;
            #[cfg(windows)]
            if !isolated_candidate(app.handle()) {
                windows_lifecycle::listen_for_uninstall(app.handle().clone())
                    .map_err(std::io::Error::other)?;
            }
            // The frontend can invoke commands as soon as the WebView starts.
            // Register desktop and menu state before creating the main window.
            let mut main_window =
                tauri::WebviewWindowBuilder::from_config(app, &main_window_config)?;
            if let Some(data_dir) = &explicit_data_dir {
                let webview_data_dir = data_dir.join("webview-data");
                std::fs::create_dir_all(&webview_data_dir)?;
                main_window = main_window.data_directory(webview_data_dir);
            }
            main_window.build()?;
            let autostart = std::env::args().any(|argument| argument == "--autostart");
            if !autostart {
                show_main_window(app.handle());
            }
            schedule_smoke_exit(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            adjustment_hud::adjustment_hud_ready,
            adjustment_hud::adjustment_hud_present,
            set_native_labels,
            desktop_status,
            start_helper,
            set_helper_elevation,
            startup_status,
            startup_items,
            config_sync,
            sync_read,
            sync_commit,
            sync_restore,
            set_startup,
            #[cfg(windows)]
            admin_startup_status,
            #[cfg(windows)]
            set_admin_startup,
            stop_helper,
            load_config,
            save_config,
            read_config_file,
            write_config_file,
            diagnostics
        ])
        .build(context)
        .expect("error while building Convenient Window");

    app.run(|app_handle, event| {
        if matches!(event, RunEvent::ExitRequested { .. } | RunEvent::Exit) {
            stop_managed_helper(app_handle);
        }
    });
}

#[cfg(test)]
mod command_io_tests;

#[cfg(test)]
mod tests {
    #[test]
    fn failed_startup_write_and_requery_keep_the_last_confirmed_tray_state() {
        let confirmed = std::sync::atomic::AtomicBool::new(true);
        assert!(super::confirmed_startup_display(
            Err("access denied".into()),
            &confirmed
        ));
        assert!(!super::confirmed_startup_display(Ok(false), &confirmed));
        assert!(!super::confirmed_startup_display(
            Err("read failed".into()),
            &confirmed
        ));
        assert!(super::confirmed_startup_display(Ok(true), &confirmed));
    }

    #[test]
    fn login_administrator_request_requires_both_flags_and_is_consumed_once() {
        for flags in [vec![], vec!["--autostart"], vec!["--request-admin"]] {
            assert!(!super::login_requests_admin(
                flags.into_iter().map(String::from)
            ));
        }
        let pending = std::sync::atomic::AtomicBool::new(super::login_requests_admin(
            ["--request-admin", "--autostart"].map(String::from),
        ));
        assert!(pending.swap(false, std::sync::atomic::Ordering::AcqRel));
        assert!(!pending.swap(false, std::sync::atomic::Ordering::AcqRel));
    }

    use super::*;

    #[test]
    fn public_repository_is_the_only_external_target() {
        assert_eq!(
            REPOSITORY_URL,
            "https://github.com/ximizhou/convenient_window_free"
        );
    }

    #[test]
    fn smoke_exit_delay_is_bounded_and_opt_in() {
        assert_eq!(
            parse_smoke_exit_delay(Some("2500")),
            Some(std::time::Duration::from_millis(2500))
        );
        assert_eq!(parse_smoke_exit_delay(None), None);
        assert_eq!(parse_smoke_exit_delay(Some("999")), None);
        assert_eq!(parse_smoke_exit_delay(Some("120001")), None);
        assert_eq!(parse_smoke_exit_delay(Some("not-a-number")), None);
    }

    #[test]
    fn desktop_settings_are_not_written_to_the_helper_config_file() {
        let root = std::env::temp_dir().join(format!(
            "convenient-window-desktop-paths-{}",
            uuid::Uuid::new_v4()
        ));
        let paths = DesktopPaths::from_roots(root.clone(), root.join("payload")).unwrap();

        assert_eq!(paths.settings_path, root.join("desktop-settings.json"));
        assert_ne!(
            paths.settings_path,
            paths.helper_data_dir.join("config.json")
        );

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn desktop_settings_migrate_once_from_the_legacy_shared_file() {
        let root = std::env::temp_dir().join(format!(
            "convenient-window-desktop-migration-{}",
            uuid::Uuid::new_v4()
        ));
        let helper_data = root.join("helper-data");
        std::fs::create_dir_all(&helper_data).unwrap();
        storage::write_json_with_backup(
            &helper_data.join("config.json"),
            &serde_json::json!({ "schemaVersion": 7, "enabled": true }),
        )
        .unwrap();

        let paths = DesktopPaths::from_roots(root.clone(), root.join("payload")).unwrap();
        assert_eq!(
            storage::read_json_with_backup(&paths.settings_path).unwrap(),
            Some(serde_json::json!({ "schemaVersion": 7, "enabled": true }))
        );

        storage::write_json_with_backup(
            &paths.settings_path,
            &serde_json::json!({ "schemaVersion": 7, "enabled": false }),
        )
        .unwrap();
        let paths = DesktopPaths::from_roots(root.clone(), root.join("payload")).unwrap();
        assert_eq!(
            storage::read_json_with_backup(&paths.settings_path).unwrap(),
            Some(serde_json::json!({ "schemaVersion": 7, "enabled": false }))
        );

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn explicit_data_directory_must_be_absolute() {
        assert!(parse_explicit_data_dir(None).unwrap().is_none());
        assert!(parse_explicit_data_dir(Some("relative".into())).is_err());
        let absolute = std::env::temp_dir().join("convenient-window-explicit-data");
        assert_eq!(
            parse_explicit_data_dir(Some(absolute.clone().into_os_string())).unwrap(),
            Some(absolute)
        );
    }
}
