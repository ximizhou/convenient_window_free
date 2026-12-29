# Architecture

## Motion and input

The desktop and DSH settings panels use the timing and easing tokens in `shared/motion.css`. The motion helpers measure the current and final bounds once per layout change. Direct manipulation cancels the pending scene move. Native controls, focus and configuration updates remain independent of the presentation clock. The system reduced-motion preference takes effect during a transition as well as on startup.

On Windows the helper checks client area animation preferences separately. Edge transitions skip missed frames and re-read the real window rectangle when the pointer reverses an eligible transition. The controller retains the original topmost state and the configured delay. Final placement also runs when animation is disabled.

## Usage statistics

The usage page reads lifetime totals from the helper's per-action counts, independently of daily retention. An authenticated client with the `usageHistory` capability can request `usage.history.get` for the lifetime breakdown and at most 180 local calendar days of history. The response echoes the request ID in `usage.history.data.requestId`. Changing the 7, 30 or 90 day range affects only the trend and its previous-period comparison.

The dashboard counts completed drags, floating views, pin toggles, edge reveals, mouse gestures, shortcut dispatches and layout restores. A successful gesture contributes one trigger, with its underlying action excluded. A layout restore contributes one trigger when at least one window is restored. Saving a layout contributes none. The dashboard excludes historical show desktop and lock screen actions.

A floating view or edge reveal counts once after 500 ms of continuous viewing or an explicit click. Stashing, automatic hiding and bulk restoration add no new triggers. Older stash toggles and edge restores remain in the counts, alongside their respective view categories. These historical actions and shortcut dispatches have no time estimate.

The default estimates of 2 seconds per floating view and 1 second per edge reveal represent the manual switching effort avoided. Users can adjust these values. The helper reports cumulative floating viewing time separately as `floatingViewMs` in both the snapshot and history. This duration contributes no additional savings. Each host retains its own counts and preferences.

## Floating windows and settings sync

`floatingStash.autoAvoid` defaults to true. Only the icon being placed moves when the intersection reaches 70% of the smaller icon's area. Docked icons fade to the configured resting opacity and reveal on hover. Window labels and same-application ordinals are runtime state, not synchronized preferences.

The UI distinguishes successful storage from a matching engine acknowledgement. A destructive configuration replacement requires a confirmed diff and a committed local backup; each host keeps the most recent three. A short undo interval defers automatic sync for reversible edits. Restoring a local backup disables automatic sync until explicitly enabled again.

The helper owns the stashed window, its icon and the restore operation. Clicking the icon opens the window. Hover previews are opt-in (300 ms to open, no delay to close). An inherited foreground state does not count as interaction. A press in the preview keeps the window open while active. Moving the window updates its icon position. The shared settings UI controls the hover delays, hit area and three opacity values.

WebDAV runs in a short-lived helper process using the host's local profile, independently of the resident window engine. The host persists settings before applying changes. Only portable preferences are synchronized. A first sync requires an explicit direction. Automatic sync is off by default and requires verified conditional writes; conflicting changes pause it. Windows protects saved login secrets with DPAPI. Use a separate connection per profile and resolve conflicting remote revisions before uploading again.

## Desktop and DSH hosts

`apps/desktop/` owns the shared Svelte settings UI and desktop native modules. `apps/dsh-plugin/` compiles those same sources into an isolated DSH settings document and a native host adapter. The single Rust window engine remains in `helper/`; there is no second engine implementation.

The DSH plugin bundles a hash-verified released helper, persists its own settings per profile, and manages only its own processes and login entry. The global single-instance guard prevents concurrent window helpers from different hosts. Switching DSH tabs or minimizing the host leaves an enabled helper running; quitting DSH stops the owned processes. Package and engine versions are independent. See the [DSH guide](../apps/dsh-plugin/README.md#维护者) and [DSH release process](release.md#dsh-plugin-releases).

## Settings normalization and application

Settings persist on committed edits. Command text remains a local draft during typing and IME composition; Enter or blur commits the complete command for confirmation. Switching gesture modifier variants resets the editor to the selected variant's saved command rather than carrying over the previous draft. The DSH adapter rejects stale or unloaded submissions, serializes writes to the same profile within one process, and rechecks the disk revision after command confirmation. This is not a cross-process lock; the remaining concurrency boundary is documented in the [DSH maintenance guide](../apps/dsh-plugin/README.md#维护者).

Gesture-sample normalization uses a weak cache keyed by the sample array, with a full coordinate comparison before reuse; in-place edits, changed lengths and replaced samples cannot reuse stale output. Returned points are copied so neither the editor nor a consumer can mutate the cached result. Invalid imports still take the validation path. The host's storage size limit and coordinate rounding remain unchanged, and helper application uses the successfully saved snapshot after the existing debounce.

## Startup applications and local maintenance (0.6.9 development)

[Startup applications](startup-apps.md) use an ordinary short-lived helper process
with bounded JSON pipes, independent of the privileged/window runtime. Known
current-user entries can be toggled; system entries remain read-only. The CLI
capability marker prevents invoking this operation on older payloads; it does
not replace payload integrity validation.

Diagnostic exports use explicit allowed fields, anonymous display geometry and
error categories. Raw logs, paths, authentication tokens and configuration bodies
are omitted. Offline display-profile removal requires a live nonempty topology,
protects both stable and legacy IDs, and publishes changes only after persistence
succeeds. Both features preserve runtime protocol v7 and configuration schema v9.

## Hot-zone hover hint

Introduced in schema v8, the optional `showHotzoneHint` boolean defaults to true for older settings and preserves an explicit false across normalization and persistence. It controls only the pale translucent hover hint. The engine keeps one shared input/hint frame and submits `None` to the dedicated hot-zone hint channel when disabled, hiding an existing hint without clearing edge-hide or gesture overlays. Detection, per-display actions, wheel accumulation, timings, and settings previews remain independent. Request deduplication is unchanged; the option adds no worker, timer, polling, or file I/O. Protocol v7 is unchanged; current settings use schema v9.

## Per-zone geometry (schema v9)

Each global or per-display hot-zone record may include a `geometry` override: `{kind:"corner",width,height,linked}` for corners (2–128 integer physical px), or `{kind:"edge",thickness,lengthPercent}` for edges (2–48 integer physical px, 10–100 integer percent). Length stays centered. Missing geometry preserves the legacy global thickness and square corners / 40% edges; migration does not materialize overrides. Reset removes only the current zone override, and profile copies own their geometry values. Corner priority is retained even for a 100% edge. Runtime hints and input use the same clipped rectangle, while shared fixtures verify the preview implementation, signed desktop coordinates and small displays. Editing the ratio lock preserves an existing rectangle rather than forcing it square.

Protocol v7 is retained, but the frontend requires an explicit schema-v9 ready handshake before flushing configuration. Old/missing/future schema reports cannot silently apply only legacy geometry. The engine resolves one shared frame per tick for both hint and input paths and bypasses display-ID allocation when no profiles exist. New shape calculations introduce no worker, polling or file I/O. Configuration loading migrates earlier supported schemas to v9 without changing actions or timings; downgrade to old hosts is not supported.

## Window Motion (0.6.5)

Schema 9/protocol 7 retains optional incremental settings: `edgeHide.animationDurationMs` (160 default,80–800 ms), `topTriggerDistance` (48 default,8–128 physical px), `topHoverDelayMs` (600 default,200–2000 ms), and `windowDrag.updateHz` (120 default,30–240 Hz). Missing fields use defaults; both hosts and the helper clamp the same ranges and preserve explicit choices through storage and import/export. These interactions require a matching 0.6.5 helper. Turning animation off retains its configured duration and performs only the final move.

Side and bottom edges retain independently enabled distance/ratio triggers. Once a move qualifies,3 px/1 percentage-point hysteresis preserves its line and release eligibility until it moves outside the exit band. Top intent instead uses its own distance and hold time. Its 4 px blue line grows from the center to the final exposed-strip width; movement beyond 8 px restarts the hold, small jitter does not. Only an earned intent may collapse its own window within 500 ms after release, after the native move/size loop ends. If that release just maximized/arranged the window, restore it before moving to the intended hidden rectangle. Existing maximized/arranged windows remain excluded. Early release, Escape, disable, target failure, exclusions and internal display seams cannot submit.

Native movement requires actual position changes with unchanged dimensions; `GUI_INMOVESIZE` also includes resizing and is only a release-order guard. Intent tracks the complete move session, including stationary samples. Arbitrary-position moves use their actual captured target and validate the final release position; resizing and cancellation cannot leave earned collapse intent. `showPreview=false` hides the blue line but retains hold-to-tuck behavior and restore regions.

The input hook only merges coordinates and notifies on start/release. The engine consumes them at the configured rate limit, subtracts processing time from its sleep budget, and skips unchanged rectangles while preserving active input arbitration. Final release/cancel updates are never deduplicated. SetWindowPos remains outside the hook and retains the targetZ-order. Invalid-window pruning stays on the existing one-second schedule. No additional drag worker or keyboard hook is introduced. Actual cadence remains bounded by Windows and application processing.

Desktop shell classes `Progman` and `WorkerW` are normal leave targets despite covering a monitor; they do not pause auto-hide as temporary fullscreen overlays do. A foreground activation restore records a pointer already inside its restore region before animation begins, so leaving during a slow animation still arms recollapse. Activation from outside the region continues to wait for pointer entry, and temporary capture/fullscreen protection and the foreground-open option remain intact. Settings place common switches/bindings before numeric tuning, with the same three-segment presets above custom inputs.

## Window Layout Snapshots and Navigation Preferences

Window layouts are protocol-v7 runtime requests, not schema-v9 settings. The helper captures ordinary visible top-level windows and excludes transient, shell and tool surfaces; no native HWND, X11 Window or CGWindow ID is persisted. Restore matches process name, class name, title and a geometry-stable occurrence, then re-checks the process, class and title identity immediately before applying state so duplicate Edge or VS Code windows cannot be redirected by a stale enumeration. Windows also retain the native normal placement and minimized state, allowing minimized windows to be restored. Missing targets are counted as `skipped`; per-window failures are returned in `errors` without aborting the remaining entries. Windows and X11 implement the supported state changes; macOS may return an item error for unsupported maximize/topmost/minimize operations, while Wayland and unsupported platforms return an explicit runtime failure. The `helper.ready.platform.capabilities.windowLayouts` flag is required before the host enables the panel, so an older helper is shown as unavailable instead of timing out silently.

Capture and complete restore batches enter the bounded queue in `helper/src/core/window_layout.rs` and run on the engine thread that owns edge-hide state. The WebSocket thread waits for the result rather than moving windows alongside the state machine. Capture replaces temporary native topmost flags with the controller's original topmost value for every managed window, including animation and cleanup states. Confirmed collapsed windows also retain `edgeHidden`, their expanded rectangle and no native placement rectangle; duplicate identities are numbered using that expanded geometry.

Each restored target first releases its existing edge-hide state through a confirmed cleanup, then applies the snapshot. When the master switch and edge hiding are enabled, an `edgeHidden` target is immediately collapsed through the ordinary edge/topology/geometry checks and confirmed before it counts as restored. A currently collapsed window still takes this path, since its saved edge or rectangle may differ. Cleanup, placement and recollapse failures become per-window errors; cleanup failure retains recovery ownership and the original topmost value. Disabled edge hiding leaves the restored window expanded. Shutdown cleanup makes up to three passes over all pending windows, rather than processing only three commands; a failing target does not block the other targets' turns.

Legacy snapshots containing `topmost: true` cannot distinguish a genuine pin from a previously captured temporary elevation. They retain the saved value; affected layouts need to be recorded again after correcting the windows' intended topmost state. These changes add no wire fields and retain protocol v7 and schema v9.

Feature-entry order and visibility are host-local UI state under `convenient-window-navigation`; layout snapshots use `convenient-window-layouts`. They are deliberately outside `AppSettings` and helper config. Bottom navigation has at most six tabs: Center is fixed and up to five others are configurable. The default features are Hot corners, Edge hide, Gestures, Appearance and Floating stash. Move and resize is independent of Edge hide and starts in the spare row alongside Window layouts and Startup. Existing choices and order are retained. Spare entries open directly or can be dragged into a free slot. Dropping on a full row gives visible feedback without changing the saved order. Bottom tabs and composer bubbles render icons through the shared `NavGlyph.svelte` component, so the two surfaces cannot drift. Both hosts keep the navigation and layout modules byte-identical, with storage differences isolated to the host adapter. The composer uses runes because its measured-width layout must re-render when `bind:clientWidth` changes; legacy reactive statements did not track state reads inside helper functions, which left bubbles sized from the 220px fallback on first paint.

## Settings focus and scrolling

Custom switch checkboxes remain native and keyboard focusable. Each transparent input is positioned within its own label with matching focus/hit bounds, so it moves with the visible control when a settings pane scrolls. Positioning an input against an outer ancestor leaves it off-screen and can cause native focus to scroll the whole drawer, shifting the pane out of view. The same positioning and visible focus indication apply to master and mini switches. Settings retain one inner scrolling pane; browser validation must check the fixed header, full-height pane, outer scroll offsets and reachable final controls after mouse and keyboard input.

## Product Boundary

```text
Standalone desktop (Tauri 2 + Svelte) ----\
                                           > shared localhost protocol -> Rust helper
Host integration (Svelte + preload) --------/
```

This repository is authoritative for the standalone desktop and the helper. Host integrations consume it as a submodule and supply only their host-specific adapters.

## Experimental Taskbar Appearance

The Appearance navigation item opens a shared `TaskbarAppearance.svelte` panel. Global settings remain in the top-right circular gear control between the master switch and theme control. The panel previews transparent, acrylic and tinted materials, but the preview never applies a system change; activation is direct and the Explorer risk note stays in the expandable prototype notes.

The current schema v9 retains the optional `taskbarAppearance.enabled`, `mode`, `opacity`, `tint` and `showBorder` fields introduced in schema v8, defaulting to a disabled transparent preset. Actual activation requires both the global master switch and this opt-in. `helper/src/platform/taskbar.rs` owns a dedicated native worker thread, while `helper/native/taskbar-appearance.cpp` selects an independently implemented Windows x64 backend: XAML Diagnostics for Windows 11 22H2+ and a runtime-resolved `SetWindowCompositionAttribute`/`ACCENT_POLICY` compatibility path for Windows 10 1903 through Windows 11 21H2. Input/window state machines do not wait for either backend initialization. The optional `taskbar.status` event, introduced in protocol v6 and retained in current v7, reports `{ state, available, materials, backgrounds, backend?, errorCode?, terminal?, retryable? }` separately from durable configuration acknowledgements. An applied state only confirms a successful background policy/brush write, not visual compatibility.

The Windows x64 build uses MSVC and the Windows SDK to compile a static-runtime DLL, embeds it in the helper executable, and materializes a content-addressed immutable DLL in the helper data directory only after opt-in. No additional release asset or download allow-list entry is required. Other platforms retain an explicit unavailable state.

Transparent mode clears the background without tint; solid mode uses a tint brush with user-selected opacity, while acrylic mode uses `AcrylicBrush` with `Backdrop` and a separate tint-opacity parameter. Legacy enabled-only configuration preserves the original transparent background and hidden border. Material capability discovery prevents an older boolean-only helper from claiming support for the new modes. Shared parameters are read as coherent bounded snapshots.

The component locates background/border rectangles under `Taskbar.TaskbarFrame`, saves their original brushes, queues changes on the owning UI thread, and requests restoration on disable, normal shutdown, or controller process death. Disable is asynchronous and retains the controller for re-enable; only shutdown/rebind detaches. A compatible pinned resident can adopt a new helper's v2 mapping through its exported attach entry (or the known 0.6.3 v2 hook), preserving the same watcher and original brushes. Only a marker that no longer identifies a loaded module may be removed; a loaded incompatible component is rejected rather than creating a second watcher. The per-user mutex and resident owner-process handle guard live conflicts. Known TranslucentTB/Windhawk processes stop application with an explicit conflict state; retry after the competing tool exits. Explorer PID or taskbar-window recreation triggers rebind. Temporary initialization failures use four bounded backoff retries and a `recovering` status; exhausted, unsupported, conflict, component-missing and connection-timeout states remain terminal errors until an explicit retry. Taskbar recovery never requests elevation, stops other tools, or restarts Explorer.

This is a disabled-by-default technical prototype. Native compilation and the disabled ABI path are tested; real Windows 10 classic rendering, Windows 11 XAML transparency/acrylic rendering, icon clarity, multi-monitor/auto-hide behavior, Explorer restart, and abnormal-exit restoration still require explicit runtime acceptance. The classic path restores the system-default Accent policy on disable as a best-effort fallback because the private API has no reliable cross-process original-policy getter. Classic enumeration, application and restoration are restricted to the resident Explorer PID; dirty notifications are forwarded to the verified resident module after helper replacement. Its border is system-managed and the UI disables the XAML-only border option. Backend capability is queried once from the OS build and reported as optional `backend: "classic" | "xaml"`, rather than advertising materials on every Windows build. Theme brush reinitialization is observed, but visual compatibility must not be inferred from successful API calls. Transient failures use a bounded retry budget; unsupported, conflict and exhausted states stop automatically and require an explicit retry.

### Administrator controller / ordinary Explorer IPC (0.6.4)

A mapping created with default object security by an elevated helper could inherit a high integrity label, preventing medium-integrity Explorer from opening the read/write `FILE_MAP_ALL_ACCESS` acknowledgement channel. [`helper/native/taskbar-shared-security.h`](../helper/native/taskbar-shared-security.h) supplies the production mapping and same-user control lock with an explicit current-user + SYSTEM DACL and a Medium `NO_WRITE_UP` integrity label. It changes only these IPC objects, not the helper process token or executable permissions, and does not grant Everyone access. Failure to construct that descriptor is an initialization error, not a reason to fall back to a permissive ACL.

The native regression checks the actual kernel mapping label/allow-list, ordinary-caller writes, and denied low-integrity impersonation writes. It does not inject into real Explorer. Passing an object-security test does not establish XAML rendering, administrator-switch restoration, or mixed-DPI/multi-monitor acceptance. These remain interactive checks.

## Source Layout

- `apps/desktop/`: reusable Svelte UI, typed host bridge, and Tauri 2 host.
- `helper/`: platform-independent core, IPC, storage, and platform adapters.
- `helper/src/platform/windows/`: complete Windows implementation.
- `helper/src/platform/macos.rs`: macOS Accessibility, Core Graphics, and permission-gated input/capture boundary.
- `helper/src/platform/linux.rs`: Linux X11/EWMH boundary; Wayland is detected and degraded.
- `scripts/`: reproducible development, packaging, smoke-test, and artifact-audit entry points.

Platform-specific behavior stays behind the helper adapter boundary. Core code must not accumulate host checks or new Linux/macOS conditional branches as a substitute for platform adapters. The `helper.ready` payload includes `platform.system`, `platform.architecture`, `platform.session`, and boolean capability fields (`globalInput`, `windowControl`, `windowTopmost`, `windowLayouts`, `screenCapture`, `ocr`, `audio`, `systemActions`, `edgeHide`). Hosts must display unavailable capabilities and continue only with actions the helper reports as supported.

## Host Bridge

Shared UI code depends on a typed bridge for lifecycle, configuration, token access, file dialogs, external links, diagnostics, and host actions. Protocol v7 emits `host.action` with generic kinds and values; the uTools adapter maps redirect actions to its host API. The helper accepts the legacy `utools-redirect` configuration value as an alias, while normalized helper state uses `host-action`. The standalone adapter hides uTools-only actions while preserving unknown action records loaded from schema v8 configuration.

## Configuration Ownership

The shared schema v9 `edgeHide.keepExpandedWhenForeground` setting defaults to `false`, so a collapsed-or-expanded window follows the normal restore delay. When the setting is enabled, an expanded edge-hidden window stays open while it is still the active foreground window. `edgeHide.showRestoreHint` defaults to `true`; disabling it hides only the pale collapsed-window outline while preserving the pointer restore hotzone. Missing fields preserve the prior behavior, while an explicit `false` survives host normalization and helper deserialization.

Edge-hide movement uses a short ease-out transition rather than an instantaneous rectangle jump; intermediate frames preserve the restored window size and the final frame reapplies its original topmost state. A transient foreground surface or a non-maximized surface covering a monitor (for example a screenshot-selection overlay) does not start the expanded-window leave timer, and a cursor inside the live expanded window clears that timer even when foreground-hold is disabled. Shutdown restoration remains immediate so lifecycle cleanup is not delayed by animation.

Startup UI queries carry a generation so a late read cannot overwrite a newer write or refresh. If both a tray write and its state re-query fail, the tray returns to its last confirmed selection and the settings window shows the error rather than implying success.

## Interface Language

`apps/desktop/src/i18n.ts` is the single source of truth for every user-visible string in the desktop settings window. The same module is mirrored byte-for-byte in the uTools plugin front end, so both hosts show identical copy and neither can drift on its own; the "no bare Chinese text nodes" rule for Svelte templates is what keeps English from silently regressing.

- The interface language follows the Windows display language when the user has never chosen one (`zh*` → Chinese, everything else → English) and the explicit choice is stored under the shared `convenient-window-language` localStorage key.
- Status text is stored as dictionary keys (for example `"helperSync"`) and translated at render time, so switching the language also retranslates the message already on screen.
- Protocol 7 reports errors as `{ code, details, requestId? }` in `runtime.error` and `adjustment.updated.error`. Hosts translate the stable `code`, use a generic localized fallback for unknown codes, and keep `details` for diagnostics. Request failures return only to the requesting socket. The error-code contract is covered by `tests/fixtures/runtime-errors.json`.

`helper.ready` reports `protocolVersion: 7` and `schemaVersion: 9`. A `config.update` payload contains `{ protocolVersion: 7, revision, config, gestureLabels? }`; `config.schemaVersion` must be 9. Other versions are rejected before storage or application. `config.applied` retains `requestId`, `revision` and `adjusted`. `gestureLabels` maps configured IDs to translated overlay labels, is capped at 80 non-control characters per label, and is excluded from storage. Hosts resend it on reconnect or language changes.

Schema 8 identifies built-in gestures by their five reserved IDs; an absent `name` selects the dictionary default and an explicit name overrides it. Schema 7 and earlier remove only names matching a reserved ID and a known historical default; other names and actions survive. Those schemas did not record whether a default name was explicitly chosen. The migration is idempotent and rejects future schemas before normalization. Shared migration cases live in `tests/fixtures/i18n-migration.json`. Historical-name rules remain frozen while old settings imports are supported; new translations never enter that table. `gesture.recognized.name` carries an override or `null`; hosts resolve display names by ID. `runtime.status` uses `gesture_not_recognized` or `window_topmost_changed`, with `{ title, topmost }` parameters for the latter.

The desktop host and helper never write the same file:

- The desktop host is the only writer of `<app-data>/desktop-settings.json`. This is the UI's authoritative settings snapshot.
- The helper is the only writer of `<app-data>/helper-data/config.json`. This is the last runtime configuration it accepted.

The UI awaits a successful durable desktop-settings write before sending that exact revision to the helper. Migration uses the same atomic writer and rolling `.bak` file; later saves replace that backup. A failed write is visible to the UI and is never applied to the helper. On first launch after upgrading from the early shared-file layout, the desktop host copies the legacy helper configuration into `desktop-settings.json` only when the new file does not exist; it never overwrites an existing desktop settings file.

## Shortcut recording and click targets (0.6.5)

Windows input installs `WH_KEYBOARD_LL` on the existing mouse-hook thread. Outside recording it passes keys through. An authenticated connection starts/cancels a UUID session with `shortcut.record.begin/cancel`; capability `helper.ready.shortcutRecording` is optional under protocol v7/schema v9. `shortcut.recording` events carry sessionId, phase (started/progress/committed/cancelled), value/hint and reason. Unavailable begin requests are correlated with requestId. Other connections cannot cancel or replace a session. Escape, focus loss, outside clicks, 15-second timeout, disconnect and helper stop cancel it. Progress/terminal events use an eight-entry mailbox; consumed key-down/up remain paired after cancellation, and helper-tagged keyboard injections pass through. Unsupported keys never save partial combinations. Older/non-Windows helpers retain browser recording; secure system combinations such as Ctrl+Alt+Delete are not capturable through this path.

Recording pauses the helper's own hot-zone, gesture and drag actions. Hosts cancel on focus/visibility/connection changes, outside control interaction and component teardown, and reject late results by session ID. Shortcut display drafts and override references synchronize by display, region, trigger and modifier variant, including import/reset and topology changes. Independent triggers may emit the same shortcut; these are output actions rather than competing global registrations.

Mouse press count, modifier sequence and original foreground HWND use one coherent fixed snapshot per button. For click dispatch only, existing Win+Up/Win+Down bindings act on that validated HWND: maximize, restore a maximized window, or minimize a restored one. Shell/tool/expired targets fail visibly instead of redirecting to another foreground window. Other custom shortcuts, hover and Show Desktop keep their keyboard/global behavior. Window calls stay outside the hook.

## Gesture settings navigation (0.6.4)

Gesture settings use the library as the single selection surface and its New button for creation; no redundant three-card overview is rendered. Removing those shortcuts does not change templates, recording, recognition, action binding, or screenshot settings, and adds no runtime work.

## Number drafts and pinned-image placement (0.6.4)

`number-setting.ts` separates incomplete numeric input from normalized settings. Valid in-range integers persist through the existing path; empty, incomplete, or out-of-range input remains a draft until blur or Enter. Changing display, hot zone, or trigger discards the old context draft. Monitor-specific hot-zone controls wait for an actual helper-reported display identity instead of writing a temporary placeholder profile. Cold-start editing can therefore be briefly unavailable.

The current schema v9 retains optional `ocr.pinOffset` (introduced in schema v8), default true when absent; host normalization also defaults invalid input to true, while the helper still requires a boolean; explicit false survives both host normalizers and helper deserialization. Pinned images start at the capture's original physical-pixel dimensions and signed virtual-desktop origin. True offsets the origin 16 px down/right; false covers the capture in place. No initial fit-to-screen scaling is applied, so large or edge-adjacent images may extend beyond the screen. Manual move/resize remains available; OCR still reads the original pixels. Topmost pin tracking checks stacking order even without a position change and keeps a pin immediately above its owner, not above unrelated higher windows.

## Runtime Center

The runtime center presents a compact running/off/starting/disconnected/error/missing state and two aligned grey master/helper cards with short descriptions. Permission controls are only in the top-right Settings panel. Technical platform, version, path and diagnostics data are in an initially collapsed details section. Errors and unknown permissions stay visible outside that section. Feature controls use the same lifecycle operation as the master switch. The login administrator-request preference is separate from the current helper permission state.

## Helper Lifecycle

Each host starts the helper with an absolute `--data-dir` owned by that product. Authentication tokens, runtime configuration, usage data, and logs remain separate between products. A platform-native single-instance lock (the `Global\ConvenientWindowHelper` mutex on Windows and an exclusive runtime/cache lock file on Unix) prevents both products from running helpers concurrently; the losing process logs `HELPER_INSTANCE_CONFLICT` and exits nonzero so the host can show a stable error.

The engine keeps its original shutdown receiver from construction and checks queued shutdown before input-hook initialization and each processing cycle. Re-subscribing at startup would discard an early authenticated stop; startup/stop races must not wait for another notification.

The desktop package resolves a platform-native helper payload. Windows includes the helper EXE and all GNU runtime DLLs required by that exact build; macOS and Linux use an executable Unix helper and never reuse Windows paths or launch commands. On Windows, the Tauri process assigns ordinary-permission desktop-owned helpers to a Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`; elevated helpers use the owner-handle/creation-time and stop-event boundary below; Unix hosts use the same authenticated stop/ownership boundary without assuming a Windows process primitive. Cleanup never searches for or kills helpers by executable name, so a separately owned uTools helper is outside the desktop lifecycle boundary.

The NSIS pre-uninstall hook signals `Local\com.ximizhou.convenientwindow.shutdown` and waits briefly for the desktop process to use the same guarded shutdown path before files are removed. Tray quit, Tauri exit events, and uninstall converge on a one-time shutdown guard. Closing the main window only hides it. Optional startup registration is exposed in Settings and as the checked start-at-login tray item; both use the same native operations. Autostart launches with `--autostart` and keeps the settings window hidden. Windows can add the separate login administrator request described below.

Automated runtime tests may set the absolute `CONVENIENT_WINDOW_DATA_DIR` override. In that mode desktop settings, helper data, and WebView data all stay below the explicit root. Production startup uses the platform application-data path.

Edge-hide state keeps the target edge and restore geometry across monitor changes. The helper enables a restore strip and its pointer hotzone only when the restore rectangle still intersects the current monitor topology, its edge remains exposed on the virtual desktop, and a visible live window still matches the hidden rectangle. Empty or changed monitor snapshots, failed platform queries, externally moved, hidden, or minimized windows, and removed displays therefore cannot leave either a stale pale outline or an invisible hotzone. Initial and repeated collapse commands remain unconfirmed until that live-geometry check succeeds; an expand command likewise remains unconfirmed until the live window reaches its restore rectangle. A mismatch enters a hint-free cleanup state, and cleanup or batch-restore failures back off and retry instead of losing the original topmost state. After a topology change, the helper relocates a window that remains at its old collapsed geometry, including when an added display turns the old outer edge into a seam, or adopts the expected new geometry when Windows already moved it. A relocation is committed only after the same check; failures back off without blocking other windows. Disabling or stopping the engine reclamps restore geometry, makes up to three immediate recovery attempts, and explicitly clears the final rendered hint frame.
Window-drag admission is split into a read-only low-level hook check and an engine-side resolver. The hook checks the pointer target against `windowDrag.pausedApps` before consuming the configured modifier+mouse press; a blocked target receives the original press, motion, and release unchanged. Only an allowed target reaches the engine resolver, which may restore a maximized window and start the drag session. The hook check must never mutate window geometry.

On Windows, one foreground snapshot retains both the raw HWND and the filtered visible window information. Hidden tray-menu owners are excluded from window candidates but remain available to the activation tracker. When the previous foreground window is destroyed, hidden or minimized, activation-based edge restoration is suppressed for the existing 250 ms fallback interval, including intermediate or empty foreground samples. The controller records the new foreground during suppression so an expired guard cannot trigger a delayed expansion. Hovering the exposed strip still restores normally; activation from a visible live window remains supported. This polling guard cannot identify a complete foreground lifecycle that occurs between samples; actual application and shell activation sequences require native acceptance.

On Windows, the edge-hide loop checks `DWMWA_CLOAKED` once per observed target per tick. A cloaked window keeps its collapse state while its restore strip and pointer trigger are suppressed. The first foreground observation after a cloak does not open the window. The move-confirmation and shutdown paths still use geometry so they can restore windows on other desktops. Hot-zone overlays use their independent input and hint state across desktops.

Windows window-info queries treat a rectangle-read failure as an empty observation only when a fresh native check confirms the HWND is destroyed or invisible. Errors for live visible targets still propagate. This handles normal exit between visibility and geometry reads without entering the engine's input-failure cleanup; the foreground snapshot retains its raw HWND for passive activation tracking.

## Brightness Controls

The `brightness-adjust` action uses presets of `0.05` and `-0.05`, measured against the device's reported brightness range with a minimum step of one hardware unit. Hot zones select the display containing the trigger point; gestures preserve their target point. Wheel and slide triggers use the existing continuous-action scaling.

A background worker merges consecutive deltas for the same display and direction. Reversals retain their order so movement away from a hardware limit remains effective. Hardware access stays outside the input loop; pending state, successful readback, and failures return through `adjustment.updated`. External commands use argument arrays, bounded output, a five-second timeout, and a process group that is cleaned up on completion or timeout.

| Platform | Internal or system-controlled display | Other external displays |
| --- | --- | --- |
| Windows | WMI when supported; DDC/CI is the peer fallback | DDC/CI through Windows monitor APIs; if WMI and DDC/CI both fail, use per-display GDI gamma software fallback (70–100%) |
| Linux X11 | sysfs backlight reads and logind `SetBrightness`; requires `busctl`, systemd-logind, and an authorized local session | `ddcutil`, VCP `0x10`; install with `sudo apt install ddcutil` on Debian/Ubuntu, enable DDC/CI, and configure [I²C permissions](https://www.ddcutil.com/i2c_permissions/) |
| macOS Intel | DisplayServices loaded at runtime | Native IOKit I²C/DDC |
| macOS Apple Silicon | DisplayServices loaded at runtime | [m1ddc](https://github.com/waydabber/m1ddc) 1.2.0 or newer; install with `brew install m1ddc` |

On Windows, WMI and DDC/CI are peer hardware candidates rather than a strict priority chain. When both are unavailable, the helper applies a per-display GDI gamma ramp as a visual fallback, clamps it to 70–100% because common Intel/Windows drivers reject lower peaks, labels the feedback as software brightness, and restores the captured ramp on normal helper shutdown. This does not replace physical backlight control; enabling DDC/CI in the monitor OSD remains preferred.

Linux matches the selected RandR output's EDID to exactly one connected DRM connector and uses that connector's DDC bus. Internal backlights must belong to the connector or its GPU, with exactly one backlight and one connected internal panel on that GPU. Ambiguous matches, missing EDIDs, virtual outputs, and cloned outputs produce errors. Backlight access follows the [kernel ABI](https://www.kernel.org/doc/Documentation/ABI/stable/sysfs-class-backlight) and [logind interface](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html).

macOS addresses the selected `CGDisplayID` and rejects mirrored displays. DisplayServices is a private interface requiring regression checks after OS updates. Intel DDC validates replies and requires a unique responding I²C bus on the display's framebuffer. Apple Silicon searches `/opt/homebrew/bin/m1ddc`, `/usr/local/bin/m1ddc`, then `PATH`, and passes `display id=<CGDisplayID>` on every read/write.

Brightness test coverage and hardware acceptance requirements are in [Testing](testing.md#brightness-controls).

## Adjustment feedback

Volume and brightness share the helper's `platform::adjustment` queue and result contract. They have separate workers so display-driver latency cannot block audio. Brightness retains the selected monitor identity; audio uses the default output and binds read, write, and readback to that same device. Consecutive inputs merge only when their display and direction match. Each queue is bounded to 32 entries, and requests waiting longer than one second expire before touching a device.

Windows reuses a worker-local `IAudioEndpointVolume` and COM apartment. Device notifications invalidate the cached output on default-device, connection, state, or name changes; failures discard the session so the next input reconnects without replaying a possibly completed write. macOS uses Core Audio HAL master volume or the device's writable channel volumes. Linux requires `pactl` with JSON output and a PulseAudio-compatible server, including PipeWire's Pulse service. Linux/macOS channel updates preserve the existing balance. All backends clamp application volume changes to 0–100%; increasing volume clears mute, while decreasing it preserves mute. Device lookup and write errors propagate to the indicator.

`adjustment.updated` carries `interaction`, `sequence`, `kind` (`volume` or `brightness`), the trigger screen's `screen` bounds, `pending`, an optional `level` (`value`, `muted`, `deviceName`), and an optional `error`. `value` is the device readback normalized to its range. Each completed readback in the active interaction updates the indicator even while newer input is queued. Pending events retain that readback, including when input arrives before the engine polls the result. Switching control or monitor, or resuming after 1.2 seconds without input, starts a new interaction that rejects earlier results. `sequence` orders feedback events within the helper process.

A failure is reported twice on purpose: the helper sends `adjustment.updated` with `error` **and** keeps the classic `runtime.error` message, so host integrations with unavailable overlays can still render the reason as status text. Hosts that show the indicator ignore the duplicate; the wording of both paths comes from the shared dictionary (`adjustmentFailed`, `adjustmentMuted`, `adjustmentPending`, `adjustmentReading`, `adjustmentVolume`, `adjustmentBrightness`).

The Tauri Rust host maintains its own authenticated subscription while its managed helper runs. A dedicated Svelte entry point (`hud.html`) renders one hidden, non-focusable, click-through window. The settings WebView does not route these events. Host revisions order live events, initial snapshots, expiry, and helper reconnects; the frontend acknowledges rendering before the host shows the window. First-use pending feedback stays hidden for 250 milliseconds; readbacks and failures appear as soon as rendered. Repeated input in the same interaction does not restart this delay. The indicator appears near the bottom of the trigger display, remains for 1.2 seconds after success or 3 seconds after failure, and updates in place. Pending feedback expires after 15 seconds. The indicator responds only to this application's actions.

Repeated feedback with unchanged visible content extends the deadline without another WebView update. Monitor placement is resolved for a new interaction, screen, or scale factor; native size, position, and visibility calls run only when those values change. Idle timer checks stay off the main thread. The progress bar uses a transform transition so intermediate animation frames do not change layout.

The current Linux input and monitor backend requires X11. Wayland support needs its own input and overlay integration. macOS window positioning and fullscreen behavior still require native machine verification.

## Platform and Release Boundary

| Host | Runtime boundary | Acceptance status | Explicitly unavailable |
| --- | --- | --- | --- |
| Windows 11 x64 | Complete helper and desktop behavior, including OCR, edge hiding, and topmost controls | Release-accepted | None in the current P0 scope |
| macOS x64/arm64 | Accessibility-gated global input/window control; Core Graphics monitor and screen capture; Core Audio volume via `platform/macos_audio.rs` | Cross-compile check; native permission, audio, and window smoke pending | OCR, edge hiding, arbitrary-window topmost |
| Linux x64 X11 | X11 global input/window control, RandR monitors, EWMH topmost, X11 capture, volume through `pactl` | Cross-compile check; native X11 runner and audio smoke pending | OCR, edge hiding |
| Linux Wayland | Session detection and capability reporting only | Degradation behavior tested; no false-ready support claim | Global input and arbitrary-window control unless a future portal path is proven |

The package produces a per-user NSIS installer and a portable archive for the currently accepted Windows target. The portable ZIP uses a versioned filename but a stable `ConvenientWindow-portable` top-level directory, so a new archive can replace an existing portable copy in place. Its settings stay under the Tauri `app_local_data_dir`; the executable directory contains only the runtime payload. macOS/Linux assets stay out of release manifests until native runner and real-machine acceptance records their exact binary, size, and SHA-256. Public GitHub Releases use immutable final-version assets: a clean `main` build is published as a Pre-release for online acceptance, then promoted in place. Automatic updates and trusted commercial code signing are not implemented.

The product name is `Convenient Window`; the identifier `com.ximizhou.convenientwindow`, executable name and application-data directory remain stable. Windows upgrades validate the legacy registration and keep the existing installation directory, then remove the old uninstall entry and matching shortcuts after installation succeeds. Startup migration accepts only entries targeting that same executable path, preserves Task Manager's disabled state, writes the new entry before deleting the old one, and can retry after interruption. Registry migration failure does not block application launch. These legacy identity rules remain isolated in the Windows adapter and installer hooks.


Edge-hide animation is controlled by the optional `edgeHide.animationEnabled` preference (default true). Disabled transitions write the final geometry/topmost state once; cleanup transitions are always immediate. Trigger conditions, collapse/restore delays and the controller acknowledgement flow do not change.
## Optional administrator helper on Windows

The desktop remains at ordinary user permissions. The administrator control under top-right Settings can restart its helper with `ShellExecuteExW` and the `runas` verb. This mode switch lasts for the current helper session and does not change the separate login preference; automatic recovery starts an ordinary helper without requesting UAC. Cancellation or a confirmed failed elevated launch restarts the ordinary helper and reports the cancellation/fallback. A replacement is started only after the previous owned process has exited. An unconfirmed elevated launch (`adminLaunchUnconfirmed`) blocks fallback and further starts rather than risking a duplicate helper or repeated UAC.

The authenticated protocol-v7/schema-v9 `helper.ready` message includes `processId`, `elevated`, and `desktopManaged`. These report the actual helper PID, token elevation, and enabled owner binding; the retained `desktopManaged` name is not a product-identity assertion. The supervisor checks the owned process ID, authentication, and protocol before accepting readiness or issuing shutdown. Permission-switch errors query actual running/elevation state again; if that query fails, the frontend uses unknown (`elevated: null`) rather than a previous cached boolean. An unconfirmed state is not evidence that an old elevated helper stopped. An ordinary helper remains in the desktop's kill-on-close Job Object. An elevated helper monitors the desktop process handle and creation time, and listens for a per-launch stop event. Owner exit or that event requests graceful shutdown, with a bounded exit fallback if runtime cleanup stalls.

Managed helpers send `desktop.command` events instead of executing configured commands. One authenticated native desktop listener handles those events, independently of the settings WebView, and launches commands with ordinary permissions. It must reconnect only to the same owned helper PID, honor cancellation during reconnect, and avoid duplicate execution. `desktop.command.data` is `{ "command": "..." }`; it is not a public elevation API. In this route `action.triggered` records dispatch, not successful child-process completion. An elevated standalone helper rejects command execution. When the desktop itself was manually elevated, existing window/input features retain inherited permissions, while permission switching and command execution are refused. Launch the desktop normally to use those features.

Administrator mode is Windows-only and does not support protected processes. The current helper mode is not stored in the settings schema; the Windows login request is stored separately in startup registration. No scheduled task is created; startup launches the ordinary-permission desktop, which requests helper elevation through UAC. Other host adapters must independently verify their ordinary-permission command broker and owner-lifetime integration; the desktop implementation alone is not their runtime evidence. The single-instance lock and fixed port `56873` remain shared, so permission switching never takes over another host's helper. UAC, multi-monitor/DPI, and taskbar restoration remain per-environment real-machine acceptance items; stable promotion does not fill missing individual records.

### Login administrator request and startup registration

The Windows desktop preference **Request administrator access at login** is off by default. Enabling it writes the current executable's quoted command with `--autostart --request-admin` to the current-user `Run` entry named `Convenient Window` and also enables startup. Disabling only the request changes an owned command back to `--autostart` without removing startup or clearing Task Manager's disabled override. These registry changes do not switch the running helper's mode and do not invoke UAC.

Only a desktop process launched with both arguments arms a one-shot login request. The first helper-start request consumes it and uses the existing guarded permission-switch path. Later requests do not rearm it; automatic recovery creates a new helper in ordinary mode, while an already running owned helper is reused in its actual mode. A foreground launch, `--autostart` alone, or `--request-admin` alone does not arm the request, even when startup registration contains the preference. A cancelled or confirmed failed request may recover an ordinary helper, but an unconfirmed launch or unconfirmed previous-process exit cannot start a replacement. The preference requests authorization at startup; it does not bypass UAC or make the interface, command broker or subsequent recovery elevated.

Startup readback checks both the registered executable command and Windows `StartupApproved\Run` state. Task Manager can disable startup while leaving `--request-admin` in the `Run` command. Re-enabling startup through the app retains that owned command's administrator argument and clears its disabled override instead of deriving the preference from the inactive checkbox state. In contrast, explicitly disabling startup in the app removes the matching `Run` and `StartupApproved` values, so a later plain re-enable defaults to an ordinary login start.

Removal is scoped to a recognized startup command whose absolute executable path matches the current executable, case-insensitively. Disabling startup from another installed or portable copy must leave the registered copy's command and approval value untouched. The per-user entry name is shared; this is an ownership check, not independent startup registration for every copy. Registry regressions use isolated temporary keys to exercise administrator-argument preservation, disabled-state handling, owned removal, repeat removal and other-copy preservation without altering production startup entries.

Native startup writes are serialized and run off the UI thread. Updates refresh the tray checkmark and emit `startup-changed`; Settings rereads startup and login-request state after changes and on window focus. Read failures remain unknown rather than being shown as disabled or as an old successful value. Tray quit, desktop exit and owner death retain the same owned-helper cleanup boundary for both permission modes. The [first-stage manual checklist](testing.md#login-administrator-request-first-stage-manual-acceptance) is still required; registry and mocked-UI tests do not establish real-user UAC, actual login, Windows 10 compatibility or packaged upgrade/uninstall acceptance.
