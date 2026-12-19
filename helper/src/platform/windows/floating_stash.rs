use super::floating_icon::{hwnd, percent_alpha, Event, IconHit, IconUi, Key};
use super::window::{is_layout_candidate, window_at_point_for_drag, window_rect};
use crate::config::FloatingStashConfig;
use crate::core::view_usage::{ViewSession, ViewUpdate};
use crate::platform::{self, InputState, Monitor, Point, Rect, WindowHandle, WindowInfo};
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HANDLE, HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::*;

const WINDOW_TOKEN: PCWSTR = w!("ConvenientWindow.FloatingStash.Owner");
const WINDOW_LIMIT: usize = 48;
const TRANSITION_TIMEOUT: Duration = Duration::from_millis(550);
const RETRY_INTERVAL: Duration = Duration::from_millis(300);
static NEXT_GENERATION: AtomicUsize = AtomicUsize::new(1);
static ICON_COUNT: AtomicUsize = AtomicUsize::new(0);
// Keep the hit at button-down, even if the pointer leaves before the next tick.
static PRESSED_ROOT: AtomicIsize = AtomicIsize::new(0);

pub(super) fn icon_added() {
    ICON_COUNT.fetch_add(1, Ordering::Release);
}
pub(super) fn icon_removed() {
    ICON_COUNT.fetch_sub(1, Ordering::Release);
}

pub(super) fn pointer_down_over_icon(point: Point) -> bool {
    if ICON_COUNT.load(Ordering::Acquire) == 0 {
        return false;
    }
    let root = root_at(point);
    if super::floating_icon::is_icon_window(root) {
        return true;
    }
    PRESSED_ROOT.store(root.0 as isize, Ordering::Relaxed);
    false
}

pub(crate) fn action_target(
    point: Option<Point>,
    target: Option<WindowHandle>,
) -> Result<WindowHandle> {
    let candidate = match target {
        Some(handle) => platform::window_info_for_handle(handle)?,
        None => match point {
            Some(point) => window_at_point_for_drag(point)?.map(|(_, window)| window),
            None => platform::foreground_window_snapshot()?.1,
        },
    };
    let window = candidate.context("未找到可收纳的窗口")?;
    anyhow::ensure!(is_layout_candidate(&window), "该窗口不支持悬浮收纳");
    Ok(window.handle)
}

#[derive(Default)]
pub(crate) struct Controller {
    ui: Option<IconUi>,
    windows: HashMap<WindowHandle, Entry>,
    monitors: Vec<Monitor>,
    icon_size: Option<i32>,
    icon_config: Option<super::floating_icon::IconConfig>,
    center_only: Option<bool>,
    usage: ViewUpdate,
    completed_gestures: u64,
}

pub(crate) type RestoreResult = Arc<OnceLock<bool>>;

struct Entry {
    key: Key,
    restore_result: Option<RestoreResult>,
    icon: WindowHandle,
    hit: IconHit,
    opacity: WindowOpacity,
    original: Rect,
    placement: WINDOWPLACEMENT,
    originally_arranged: bool,
    relocated: bool,
    restore_normal_band: bool,
    phase: Phase,
    icon_visible: bool,
    suppress_hover_until_leave: bool,
    view: Option<ViewSession>,
    gesture_toggle_pending: bool,
}

#[derive(Clone, Copy, Debug)]
enum Phase {
    Minimizing {
        until: Instant,
        initial: bool,
    },
    Hidden {
        hover_since: Option<Instant>,
    },
    Showing {
        until: Instant,
        intent: Intent,
        was_minimized: bool,
        confirm_after: Instant,
        attempts: u8,
    },
    Preview {
        rect: Rect,
        interacted: bool,
        settle_until: Instant,
        leave_since: Option<Instant>,
    },
    RestorePending {
        retry_at: Instant,
        intent: Intent,
        attempts: u8,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Intent {
    Preview,
    Activate,
    Release,
}

impl Controller {
    pub fn owns(&self, target: WindowHandle) -> bool {
        self.windows
            .get(&target)
            .is_some_and(|entry| owns(entry.key))
    }

    pub fn active(&self) -> bool {
        !self.windows.is_empty()
    }

    pub fn toggle(
        &mut self,
        target: WindowHandle,
        config: &FloatingStashConfig,
        now: Instant,
        from_gesture: bool,
    ) -> Result<()> {
        if !config.enabled {
            return Ok(());
        }
        if self.owns(target) {
            let entry = self
                .windows
                .get_mut(&target)
                .expect("owned floating stash entry");
            // Check the live preview before request_show replaces its geometry.
            if matches!(entry.phase, Phase::Preview { .. })
                && !platform::window_is_minimized(target)
            {
                let released = finish_show(entry, Intent::Release, false, &self.monitors).is_some();
                self.completed_gestures += u64::from(from_gesture && released);
                self.remove(target);
                return Ok(());
            }
            request_show(entry, Intent::Release, 1, now)?;
            entry.gesture_toggle_pending = from_gesture;
            return Ok(());
        }
        self.remove(target);
        anyhow::ensure!(
            self.windows.len() < WINDOW_LIMIT,
            "悬浮收纳窗口数量已达上限"
        );
        let window = platform::window_info_for_handle(target)?.context("窗口已关闭")?;
        ensure_candidate(&window)?;
        if self.ui.is_none() {
            self.ui = Some(IconUi::start()?);
        }
        self.configure_icons(config);
        let ui = self.ui.as_ref().expect("started floating icon UI");
        let key = claim(target)?;
        let snapshot = original_placement(target);
        let parked = snapshot.and_then(|placement| {
            let hit = IconHit::default();
            hit.set_center_only(config.center_only);
            let icon = ui.create(
                key,
                window.rect,
                config.icon_size,
                window.title.clone(),
                hit.clone(),
            )?;
            if let Err(error) = minimize(key) {
                ui.remove(icon);
                return Err(error);
            }
            Ok(Entry {
                key,
                restore_result: None,
                icon,
                hit,
                original: window.rect,
                opacity: WindowOpacity::default(),
                placement,
                originally_arranged: window.arranged,
                relocated: false,
                restore_normal_band: false,
                icon_visible: false,
                suppress_hover_until_leave: true,
                view: None,
                gesture_toggle_pending: from_gesture,
                phase: Phase::Minimizing {
                    until: now + TRANSITION_TIMEOUT,
                    initial: true,
                },
            })
        });
        match parked {
            Ok(entry) => {
                self.windows.insert(target, entry);
            }
            Err(error) => {
                release(key);
                return Err(error);
            }
        }
        Ok(())
    }

    pub fn restore_all(&mut self, now: Instant) -> Vec<RestoreResult> {
        let mut requested = Vec::with_capacity(self.windows.len());
        let mut remove = Vec::new();
        for entry in self.windows.values_mut() {
            entry.gesture_toggle_pending = false;
            entry.view = None;
            requested.push(Arc::clone(
                entry.restore_result.get_or_insert_with(Default::default),
            ));
            if !owns(entry.key) {
                remove.push(entry.key.target);
                continue;
            }
            if matches!(
                entry.phase,
                Phase::Showing {
                    intent: Intent::Release,
                    ..
                } | Phase::RestorePending {
                    intent: Intent::Release,
                    ..
                }
            ) {
                continue;
            }
            if !platform::window_is_minimized(entry.key.target)
                && !matches!(entry.phase, Phase::Minimizing { .. })
            {
                let _ = finish_show(entry, Intent::Release, false, &self.monitors);
                remove.push(entry.key.target);
                continue;
            }
            if request_show(entry, Intent::Release, 1, now).is_err() {
                entry.phase = Phase::RestorePending {
                    retry_at: now + RETRY_INTERVAL,
                    intent: Intent::Release,
                    attempts: 1,
                };
            }
        }
        for target in remove {
            self.remove(target);
        }
        requested
    }

    pub fn restore_status(
        requested: &[RestoreResult],
    ) -> (crate::core::floating_stash::RestoreSummary, bool) {
        let mut summary = crate::core::floating_stash::RestoreSummary::default();
        let mut finished = true;
        for result in requested {
            match result.get() {
                Some(true) => summary.restored += 1,
                Some(false) => summary.skipped += 1,
                None => {
                    summary.skipped += 1;
                    finished = false;
                }
            }
        }
        (summary, finished)
    }

    pub fn manage_layout_target(&mut self, target: WindowHandle, applied: bool) -> Result<()> {
        if applied {
            self.remove(target);
        } else if let Some(entry) = self.windows.get(&target).filter(|entry| owns(entry.key)) {
            anyhow::ensure!(
                !matches!(
                    entry.phase,
                    Phase::Minimizing { .. } | Phase::Showing { .. }
                ),
                "floating stash target is still moving"
            );
        }
        Ok(())
    }

    pub fn captured_window(&self, target: WindowHandle) -> Option<(Rect, Option<Rect>, bool)> {
        let entry = self.windows.get(&target)?;
        owns(entry.key).then(|| {
            let normal = entry.placement.rcNormalPosition;
            (
                entry.original,
                (!entry.originally_arranged).then_some(Rect {
                    left: normal.left,
                    top: normal.top,
                    right: normal.right,
                    bottom: normal.bottom,
                }),
                false,
            )
        })
    }

    pub fn take_usage(&mut self) -> ViewUpdate {
        std::mem::take(&mut self.usage)
    }

    pub fn take_completed_gestures(&mut self) -> u64 {
        std::mem::take(&mut self.completed_gestures)
    }

    fn configure_icons(&mut self, config: &FloatingStashConfig) {
        let config = super::floating_icon::IconConfig::from(config);
        if self.icon_config != Some(config) {
            if let Some(ui) = &self.ui {
                ui.configure(config);
                self.icon_config = Some(config);
            }
        }
    }

    pub fn tick(
        &mut self,
        input: InputState,
        cursor: Option<Point>,
        monitors: &[Monitor],
        config: &FloatingStashConfig,
        enabled: bool,
        now: Instant,
    ) -> Vec<anyhow::Error> {
        if self.windows.is_empty() {
            return Vec::new();
        }
        self.configure_icons(config);
        let Some(ui) = self.ui.as_ref() else {
            return Vec::new();
        };
        if self.icon_size != Some(config.icon_size)
            || (!monitors.is_empty() && self.monitors != monitors)
        {
            ui.relayout(config.icon_size);
            self.icon_size = Some(config.icon_size);
            self.monitors = monitors.to_vec();
        }
        if self.center_only != Some(config.center_only) {
            for entry in self.windows.values_mut() {
                entry.hit.set_center_only(config.center_only);
                if let Phase::Hidden { hover_since } = &mut entry.phase {
                    *hover_since = None;
                }
            }
            self.center_only = Some(config.center_only);
        }
        let events = ui.events();
        if enabled
            && events
                .iter()
                .any(|event| matches!(event, Event::RestoreAll))
        {
            self.restore_all(now);
        }
        let Some(ui) = self.ui.as_ref() else {
            return Vec::new();
        };
        for event in events.into_iter().filter(|_| enabled) {
            let (key, intent) = match event {
                Event::Activate(key) => (key, Intent::Activate),
                Event::Restore(key) => (key, Intent::Release),
                Event::Dragged(key) => {
                    if let Some(entry) = self
                        .windows
                        .get_mut(&key.target)
                        .filter(|entry| entry.key == key)
                    {
                        entry.suppress_hover_until_leave = true;
                        if matches!(entry.phase, Phase::Hidden { .. }) {
                            entry.phase = Phase::Hidden { hover_since: None };
                        }
                    }
                    continue;
                }
                Event::RestoreAll => continue,
            };
            if let Some(entry) = self
                .windows
                .get_mut(&key.target)
                .filter(|entry| entry.key == key && owns(key))
            {
                entry.gesture_toggle_pending = false;
                if request_show(entry, intent, 1, now).is_err() {
                    entry.phase = Phase::RestorePending {
                        retry_at: now + RETRY_INTERVAL,
                        intent,
                        attempts: 1,
                    };
                }
            }
        }
        let mouse = cursor.map(root_at);
        let pressed = hwnd(WindowHandle(PRESSED_ROOT.swap(0, Ordering::Relaxed)));
        let foreground = unsafe { GetForegroundWindow() };
        let buttons = input.left_down || input.right_down || input.middle_down;
        let mut remove = Vec::new();
        let mut errors = Vec::new();
        for (&target, entry) in &mut self.windows {
            if entry.restore_normal_band && owns(entry.key) {
                entry.restore_normal_band = raise(hwnd(target), HWND_NOTOPMOST).is_err();
            }
            let live = observe(entry, cursor, mouse, pressed, foreground, buttons);
            let was_stashing = matches!(entry.phase, Phase::Minimizing { initial: true, .. });
            if !enabled {
                entry.gesture_toggle_pending = false;
            }
            let decision = step(entry, live, enabled, config, now);
            if was_stashing
                && matches!(entry.phase, Phase::Hidden { .. })
                && !live.cloaked
                && std::mem::take(&mut entry.gesture_toggle_pending)
            {
                self.completed_gestures += 1;
            }
            match decision {
                Decision::Keep => {}
                Decision::Follow(from, to) => {
                    // A user move supersedes a temporary relocation made for a peek.
                    entry.original = to;
                    entry.relocated = false;
                    entry.originally_arranged = unsafe { IsWindowArranged(hwnd(target)).as_bool() };
                    if let Ok(placement) = original_placement(target) {
                        entry.placement = placement;
                    }
                    ui.follow(entry.icon, from, to);
                }
                Decision::Discard => remove.push(target),
                Decision::Shown(intent, was_minimized) => {
                    let requested = matches!(entry.phase, Phase::Showing { .. });
                    let actual = finish_show(entry, intent, was_minimized, monitors);
                    if intent == Intent::Release {
                        self.completed_gestures += u64::from(
                            std::mem::take(&mut entry.gesture_toggle_pending)
                                && actual.is_some()
                                && !live.cloaked,
                        );
                    }
                    if let Some(rect) =
                        actual.filter(|_| intent != Intent::Release && !live.cloaked)
                    {
                        // A parked icon may be outside the original window (for
                        // example after dragging it). Grant one uninterrupted
                        // visit until the pointer leaves the original icon spot.
                        entry.suppress_hover_until_leave = true;
                        entry.phase = Phase::Preview {
                            rect,
                            interacted: intent == Intent::Activate || live.pressed,
                            settle_until: now + Duration::from_millis(200),
                            leave_since: None,
                        };
                        if requested && was_minimized && entry.view.is_none() {
                            entry.view = Some(ViewSession::default());
                        }
                    } else {
                        remove.push(target);
                    }
                }
                Decision::Minimize => match minimize(entry.key) {
                    Ok(()) => {
                        entry.phase = Phase::Minimizing {
                            until: now + TRANSITION_TIMEOUT,
                            initial: false,
                        };
                    }
                    Err(error) => {
                        errors.push(error);
                        remove.push(target);
                    }
                },
                Decision::Show(intent, attempts) => {
                    match request_show(entry, intent, attempts, now) {
                        Ok(()) => {}
                        Err(error) => {
                            entry.phase = Phase::RestorePending {
                                retry_at: now + RETRY_INTERVAL,
                                intent,
                                attempts,
                            };
                            errors.push(error);
                        }
                    }
                }
            }
            let expanded = enabled
                && live.exists
                && !live.minimized
                && matches!(entry.phase, Phase::Preview { .. });
            if !enabled
                || !live.exists
                || live.minimized
                || live.cloaked
                || matches!(
                    decision,
                    Decision::Discard | Decision::Shown(Intent::Release, _)
                )
                || matches!(entry.phase, Phase::Minimizing { .. } | Phase::Hidden { .. })
            {
                entry.view = None;
            } else if let Some(view) = entry.view.as_mut() {
                let target = hwnd(target);
                let interacted = matches!(
                    entry.phase,
                    Phase::Preview {
                        interacted: true,
                        ..
                    }
                );
                let activated = matches!(decision, Decision::Shown(Intent::Activate, _));
                let explicit = activated || live.pressed;
                // With the cursor still over the icon, confirm the preview is above
                // other windows at its center before counting unattended hover time.
                let preview_hits = (live.icon_hovered || activated)
                    && live
                        .rect
                        .is_some_and(|rect| belongs_to(root_at(rect_center(rect)), target));
                let focused = (interacted || activated)
                    && belongs_to(
                        if activated {
                            unsafe { GetForegroundWindow() }
                        } else {
                            foreground
                        },
                        target,
                    );
                let visible = expanded
                    && live.rect.is_some()
                    && (live.window_hovered || preview_hits || focused || live.pressed);
                let update = view.observe(now, visible, explicit);
                self.usage.views += update.views;
                self.usage.duration = self.usage.duration.max(update.duration);
            }
            entry.opacity.update(
                entry.key,
                if expanded { config.window_opacity } else { 100 },
            );
            let icon_visible = enabled
                && live.minimized
                && !live.cloaked
                && live.exists
                && matches!(entry.phase, Phase::Hidden { .. });
            if entry.icon_visible != icon_visible {
                ui.show(entry.icon, icon_visible);
                entry.icon_visible = icon_visible;
            }
        }
        for target in remove {
            self.remove(target);
        }
        errors
    }

    fn remove(&mut self, target: WindowHandle) {
        if let Some(mut entry) = self.windows.remove(&target) {
            entry.opacity.update(entry.key, 100);
            if let Some(result) = &entry.restore_result {
                let restored = owns(entry.key)
                    && unsafe { IsWindowVisible(hwnd(target)) }.as_bool()
                    && !platform::window_is_minimized(target);
                let _ = result.set(restored);
            }
            restore_z_order(&entry);
            release(entry.key);
            if let Some(ui) = &self.ui {
                ui.remove(entry.icon);
            }
        }
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        // Cover abnormal engine termination and the final shutdown attempt.
        for entry in self.windows.values_mut() {
            entry.opacity.update(entry.key, 100);
            if !owns(entry.key) {
                continue;
            }
            if platform::window_is_minimized(entry.key.target)
                || matches!(entry.phase, Phase::Minimizing { .. })
            {
                if request_show(entry, Intent::Release, 1, Instant::now()).is_ok()
                    && (entry.relocated || entry.originally_arranged)
                {
                    let _ = restore_original_position(entry);
                }
            } else {
                let _ = finish_show(entry, Intent::Release, false, &self.monitors);
            }
            restore_z_order(entry);
            release(entry.key);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct LayerAttributes {
    color: COLORREF,
    alpha: u8,
    flags: LAYERED_WINDOW_ATTRIBUTES_FLAGS,
}

impl LayerAttributes {
    fn read(window: HWND) -> Option<Self> {
        let mut attrs = Self::default();
        unsafe {
            GetLayeredWindowAttributes(
                window,
                Some(&mut attrs.color),
                Some(&mut attrs.alpha),
                Some(&mut attrs.flags),
            )
            .ok()?;
        }
        if attrs.flags.0 & LWA_COLORKEY.0 == 0 {
            attrs.color = COLORREF(0);
        }
        Some(attrs)
    }

    fn write(self, window: HWND) -> bool {
        unsafe { SetLayeredWindowAttributes(window, self.color, self.alpha, self.flags).is_ok() }
    }
}

#[derive(Default)]
struct WindowOpacity {
    requested: Option<u8>,
    original: Option<LayerAttributes>,
    applied: Option<LayerAttributes>,
}

impl WindowOpacity {
    fn update(&mut self, key: Key, percent: u8) {
        let requested = (percent < 100).then_some(percent);
        if self.requested == requested || !owns(key) {
            return;
        }
        let window = hwnd(key.target);
        let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) };
        let layered = WS_EX_LAYERED.0 as isize;
        let first = self.requested.is_none();
        self.requested = requested;
        if first {
            if style & layered != 0 {
                // Per-pixel layered apps cannot safely switch to global alpha.
                self.original = LayerAttributes::read(window);
                if self.original.is_none() {
                    return;
                }
            } else {
                unsafe {
                    SetWindowLongPtrW(window, GWL_EXSTYLE, style | layered);
                }
                if unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } & layered == 0 {
                    return;
                }
            }
        } else if self.applied.is_none() || LayerAttributes::read(window) != self.applied {
            // The application changed its own effect. Leave it alone until the next preview.
            self.original = None;
            self.applied = None;
            return;
        }
        if let Some(percent) = requested {
            let base = self.original.unwrap_or_default();
            let attrs = LayerAttributes {
                alpha: percent_alpha(percent),
                flags: base.flags | LWA_ALPHA,
                ..base
            };
            if attrs.write(window) {
                self.applied = Some(attrs);
                return;
            }
        }
        if let Some(original) = self.original.take() {
            original.write(window);
        } else {
            unsafe {
                SetWindowLongPtrW(window, GWL_EXSTYLE, style & !layered);
            }
        }
        self.applied = None;
    }
}

fn restore_z_order(entry: &Entry) {
    if entry.restore_normal_band && owns(entry.key) {
        let _ = raise(hwnd(entry.key.target), HWND_NOTOPMOST);
    }
}

fn ensure_candidate(window: &WindowInfo) -> Result<()> {
    anyhow::ensure!(is_layout_candidate(window), "该窗口不支持悬浮收纳");
    anyhow::ensure!(
        !platform::window_is_minimized(window.handle),
        "窗口已经最小化"
    );
    anyhow::ensure!(
        !platform::window_is_cloaked(window.handle),
        "窗口不在当前虚拟桌面"
    );
    anyhow::ensure!(!window.maximized, "请先退出最大化，再收纳窗口");
    let style = unsafe { GetWindowLongPtrW(hwnd(window.handle), GWL_STYLE) } as u32;
    anyhow::ensure!(style & WS_MINIMIZEBOX.0 != 0, "该窗口不支持最小化");
    Ok(())
}

fn claim(target: WindowHandle) -> Result<Key> {
    let window = hwnd(target);
    let generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
    let key = Key { target, generation };
    unsafe {
        anyhow::ensure!(
            GetPropW(window, WINDOW_TOKEN).0.is_null(),
            "窗口已由另一个实例收纳"
        );
        SetPropW(window, WINDOW_TOKEN, token(key)).context("无法验证该窗口的收纳所有权")?;
    }
    Ok(key)
}

fn token(key: Key) -> HANDLE {
    HANDLE(key.generation as *mut c_void)
}

fn owns(key: Key) -> bool {
    unsafe { GetPropW(hwnd(key.target), WINDOW_TOKEN) == token(key) }
}

fn release(key: Key) {
    if owns(key) {
        let _ = unsafe { RemovePropW(hwnd(key.target), WINDOW_TOKEN) };
    }
}

fn original_placement(target: WindowHandle) -> Result<WINDOWPLACEMENT> {
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    unsafe {
        GetWindowPlacement(hwnd(target), &mut placement)?;
    }
    Ok(placement)
}

fn minimize(key: Key) -> Result<()> {
    anyhow::ensure!(owns(key), "floating stash target changed before minimizing");
    let window = hwnd(key.target);
    unsafe {
        ShowWindowAsync(window, SW_SHOWMINNOACTIVE).ok()?;
    }
    Ok(())
}

fn request_show(entry: &mut Entry, intent: Intent, attempts: u8, now: Instant) -> Result<()> {
    if intent == Intent::Release {
        entry.view = None;
    }
    let show_was_pending = matches!(
        entry.phase,
        Phase::Minimizing { .. }
            | Phase::Showing {
                was_minimized: true,
                ..
            }
    );
    let was_minimized = platform::window_is_minimized(entry.key.target) || show_was_pending;
    if was_minimized {
        show_window(entry, intent)?;
    }
    entry.phase = Phase::Showing {
        until: now + TRANSITION_TIMEOUT,
        intent,
        was_minimized,
        confirm_after: if show_was_pending {
            now + Duration::from_millis(50)
        } else {
            now
        },
        attempts,
    };
    Ok(())
}

fn show_window(entry: &Entry, intent: Intent) -> Result<()> {
    anyhow::ensure!(
        owns(entry.key),
        "floating stash target changed before restore"
    );
    let window = hwnd(entry.key.target);
    let command = if intent == Intent::Activate {
        SW_RESTORE
    } else {
        SW_SHOWNOACTIVATE
    };
    unsafe {
        ShowWindowAsync(window, command).ok()?;
    }
    Ok(())
}

fn finish_show(
    entry: &mut Entry,
    intent: Intent,
    was_minimized: bool,
    monitors: &[Monitor],
) -> Option<Rect> {
    if !owns(entry.key) {
        return None;
    }
    let window = hwnd(entry.key.target);
    let mut rect = window_rect(window).ok()?;
    if intent == Intent::Release {
        let manually_moved = matches!(entry.phase, Phase::Preview { rect: expected, .. }
            if materially_moved(expected, rect));
        if !manually_moved && (entry.relocated || (was_minimized && entry.originally_arranged)) {
            let _ = restore_original_position(entry);
        }
        return Some(rect);
    }
    if was_minimized && !platform::window_is_cloaked(entry.key.target) {
        let icon = window_rect(hwnd(entry.icon)).ok()?;
        let center = rect_center(icon);
        if let Some(monitor) = monitors
            .iter()
            .find(|monitor| monitor.bounds.contains(center))
        {
            let desired = preview_rect(entry.original, icon, monitor.work_area);
            if materially_moved(desired, rect) && move_no_activate(entry.key, desired).is_ok() {
                rect = desired;
            }
            entry.relocated = materially_moved(entry.original, rect);
        }
    }
    if intent == Intent::Activate {
        unsafe {
            let _ = SetForegroundWindow(window);
        }
    } else if was_minimized && !platform::window_is_cloaked(entry.key.target) {
        // HWND_TOP can leave an inactive window behind the current foreground.
        // Moving through the topmost band makes it visible without activation.
        // Only undo topmost when we added it, including on cleanup after failure.
        if unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0 == 0 {
            if raise(window, HWND_TOPMOST).is_ok() && owns(entry.key) {
                entry.restore_normal_band = raise(window, HWND_NOTOPMOST).is_err();
            }
        } else {
            let _ = raise(window, HWND_TOPMOST);
        }
    }
    Some(rect)
}

fn restore_original_position(entry: &Entry) -> Result<()> {
    if platform::monitors().is_ok_and(|monitors| {
        monitors
            .iter()
            .any(|monitor| monitor.bounds.contains(rect_center(entry.original)))
    }) {
        move_no_activate(entry.key, entry.original)?;
    }
    Ok(())
}

fn move_no_activate(key: Key, rect: Rect) -> Result<()> {
    anyhow::ensure!(
        owns(key),
        "floating stash target changed before positioning"
    );
    unsafe {
        SetWindowPos(
            hwnd(key.target),
            HWND::default(),
            rect.left,
            rect.top,
            rect.width(),
            rect.height(),
            SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
        )?;
    }
    Ok(())
}

fn preview_rect(original: Rect, icon: Rect, area: Rect) -> Rect {
    let center = rect_center(icon);
    if original.contains(center) && area.contains(rect_center(original)) {
        return original;
    }
    let width = original.width().min(area.width());
    let height = original.height().min(area.height());
    let left = (center.x - width / 2).clamp(area.left, area.right - width);
    let top = (center.y - icon.height()).clamp(area.top, area.bottom - height);
    Rect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

fn raise(target: HWND, insert_after: HWND) -> Result<()> {
    unsafe {
        SetWindowPos(
            target,
            insert_after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS,
        )?;
    }
    Ok(())
}

#[derive(Clone, Copy, Default)]
struct Live {
    exists: bool,
    minimized: bool,
    cloaked: bool,
    icon_hovered: bool,
    window_hovered: bool,
    pressed: bool,
    foreground: bool,
    busy: bool,
    rect: Option<Rect>,
}

fn observe(
    entry: &Entry,
    cursor: Option<Point>,
    mouse: Option<HWND>,
    pressed: HWND,
    foreground: HWND,
    buttons: bool,
) -> Live {
    if !owns(entry.key) {
        return Live::default();
    }
    let target = hwnd(entry.key.target);
    if !unsafe { IsWindowVisible(target) }.as_bool() {
        return Live::default();
    }
    let minimized = platform::window_is_minimized(entry.key.target);
    let cloaked = platform::window_is_cloaked(entry.key.target);
    let icon = hwnd(entry.icon);
    let icon_hovered = if matches!(entry.phase, Phase::Preview { .. }) {
        cursor.is_some_and(|point| window_rect(icon).is_ok_and(|rect| rect.contains(point)))
    } else {
        if entry.icon_visible {
            mouse == Some(icon)
                && foreground != icon
                && cursor.is_some_and(|p| {
                    window_rect(icon).is_ok_and(|rect| {
                        entry.hit.opens(
                            Point {
                                x: p.x - rect.left,
                                y: p.y - rect.top,
                            },
                            rect.width(),
                        )
                    })
                })
        } else {
            cursor.is_some_and(|point| window_rect(icon).is_ok_and(|rect| rect.contains(point)))
        }
    };
    let window_hovered = !minimized && mouse.is_some_and(|over| belongs_to(over, target));
    let foreground = !minimized && belongs_to(foreground, target);
    let busy = buttons || (!minimized && thread_busy(target));
    let rect = (!minimized && !cloaked)
        .then(|| window_rect(target).ok())
        .flatten();
    Live {
        exists: true,
        minimized,
        cloaked,
        icon_hovered,
        window_hovered,
        pressed: !minimized && belongs_to(pressed, target),
        foreground,
        busy,
        rect,
    }
}

fn root_at(point: Point) -> HWND {
    unsafe {
        GetAncestor(
            WindowFromPoint(POINT {
                x: point.x,
                y: point.y,
            }),
            GA_ROOT,
        )
    }
}

fn belongs_to(window: HWND, target: HWND) -> bool {
    !window.0.is_null()
        && (window == target || unsafe { GetAncestor(window, GA_ROOTOWNER) } == target)
}

fn thread_busy(target: HWND) -> bool {
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    let thread = unsafe { GetWindowThreadProcessId(target, None) };
    if thread == 0 || unsafe { GetGUIThreadInfo(thread, &mut info) }.is_err() {
        return false;
    }
    (info.flags.0 & (GUI_INMOVESIZE | GUI_INMENUMODE | GUI_POPUPMENUMODE | GUI_SYSTEMMENUMODE).0
        != 0
        && [info.hwndActive, info.hwndMenuOwner, info.hwndMoveSize]
            .into_iter()
            .any(|window| belongs_to(window, target)))
        || belongs_to(unsafe { GetAncestor(info.hwndCapture, GA_ROOT) }, target)
}

fn rect_center(rect: Rect) -> Point {
    Point {
        x: rect.left + rect.width() / 2,
        y: rect.top + rect.height() / 2,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Decision {
    Keep,
    Follow(Rect, Rect),
    Discard,
    Minimize,
    Show(Intent, u8),
    Shown(Intent, bool),
}

fn step(
    entry: &mut Entry,
    live: Live,
    enabled: bool,
    config: &FloatingStashConfig,
    now: Instant,
) -> Decision {
    if !live.exists {
        return Decision::Discard;
    }
    if !enabled
        && !matches!(
            entry.phase,
            Phase::Showing {
                intent: Intent::Release,
                ..
            } | Phase::RestorePending {
                intent: Intent::Release,
                ..
            }
        )
    {
        if live.minimized || matches!(entry.phase, Phase::Minimizing { .. }) {
            return Decision::Show(Intent::Release, 1);
        }
        return Decision::Shown(Intent::Release, false);
    }
    match &mut entry.phase {
        Phase::Minimizing { until, initial } => {
            if live.minimized {
                entry.suppress_hover_until_leave |= !*initial;
                entry.phase = Phase::Hidden { hover_since: None };
            } else if now >= *until {
                return Decision::Discard;
            }
        }
        Phase::Hidden { hover_since } => {
            if !live.minimized {
                return Decision::Discard;
            }
            if !live.icon_hovered && entry.icon_visible {
                entry.suppress_hover_until_leave = false;
            }
            if !config.hover_to_open
                || live.cloaked
                || live.busy
                || !live.icon_hovered
                || entry.suppress_hover_until_leave
            {
                *hover_since = None;
            } else if elapsed(hover_since, now, config.hover_delay_ms) {
                return Decision::Show(Intent::Preview, 1);
            }
        }
        Phase::Showing {
            until,
            intent,
            was_minimized,
            confirm_after,
            attempts,
        } => {
            if !live.minimized && now >= *confirm_after {
                let intent = *intent;
                return Decision::Shown(intent, *was_minimized);
            }
            if now >= *until {
                if *intent == Intent::Release || *intent == Intent::Activate {
                    entry.phase = Phase::RestorePending {
                        retry_at: now + RETRY_INTERVAL,
                        intent: *intent,
                        attempts: *attempts,
                    };
                } else {
                    entry.suppress_hover_until_leave = true;
                    entry.phase = Phase::Hidden { hover_since: None };
                }
            }
        }
        Phase::Preview {
            rect,
            interacted,
            settle_until,
            leave_since,
        } => {
            if live.minimized {
                return Decision::Discard;
            }
            // A no-activate restore can inherit the foreground from before stashing.
            // Only a deliberate activation or a press inside this preview pins it.
            *interacted |= live.pressed;
            if let Some(current) = live
                .rect
                .filter(|current| now >= *settle_until && materially_moved(*rect, *current))
            {
                *leave_since = None;
                return Decision::Follow(std::mem::replace(rect, current), current);
            }
            if !live.icon_hovered {
                entry.suppress_hover_until_leave = false;
            }
            if live.busy
                || (*interacted && live.foreground)
                || live.window_hovered
                || (entry.suppress_hover_until_leave && live.icon_hovered)
            {
                *leave_since = None;
            } else if elapsed(leave_since, now, config.leave_delay_ms) {
                return Decision::Minimize;
            }
        }
        Phase::RestorePending {
            retry_at,
            intent,
            attempts,
        } => {
            if !live.minimized {
                return Decision::Shown(*intent, true);
            }
            if now >= *retry_at {
                if *attempts >= 4 {
                    if !enabled {
                        return Decision::Discard;
                    }
                    if let Some(result) = entry.restore_result.take() {
                        let _ = result.set(false);
                    }
                    entry.suppress_hover_until_leave = true;
                    entry.phase = Phase::Hidden { hover_since: None };
                } else {
                    return Decision::Show(*intent, attempts.saturating_add(1));
                }
            }
        }
    }
    Decision::Keep
}

fn elapsed(started: &mut Option<Instant>, now: Instant, delay_ms: u64) -> bool {
    now.saturating_duration_since(*started.get_or_insert(now)) >= Duration::from_millis(delay_ms)
}

fn materially_moved(original: Rect, live: Rect) -> bool {
    let original = [original.left, original.top, original.right, original.bottom];
    let live = [live.left, live.top, live.right, live.bottom];
    original
        .into_iter()
        .zip(live)
        .any(|(from, to)| from.abs_diff(to) > 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::windows::native_test_windows::{IsolatedDesktop, TestWindow};

    fn dir_rect(left: i32, top: i32, width: i32, height: i32) -> Rect {
        Rect {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    fn fixture() -> Entry {
        Entry {
            restore_result: None,
            key: Key {
                target: WindowHandle(1),
                generation: 1,
            },
            icon: WindowHandle(2),
            hit: IconHit::default(),
            opacity: WindowOpacity::default(),
            original: dir_rect(100, 100, 300, 200),
            placement: WINDOWPLACEMENT::default(),
            originally_arranged: false,
            relocated: false,
            restore_normal_band: false,
            icon_visible: true,
            suppress_hover_until_leave: true,
            view: None,
            gesture_toggle_pending: false,
            phase: Phase::Hidden { hover_since: None },
        }
    }

    #[test]
    fn defaults_and_legacy_profiles_require_a_click_even_after_a_long_hover() {
        let start = Instant::now();
        let config: FloatingStashConfig = serde_json::from_str(r#"{"hoverDelayMs":0}"#).unwrap();
        assert!(!config.hover_to_open && !FloatingStashConfig::default().hover_to_open);
        assert!(config.center_only && FloatingStashConfig::default().center_only);
        assert_eq!(
            (
                config.icon_opacity,
                config.docked_opacity,
                config.window_opacity
            ),
            (100, 50, 100)
        );
        assert_eq!(config.hover_delay_ms, 0);
        assert_eq!(config.leave_delay_ms, 0);
        let mut entry = fixture();
        entry.suppress_hover_until_leave = false;
        for at in [0, 200, 2000] {
            let live = Live {
                exists: true,
                minimized: true,
                icon_hovered: true,
                ..Default::default()
            };
            assert_eq!(
                step(
                    &mut entry,
                    live,
                    true,
                    &config,
                    start + Duration::from_millis(at)
                ),
                Decision::Keep
            );
        }
    }

    #[test]
    fn hover_requires_reentry_and_a_continuous_visit() {
        let start = Instant::now();
        let config = FloatingStashConfig {
            hover_to_open: true,
            ..Default::default()
        };
        let mut entry = fixture();
        let mut next = |at, over, down| {
            step(
                &mut entry,
                Live {
                    exists: true,
                    minimized: true,
                    icon_hovered: over,
                    busy: down,
                    ..Default::default()
                },
                true,
                &config,
                start + Duration::from_millis(at),
            )
        };
        assert_eq!(next(0, true, false), Decision::Keep);
        assert_eq!(next(200, true, false), Decision::Keep);
        assert_eq!(next(210, false, false), Decision::Keep);
        assert_eq!(next(220, true, false), Decision::Keep);
        assert_eq!(next(300, false, false), Decision::Keep);
        assert_eq!(next(310, true, true), Decision::Keep);
        assert_eq!(next(600, true, true), Decision::Keep);
        assert_eq!(next(610, true, false), Decision::Keep);
        assert_eq!(next(909, true, false), Decision::Keep);
        assert_eq!(next(910, true, false), Decision::Show(Intent::Preview, 1));
    }

    #[test]
    fn first_hover_leaves_even_if_the_window_is_still_foreground() {
        let now = Instant::now();
        let mut entry = fixture();
        entry.phase = Phase::Preview {
            rect: entry.original,
            interacted: false,
            settle_until: now,
            leave_since: None,
        };
        let config = FloatingStashConfig {
            hover_to_open: true,
            ..Default::default()
        };
        let mut live = Live {
            exists: true,
            foreground: true,
            window_hovered: true,
            icon_hovered: true,
            ..Default::default()
        };
        assert_eq!(step(&mut entry, live, true, &config, now), Decision::Keep);
        live.window_hovered = false;
        live.icon_hovered = false;
        assert_eq!(
            step(
                &mut entry,
                live,
                true,
                &config,
                now + Duration::from_millis(25)
            ),
            Decision::Minimize
        );
    }

    #[test]
    fn quick_press_in_preview_keeps_it_open_until_focus_leaves() {
        let now = Instant::now();
        let mut entry = fixture();
        entry.phase = Phase::Preview {
            rect: entry.original,
            interacted: false,
            settle_until: now,
            leave_since: None,
        };
        let config = FloatingStashConfig::default();
        let mut live = Live {
            exists: true,
            foreground: true,
            pressed: true,
            ..Default::default()
        };
        assert_eq!(step(&mut entry, live, true, &config, now), Decision::Keep);
        live.pressed = false;
        assert_eq!(step(&mut entry, live, true, &config, now), Decision::Keep);
        live.foreground = false;
        assert_eq!(
            step(&mut entry, live, true, &config, now),
            Decision::Minimize
        );
    }

    #[test]
    fn foreground_and_native_interaction_reset_leave_delay_and_real_move_follows() {
        let start = Instant::now();
        let config = FloatingStashConfig {
            leave_delay_ms: 400,
            ..Default::default()
        };
        let mut entry = fixture();
        let rect = entry.original;
        entry.phase = Phase::Preview {
            rect,
            interacted: true,
            settle_until: start,
            leave_since: None,
        };
        let mut next = |at, hover, focus, busy, rect| {
            step(
                &mut entry,
                Live {
                    exists: true,
                    window_hovered: hover,
                    foreground: focus,
                    busy,
                    rect: Some(rect),
                    ..Default::default()
                },
                true,
                &config,
                start + Duration::from_millis(at),
            )
        };
        assert_eq!(next(0, false, false, false, rect), Decision::Keep);
        assert_eq!(next(399, false, true, false, rect), Decision::Keep);
        assert_eq!(next(700, false, false, true, rect), Decision::Keep);
        assert_eq!(next(900, true, false, false, rect), Decision::Keep);
        assert_eq!(next(1000, false, false, false, rect), Decision::Keep);
        assert_eq!(next(1399, false, false, false, rect), Decision::Keep);
        assert_eq!(next(1400, false, false, false, rect), Decision::Minimize);
        assert_eq!(
            next(1500, true, true, true, dir_rect(120, 100, 300, 200)),
            Decision::Follow(rect, dir_rect(120, 100, 300, 200))
        );
    }

    #[test]
    fn preview_follows_a_dragged_icon_and_stays_in_its_work_area() {
        let original = dir_rect(50, 80, 320, 260);
        let local_icon = dir_rect(200, 140, 44, 44);
        assert_eq!(
            preview_rect(original, local_icon, dir_rect(0, 0, 1000, 700)),
            original
        );
        let moved_icon = dir_rect(-60, 460, 44, 44);
        let moved = preview_rect(original, moved_icon, dir_rect(-960, 0, 960, 520));
        assert!(moved.contains(rect_center(moved_icon)));
        assert_eq!(moved.right, 0);
        assert_eq!(moved.bottom, 520);
        assert_eq!(moved.width(), original.width());
    }

    fn pump() {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    #[track_caller]
    fn wait(mut predicate: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            pump();
            if predicate() {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "isolated floating stash condition timed out"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn ordinary_window(title: &str, rect: Rect) -> TestWindow {
        let window = TestWindow::new(title);
        unsafe {
            let target = hwnd(window.handle());
            let style = GetWindowLongPtrW(target, GWL_STYLE);
            SetWindowLongPtrW(
                target,
                GWL_STYLE,
                // STATIC is mouse-transparent unless SS_NOTIFY is enabled.
                style | WS_MINIMIZEBOX.0 as isize | WS_SYSMENU.0 as isize | 0x0100,
            );
            SetWindowPos(
                target,
                HWND::default(),
                rect.left,
                rect.top,
                rect.width(),
                rect.height(),
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED,
            )
            .unwrap();
        }
        window
    }

    #[test]
    fn isolated_native_floating_stash_preserves_window_placement_and_topmost() {
        let _desktop = IsolatedDesktop::new();
        let rect = dir_rect(110, 150, 410, 280);
        let first = ordinary_window("floating normal", rect);
        let second = ordinary_window("floating already topmost", rect);
        let cover = ordinary_window("ordinary window covering the preview", rect);
        platform::set_window_topmost(second.handle(), true).unwrap();
        let original = window_rect(hwnd(first.handle())).unwrap();
        let originally_focused = unsafe { GetForegroundWindow() };
        let mut controller = Controller::default();
        let config = FloatingStashConfig {
            leave_delay_ms: 400,
            ..Default::default()
        };
        let monitors = platform::monitors().unwrap();
        for target in [first.handle(), second.handle()] {
            controller
                .toggle(target, &config, Instant::now(), false)
                .unwrap();
        }
        wait(|| {
            let errors = controller.tick(
                InputState::default(),
                None,
                &monitors,
                &config,
                true,
                Instant::now(),
            );
            assert!(errors.is_empty(), "{errors:?}");
            controller.windows.values().all(|entry| {
                matches!(entry.phase, Phase::Hidden { .. })
                    && unsafe { IsWindowVisible(hwnd(entry.icon)).as_bool() }
            })
        });
        let first_icon = controller.windows[&first.handle()].icon;
        let second_icon = controller.windows[&second.handle()].icon;
        assert_ne!(
            window_rect(hwnd(first_icon)).unwrap(),
            window_rect(hwnd(second_icon)).unwrap()
        );
        assert!(platform::window_is_minimized(first.handle()));
        assert!(platform::window_is_minimized(second.handle()));
        assert!(controller.captured_window(first.handle()).is_some());
        let first_key = controller.windows[&first.handle()].key;
        raise(hwnd(cover.handle()), HWND_TOPMOST).unwrap();
        raise(hwnd(cover.handle()), HWND_NOTOPMOST).unwrap();
        request_show(
            controller.windows.get_mut(&first.handle()).unwrap(),
            Intent::Preview,
            1,
            Instant::now(),
        )
        .unwrap();
        wait(|| {
            let _ = controller.tick(
                InputState::default(),
                None,
                &monitors,
                &config,
                true,
                Instant::now(),
            );
            matches!(
                controller.windows[&first.handle()].phase,
                Phase::Preview { .. }
            ) && unsafe { !IsWindowVisible(hwnd(first_icon)).as_bool() }
        });
        assert_eq!(unsafe { GetForegroundWindow() }, originally_focused);
        assert_eq!(window_rect(hwnd(first.handle())).unwrap(), original);
        let mut before_cover = false;
        let mut window = unsafe { GetTopWindow(HWND::default()).unwrap() };
        while !window.0.is_null() {
            if window == hwnd(first.handle()) {
                before_cover = true;
                break;
            }
            if window == hwnd(cover.handle()) {
                break;
            }
            window = unsafe { GetWindow(window, GW_HWNDNEXT).unwrap_or_default() };
        }
        assert!(
            before_cover,
            "preview must be above an overlapping ordinary window"
        );
        assert!(!first.topmost());
        assert!(second.topmost());

        // Disable during preview must remove both icons and release both real windows.
        let requested = controller.restore_all(Instant::now());
        wait(|| {
            let _ = controller.tick(
                InputState::default(),
                None,
                &monitors,
                &config,
                false,
                Instant::now(),
            );
            let (summary, finished) = Controller::restore_status(&requested);
            finished && summary.restored == 2 && !controller.active()
        });
        assert!(!owns(first_key));
        assert!(!platform::window_is_minimized(second.handle()));
        assert!(second.topmost());
        wait(|| unsafe {
            !IsWindow(hwnd(first_icon)).as_bool() && !IsWindow(hwnd(second_icon)).as_bool()
        });
    }

    #[test]
    fn isolated_hover_roundtrip_uses_the_visible_icon_and_real_hit_testing() {
        let _desktop = IsolatedDesktop::new();
        let target = ordinary_window("floating hover cycle", dir_rect(110, 150, 410, 280));
        let config = FloatingStashConfig {
            hover_to_open: true,
            ..Default::default()
        };
        let monitors = platform::monitors().unwrap();
        let mut controller = Controller::default();
        let mut measured = ViewUpdate::default();
        let handle = target.handle();
        let away = Point { x: 10, y: 10 };
        assert_eq!(
            action_target(Some(Point { x: 200, y: 220 }), None).unwrap(),
            handle
        );
        controller
            .toggle(handle, &config, Instant::now(), false)
            .unwrap();
        let icon = hwnd(controller.windows[&handle].icon);
        let mut sample = |cursor, now| {
            let errors = controller.tick(
                InputState::default(),
                Some(cursor),
                &monitors,
                &config,
                true,
                now,
            );
            assert!(errors.is_empty(), "{errors:?}");
            let update = controller.take_usage();
            measured.views += update.views;
            measured.duration += update.duration;
            controller.windows[&handle].phase
        };
        wait(|| {
            matches!(sample(away, Instant::now()), Phase::Hidden { .. })
                && unsafe { IsWindowVisible(icon).as_bool() }
        });
        let center = rect_center(window_rect(icon).unwrap());
        assert_eq!(root_at(center), icon, "visible icon must be hit-testable");
        assert!(pointer_down_over_icon(center));
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        sample(away, at(0));
        let bounds = window_rect(icon).unwrap();
        let rim = Point {
            x: bounds.left + bounds.width() / 8,
            y: center.y,
        };
        assert_eq!(root_at(rim), icon);
        assert!(matches!(
            sample(rim, at(5)),
            Phase::Hidden { hover_since: None }
        ));
        sample(center, at(10));
        assert!(matches!(
            sample(rim, at(100)),
            Phase::Hidden { hover_since: None }
        ));
        sample(center, at(110));
        assert!(matches!(sample(center, at(409)), Phase::Hidden { .. }));
        assert!(matches!(sample(center, at(410)), Phase::Showing { .. }));
        wait(|| {
            matches!(sample(center, at(430)), Phase::Preview { .. })
                && !unsafe { IsWindowVisible(icon).as_bool() }
        });
        assert!(!platform::window_is_minimized(handle));
        assert_eq!(root_at(center), hwnd(handle));
        assert!(matches!(sample(away, at(450)), Phase::Minimizing { .. }));
        wait(|| {
            matches!(sample(away, at(480)), Phase::Hidden { .. })
                && unsafe { IsWindowVisible(icon).as_bool() }
        });
        assert!(platform::window_is_minimized(handle));
        assert!(pointer_down_over_icon(center));
        sample(away, at(500));
        sample(center, at(520));
        assert!(matches!(sample(center, at(820)), Phase::Showing { .. }));
        wait(|| {
            matches!(
                sample(center, at(840)),
                Phase::Preview {
                    interacted: false,
                    ..
                }
            ) && !unsafe { IsWindowVisible(icon).as_bool() }
        });
        assert!(!pointer_down_over_icon(away));
        assert!(matches!(
            sample(center, at(860)),
            Phase::Preview {
                interacted: false,
                ..
            }
        ));
        assert!(!pointer_down_over_icon(center));
        assert!(matches!(
            sample(center, at(880)),
            Phase::Preview {
                interacted: true,
                ..
            }
        ));
        sample(center, at(1000));
        sample(away, at(1020));
        wait(|| {
            matches!(sample(away, at(1050)), Phase::Hidden { .. })
                && unsafe { IsWindowVisible(icon).as_bool() }
        });
        sample(away, at(1070));
        sample(center, at(1100));
        assert!(matches!(sample(center, at(1400)), Phase::Showing { .. }));
        wait(|| {
            matches!(sample(center, at(1420)), Phase::Preview { .. })
                && !unsafe { IsWindowVisible(icon).as_bool() }
        });
        sample(center, at(1670));
        sample(center, at(1920));
        sample(away, at(1940));
        wait(|| matches!(sample(away, at(1960)), Phase::Hidden { .. }));
        assert_eq!(measured.views, 2);
        assert_eq!(measured.duration, Duration::from_millis(660));
        let requested = controller.restore_all(at(2000));
        wait(|| {
            controller.tick(
                InputState::default(),
                None,
                &monitors,
                &config,
                true,
                at(2100),
            );
            Controller::restore_status(&requested).1
        });
        assert_eq!(controller.take_usage(), ViewUpdate::default());
        drop(controller);
        wait(|| !platform::window_is_minimized(handle) && !unsafe { IsWindow(icon).as_bool() });
    }

    fn icon_message(icon: HWND, message: u32, x: i32, y: i32) {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        let coordinates = LPARAM((x as u16 as isize) | ((y as u16 as isize) << 16));
        unsafe {
            let _ = SendMessageW(icon, message, WPARAM(0), coordinates);
        }
    }

    #[test]
    fn isolated_preview_opacity_preserves_existing_color_key_and_app_changes() {
        let _desktop = IsolatedDesktop::new();
        let target = ordinary_window("opacity", dir_rect(120, 110, 410, 280));
        let window = hwnd(target.handle());
        let key = claim(target.handle()).unwrap();
        let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) };
        unsafe {
            SetWindowLongPtrW(window, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as isize);
        }
        let original = LayerAttributes {
            color: COLORREF(0x00223344),
            alpha: 211,
            flags: LWA_COLORKEY | LWA_ALPHA,
        };
        assert!(original.write(window));
        let mut opacity = WindowOpacity::default();
        opacity.update(key, 55);
        assert_eq!(
            LayerAttributes::read(window),
            Some(LayerAttributes {
                alpha: 140,
                ..original
            })
        );
        opacity.update(key, 100);
        assert_eq!(LayerAttributes::read(window), Some(original));
        opacity.update(key, 30);
        let app_change = LayerAttributes {
            alpha: 169,
            ..original
        };
        assert!(app_change.write(window));
        opacity.update(key, 100);
        assert_eq!(LayerAttributes::read(window), Some(app_change));
        release(key);
    }

    #[test]
    fn isolated_click_moves_with_window_and_badge_releases_without_closing() {
        let _desktop = IsolatedDesktop::new();
        let original = dir_rect(120, 110, 410, 280);
        let target = ordinary_window("floating click and close", original);
        let handle = target.handle();
        let mut config = FloatingStashConfig::default();
        config.window_opacity = 50;
        let monitors = platform::monitors().unwrap();
        let mut controller = Controller::default();
        let tick = |controller: &mut Controller, config: &FloatingStashConfig, cursor, now| {
            let errors = controller.tick(
                InputState::default(),
                Some(cursor),
                &monitors,
                config,
                true,
                now,
            );
            assert!(errors.is_empty(), "{errors:?}");
        };
        let away = Point { x: 5, y: 5 };
        controller
            .toggle(handle, &config, Instant::now(), false)
            .unwrap();
        let icon = hwnd(controller.windows[&handle].icon);
        wait(|| {
            tick(&mut controller, &config, away, Instant::now());
            unsafe { IsWindowVisible(icon).as_bool() }
        });
        let before = window_rect(icon).unwrap();
        assert!((1..before.width()).contains(&(before.left - original.left)));
        assert!((1..before.height()).contains(&(before.top - original.top)));
        let center = rect_center(before);
        let now = Instant::now();
        let at = |ms| now + Duration::from_millis(ms);
        tick(&mut controller, &config, center, at(0));
        tick(&mut controller, &config, center, at(600));
        assert!(platform::window_is_minimized(handle));
        let half = before.width() / 2;
        let rim = before.width() / 8;
        for message in [WM_LBUTTONDOWN, WM_LBUTTONUP] {
            icon_message(icon, message, rim, half);
        }
        tick(&mut controller, &config, center, at(605));
        assert!(matches!(
            controller.windows[&handle].phase,
            Phase::Hidden { .. }
        ));
        for message in [WM_LBUTTONDOWN, WM_LBUTTONUP] {
            icon_message(icon, message, half, half);
        }
        wait(|| {
            tick(&mut controller, &config, center, at(610));
            matches!(
                controller.windows[&handle].phase,
                Phase::Preview {
                    interacted: true,
                    ..
                }
            ) && !unsafe { IsWindowVisible(icon).as_bool() }
        });
        assert_eq!(LayerAttributes::read(hwnd(handle)).unwrap().alpha, 128);
        config.window_opacity = 80;
        tick(&mut controller, &config, center, at(620));
        assert_eq!(LayerAttributes::read(hwnd(handle)).unwrap().alpha, 204);
        config.window_opacity = 100;
        tick(&mut controller, &config, center, at(630));
        assert_eq!(
            unsafe { GetWindowLongPtrW(hwnd(handle), GWL_EXSTYLE) } as u32 & WS_EX_LAYERED.0,
            0
        );
        config.window_opacity = 70;
        tick(&mut controller, &config, center, at(640));
        let moved = dir_rect(198, 146, original.width(), original.height());
        platform::set_window_rect(handle, moved).unwrap();
        wait(|| {
            tick(&mut controller, &config, rect_center(moved), at(920));
            window_rect(icon).is_ok_and(|r| r.left == before.left + 78 && r.top == before.top + 36)
        });
        assert!(matches!(
            controller.windows[&handle].phase,
            Phase::Preview { .. }
        ));
        assert!(!platform::window_is_minimized(handle));
        controller.toggle(handle, &config, at(930), false).unwrap();
        wait(|| unsafe { !IsWindow(icon).as_bool() });
        assert_eq!(window_rect(hwnd(handle)).unwrap(), moved);

        assert_eq!(
            unsafe { GetWindowLongPtrW(hwnd(handle), GWL_EXSTYLE) } as u32 & WS_EX_LAYERED.0,
            0
        );
        config.hover_to_open = true;
        controller.toggle(handle, &config, at(940), false).unwrap();
        let icon = hwnd(controller.windows[&handle].icon);
        wait(|| {
            tick(&mut controller, &config, away, at(950));
            unsafe { IsWindowVisible(icon).as_bool() }
        });
        let rect = window_rect(icon).unwrap();
        let inset = rect.width() / 5;
        let close = Point {
            x: rect.right - inset,
            y: rect.top + inset,
        };
        assert_eq!(root_at(close), icon);
        let rim = Point {
            x: rect.left + rect.width() / 8,
            y: rect_center(rect).y,
        };
        config.center_only = false;
        tick(&mut controller, &config, rim, at(960));
        assert!(matches!(
            controller.windows[&handle].phase,
            Phase::Hidden {
                hover_since: Some(_)
            }
        ));
        tick(&mut controller, &config, close, at(970));
        tick(&mut controller, &config, close, at(1500));
        assert!(matches!(
            controller.windows[&handle].phase,
            Phase::Hidden { .. }
        ));
        for message in [WM_LBUTTONDOWN, WM_LBUTTONUP] {
            icon_message(icon, message, rect.width() - inset, inset);
        }
        wait(|| {
            tick(&mut controller, &config, close, at(1510));
            !controller.active() && !unsafe { IsWindow(icon).as_bool() }
        });
        assert!(unsafe { IsWindowVisible(hwnd(handle)).as_bool() });
        assert!(!platform::window_is_minimized(handle));
        assert_eq!(window_rect(hwnd(handle)).unwrap(), moved);
    }

    #[test]
    fn isolated_restore_skips_a_visible_window_that_lost_its_token() {
        let _desktop = IsolatedDesktop::new();
        let target = ordinary_window("floating restore ownership", dir_rect(80, 80, 300, 180));
        let config = FloatingStashConfig::default();
        let monitors = platform::monitors().unwrap();
        let mut controller = Controller::default();
        controller
            .toggle(target.handle(), &config, Instant::now(), false)
            .unwrap();
        wait(|| platform::window_is_minimized(target.handle()));
        let entry = &controller.windows[&target.handle()];
        let key = entry.key;
        let icon = hwnd(entry.icon);
        let requested = controller.restore_all(Instant::now());
        release(key);
        wait(|| !platform::window_is_minimized(target.handle()));
        let _ = controller.tick(
            InputState::default(),
            None,
            &monitors,
            &config,
            true,
            Instant::now(),
        );
        let (summary, finished) = Controller::restore_status(&requested);
        assert!(finished);
        assert_eq!((summary.restored, summary.skipped), (0, 1));
        wait(|| unsafe { !IsWindow(icon).as_bool() });
    }

    #[test]
    fn isolated_window_move_follows_and_second_toggle_keeps_the_new_placement() {
        let _desktop = IsolatedDesktop::new();
        let original = dir_rect(80, 80, 330, 230);
        let target = ordinary_window("floating position and cleanup", original);
        let config = FloatingStashConfig::default();
        let monitors = platform::monitors().unwrap();
        let mut controller = Controller::default();
        controller
            .toggle(target.handle(), &config, Instant::now(), false)
            .unwrap();
        wait(|| {
            let _ = controller.tick(
                InputState::default(),
                None,
                &monitors,
                &config,
                true,
                Instant::now(),
            );
            matches!(
                controller.windows[&target.handle()].phase,
                Phase::Hidden { .. }
            )
        });
        let icon = hwnd(controller.windows[&target.handle()].icon);
        let monitor = monitors
            .iter()
            .find(|monitor| monitor.bounds.contains(Point { x: 80, y: 80 }))
            .unwrap();
        let dragged = Point {
            x: monitor.work_area.right - 120,
            y: monitor.work_area.bottom - 120,
        };
        let start = window_rect(icon).unwrap();
        let half = start.width() / 2;
        icon_message(icon, WM_LBUTTONDOWN, half, half);
        icon_message(
            icon,
            WM_MOUSEMOVE,
            dragged.x - start.left + half,
            dragged.y - start.top + half,
        );
        icon_message(icon, WM_LBUTTONUP, half, half);
        let icon_bounds = window_rect(icon).unwrap();
        assert_eq!((icon_bounds.left, icon_bounds.top), (dragged.x, dragged.y));
        let expected = preview_rect(original, icon_bounds, monitor.work_area);
        assert_ne!(expected, original);
        request_show(
            controller.windows.get_mut(&target.handle()).unwrap(),
            Intent::Preview,
            1,
            Instant::now(),
        )
        .unwrap();
        wait(|| {
            let _ = controller.tick(
                InputState::default(),
                Some(rect_center(icon_bounds)),
                &monitors,
                &config,
                true,
                Instant::now(),
            );
            window_rect(hwnd(target.handle())).unwrap() == expected
        });
        assert!(controller.owns(target.handle()));
        std::thread::sleep(Duration::from_millis(220));
        let manual = dir_rect(
            expected.left - 18,
            expected.top,
            expected.width(),
            expected.height(),
        );
        platform::set_window_rect(target.handle(), manual).unwrap();
        wait(|| {
            let _ = controller.tick(
                InputState::default(),
                Some(rect_center(icon_bounds)),
                &monitors,
                &config,
                true,
                Instant::now(),
            );
            controller.windows[&target.handle()].original == manual
        });
        assert!(controller.owns(target.handle()));
        wait(|| {
            window_rect(icon)
                .is_ok_and(|r| r.left == icon_bounds.left - 18 && r.top == icon_bounds.top)
        });
        controller
            .toggle(target.handle(), &config, Instant::now(), false)
            .unwrap();
        wait(|| {
            let _ = controller.tick(
                InputState::default(),
                None,
                &monitors,
                &config,
                true,
                Instant::now(),
            );
            !controller.active()
        });
        assert_eq!(window_rect(hwnd(target.handle())).unwrap(), manual);
        assert!(!platform::window_is_minimized(target.handle()));
        wait(|| unsafe { !IsWindow(icon).as_bool() });

        controller
            .toggle(target.handle(), &config, Instant::now(), false)
            .unwrap();
        wait(|| {
            let _ = controller.tick(
                InputState::default(),
                None,
                &monitors,
                &config,
                true,
                Instant::now(),
            );
            matches!(
                controller.windows[&target.handle()].phase,
                Phase::Hidden { .. }
            )
        });
        unsafe {
            let _ = ShowWindow(hwnd(target.handle()), SW_RESTORE);
        }
        wait(|| {
            let _ = controller.tick(
                InputState::default(),
                None,
                &monitors,
                &config,
                true,
                Instant::now(),
            );
            !controller.active()
        });
        assert!(!platform::window_is_minimized(target.handle()));

        controller
            .toggle(target.handle(), &config, Instant::now(), false)
            .unwrap();
        wait(|| platform::window_is_minimized(target.handle()));
        let icon = hwnd(controller.windows[&target.handle()].icon);
        drop(controller);
        wait(|| {
            !platform::window_is_minimized(target.handle()) && !unsafe { IsWindow(icon).as_bool() }
        });
    }
}
