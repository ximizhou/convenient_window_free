# Testing

## Motion and interruption

Switch between the gesture pane and a narrow pane, reverse a close halfway through and immediately drag the divider. Check the edge position and hit targets during the change. Use Escape to dismiss one layer at a time. Close and reopen settings groups with the keyboard and verify that unsaved text stays intact. Test both themes, a short landscape viewport, narrow and wide layouts, and a live change of the system motion preference.

With a long startup list, filter while items are arriving, press End, then repeat with Home or a new filter. Verify focus, scroll extent and expanded commands after resizing. Measure first use separately from repeated interactions and check frame intervals, layout time and long tasks. Use a disposable Windows window to verify edge reversal, delay, topmost state and final placement with animation disabled.

## Homepage screenshots

The English and Chinese galleries show the desktop 0.6.17 production UI with simulated host and helper responses. Display names, window layouts, shortcuts and usage counts are examples. These screenshots document the interface. Native behavior requires separate Windows checks.

The two DSH panels show plugin [0.3.8](release-notes/dsh-0.3.8.md) in an isolated Windows installation of DSH 0.4.0-rc.1. All 27 installed files matched the [release archive](release.md#dsh-plugin-releases). The workspace was empty. The capture session stopped its helper, closed its host and verified that the helper port was free.

## 0.6.17 formal release checks

The formal desktop, helper and DSH releases were promoted on December 27, 2026. DSH compatibility checks passed for `0.4.0-rc.1`, the plugin suite passed 77 tests, the package gate passed 22 tests, and the released TGZ passed installed-package and native status verification. The current daily uTools helper owns port `127.0.0.1:56873`, so a second full UI run was not forced over the user's process. The earlier isolated desktop acceptance on the same host passed installation, sidebar loading, restart and removal. npm `0.3.8` was not published, so npm discovery is outside this release's verified surfaces.

## DSH 0.3.5 on Windows x64

On December 18, 2026, the [0.3.5 release archive](release-notes/dsh-0.3.5.md) passed four isolated desktop runs. Both `0.3.0-rc.4` (Windows stable and npm next) and `0.3.0-rc.3` (npm latest) passed fresh installation. Two more profiles started on `0.3.0-rc.2`, one with plugin 0.3.4 and one with 0.3.3. Both upgraded directly to 0.3.5 on rc.4 and preserved settings and layout exclusions.

All 27 installed files matched the same archive in every run. Checks covered sidebar loading, navigation, language switching, import preview, helper startup, minimizing, restart and removal. The Windows listener kept the same process ID while minimized and after restore.

Two initial rc.4 runs hit the test's five-second status deadline. The desktop test now uses the panel's uncached GET and 15-second deadline, logs reads over one second and checks the helper independently while minimized. Fresh installs recorded reads of 5.259 seconds on rc.4 and 5.595 seconds on rc.3. The cause of the delay is unresolved.

## DSH 0.3.4 on Windows x64

On December 15, 2026, the [GitHub archive](release-notes/dsh-0.3.4.md) passed both a clean install and an upgrade from 0.3.3 in isolated DSH `0.3.0-rc.2` profiles. All 27 installed files matched the archive. Checks covered the sidebar, language switching, the separate move/resize and edge hiding controls, import preview, minimizing the host, restart and removal. These checks used the downloaded archive, not the community catalog.

## DSH 0.3.3 on Windows x64

On December 14, 2026, we tested the [0.3.3 archive](release-notes/dsh-0.3.3.md) in two isolated desktop profiles without version exemptions:

- **Fresh installation:** DSH `0.3.0-rc.2` installed the package offline. All 27 files matched the archive, including the native host and the pinned 0.6.14 helper files.
- **Upgrade across hosts:** DSH `0.3.0-rc.1` ran plugin `0.3.2` and saved settings and layout exclusions. In the same profile, DSH `0.3.0-rc.2` installed `0.3.3` without uninstalling the old plugin. The saved preferences survived and all 27 installed files matched.

Both runs verified the sidebar, language switching, import preview before confirmation, background operation while minimized, restart and removal. The adapter suite passed 72 tests, the package and release suites passed 29 after the workflow fix, and the native lifecycle check passed. These runs did not test community marketplace installation or repeat the older `0.2.2` host matrix.

After publication, DSH `0.3.0-rc.2` installed `dsh-convenient-window@0.3.3` from the official npm registry in a separate profile with an empty cache. The enabled bundle list, lockfile integrity and all 27 installed files matched the verified release.

## Development checks for 0.6.14 and DSH 0.3.2

- Exercise same-app icon numbering, the 70% overlap boundary, edge docking, mixed DPI and the opt-out. Run the ignored `measure_avoidance_with_thirty_icons` test separately in release mode to measure placement cost only.
- Test import cancellation, invalid and newer formats, backup failure, restore and stale acknowledgements. Verify that a rejected replacement cannot be retried as an ordinary save. Check the narrow English view and Chinese desktop view.
- Record an occupied layout shortcut, cancel or replace it, then undo. Test duplicate legacy bindings and concurrent DSH tabs. Verify background bindings after closing the recording tab, including an unclean disconnect.

## 0.6.13 Windows x64 release checks

See the [desktop notes](release-notes/0.6.13.md) and [DSH 0.3.0 release verification](release.md#dsh-plugin-releases). The DSH desktop run used `0.2.2-rc.5`, not `rc.1`. The following checks are a regression checklist, not a claim that every hardware combination was tested.

Check first hover and exit without clicking, drag and re-stash, restore with the close bubble, and verify that only the outer rim is excluded by default. Click and hover in the center, transparent logo holes and white interior; all should work. Check the full-tile option and the independent close bubble. Test screen-edge docking and separate icon and window opacity settings across displays. Use isolated profiles for WebDAV upload, conflict handling, download and restore. Check that display mappings and the local master switch survive download. Test the downloaded installer and portable archive separately.

Use a fresh window for the first hover. A foreground state inherited from before stashing is not a click. Verify that a press inside the preview keeps it open while active. Moving the window must not end the stash. Test a drop short of the edge as well as one touching it. For WebDAV, test competing changes on both devices and recheck the remote state after a write timeout before retrying.

## DSH 0.2.1 accepted package

On December 2, 2026, the user accepted the Windows x64 candidate built from `00a2d80bb217f8dd5444cd0f9dc91c0f78b9ea94`, including the fixes contributed by @zeki520 in PR #36. Its 27-file archive is 6,369,098 bytes, SHA-256 `85c2ac77f51c1378edd94f793442ec9244a9a6f42891e4fc2f911233cd891b23`. This supersedes the earlier 0.2.1 candidate built from `56f194d`; the two archives must not share acceptance evidence.

The normal native build, `prepack` and `npm pack` gates passed without bypassing validation. DSH and package-helper tests passed 81 cases with no skips; desktop tests passed 387 cases across 39 files; Svelte reported zero errors and warnings. Native lifecycle, offline package installation, source-input and bundled-helper verification passed. The installed native status probe ran with an ordinary token and exited gracefully with code 0.

Actual DSH isolated 0.2.0 upgrade acceptance passed installed-file equality, settings and locale persistence, navigation, minimized background operation, restart and removal. The first run hit `Failed to fetch` when requesting state after switching to the Plugins page; an unchanged second run passed the complete scenario. The transient failure's cause remains undetermined and is retained as a limitation. Real UAC/login, multi-monitor/DPI and long-running behavior are not certified by these automated checks. Public GitHub and npm publication remain separately verifiable states.

After official npm publication on December 2, 2026, an anonymous registry download matched the accepted archive above byte-for-byte, `latest` resolved to 0.2.1, and a new isolated DSH profile installed the fixed version from the official registry. All 27 installed files matched the archive. GitHub's three formal assets had also passed anonymous hash verification. These online checks did not modify the user's daily profile or rebuild the accepted package.

## DSH 0.2.0 candidate

The [DSH 0.2.0 pre-release](https://github.com/ximizhou/convenient_window_free/releases/tag/dsh-v0.2.0) bundles product/native/helper 0.6.12, built from clean commit `e3c783dbdbfd637f6ded8d2ede024b142d83a95b`. The 26-file archive is 6,364,890 bytes with SHA-256 `d1825fbad7c7b927489606d01701283015ba15bb9f4b424d62877f5760e3fb62`. On November 30, 2026, adapter tests (14), native lifecycle checks, fresh installation and direct same-name upgrade from the accepted beta.3 archive passed on Windows 11 x64 / DSH 0.2.2-rc.5. Installed bytes matched the archive; settings and exclusion preferences survived the upgrade. GitHub attachments, npm publication, market availability and user acceptance are separate states.

The desktop acceptance script completes the host's welcome flow immediately after each launch, including initial profile creation: it selects the API setup entry and **Configure later**, then requires the plugin shell before proceeding. It never supplies an API key. Each test uses its own isolated profile; a new run still checks onboarding rather than inheriting a completed user profile. Failed onboarding saves a screenshot and fails the run. A visible API prompt during this short transition is expected; a persistent prompt must not be bypassed by weakening acceptance checks.

These test-script and documentation changes do not alter or rebuild the accepted archive, its build commit or release tag. Real login/UAC, multi-monitor/DPI and everyday window behavior still require user acceptance.

## DSH 0.2.0-beta.3 acceptance

Accepted package source: `9021bdc9ed346492f9bbfdd1ea23e3e823173d96` (`dsh-v0.2.0-beta.3`). The Windows 11 x64 / DSH 0.2.2-rc.5 package contains engine 0.6.11. On November 24, 2026, the adapter suite passed 14 tests; native lifecycle checks and an isolated DSH installation/old-name migration passed. The 26 installed files matched the accepted archive byte-for-byte. A fresh profile installed the npm beta from the official registry; GitHub and npm downloads matched the accepted 6,352,237-byte tarball with SHA-256 `c06691a5a736e455c2c26486e6f030d62cf78bc64f8585c876183d68c14aae2e`.

The user reported local acceptance. Automated checks covered settings acknowledgements, language switching, tab/minimize persistence, restart behavior, ownership and cleanup, with cancelled native confirmation dialogs. They do not certify actual login/UAC approval, every multi-monitor/DPI arrangement or all taskbar/OCR effects. Other DSH versions and live market installation need separate evidence.

The earlier DSH screenshot was captured in light mode from a fresh isolated installation of the same accepted package on November 24, 2026. Its 26 installed files were verified against the archive; the screenshot has an empty workspace and no user conversation content. The capture session closed its own host and released the helper port. Later documentation commits do not change package provenance. Test commands and upgrade handling are in the [DSH guide](../apps/dsh-plugin/README.md#维护者).

## 0.6.11 Online Acceptance

The user accepted the 0.6.11 helper and Windows x64 desktop releases on November 20, 2026. Both GitHub releases were promoted in place; assets were not rebuilt or replaced. The [desktop release](https://github.com/ximizhou/convenient_window_free/releases/tag/v0.6.11) uses source commit `aa26835bfc5c59968c288737fa9ea2a454f7b829`; the [helper release](https://github.com/ximizhou/convenient-window-helper-releases/releases/tag/v0.6.11) contains the matching build. Windows CI [44665915235](https://github.com/ximizhou/convenient_window_free/actions/runs/44665915235) passed build, portable runtime, installer, upgrade and artifact audit gates. The user reported the candidate passed testing. The recorded Windows 11 native desktop-switch smoke passed; separate Windows 10 field evidence is not recorded here.

UPXS export identity and per-step install evidence were not supplied, and the uTools market submission and live verification remain incomplete.

## 0.6.11 settings and window-query regression

`settings-sync.test.ts` verifies unchanged samples avoid resampling, coordinate/length/replacement edits invalidate the cache, and normalized output cannot mutate the draft or cached samples. Existing storage tests retain immediate persistence, coordinate rounding and capacity limits. Desktop apply-controller tests preserve persistence-before-application and revision ordering; runtime language tests exercise Chinese/English switching.

On Windows, `window_destroyed_during_foreground_read_is_an_empty_observation` destroys a real isolated window after the visibility check and before `GetWindowRect`, repeating 32 times. The old implementation returns invalid-window-handle error 0x80070578; the corrected path returns no candidate. Adjacent tests check an invisible target and propagation of genuine query failures for still-visible windows. Test windows never operate the user's existing desktop windows.

`virtual_desktop_shell_smoke` exercises a real Explorer desktop switch with an owned test window and native overlays. Windows 11 build 26200 reproduced the stale strip before the fix. After the fix, the strip and its pointer target disappear on the new desktop, the hot-zone hint remains visible, and returning restores the strip without opening the window. Windows 10 field validation is pending. To repeat this opt-in smoke, start with a single desktop in an interactive session, set `CW_VIRTUAL_DESKTOP_SMOKE=1`, then run `cargo test virtual_desktop_shell_smoke -- --ignored --nocapture` from `helper/`. The test creates and closes a temporary virtual desktop using Explorer shortcuts.

## Passive foreground changes during edge hiding

Version declarations and package lockfiles advanced together for 0.6.11; published assets are recorded in the release acceptance section above.

The Windows helper regression `passive_foreground_loss_does_not_expand_other_top_hidden_windows` creates two real top-edge windows on a private, undisplayed desktop. It hides or destroys the left window, passes an empty foreground sample, and replays fallback to the right window with the pointer away from both strips. The right window must stay collapsed beyond the 250 ms guard. The same test checks strip restoration under suppression and activation from a live visible source. `foreground_snapshot_retains_hidden_tray_owner_without_making_it_a_candidate` verifies raw HWND retention without making a hidden owner eligible for collapse.

These tests do not operate existing user windows or establish behavior for every tray application. Native input acceptance should additionally cover ordinary Alt+Tab, taskbar selection and a tray menu's Open command, as a disappearing selection surface can also look like passive foreground loss. Foreground lifecycles that fall entirely between polling samples remain a limitation.

## 0.6.10 Online Acceptance

The Windows x64 0.6.10 release was accepted by the user and promoted in place to stable / Latest on November 4, 2026. The [desktop release](https://github.com/ximizhou/convenient_window_free/releases/tag/v0.6.10) and [helper release](https://github.com/ximizhou/convenient-window-helper-releases/releases/tag/v0.6.10) retain their accepted assets and build source `c977f5eeebd61aeed8ad2a9c2eb22bc48d7a4a30`; neither was rebuilt or re-uploaded. Version 0.6.9 remains available for rollback.

Windows CI run [41655483976](https://github.com/ximizhou/convenient_window_free/actions/runs/41655483976) passed frontend tests (378), helper tests (312 passed, 3 ignored), desktop host tests (42), portable lifecycle checks, NSIS installation/upgrade/uninstallation and artifact audits. User acceptance does not supply individual records for every UAC, sign-in, mixed-DPI, multi-monitor or taskbar-restoration scenario. Non-Windows builds did not pass and no macOS/Linux 0.6.10 assets were published.

### UI and candidate verification

The source candidate preserves the home screen and display preview, simplifies repeated panel headings, discloses advanced settings, and adds keyboard tabs, modal confirmations and save feedback. Tooltip stacking raises the hovered or keyboard-focused bubble and its stage; raising only the nested tooltip cannot escape a transformed ancestor's stacking context. Hit testing must temporarily enable pointer events on the tooltip and restore them afterwards, since normal tooltips intentionally allow pointer events to pass through.

The final UI review covers both frontends, Chinese/English and light/dark themes, with 520 panel states and 480 tooltip checks. Focused checks cover startup-search focus within the search border and narrow-panel layout; standard flows exercise real browser clicks, keyboard navigation and language round trips. Host and WebSocket state is mocked, so these results do not establish native host, DPI or installation acceptance.

Local Rust checks include the edge-hide state machine, serialized layout capture/restore and isolated-desktop topmost regressions, plus all 42 desktop host tests. Full native tests and package lifecycle gates run on the isolated Windows CI runner. A successful run preserves the audited `artifacts/` tree as `windows-x64-candidate`; reuse requires the exact clean source commit and unchanged manifest, file inventory and SHA-256 values. Installer, portable, upgrade and uninstall acceptance must refer to that same candidate.

The candidate uses Vite 6.4.5, Vitest 4.1.12 and happy-dom 21.0.4. The frontend suite passes 378 tests after a clean dependency install. The high-severity audit gate passes and production dependencies report no vulnerabilities. Three low-severity development-tree entries remain from the same unpatched `deepmerge` advisory, reached only through local build configuration merging; they are not runtime dependencies.

## 0.6.9 development checks

The startup manager backend has four isolated Windows tests covering temporary
registry entries, shortcut creation, reversible approval changes and stale
revisions. The helper suite passes 305 tests with three existing ignored cases;
the desktop native suite passes 42 tests. Startup UI and model tests cover
confirmed writes, read-only states, add confirmation, errors, language changes and
focus refresh. Diagnostic and offline-display panels cover allowed export fields,
save cancellation/failure and reconnect protection.

Real startup enumeration has been checked read-only. Mutation tests do not use
existing user startup entries. The next Windows sign-in and installed-app file
dialogs remain separate acceptance checks. See [Startup applications](startup-apps.md)
for the supported sources and operational limits.

## 0.6.8 Online Acceptance

The Windows x64 0.6.8 candidates were accepted by the user and promoted in place to stable / Latest on October 27, 2026. The installer, portable archive, manifest and checksums retain their accepted identities; nothing was rebuilt or re-uploaded. The 0.6.7 stable downloads remain available for rollback.

- Desktop: [v0.6.8](https://github.com/ximizhou/convenient_window_free/releases/tag/v0.6.8) NSIS installer and portable archive (build source `c4a43e5448feb82198cc07f7985292fbd51e5f29`);
- Helper: [v0.6.8](https://github.com/ximizhou/convenient-window-helper-releases/releases/tag/v0.6.8), downloaded by the packaged plugin after explicit user consent (helper build source `7fb560a50ab8511b20766e7c6d25e7533e8d873e`; behavior unchanged from 0.6.7);
- uTools plugin: packaged from the fixed market candidate `release/utools-plugin/plugin.json` (plugin 0.6.8); the plugin package itself contains no executable helper files. The 0.6.8 UPXS export, installed acceptance and market submission are tracked in the private release record.

The acceptance list below is the tested scope and remains a regression reference; it is not a claim that every hardware, DPI or UAC scenario has an individual record.

1. Internationalization: English mode switches the bottom tabs, feature entries, settings panels and helper-install/operation feedback; no Chinese labels remain in English mode, and narrow windows keep the tabs readable.
2. Feature regression: hot corners, edge hiding, window drag/resize, mouse gestures, screenshots and local OCR, window layouts, topmost pins and taskbar appearance behave as in 0.6.7.
3. Desktop: install from the 0.6.8 NSIS package, run it, verify tray exit and uninstall; test the portable archive from a separate folder.
4. Settings: master-switch cycles, UAC approval/cancellation, theme switching and layout restart flows.

Status after publication: helper and desktop are stable / Latest. The 0.6.8 plugin UPXS identity, installed acceptance and market submission remain pending in the private release record.

## 0.6.7 Online Acceptance

The Windows x64 0.6.7 candidates were accepted by the user and promoted in place to stable / Latest on October 20, 2026. The installer, portable archive, manifest and checksums retain their accepted identities; nothing was rebuilt or re-uploaded. The 0.6.6 stable downloads remain available for rollback.

- Desktop: [v0.6.7](https://github.com/ximizhou/convenient_window_free/releases/tag/v0.6.7) NSIS installer and portable archive;
- Helper: [v0.6.7](https://github.com/ximizhou/convenient-window-helper-releases/releases/tag/v0.6.7), downloaded by the packaged plugin after explicit user consent;
- uTools plugin: packaged from the fixed market candidate; the plugin package itself contains no executable helper files.

The acceptance list below is the tested scope and remains a regression reference; it is not a claim that every hardware, DPI or UAC scenario has an individual record.

1. Packaged plugin: install the exported UPXS, let it download and verify the 0.6.7 helper after explicit consent, restart both hosts, then stop and start the helper and confirm it reconnects.
2. Window layouts: record a desktop with snapped windows, duplicated browser/editor windows and a minimized window; restore and confirm position, size, maximized/minimized, topmost and collapsed-at-edge states, with skipped entries reported individually.
3. Layout extras: record a global shortcut per layout and trigger it from another app; add an excluded app and confirm recording, restore and preview all skip it; rename a layout and click away; confirm the compact restore button.
4. Edge hiding: drag a window above the top edge past the move-out ratio and confirm the full-width blue line and top tuck; drag back below the ratio to cancel; tuck a window at a side edge, record a layout, then restore and confirm it returns to the collapsed state.
5. Pins and overlays: leave a window topmost, restart the host, confirm the pin reappears and cancels the state; tuck a window at an edge, open and close a screenshot overlay and confirm the hidden window stays hidden; hover the exposed strip to expand it normally.
6. Desktop: install from the 0.6.7 NSIS package, run it, verify tray exit and uninstall; test the portable archive from a separate folder.
7. Regression: language/theme/narrow layouts, master-switch cycles, UAC approval/cancellation, hot zones, gestures, screenshots and taskbar behavior.

Status after publication: helper and desktop are stable / Latest. The user confirmed the installed UPXS and the online helper download during acceptance, and the exported UPXS identity (path, size, SHA-256) is recorded in the release record; the market submission has not been made.

## 0.6.6 Online Acceptance

The Windows x64 0.6.6 candidates were accepted by the user and promoted in place to stable / Latest on October 17, 2026. The installer, portable archive, manifest and checksums retain their accepted identities; nothing was rebuilt or re-uploaded. The 0.6.5 stable downloads remain available for rollback.

- Desktop: [v0.6.6](https://github.com/ximizhou/convenient_window_free/releases/tag/v0.6.6) NSIS installer and portable archive;
- Helper: [v0.6.6](https://github.com/ximizhou/convenient-window-helper-releases/releases/tag/v0.6.6), downloaded by the packaged plugin after explicit user consent;
- uTools plugin: packaged from the fixed market candidate; the plugin package itself contains no executable helper files. The UPXS file identity is still pending from the user, and the market submission has not been made.

The acceptance list below is the tested scope and remains a regression reference; it is not a claim that every hardware, DPI or UAC scenario has an individual record.

1. Packaged plugin: install the exported UPXS, let the plugin download and verify the 0.6.6 helper after explicit consent, then restart both hosts.
2. Window layouts: record the current desktop with duplicated browser/editor windows and a minimized window, move/resize/maximize/pin the targets, then restore. Confirm position, size, maximized, minimized and topmost states, and that closed or inaccessible windows are reported as skipped instead of failing the batch.
3. Feature entries: open Settings; confirm the first paint of the bubbles, hover/focus descriptions, click-to-open, same-row and cross-row dragging with live reflow, and that dragging a fifth entry onto the full highlighted row shows the red "full" state and is rejected. Confirm bottom tabs and bubbles use the same glyph for each feature.
4. Desktop: install from the 0.6.6 NSIS package, run it, and uninstall it; test the portable archive from a separate folder after closing the installed app.
5. Regression: language/theme/narrow layouts, master-switch cycles, UAC approval/cancellation, existing hot zones, gestures, pins, screenshots and taskbar behavior.

Status after publication: helper and desktop are stable / Latest. The UPXS file identity was still pending from the user at promotion time, and the market submission has not been made.

## 0.6.5 Online Acceptance

The 0.6.5 candidate was accepted by the user and promoted in place on October 13, 2026. Its installer, portable archive, manifest and checksums retain their identity. The following list is the acceptance scope and a regression reference, not a claim that every hardware/UAC scenario has an individual record; no new build or extra acceptance round is required by promotion. Export existing settings before regression checks, and exit the other host normally; the helper port is shared. New portable candidates must keep the versioned ZIP filename and the stable `ConvenientWindow-portable` directory inside the archive; the artifact audit checks both the staging directory and the extracted archive layout.

1. Upgrade from the existing stable installation, confirm version 0.6.5 and preserved settings, then verify restart, tray exit and uninstall. Test portable from a separate folder after closing the installed app.
2. Compare 160/260/400 ms and custom 80/800 ms animation durations. After each change, restore from the edge, leave the window, click the desktop and repeat at least five times. Disable/re-enable animation and confirm complete settings and reachable final controls.
3. Hold a window at a side threshold, pause and move along the edge: the qualified blue line remains stable. Near the top, release before completion to retain Snap; wait until the line fills to tuck. Moving away or Escape cancels. Test a maximized window dragged down first.
4. Compare anywhere-move/resize at 60/120/240 Hz in a real browser and editor. Check stationary updates, Escape, rapid release, negative-coordinate displays and mixed DPI.
5. Record Alt+1, Ctrl+W, Alt+Tab and Win+Up, including an output already configured elsewhere. During capture, ordinary shortcut actions must not fire. Outside click, Escape or focus loss cancels. Ctrl+Alt+Delete is unsupported. Assign Alt+1 to the top edge and maximize to the top-left corner, switch contexts and restart: both display and behavior remain correct.
6. Test corner left-click maximize, restore/minimize and Show desktop against a separate target window. Compare hover and confirm the intended window receives the action.
7. Verify language/theme/narrow layouts, master-switch cycles, UAC approval/cancellation, ordinary-permission commands, existing gestures/pins/OCR and taskbar restoration. Record system build, DPI, exact asset identity, steps and expected/actual behavior.

Publication, interactive acceptance and stable promotion are separate states. All stable assets, including 0.6.5 and earlier versions, are immutable. Do not silently replace an existing installation during automatic tests. Development acceptance sections below preserve their original task scope and artifact state; they do not describe the current release status.

## Window Layout and Feature Entry Acceptance

Open Settings and verify that the feature bubbles are centered on first paint. Center is fixed. The bottom bar accepts up to five configurable entries (six tabs in total). Preserve the fifth entry across reloads. Reject a sixth configurable entry with visible feedback and no change to the saved order. Open a spare feature directly without pinning it or changing its enabled state. Check hover and focus descriptions, pointer reordering across rows, keyboard controls, and the case where all eight configurable features are in the spare row.

Use stable `data-feature-id` selectors. Bottom tabs and bubbles must render matching `NavGlyph` paths. At 100%, 125% and 150% scaling, compare icon bounds, label baselines and overlap in both languages and themes. Layout UI tests cover disconnected-helper disabled states, capture/rename/delete/restore, skipped/error summaries, malformed local snapshots, storage persistence and language switching.

Native acceptance uses real Windows windows and the matching helper: capture ordinary visible windows, include duplicate process/class/title identities, move and resize targets, restore maximized/topmost state, close one target before restore, and verify restored/skipped/errors counts. Include both ordinary and genuinely pinned edge-hidden windows, restore a different saved edge or rectangle while they are already collapsed, repeat capture/restore and stop with more than three managed windows. Ordinary windows must recover their original non-topmost state; genuine pins must stay pinned. Disabled edge hiding leaves restored targets expanded, and cleanup or recollapse failures must be reported per window instead of being acknowledged at queue admission. Legacy layouts that already saved a temporary topmost value need to be recorded again after correcting the intended native state. Verify that layout operations do not mutate schema-v9 settings or helper config persistence. Linux X11/macOS evidence remains platform-boundary evidence; Wayland and unsupported states are not described as fully accepted. Browser mocks, Rust unit tests and isolated windows cannot replace this real-window acceptance.

Targeted helper regression entry points, run from `helper/` with the repository toolchain:

```text
cargo test core::window_layout::tests::
cargo test shutdown_restores_every_edge_window_and_preserves_original_topmost
cargo test isolated_non_topmost_restore_does_not_inherit_topmost_from_neighbours
```

The Windows layout-cycle and platform topmost fixtures create their own windows on a private test desktop through `platform/windows/native_test_windows.rs`; they never switch the visible desktop or operate on existing user windows. The layout-cycle fixture covers temporary topmost capture, repeated restore, genuine pins, disabled-feature expansion and injected cleanup failure. The shutdown regression covers more than three pending targets and preserves their original topmost values. These entry points describe the regression scope, not a substitute for interactive acceptance or a release test total.

## Shortcut capture and corner-click development acceptance (0.6.5, 2026-10-13)

The desktop frontend passes 290 tests, zero-error/warning Svelte checks and production build. The paired frontend passes 362 tests; helper passes 270 tests with 3 existing ignored tests and format check. Dictionary parity includes the shared recorder/key parser. Public source audit passes. No new desktop installer/portable or stable release is produced.

A production-browser gate covers saved shortcut display after display/region/trigger/modifier switches, duplicate output reuse, outside-click/Escape/blur cancellation, clearing and stale native-session events. It runs in the paired integration CI alongside the eight-viewport switch/focus gate. Host/WebSocket state is mocked, so it does not prove native system interception.

The real isolated Win32 engine click-dispatch fixture maximizes a recorded non-foreground target, restores it on Win+Down, then minimizes it, and checks expired handles and custom keyboard fallback. It does not control user windows. Real helper IPC smoke verifies connection-owned recording begin/cancel, busy rejection and disconnect cleanup, plus ordinary host config/ping/start/stop/restart/owner exit; it does not inject keys or write user data. Actual host/system shortcut interception, keyboard-hook ordering, elevated windows, multiple monitors and mixed DPI still require interactive acceptance. Secure combinations such as Ctrl+Alt+Delete are not supported.

## Window Motion Development Acceptance (0.6.5)

The frontend passes 289 tests, zero-error/warning Svelte checks and a production build. The paired integration frontend passes 361 tests. Shared-module/dictionary parity and the development source version audit pass; the helper passes 260 tests with 3 existing ignored tests (two installed-OCR-language requirements and one real audio endpoint test). Public-source audit passes.

Regressions exercise a paused native move, resize/cancel suppression, dragging restored maximized windows, side hysteresis and release parity, growing top hold feedback, early release, movement-reset and native-loop ordering, unchanged-position deduplication, processing-time budgeting and animation durations. An isolated Win 32 fixture exercises 20 real SetWindowPos moves, stationary active arbitration, cancellation back to the original rectangle, resize commit and action events. It installs no global input hook and does not control user windows.

Recollapse regressions fail before the fix for desktop foreground and pointer entry before an activation animation. State tests cover five durations (80/160/260/400/800 ms) and Progman/WorkerW; a visible isolated Win32 fixture uses the production engine and animations to verify restore/leave/recollapse geometry and action events after each duration change. Common switches and bindings precede numeric tuning; all eight edge numeric controls stay in the bottom tuning section, and presets precede custom inputs. Browser assertions verify this order and scrolling to the final settings.

Production-browser checks use isolated host/WebSocket mocks to verify animation presets, off-state controls, drag-rate persistence, Chinese/English and narrow layouts. They are not native Snap, real host lifecycle or subjective responsiveness evidence. Desktop source/configuration is synchronized; no new 0.6.5 installer or portable package has been built in this task.

The paired host's native adapter smoke passes with the new 0.6.5 payload and isolated data: ordinary-permission startup, authenticated configuration/ping, duplicate-start protection, normal IPC stop, restart, owner-event stop and idempotent stop. User runtime data remains untouched. This is actual helper/adapter evidence, not a real host WebView lifecycle test. Global input-injection smoke has not been run in this task; do not equate the isolated Win32 fixture with full input/Snap acceptance.

Manual acceptance: use the matching 0.6.5 helper after normally stopping the currently owned older instance. Verify 160 ms default and custom timing; hold/move along the side thresholds without flashing; release early near the top to retain Snap; hold until the blue line fills to tuck; move away or press Escape to cancel; drag a maximized window down before testing; compare 60/120/240 Hz with your actual applications. Repeat with signed multi-monitor coordinates, mixed DPI, partial seams and monitor-profile-disabled edges.

## Switch focus and complete settings viewport (0.6.5, 2026-10-12)

The old production UI reproduces a truncated drawer by scrolling the animation label into view and focusing its native checkbox, without changing configuration. The transparent input stayed at its original off-screen coordinates, so focus scrolled the outer drawer by 270 px. Native switch inputs now stay within their labels, including the master switch, with a visible keyboard focus indication.

Production-browser regressions measure input/label bounds, fixed header and full-height pane alignment, zero outer scroll offsets and final-control hit testing. They exercise actual label clicks, Space and Shift+Tab in corners, edge hide, drag and gestures, with ten animation cycles per viewport and paired hosts at 800×544, 359×544, 640×600 and 800×600. The companion UI checks cover English/Chinese, light/dark and narrow layouts. Host and WebSocket mocks remain isolated; this is browser layout evidence rather than real host lifecycle or native window motion acceptance. Frontend check/test/build passes (289 desktop tests, 361 paired tests); the helper and installers are unchanged.

Future UI/CSS changes must verify the complete vertical viewport and actual native focus, not only synthetic change events, stored settings or horizontal overflow. The paired integration CI executes the browser gate and keeps reports/screenshots.

## Startup and scroll-layout follow-up (0.6.4, 2026-10-10)

The desktop frontend passes 25 test files / 272 tests, zero-error/warning Svelte checks and a production frontend build. A compiled geometry DOM regression keeps editor nodes mounted across helper readiness changes while still cancelling drafts at display/area boundaries. Production UI smoke covers 800×544, 359×544, 640×600 and 800×600 layouts with ten power/hint cycles per size, failed-save and duplicate-start protection, unchanged-display snapshot reuse and reachable bottom content. The browser uses mocked host/IPC and does not replace native Windows, DPI or multi-monitor acceptance.

Verify the master switch reports progress promptly, does not start after a failed save, and preserves action/hint choices. Scroll to geometry and the last settings section before and after disconnect/reconnect; inputs, presets and bottom content must remain reachable without clipping. Unchanged runtime display snapshots must not rebuild the preview; bounds, work-area, primary-display and identity changes must still refresh it. This frontend-only follow-up does not change the helper, schema or protocol, and previously packaged installers do not contain it until rebuilt.

## Per-zone geometry and schema-v9 acceptance

Require the exact protocol7/schema9 ready handshake before sending configuration; test old, missing and future schemas without writes or dropped geometry. Migrate earlier settings without materializing overrides or changing legacy global sizes and actions. Verify shared rectangle/normalization fixtures, corner priority over full-length edges, per-display isolation, deep copies, persistence, export/import and per-zone reset. UI regression must mount the real App, cancel numeric drafts on context changes, preserve non-square ratios, update both previews, and allow selecting all eight zones inside a narrow drawer. Browser host/IPC mocks are not native acceptance evidence.

Helper verification: 235 passed / 3 existing ignored tests, including the shared hot-zone-frame path, schema-v8 migration and stale-schema rejection.

Development evidence: the desktop frontend passes 267 tests across 25 files, with zero Svelte errors/warnings. The corresponding other-host frontend passes 327 tests across 26 files. Shared fixtures and modules pass parity checks. Real-browser acceptance covers 28 paired-host geometry scenarios and the standard modifier/language/layout smoke; host and IPC mocks are explicitly not native evidence.

Manual Windows acceptance must include bottom-edge wheel controls at centered and 100% lengths, endpoints versus corner priority, hint-off actions, independent displays, negative coordinates, portrait orientation, and 100–200% DPI. Unlinked 12×24 then linked width24 must produce 24×48. Reset removes only the current override and falls back to the legacy global thickness/40%. Do not install over existing user software automatically. New schema settings require the matching helper and are not a downgrade artifact.

The engine resolves one per-display hot-zone frame per tick for both hint and action paths; geometry adds no worker, polling or runtime I/O. Real-user responsiveness remains a manual acceptance item, not a conclusion from unit-test durations.

## Hot-zone hover hint (0.6.4)

Both frontends default the optional `showHotzoneHint` flag on for missing or malformed values and preserve false across normalization, storage, import/export, remounting, and feature-switch changes. The shared configuration fixture includes false. DOM checks mount the real App with mocked host/IPC; real-browser checks cover light/dark, English, narrow layouts, toggling and reloads. Native helper tests cover persistence, independent wheel detection, per-display actions, hiding/reusing the hot-zone HWND, and preserving the separate edge-preview hint.

Manual Windows acceptance: restart the updated helper, keep a bottom-edge volume-wheel action configured, and disable the hover hint in Corner parameters. Verify no pale background appears while scrolling still changes volume. Reenable to restore the hint, then disable and restart to verify persistence. Edge-hide hints, gesture trails, topmost pins, and the settings preview must remain unchanged. The option introduces no worker, timer, polling or runtime file reads; automated evidence is not a real-user responsiveness measurement. Custom zone lengths are not part of this change.

## Required Baselines

Historical regression floors remain useful, but they are not current candidate results. Migration work originally required 71 host-integration frontend tests and 129 default helper tests (2 Windows OCR tests explicitly ignored). The archived 0.5.9 candidate reported 107 host-integration tests, 79 standalone frontend tests, 165 helper tests (2 ignored), and 13 Tauri host tests.

The 0.6.4 source integrates PRs #21–#25 on the full 0.6.3 baseline. Record the actual candidate commit, complete automated results, ignored-test reasons, and artifact identity after the final integration run; no current totals or real-machine acceptance are asserted here. Previous release results cannot substitute for new UAC, multi-monitor/DPI, taskbar recovery, or host-adapter runtime evidence.

## Local Gates

Every cross-host change runs the closest unit and contract tests first, followed by:

1. Svelte type checking, frontend tests, and production build.
2. Rust formatting and the full helper test suite with the pinned Windows gnullvm toolchain.
3. Tauri compilation and package build on Windows 11 x64.
4. Native macOS and Linux X11 helper/Tauri compilation on their own runners; Linux uses Xvfb for display-backed checks.
5. IPC, 64-update configuration stress, gesture, window-drag, and reliability smoke tests.
6. Artifact inventory and secret scan for installers and portable output.

Tests must not be skipped, converted to TODOs, weakened, or replaced with mocks of the behavior under test merely to satisfy a gate.
Window-drag acceptance must include a real application in `windowDrag.pausedApps`: the configured modifier+mouse combination must remain usable by that application, including both the original press and release, while the same combination still moves/resizes an unlisted ordinary window. A maximized unlisted window must still restore and drag, and the low-level admission check must not change its geometry before the engine accepts the capture.


Cross-host UI acceptance requires settings to persist on each valid change without a generic manual-save button. Turning off the global master or an individual hot-zone, edge-hide, window-drag, or gesture feature must mute its settings with grayscale and reduced opacity, without a redundant paused banner. Settings remain editable and saveable while execution is paused; enabling the feature again restores normal color and uses the saved configuration. The hot-zone preview and configured markers remain visible, and its editor is inert only while live display information is unavailable. Verify both themes, individual and global switches, edits while paused, and re-enabling. Check the Edge hide tutorial: one circled question mark beside the feature information disclosure, a hover/focus card that remains readable while the pointer enters it, the center-to-right/collapse/restore CSS sequence, no horizontal overflow at 1280x720, 900x600, or 640x600, and no positional animation under reduced motion. Both hosts expose `showRestoreHint`, default it on for missing legacy fields, preserve an explicit off value, and explain that disabling it hides only the pale outline while edge restore remains active.

Check one drawer title and one header switch on each of Hot corners, Gestures, Edge hide, and Move and resize. Open Move and resize from the spare row. Drag its preview and resize from the lower right with the master off. Neither preview action may edit an edge or monitor selection. Switching pages must not save settings, and changing either feature switch must leave the other untouched. Check keyboard navigation, controls while paused, and localized headers at narrow widths.

UI layout checks must also cover the minimum draggable drawer width: keep the edge-hide tutorial inside the drawer, sample its expanded and collapsed animation frames, retain a visible collapsed strip, and keep the pointer within the demo screen. Reduced-motion still images must fit as well. Gesture recognition controls need internal card padding, including slider values; the runtime center must align to the whole drawer even when a scrollbar gutter is reserved. The display status is read-only; connection testing remains in the runtime center with visible progress and success/failure feedback. Collapsed feature introductions describe core capabilities.

The capture-exclusion assertions remain strict on the supported Windows 11 workstation target. Windows Server CI may report display affinity `0` after a successful `SetWindowDisplayAffinity` call; tests recognize that product type explicitly rather than weakening the Windows 11 assertion. macOS capture tests require Screen Recording permission, and Accessibility permission is required for global input/window control; a permission denial must be surfaced as unavailable, never counted as a passing capability. Linux helper tests run under X11 (`DISPLAY` and `XDG_SESSION_TYPE=x11`); Wayland tests verify detection and explicit degradation only.

## Native Runner Gates

The repository pins a Windows GNU target in `rust-toolchain` and `helper/.cargo/config.toml`, so native jobs invoke `cargo +stable` and pass their host target explicitly. Cross-compiling Linux X11 from Windows is not a substitute for a native runner because `rdev` links to system X11 libraries through `pkg-config`.

The `macOS and Linux X11` workflow runs the desktop frontend checks, helper format/tests, and Tauri host tests/checks on macOS x64, macOS arm64, and Ubuntu x64. Ubuntu installs the X11/Tauri development libraries, starts Xvfb with `-noreset` to avoid display-reset races during lifecycle smoke, then runs `scripts/helper-instance-smoke.mjs` against the native helper. The smoke requires helper readiness, intentional single-instance conflict with a nonzero exit and `HELPER_INSTANCE_CONFLICT`, authenticated stop, and clean recovery.

Native acceptance still needs one real macOS machine with Accessibility and Screen Recording enabled, plus one Linux X11 desktop (not only Xvfb), to verify hot zones, global gestures, move/resize, foreground selection, topmost, and screenshot output. Linux Wayland is intentionally limited to the capability/degradation contract.

Taskbar appearance remains a Windows-only real-machine gate: Windows 10 1903+ and Windows 11 21H2 use the classic `SetWindowCompositionAttribute` compatibility backend; Windows 11 22H2+ uses the XAML Diagnostics backend. Automated native regressions do not inject Explorer. Verify all three materials, Explorer restart, multiple taskbars, auto-hide, DPI/theme changes, disable/restore, competing tools, and that terminal failures stop instead of retrying forever. Windows 10 acrylic is compatibility-only and may look different from Windows 11.

## Brightness Controls

Automated tests cover target-display selection, brightness range/clamping, per-display queue coalescing, duplicate/disconnected DRM connectors, backlight association, DDC packets, Windows WMI/DDC fallback resolution, GDI gamma scaling/clamping, command failure/timeout cleanup, and settings round trips. macOS protocol and value tests also run on Windows and Linux; Intel IOKit ABI layout assertions run when compiling for that target.

Hardware acceptance must verify internal/external pairs, same-model displays, negative desktop coordinates, rapid scrolling, unplug/replug, mirrored outputs, missing dependencies, denied device access, brightness limits, coexistence with desktop brightness controls, and a Windows display with WMI/DDC/CI unavailable to confirm the 70% software fallback and normal-shutdown gamma restoration. Only the triggering display should change, and mouse input must remain responsive while hardware calls are pending. Use the [platform requirements](architecture.md#brightness-controls) to prepare each machine.

WSL/Xvfb checks do not exercise physical backlight or DDC devices. macOS cross-compilation does not exercise native linking or DisplayServices. Actual display control requires hardware acceptance on each platform.

## Volume and Adjustment Feedback

The adjustment tests cover direction-preserving coalescing, display selection, PulseAudio channel ordering, readback delivery during continuous input, interaction switches and idle resumption, delayed pending visibility, indicator expiry, and frontend snapshot ordering across reconnects. Run the helper suite, desktop frontend tests/check/build, and Tauri host tests after changing the result contract.

Two native audio tests are opt-in:

- Windows: `cargo test --manifest-path helper/Cargo.toml real_endpoint_roundtrip_restores_the_original_state -- --ignored --test-threads=1`. It changes the real default endpoint and restores its original volume and mute state with a scope guard.
- Linux: `cargo +stable test --manifest-path helper/Cargo.toml real_pulse_volume_preserves_balance_and_reports_mute_and_limits -- --ignored --test-threads=1`. Point `PULSE_SERVER` at an isolated PulseAudio server with a stereo null sink named `cw_adjustment_test` as its default. The test checks channel balance, mute behavior, clamping, and movement away from zero. It leaves that disposable sink at 2%.

Indicator hardware acceptance covers successful readback, mute, unavailable devices, rapid direction changes, audio changes during slow DDC operations, helper restart, mixed display scales, fullscreen windows, and operation with settings hidden. The indicator must appear on the trigger display, preserve focus, pass pointer events through, and disappear after its deadline. Run these checks on macOS and Linux X11 as well as Windows.

## Lifecycle and Compatibility

Acceptance must exercise separate uTools and desktop data directories, intentional helper lock contention with a nonzero result, recovery after the first helper exits, schema v8 migration, unknown action preservation, token creation, normal stop, and original configuration restoration after smoke tests. Edge-hide coverage must verify that `keepExpandedWhenForeground` defaults off for new configurations without changing existing configurations, preserves an explicit `false`, keeps an expanded foreground window open when enabled, and allows the same window to recollapse after the restore delay when disabled. It must also verify the animated collapse/restore path has no visible jump, keeps the window size stable during movement, does not recollapse while the pointer is inside the restored window, and ignores transient/full-screen screenshot surfaces until a normal foreground window returns. While checking the blue edge preview, a stationary left-button press on a window already touching an outer edge must not show a preview; the line may appear only after pointer motion during a real drag and must disappear after release, including on a left/negative-coordinate monitor. Restore-strip coverage must clear both the pale outline and its pointer hotzone when the monitor snapshot is empty, a platform query fails, the original monitor is removed, the collapsed window is externally moved, hidden, or minimized, or the engine is disabled or stopped. Turning `showRestoreHint` off must clear only the outline while the same edge hotzone still restores the window. Initial and repeated collapses must not expose a strip or hotzone until live geometry confirms the hidden rectangle; a mismatch or failed collapse must retain a hint-free cleanup state, retry a failed cleanup after backoff, and restore the original topmost state before removal. After a monitor change, including adding a display outside the old edge, the old edge must remain clear while the helper relocates the live window or adopts an expected Windows relocation; the new strip and hotzone become eligible only after live and cached collapsed geometry agree. A rejected or unverified relocation must back off without blocking another collapsed window's hotzone. The executable lock check is `node scripts/helper-instance-smoke.mjs <packaged-helper.exe>`; it requires the failure log marker `HELPER_INSTANCE_CONFLICT` before testing recovery.

After `npm run desktop:build`, run all packaged desktop lifecycle gates:

```powershell
npm run desktop:runtime-smoke
npm run desktop:runtime-conflict-smoke
npm run desktop:runtime-force-kill-smoke
```

The normal gate verifies helper readiness, schema v9 persistence, graceful stop, and zero sidecar residue. The conflict gate creates its own lock-holding helper, requires the desktop log marker `HELPER_INSTANCE_CONFLICT`, and then stops the holder through the authenticated protocol. The force-kill gate waits for the real packaged helper, force-terminates the owning desktop process, and requires the Job Object to remove the assigned sidecar and close port `56873`. All gates require a fresh explicit temporary data root, place WebView data under that root, reject writes to the real application-data directory, and remove their temporary data unless `-KeepData` is requested for diagnosis.

## Release Script API Parameters

The desktop build runs `scripts/publish-desktop-release.test.ps1` before packaging. This read-only AST check validates every static REST parameter against the local cmdlet metadata, catching split or ambiguous switches in creation, upload, replacement and promotion paths without network calls or credentials. It must fail on `-Use BasicParsing` and accept the full `-UseBasicParsing` parameter.

## Gesture Settings Navigation

The full-App regression must assert that no three-card overview is rendered, while the library still selects built-in/action and screenshot templates. Its New button must create and persist a custom action gesture without replacing built-ins. Switching to screenshot must not create or delete templates; recording/action controls, pin-offset persistence and responsive layouts remain accessible. UI simplification does not change helper recognition or runtime configuration.

## Experimental Taskbar Appearance Acceptance

Automatic gates cover both frontends, legacy/default-off configuration, enabled-only prototype migration, all material/color/opacity/border round-trips, material-capability discovery, native snapshot/options ABI, error/restoring states, a disabled worker, and loading the embedded DLL with its disabled export. `helper/native/tests/run-native-test.ps1` drives the production hook against isolated Win32 windows and real v2 mappings: compatible current/legacy resident reuse, unloaded stale marker cleanup, live-owner conflict and incompatible-wire refusal. It includes the reported `0x80070666` regression and never injects into Explorer. Pass `-ComponentPath <already-built-taskbar-appearance.dll>` to reuse a verified build instead of recompiling the component. Rust regressions cover retry deadlines, bounded exhaustion, cancellation and environmental conflict probes. These tests do not inject into Explorer. Frontend mock-IPC preview/apply/restore tests verify direct activation without confirmation dialogs, coherent parameter persistence, restoration and refusal to trust a material-unaware helper. They must not be presented as proof of actual taskbar rendering.

Manual acceptance must record Windows build/revision, theme, DPI, and monitor layout. Explicitly opt in, verify that only the background disappears while icons/text remain clear, exercise clicks, Start/search, and auto-hide, then restore the system background. Subsequently test monitor hotplug, Explorer recreation, theme/DPI changes, repeated start/stop, and controlled termination of the owning helper. Failed initialization or restoration must remain visible. Existing user processes must not be terminated to make a smoke test pass.

The native component can remain pinned until Explorer exits. Compatible resident reuse preserves its original brushes across helper restart; a loaded incompatible module is never replaced, and a live helper still wins through the per-user mutex/process-handle guard. Manual acceptance must include rapid off/on during connecting/restoring, repeated helper restart without restarting Explorer, temporary taskbar recreation, competing tools starting/stopping, sleep/resume, and successful restoration for each supported material. The test runner must not restart Explorer automatically. Isolated native attachment tests do not prove XAML rendering or full product upgrade/uninstall behavior.

## Installation Acceptance

Run NSIS install/uninstall/upgrade automation only in an isolated account or CI runner with no existing installed or running product. An isolated application-data directory does not isolate HKCU installation registrations and shortcuts. On a workstation with 0.6.3 installed, do not automatically replace or uninstall it for the 0.6.4 local candidate; hand the final setup to the user for first-stage installation/upgrade acceptance.

After building and auditing the artifacts, run:

```powershell
npm run desktop:install-smoke
```

The gate silently installs the current-user NSIS package below a disposable directory, verifies the installed executable, repository-root `LICENSE`, and complete helper payload, and launches it with isolated application/WebView data. It invokes the real uninstaller while the desktop app and its helper are still running, requiring the named shutdown event to produce a graceful helper log, exit both processes, and close port `56873` before the install directory is removed. It then reinstalls, starts a helper from a separate uTools-owned payload/data path, confirms the desktop reports `HELPER_INSTANCE_CONFLICT`, uninstalls the desktop, and requires that external helper and its port to remain alive until the test stops it through authenticated IPC. Both passes require the matching HKCU uninstall entry, current-user shortcuts, install directory, and test processes to be removed. The portable package is exercised separately by the three runtime smoke commands. Artifact inspection requires the repository-root `LICENSE` and generated `THIRD-PARTY-NOTICES.txt` in the portable directory, portable ZIP, and NSIS payload; it verifies representative npm/Cargo components and MIT, Apache, BSD, and MPL terms, rejects the project PolyForm text inside third-party notices, rejects repository-private files, credentials, user configuration, logs, `node_modules`, Rust `target`, source caches, or undeclared binaries, and scans every tracked or untracked non-ignored public source file for credentials before the source is committed.

The install gate first runs `scripts/read-text-file-with-retry.test.ps1`, which holds a synthetic helper log with `FileShare.None` and requires the shared reader to recover after the lock is released. Runtime and install scripts retry only transient `IOException` reads within a bounded deadline; readiness markers, process identity, port closure, uninstall cleanup, and helper-ownership assertions remain strict.

A clean clone of this repository must reproduce the desktop build. Manual Windows checks remain required for tray behavior, optional startup, global input, hot zones, gestures, drag, edge hiding, screenshots, OCR, and topmost controls. macOS checks must include permission prompts and supported window/screenshot actions; Linux checks must run under X11 and verify explicit Wayland degradation. Passing unit tests or a cross-compile alone is not release evidence.

Local desktop acceptance uses the matching locally built installer and portable archive; it does not establish release acceptance. Before release, rebuild from clean `main`, publish the final installer and portable archive as a GitHub Pre-release, and test the public downloads end to end. While the Release remains a Pre-release, a failed candidate may be refreshed under the same version by replacing the complete asset set and re-running public download acceptance. The final manifest must identify the clean `main` commit and `SHA256SUMS` must match both deliverables. Stable promotion is allowed only for the exact accepted remote assets; once stable, changed binaries require a new patch version and tag.

Frontend and helper tests share the schema migration and error-code fixtures under `tests/fixtures/`. They cover user overrides, action preservation, repeat migrations, unknown error codes and incompatible protocol/schema rejection.

Windows upgrade acceptance uses `scripts/desktop-upgrade-smoke.ps1 -LegacyInstaller <0.6.x-setup.exe> -Installer <new-setup.exe>`. Run it in an account without an installed or running copy. It backs up stale product registration, installs into a temporary custom Unicode path, verifies schema 7 to 8 migration and its backup with the real packaged app, then checks reinstall, uninstall and user-file retention. Windows CI downloads the immutable 0.6.2 release for this gate. Startup migration unit tests use isolated temporary registry keys and cover disabled-state preservation and repeat runs.


For edge hide, `animationEnabled` defaults to true. Verify explicit false survives import and serialization, performs a single final move with no frame delays, and preserves the configured hide/restore delay and original topmost state. Animated movement keeps its interpolation path. Frontend Vitest suites cap workers at two to avoid memory pressure; parallelize only independent outputs and serialize real helper/installer integration tests.
## Windows helper permission switching

Run `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/helper-owner-smoke.ps1 -HelperPath apps/desktop/src-tauri/resources/helper/magic-corners-helper.exe` to verify owner-exit cleanup, the explicit stop event, and rejection of a reused/stale owner identity. Use an ordinary-permission shell with no other helper running.

For interactive acceptance, start the desktop normally with an isolated data directory. In top-right Settings, enable the current-session administrator mode and cancel UAC: the helper must reconnect in ordinary mode with its configuration intact. Repeat and approve UAC: only the helper should be elevated. Exercise a shortcut and window movement against an elevated test window, then return to ordinary mode. Confirm a configured command launches without elevation. Repeat with the settings window hidden, then force-exit the desktop and verify no helper or listening port remains. Also check a denied elevation request, another helper occupying the fixed port, and repeated permission switches. Session mode switches must not alter the saved login administrator request. Administrator mode improves interaction with elevated desktop windows; protected applications can impose additional restrictions.

### Login administrator request: first-stage manual acceptance

This is an expected-behavior checklist for the PR #26 integration, not a completed acceptance record. Use an ordinary-permission Windows 11 x64 account or isolated test environment, record the exact desktop/helper build and OS version, and stop only helpers owned by that test copy. No real-user UAC, actual login, Windows 10 compatibility or packaged upgrade/uninstall pass is claimed here. Keep simulated launches distinct from actual sign-in; all items below remain unchecked until evidence is recorded.

- [ ] **Default off:** with no startup entry owned by this copy, confirm **Request administrator access at login** is off and a normal helper start uses ordinary permissions. No scheduled administrator task should be created.
- [ ] **Save without immediate elevation:** enable the login request in Settings. Confirm start at login also becomes enabled and the owned `Run` command contains `--autostart --request-admin`; reopening Settings preserves the choice. The running helper PID/mode must not change and no UAC prompt should appear. Turn only the request off: the owned command returns to `--autostart`, without disabling startup or changing the current helper mode.
- [ ] **Foreground start without UAC:** exit the copy normally, leave its registered login request enabled, then launch the executable without startup arguments. Confirm ordinary desktop/helper permissions and no UAC. Repeat with `--autostart` alone and `--request-admin` alone; neither may request elevation.
- [ ] **Simulated login / allow:** with no test-owned helper left running, start `ConvenientWindow.exe --autostart --request-admin` from an ordinary shell and allow UAC. The first helper start may request authorization once; only the helper should be elevated. The settings window starts hidden, while the desktop and configured commands remain ordinary, including commands triggered while Settings is hidden.
- [ ] **Simulated login / cancel:** repeat the paired-argument launch and cancel UAC. Confirm an ordinary helper, retained configuration and a cancellation/fallback notice. Later helper starts or automatic recovery must not repeat UAC in that desktop process.
- [ ] **Actual sign-in / allow:** enable the preference, exit the app, sign out and sign in again. Allow UAC and verify the startup command, hidden settings window, ordinary desktop/commands and elevated owned helper. Record the real sign-in result separately from the simulated launch.
- [ ] **Actual sign-in / cancel:** repeat actual sign-in and cancel UAC. Confirm ordinary-mode recovery, a visible cancellation/fallback status and no repeated automatic authorization request. Cancellation must not erase the preference for a future login.
- [ ] **Mode switching and fallback:** explicitly switch the current helper ordinary → administrator → ordinary in Settings, including cancellation and a confirmed failed elevation. Verify actual ready/elevation state, configuration and ordinary command tokens. These session switches and fallbacks must not rewrite the login preference. A failed state query must show unknown, not an old or false permission value.
- [ ] **Settings / tray synchronization:** toggle start at login through each control and verify the other updates. Enabling the login request must check startup in both places; disabling startup in the app must clear its owned request. Failed reads/writes must be reported rather than displaying a fabricated successful state.
- [ ] **Task Manager disable / restore:** register the administrator login request, disable the entry in Task Manager, then refocus Settings and confirm startup reports disabled while the owned `Run` command still retains `--request-admin`. Re-enable startup through the app and confirm that argument is retained and the disabled `StartupApproved` override is cleared. Also check Task Manager's own re-enable path and the next qualifying login start; changing startup must not immediately request UAC.
- [ ] **Two copies:** use installed and portable executables at different paths. Register copy A, including a Task Manager disabled override, then disable startup from copy B; A's `Run` command and `StartupApproved` value must remain unchanged. Disabling from A must remove both owned values, and a repeat disable must be harmless. A later plain app re-enable defaults to `--autostart`, without reviving the removed administrator preference.
- [ ] **No duplicate helper / unconfirmed start:** repeat start requests and helper recovery after login allow/cancel. Exercise controlled failed-stop and unconfirmed-start conditions: no replacement may start before the old owned process exits, and `adminLaunchUnconfirmed` must not trigger ordinary fallback or another UAC request. Another copy or host holding the helper lock must remain untouched.
- [ ] **Exit cleanup:** test tray quit and desktop process termination in both permission modes. Confirm the owned helper exits and releases its listening port/instance lock; repeat with Settings hidden. Do not infer cleanup by killing all processes with the helper name or by killing a port owner; unrelated owned helpers must remain untouched.
- [ ] **Upgrade (pending):** use the rebuilt candidate installer in an isolated account. Verify the executable/install identity, startup arguments, Task Manager disabled-state preservation and helper lifecycle across upgrade. Older packaged outputs are not evidence for this integration.
- [ ] **Uninstall (pending):** test the rebuilt candidate uninstaller with ordinary and elevated owned helpers. Verify process/port cleanup, removal of only matching startup/approval entries, retention of user files and preservation of another installed/portable copy's registration and helper.

Registry regression tests in `apps/desktop/src-tauri/src/windows_autostart.rs` use temporary keys, covering retained administrator arguments after Task Manager disabling, removal of the current executable's entries, idempotent removal and other-copy preservation. Supervisor regressions cover failed-stop/unconfirmed-launch guards and ordinary fallback; host/UI regressions cover preference updates, unknown-state reporting and startup synchronization. These checks do not interact with real sign-in or approve a real UAC prompt, and no automated totals are assigned to this candidate here.

## 0.6.4 local candidate acceptance

Runtime-center layout regressions and isolated Chromium host/WebSocket mocks cover two equal-height grey cards with aligned, short unclipped descriptions across Chinese/English and 800/640px layouts, permission controls only in Settings, disabled unknown-permission controls, visible warning/error states, details disclosure, ping, themes and start/stop. Unit regressions retain permission-cancellation, reconnection, failed/unknown state and pending-operation guards at the new entry. This is UI/state evidence, not actual UAC, login, installation or upgrade/uninstall acceptance. The login administrator request uses the existing permission-switch path, not a scheduled task; its [first-stage checks](#login-administrator-request-first-stage-manual-acceptance) remain separate from browser-mock results.


Keep an existing 0.6.3 installation intact. NSIS replacement/uninstall is not an automatic local development action; the user performs the actual candidate install/upgrade, while installer automation belongs in an isolated account/CI.

This is development acceptance only: no Release, tag, stable replacement, or release-freeze claim. Preserve existing 0.6.3 outputs by selecting a separate directory for every package gate, from the repository root:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build-desktop.ps1 -ArtifactsDir artifacts/0.6.4
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/audit-desktop-artifacts.ps1 -ArtifactsDir artifacts/0.6.4
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/desktop-runtime-smoke.ps1 -AppPath artifacts/0.6.4/ConvenientWindow-portable/ConvenientWindow.exe
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/desktop-runtime-smoke.ps1 -AppPath artifacts/0.6.4/ConvenientWindow-portable/ConvenientWindow.exe -ExpectConflict
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/desktop-runtime-smoke.ps1 -AppPath artifacts/0.6.4/ConvenientWindow-portable/ConvenientWindow.exe -ForceAppKill
# Isolated account/CI only; do not replace an existing 0.6.3 workstation installation
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/desktop-install-smoke.ps1 -ArtifactsDir artifacts/0.6.4
```

`-ArtifactsDir` is restricted to this repository's artifacts directory. Default npm smoke commands still select root artifacts and may exercise an older package; they are not 0.6.4 evidence unless the paths match. Audit the manifest, checksums, portable payload and `artifacts/0.6.4/convenient-window-0.6.4-windows-x64-setup.exe` before handing off. These are expected paths, not a claim that the files exist or passed. Serialize real helper/install gates; stop the current owned helper normally before changing hosts, never kill by port/name. Both hosts share the single-instance boundary and fixed port 56873.

| Change | Automated regression and manual expectation |
| --- | --- |
| #21 pin order | Check a stationary owner raised above its pin, two overlapping topmost owners, minimize/restore and click-to-unpin. The pin stays above its own window but behind unrelated higher windows. |
| #22 original-pixel pinning | Verify small/large captures, signed coordinates and different DPI. Offset defaults to true (16 px down/right), explicit false survives save/import/reload and covers in place. Large/edge images may extend beyond the screen; manual scaling and original-pixel OCR still work. |
| #23 numeric drafts | Exercise DOM input and configuration readback, not only pure helpers. Valid integers persist; empty/incomplete/out-of-range drafts commit on blur/Enter, old context drafts do not leak across monitor/zone/trigger changes, and temporary displays never gain profiles. |
| #24 early shutdown | Queue stop before engine start and repeat start/stop. Original subscription receives it, cleanup exits normally, no leaked listener or unintended recovery remains. Linux Xvfb lifecycle smoke keeps `-noreset`. |
| #25 permissions and commands | Cover failure-state re-query/unknown, same-owner authenticated broker recovery, cancellation and no duplicate execution. Real UAC cancellation/approval, ordinary command tokens, hidden-settings commands and owner-exit cleanup require interactive acceptance. |
| #26 login administrator request | Cover paired-argument/one-shot launch, cancellation versus unconfirmed launch, Settings/tray synchronization, Task Manager disabled-state recovery and executable-scoped startup removal. Isolated registry regressions are not real login or UAC acceptance; complete the [first-stage checklist](#login-administrator-request-first-stage-manual-acceptance). |

Test both `old helper stopped / replacement failed` and `old elevated helper did not stop`; only a successful state query can confirm the actual permission state. A failed query must show unknown, not false or an old cached true. An ordinary shell/host must remain ordinary even when the helper is elevated. A normal foreground restart or automatic helper recovery must not request elevation. Only the first helper start in a desktop process launched with both `--autostart --request-admin` may consume the saved login request; saving that preference alone must not elevate the current session. Another host occupying the instance lock must remain untouched. Repeat on each host adapter; desktop tests do not prove another adapter works.

Preserve 0.6.3 behavior: edge-hide animation on/off, screenshot-selection overlays, taskbar transparent/acrylic/tinted restoration, master-switch stop, tray quit and uninstall. Test negative coordinates, mixed DPI and multiple displays without automatically restarting Explorer. Administrator mode does not support protected processes. No scheduled task is used; validate the separate login request with the first-stage checklist. Automated totals and real UAC/multi-monitor/taskbar results remain unfilled until obtained from this candidate.

### Evidence boundary for browser mocks and taskbar kernel tests

A real browser with mocked host bridges, WebSocket protocol and UAC outcomes can cover numeric drafts, monitor readiness, pinOffset persistence and failed/unknown permission UI states. It is DOM/state evidence only, not real UAC, native helper elevation, another host adapter's preload/command processes, or installer acceptance. Preserve this distinction when recording candidate results.

[`taskbar-appearance-native-test.cpp`](../helper/native/tests/taskbar-appearance-native-test.cpp) exercises the production security factory in `taskbar-shared-security.h`. It inspects an actual kernel mapping for a Medium mandatory label and only current-user/SYSTEM access SIDs, verifies ordinary-caller write access, and verifies that low-integrity impersonation cannot write. The helper process stays elevated when selected; Everyone is not granted access. These tests do not inject into real Explorer. Record their actual run separately from real transparent/acrylic/tinted rendering, ordinary/elevated/ordinary switches, restoration, old-component adoption and multi-monitor/DPI checks. Neither browser mocks nor kernel-object tests complete interactive acceptance.

Full-App integration tests bound their child process to 30 seconds and the enclosing test to 60 seconds. On memory-constrained machines, serialize validation lanes and use a single Vitest worker rather than running UI compilation alongside native builds; these timeouts do not skip assertions or authorize unlimited retries.
