use crate::config::{Edge, EdgeHideConfig};
use crate::core::view_usage::ViewSession;
use crate::platform::{Monitor, Point, Rect, WindowHandle, WindowInfo};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

const EDGE_HIDE_PREVIEW_THICKNESS: i32 = 4;
const RELOCATION_RETRY_DELAY: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EdgeHideCommand {
    Collapse {
        handle: WindowHandle,
        rect: Rect,
    },
    Restore {
        handle: WindowHandle,
        rect: Rect,
        topmost: bool,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EdgeHideLiveState {
    Visible(Rect),
    Cloaked,
    Minimized,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EdgeHideInput {
    pub left_button_down: bool,
    pub right_button_pressed: bool,
    pub context_menu_dismissed: bool,
    pub suppress_foreground_restore: bool,
}

#[derive(Clone, Debug)]
enum EdgeHideState {
    Pending {
        edge: Edge,
        observed_rect: Rect,
        restore_rect: Rect,
        original_topmost: bool,
        since: Instant,
    },
    Collapsing {
        edge: Edge,
        restore_rect: Rect,
        hidden_rect: Rect,
        original_topmost: bool,
        was_foreground: bool,
    },
    Collapsed {
        edge: Edge,
        restore_rect: Rect,
        hidden_rect: Rect,
        original_topmost: bool,
        was_foreground: bool,
    },
    Expanding {
        edge: Edge,
        restore_rect: Rect,
        hidden_rect: Rect,
        original_topmost: bool,
        pointer_entered: bool,
    },
    Relocating {
        edge: Edge,
        restore_rect: Rect,
        hidden_rect: Rect,
        previous_restore_rect: Rect,
        previous_hidden_rect: Rect,
        original_topmost: bool,
        was_foreground: bool,
    },
    Expanded {
        edge: Edge,
        restore_rect: Rect,
        hidden_rect: Rect,
        original_topmost: bool,
        pointer_entered: bool,
        leave_since: Option<Instant>,
    },
    CleaningUp {
        rect: Rect,
        original_topmost: bool,
    },
}

pub(crate) struct MotionPointer {
    last: Point,
    left_at: Option<Instant>,
}

impl MotionPointer {
    pub(crate) fn new(last: Point) -> Self {
        Self {
            last,
            left_at: None,
        }
    }
}

pub struct EdgeHideController {
    states: HashMap<WindowHandle, EdgeHideState>,
    restore_queue: VecDeque<EdgeHideCommand>,
    relocation_retry_after: HashMap<WindowHandle, Instant>,
    context_menu_guard: Option<WindowHandle>,
    drag_intent: Option<DragIntent>,
    released_top_intent: Option<DragIntent>,
    released_side_intent: Option<DragIntent>,
    pointer_expansion: Option<WindowHandle>,
    views: HashMap<WindowHandle, ViewSession>,
}

#[derive(Clone, Debug)]
struct DragIntent {
    handle: WindowHandle,
    edge: Edge,
    monitor_id: String,
    rect: Rect,
    anchor_rect: Rect,
    since: Instant,
    ready: bool,
    released_at: Option<Instant>,
}

impl EdgeHideController {
    pub fn new() -> Self {
        Self {
            states: HashMap::new(),
            restore_queue: VecDeque::new(),
            relocation_retry_after: HashMap::new(),
            context_menu_guard: None,
            drag_intent: None,
            released_top_intent: None,
            released_side_intent: None,
            pointer_expansion: None,
            views: HashMap::new(),
        }
    }

    pub(crate) fn sample_views(
        &mut self,
        now: Instant,
        mut visible: impl FnMut(WindowHandle, Rect) -> bool,
        mut clicked: impl FnMut(WindowHandle) -> bool,
    ) -> u64 {
        let mut count = 0;
        self.views.retain(|handle, view| {
            let Some(EdgeHideState::Expanded { restore_rect, .. }) = self.states.get(handle) else {
                return false;
            };
            count += view
                .observe(now, visible(*handle, *restore_rect), clicked(*handle))
                .views;
            true
        });
        count
    }

    pub(crate) fn clear_views(&mut self) {
        self.pointer_expansion = None;
        self.views.clear();
    }

    /// Keep feedback for the complete move session, including stationary samples.
    /// Top-edge intent is earned while holding the window, never after an early release.
    pub fn update_drag_preview(
        &mut self,
        now: Instant,
        config: &EdgeHideConfig,
        monitors: &[Monitor],
        window: Option<&WindowInfo>,
        dragging: bool,
    ) -> Option<Rect> {
        if !config.enabled {
            self.drag_intent = None;
            self.released_top_intent = None;
            self.released_side_intent = None;
            return None;
        }
        if !dragging {
            if let Some(mut intent) = self.drag_intent.take() {
                intent.released_at = Some(now);
                self.released_top_intent =
                    (intent.edge == Edge::Top && intent.ready).then_some(intent.clone());
                self.released_side_intent =
                    (intent.edge != Edge::Top && intent.ready).then_some(intent);
            }
            return None;
        }
        self.released_top_intent = None;
        self.released_side_intent = None;
        let Some(window) = window.filter(|window| {
            self.context_menu_guard != Some(window.handle) && is_candidate_window(window, config)
        }) else {
            self.drag_intent = None;
            return None;
        };
        // Small input/Win32 rounding differences should not toggle a qualified edge.
        let previous = self
            .drag_intent
            .as_ref()
            .filter(|intent| intent.handle == window.handle);
        let candidate = previous
            .and_then(|intent| {
                let monitor = monitor_for_rect(window.rect, monitors)?;
                (monitor.id() == intent.monitor_id
                    && edges_for_monitor(config, monitor).contains(&intent.edge)
                    && edge_triggered(window.rect, monitor.work_area, intent.edge, config, 3)
                    && is_edge_exposed_for_rect(monitor, intent.edge, window.rect, monitors))
                .then_some((intent.edge, monitor))
            })
            .or_else(|| detect_window_edge(window.rect, monitors, config));
        let Some((edge, monitor)) = candidate else {
            self.drag_intent = None;
            return None;
        };
        let since = self
            .drag_intent
            .as_ref()
            .filter(|intent| {
                intent.handle == window.handle
                    && intent.edge == edge
                    && intent.monitor_id == monitor.id()
                    && (edge != Edge::Top
                        || ((intent.anchor_rect.left - window.rect.left).abs() <= 8
                            && (intent.anchor_rect.top - window.rect.top).abs() <= 8))
            })
            .map(|intent| intent.since)
            .unwrap_or(now);
        let dwell = Duration::from_millis(config.top_hover_delay_ms);
        // Moving the window further off the top resets `since`, so the hover dwell can never
        // finish while the user keeps dragging up. A drag that already meets the top out-of-screen
        // ratio is ready immediately, matching the left/right/bottom ratio triggers.
        let ratio_ready = edge == Edge::Top
            && ratio_triggered(window.rect, monitor.work_area, Edge::Top, config, 0);
        let progress = if ratio_ready {
            1.0
        } else if edge == Edge::Top && !dwell.is_zero() {
            (now.saturating_duration_since(since).as_secs_f64() / dwell.as_secs_f64()).min(1.0)
        } else {
            1.0
        };
        self.drag_intent = Some(DragIntent {
            handle: window.handle,
            edge,
            monitor_id: monitor.id(),
            rect: window.rect,
            anchor_rect: self
                .drag_intent
                .as_ref()
                .filter(|intent| intent.since == since)
                .map(|intent| intent.anchor_rect)
                .unwrap_or(window.rect),
            since,
            ready: progress >= 1.0,
            released_at: None,
        });
        if !config.show_preview {
            return None;
        }
        let mut preview =
            edge_preview_rect(window.rect, monitor.work_area, edge, config.strip_size);
        if edge == Edge::Top {
            let width = preview.width();
            let visible = ((width as f64 * progress).round() as i32).max(4).min(width);
            let center = preview.left + width / 2;
            preview.left = center - visible / 2;
            preview.right = preview.left + visible;
        }
        Some(preview)
    }

    pub fn cancel_drag_preview(&mut self) {
        self.drag_intent = None;
        self.released_top_intent = None;
        self.released_side_intent = None;
    }

    /// Only an earned top-edge intent can replace the native Snap after release.
    pub fn released_top_handle(&self) -> Option<WindowHandle> {
        self.released_top_intent
            .as_ref()
            .map(|intent| intent.handle)
    }

    pub fn take_top_drop(
        &mut self,
        now: Instant,
        config: &EdgeHideConfig,
        monitors: &[Monitor],
        window: Option<&WindowInfo>,
        native_move_active: bool,
    ) -> Option<EdgeHideCommand> {
        let intent = self.released_top_intent.as_ref()?;
        if !config.enabled
            || intent
                .released_at
                .is_some_and(|at| now.saturating_duration_since(at) > Duration::from_millis(500))
        {
            self.released_top_intent = None;
            return None;
        }
        let Some(window) = window.filter(|window| window.handle == intent.handle) else {
            self.released_top_intent = None;
            return None;
        };
        if native_move_active {
            return None;
        }
        let intent = self.released_top_intent.take()?;
        let monitor = monitors
            .iter()
            .find(|monitor| monitor.id() == intent.monitor_id)?;
        let mut candidate = window.clone();
        candidate.rect = intent.rect;
        candidate.maximized = false;
        candidate.arranged = false;
        if !is_candidate_window(&candidate, config)
            || !edges_for_monitor(config, monitor).contains(&Edge::Top)
            || !is_edge_exposed_for_rect(monitor, Edge::Top, intent.rect, monitors)
            || (!window.maximized
                && !window.arranged
                && !rects_roughly_equal(window.rect, intent.rect))
        {
            return None;
        }
        let original_topmost = match self.states.get(&intent.handle) {
            Some(
                EdgeHideState::Pending {
                    original_topmost, ..
                }
                | EdgeHideState::Collapsing {
                    original_topmost, ..
                }
                | EdgeHideState::Collapsed {
                    original_topmost, ..
                }
                | EdgeHideState::Expanding {
                    original_topmost, ..
                }
                | EdgeHideState::Expanded {
                    original_topmost, ..
                }
                | EdgeHideState::Relocating {
                    original_topmost, ..
                }
                | EdgeHideState::CleaningUp {
                    original_topmost, ..
                },
            ) => *original_topmost,
            None => window.topmost,
        };
        let restore_rect = restore_rect_for(intent.rect, monitor.work_area);
        let hidden_rect = hidden_rect_for(
            restore_rect,
            monitor.work_area,
            Edge::Top,
            config.strip_size,
        );
        self.states.insert(
            intent.handle,
            EdgeHideState::Collapsing {
                edge: Edge::Top,
                restore_rect,
                hidden_rect,
                original_topmost,
                was_foreground: true,
            },
        );
        Some(EdgeHideCommand::Collapse {
            handle: intent.handle,
            rect: hidden_rect,
        })
    }

    /// Returns strip hints only for collapsed windows that still occupy their hidden rect.
    ///
    /// A live window query is kept at the rendering boundary so an externally moved or hidden
    /// window cannot leave a stale white restore strip behind. Minimized and unavailable windows
    /// keep their recoverable state but do not expose a misleading strip or hotzone.
    pub fn collapsed_strips_with_live_state(
        &self,
        monitors: &[Monitor],
        mut window_state: impl FnMut(WindowHandle, Rect) -> EdgeHideLiveState,
    ) -> Vec<Rect> {
        self.collapsed_strips_filtered(monitors, |handle, hidden_rect| {
            live_window_matches_hidden_rect(hidden_rect, window_state(handle, hidden_rect))
        })
    }

    fn collapsed_strips_filtered(
        &self,
        monitors: &[Monitor],
        mut keep: impl FnMut(WindowHandle, Rect) -> bool,
    ) -> Vec<Rect> {
        self.states
            .iter()
            .filter_map(|(handle, state)| {
                let EdgeHideState::Collapsed {
                    edge,
                    restore_rect,
                    hidden_rect,
                    ..
                } = state
                else {
                    return None;
                };
                if self.relocation_retry_after.contains_key(handle) || !keep(*handle, *hidden_rect)
                {
                    return None;
                }
                let monitor = exposed_monitor_for_restore(*restore_rect, *edge, monitors)?;
                let strip = strip_rect(*hidden_rect, monitor.work_area);
                (strip.width() > 0 && strip.height() > 0).then_some(strip)
            })
            .collect()
    }

    /// Windows the controller currently keeps hidden at a screen edge.
    ///
    /// Layout capture reads this so it records the expanded restore rectangle
    /// and the edge instead of the window's off-screen hidden rectangle.
    pub fn collapsed_windows(&self) -> Vec<CollapsedWindow> {
        self.states
            .iter()
            .filter_map(|(handle, state)| {
                let EdgeHideState::Collapsed {
                    edge,
                    restore_rect,
                    hidden_rect,
                    original_topmost,
                    ..
                } = state
                else {
                    return None;
                };
                Some(CollapsedWindow {
                    handle: *handle,
                    edge: *edge,
                    restore_rect: *restore_rect,
                    hidden_rect: *hidden_rect,
                    original_topmost: *original_topmost,
                })
            })
            .collect()
    }

    /// The window's topmost state before edge hiding temporarily raised it.
    /// Queued cleanup still owns that state after the active map is drained.
    pub fn original_topmost(&self, handle: WindowHandle) -> Option<bool> {
        if let Some(state) = self.states.get(&handle) {
            return Some(match state {
                EdgeHideState::Pending {
                    original_topmost, ..
                }
                | EdgeHideState::Collapsing {
                    original_topmost, ..
                }
                | EdgeHideState::Collapsed {
                    original_topmost, ..
                }
                | EdgeHideState::Expanding {
                    original_topmost, ..
                }
                | EdgeHideState::Expanded {
                    original_topmost, ..
                }
                | EdgeHideState::Relocating {
                    original_topmost, ..
                }
                | EdgeHideState::CleaningUp {
                    original_topmost, ..
                } => *original_topmost,
            });
        }
        self.restore_queue
            .iter()
            .rev()
            .find_map(|command| match command {
                EdgeHideCommand::Restore {
                    handle: queued,
                    topmost,
                    ..
                } if *queued == handle => Some(*topmost),
                _ => None,
            })
    }

    /// Release one owned window before applying a layout snapshot.
    ///
    /// The caller must execute and acknowledge the returned cleanup before
    /// applying the layout. Ownership remains in `CleaningUp` until that move
    /// succeeds, so a failed release can still restore the original topmost bit.
    pub fn prepare_layout_restore(&mut self, handle: WindowHandle) -> Option<EdgeHideCommand> {
        let cleanup = match self.states.get(&handle) {
            Some(
                EdgeHideState::Pending {
                    restore_rect,
                    original_topmost,
                    ..
                }
                | EdgeHideState::Collapsing {
                    restore_rect,
                    original_topmost,
                    ..
                }
                | EdgeHideState::Collapsed {
                    restore_rect,
                    original_topmost,
                    ..
                }
                | EdgeHideState::Expanding {
                    restore_rect,
                    original_topmost,
                    ..
                }
                | EdgeHideState::Expanded {
                    restore_rect,
                    original_topmost,
                    ..
                }
                | EdgeHideState::Relocating {
                    restore_rect,
                    original_topmost,
                    ..
                },
            ) => Some((*restore_rect, *original_topmost)),
            Some(EdgeHideState::CleaningUp {
                rect,
                original_topmost,
            }) => Some((*rect, *original_topmost)),
            None => self
                .restore_queue
                .iter()
                .rev()
                .find_map(|command| match command {
                    EdgeHideCommand::Restore {
                        handle: queued,
                        rect,
                        topmost,
                    } if *queued == handle => Some((*rect, *topmost)),
                    _ => None,
                }),
        };
        self.restore_queue.retain(|command| match command {
            EdgeHideCommand::Collapse { handle: queued, .. }
            | EdgeHideCommand::Restore { handle: queued, .. } => *queued != handle,
        });
        self.relocation_retry_after.remove(&handle);
        if self.context_menu_guard == Some(handle) {
            self.context_menu_guard = None;
        }
        if self
            .drag_intent
            .as_ref()
            .is_some_and(|intent| intent.handle == handle)
        {
            self.drag_intent = None;
        }
        if self
            .released_top_intent
            .as_ref()
            .is_some_and(|intent| intent.handle == handle)
        {
            self.released_top_intent = None;
        }
        if self
            .released_side_intent
            .as_ref()
            .is_some_and(|intent| intent.handle == handle)
        {
            self.released_side_intent = None;
        }
        let (rect, original_topmost) = cleanup?;
        self.states.insert(
            handle,
            EdgeHideState::CleaningUp {
                rect,
                original_topmost,
            },
        );
        Some(EdgeHideCommand::Restore {
            handle,
            rect,
            topmost: original_topmost,
        })
    }

    /// Re-collapses a window that a layout restore has just placed at
    /// `restore_rect`.
    ///
    /// The restore path is trusted only after every input is validated against
    /// the live window and the current monitor profile: a stale snapshot must
    /// never be able to push a window off-screen when its edge is no longer
    /// enabled, when the window stopped being an edge-hide candidate, or when
    /// the restore did not actually land on the recorded rectangle. Returns the
    /// collapse command to execute on success.
    pub fn collapse_now(
        &mut self,
        _now: Instant,
        config: &EdgeHideConfig,
        monitors: &[Monitor],
        window: &WindowInfo,
        edge: Edge,
        restore_rect: Rect,
        hidden_rect: Rect,
    ) -> Option<EdgeHideCommand> {
        let monitor = monitor_for_rect(restore_rect, monitors)?;
        if !config.enabled
            || !is_candidate_window(window, config)
            || !edges_for_monitor(config, monitor).contains(&edge)
            || !rects_roughly_equal(
                restore_rect_for(restore_rect, monitor.work_area),
                restore_rect,
            )
            || !is_edge_exposed_for_rect(monitor, edge, restore_rect, monitors)
            || !rects_roughly_equal(window.rect, restore_rect)
            || hidden_rect.width() != restore_rect.width()
            || hidden_rect.height() != restore_rect.height()
            || hidden_rect == restore_rect
        {
            return None;
        }
        self.relocation_retry_after.remove(&window.handle);
        let original_topmost = self
            .original_topmost(window.handle)
            .unwrap_or(window.topmost);
        self.states.insert(
            window.handle,
            EdgeHideState::Collapsing {
                edge,
                restore_rect,
                hidden_rect,
                original_topmost,
                was_foreground: false,
            },
        );
        Some(EdgeHideCommand::Collapse {
            handle: window.handle,
            rect: hidden_rect,
        })
    }

    pub fn prune_invalid_windows(&mut self, mut window_exists: impl FnMut(WindowHandle) -> bool) {
        self.states.retain(|handle, _| window_exists(*handle));
        self.relocation_retry_after
            .retain(|handle, _| window_exists(*handle));
        self.restore_queue.retain(|command| {
            let handle = match command {
                EdgeHideCommand::Collapse { handle, .. }
                | EdgeHideCommand::Restore { handle, .. } => *handle,
            };
            window_exists(handle)
        });
        if self
            .context_menu_guard
            .is_some_and(|handle| !window_exists(handle))
        {
            self.context_menu_guard = None;
        }
    }

    pub fn restore_if_needed(&mut self) -> Option<EdgeHideCommand> {
        if self.restore_queue.is_empty() {
            self.queue_restore_all();
        }
        self.restore_queue.pop_front()
    }

    pub fn has_restore_work(&self) -> bool {
        !self.states.is_empty() || !self.restore_queue.is_empty()
    }

    pub fn restore_work_count(&self) -> usize {
        self.states
            .keys()
            .copied()
            .chain(self.restore_queue.iter().map(|command| match command {
                EdgeHideCommand::Collapse { handle, .. }
                | EdgeHideCommand::Restore { handle, .. } => *handle,
            }))
            .collect::<HashSet<_>>()
            .len()
    }

    pub fn prepare_restore_all(&mut self, monitors: &[Monitor], strip_size: i32) {
        self.clear_views();
        if self.restore_queue.is_empty() {
            self.reconcile_for_restore(monitors, strip_size);
        }
    }

    pub fn command_succeeded(
        &mut self,
        command: EdgeHideCommand,
        live_state: EdgeHideLiveState,
        now: Instant,
    ) -> Option<EdgeHideCommand> {
        match command {
            EdgeHideCommand::Restore {
                handle,
                rect,
                topmost,
            } => {
                let pointer_expansion = self.pointer_expansion.take() == Some(handle);
                match self.states.get(&handle).cloned() {
                    Some(EdgeHideState::CleaningUp {
                        rect: cleanup_rect,
                        original_topmost,
                    }) if cleanup_rect == rect && original_topmost == topmost => {
                        if live_window_matches_rect(rect, live_state) {
                            self.states.remove(&handle);
                            self.relocation_retry_after.remove(&handle);
                        } else {
                            self.relocation_retry_after
                                .insert(handle, now + RELOCATION_RETRY_DELAY);
                        }
                    }
                    Some(EdgeHideState::Expanding {
                        edge,
                        restore_rect,
                        hidden_rect,
                        original_topmost,
                        pointer_entered,
                    }) if restore_rect == rect && original_topmost == topmost => match live_state {
                        EdgeHideLiveState::Visible(actual)
                            if rects_roughly_equal(actual, restore_rect) =>
                        {
                            if pointer_expansion {
                                self.views.insert(handle, ViewSession::default());
                            }
                            self.states.insert(
                                handle,
                                EdgeHideState::Expanded {
                                    edge,
                                    restore_rect,
                                    hidden_rect,
                                    original_topmost,
                                    pointer_entered,
                                    leave_since: None,
                                },
                            );
                            self.relocation_retry_after.remove(&handle);
                        }
                        EdgeHideLiveState::Visible(actual)
                            if rects_roughly_equal(actual, hidden_rect) =>
                        {
                            self.states.insert(
                                handle,
                                EdgeHideState::Collapsed {
                                    edge,
                                    restore_rect,
                                    hidden_rect,
                                    original_topmost,
                                    was_foreground: false,
                                },
                            );
                            self.relocation_retry_after.remove(&handle);
                        }
                        EdgeHideLiveState::Visible(_) => {
                            self.states.remove(&handle);
                            self.relocation_retry_after.remove(&handle);
                        }
                        EdgeHideLiveState::Cloaked
                        | EdgeHideLiveState::Minimized
                        | EdgeHideLiveState::Unavailable => {
                            self.relocation_retry_after
                                .insert(handle, now + RELOCATION_RETRY_DELAY);
                        }
                    },
                    Some(EdgeHideState::Expanded {
                        edge,
                        restore_rect,
                        hidden_rect,
                        original_topmost,
                        pointer_entered,
                        leave_since,
                    }) if restore_rect == rect && original_topmost == topmost => match live_state {
                        EdgeHideLiveState::Visible(actual)
                            if rects_roughly_equal(actual, hidden_rect) =>
                        {
                            self.states.insert(
                                handle,
                                EdgeHideState::Collapsed {
                                    edge,
                                    restore_rect,
                                    hidden_rect,
                                    original_topmost,
                                    was_foreground: false,
                                },
                            );
                            self.relocation_retry_after.remove(&handle);
                        }
                        EdgeHideLiveState::Visible(actual)
                            if rects_roughly_equal(actual, restore_rect) =>
                        {
                            self.states.insert(
                                handle,
                                EdgeHideState::Expanded {
                                    edge,
                                    restore_rect,
                                    hidden_rect,
                                    original_topmost,
                                    pointer_entered,
                                    leave_since,
                                },
                            );
                            self.relocation_retry_after.remove(&handle);
                        }
                        EdgeHideLiveState::Visible(_) => {
                            self.states.remove(&handle);
                            self.relocation_retry_after.remove(&handle);
                        }
                        EdgeHideLiveState::Cloaked
                        | EdgeHideLiveState::Minimized
                        | EdgeHideLiveState::Unavailable => {
                            self.states.insert(
                                handle,
                                EdgeHideState::Expanding {
                                    edge,
                                    restore_rect,
                                    hidden_rect,
                                    original_topmost,
                                    pointer_entered,
                                },
                            );
                            self.relocation_retry_after
                                .insert(handle, now + RELOCATION_RETRY_DELAY);
                        }
                    },
                    None if !live_window_matches_rect(rect, live_state) => {
                        self.states.insert(
                            handle,
                            EdgeHideState::CleaningUp {
                                rect,
                                original_topmost: topmost,
                            },
                        );
                        self.relocation_retry_after
                            .insert(handle, now + RELOCATION_RETRY_DELAY);
                    }
                    _ => {}
                }
                None
            }
            EdgeHideCommand::Collapse { handle, rect } => match self.states.get(&handle).cloned() {
                Some(EdgeHideState::Collapsing {
                    edge,
                    restore_rect,
                    hidden_rect,
                    original_topmost,
                    was_foreground,
                }) if hidden_rect == rect => match live_state {
                    EdgeHideLiveState::Visible(actual)
                        if rects_roughly_equal(actual, hidden_rect) =>
                    {
                        self.states.insert(
                            handle,
                            EdgeHideState::Collapsed {
                                edge,
                                restore_rect,
                                hidden_rect,
                                original_topmost,
                                was_foreground,
                            },
                        );
                        None
                    }
                    EdgeHideLiveState::Visible(actual) => {
                        self.states.insert(
                            handle,
                            EdgeHideState::CleaningUp {
                                rect: actual,
                                original_topmost,
                            },
                        );
                        Some(EdgeHideCommand::Restore {
                            handle,
                            rect: actual,
                            topmost: original_topmost,
                        })
                    }
                    EdgeHideLiveState::Cloaked
                    | EdgeHideLiveState::Minimized
                    | EdgeHideLiveState::Unavailable => None,
                },
                Some(EdgeHideState::Relocating {
                    edge,
                    restore_rect,
                    hidden_rect,
                    previous_restore_rect,
                    previous_hidden_rect,
                    original_topmost,
                    was_foreground,
                }) if hidden_rect == rect => match live_state {
                    EdgeHideLiveState::Visible(actual)
                        if rects_roughly_equal(actual, hidden_rect) =>
                    {
                        self.relocation_retry_after.remove(&handle);
                        self.states.insert(
                            handle,
                            EdgeHideState::Collapsed {
                                edge,
                                restore_rect,
                                hidden_rect,
                                original_topmost,
                                was_foreground,
                            },
                        );
                        None
                    }
                    EdgeHideLiveState::Visible(actual)
                        if !rects_roughly_equal(actual, previous_hidden_rect) =>
                    {
                        self.states.insert(
                            handle,
                            EdgeHideState::CleaningUp {
                                rect: actual,
                                original_topmost,
                            },
                        );
                        self.relocation_retry_after.remove(&handle);
                        Some(EdgeHideCommand::Restore {
                            handle,
                            rect: actual,
                            topmost: original_topmost,
                        })
                    }
                    _ => {
                        self.states.insert(
                            handle,
                            EdgeHideState::Collapsed {
                                edge,
                                restore_rect: previous_restore_rect,
                                hidden_rect: previous_hidden_rect,
                                original_topmost,
                                was_foreground,
                            },
                        );
                        self.relocation_retry_after
                            .insert(handle, now + RELOCATION_RETRY_DELAY);
                        None
                    }
                },
                _ => None,
            },
        }
    }

    pub fn command_failed(&mut self, command: EdgeHideCommand, now: Instant) {
        match command {
            EdgeHideCommand::Collapse { handle, rect } => {
                let previous = match self.states.get(&handle) {
                    Some(EdgeHideState::Relocating {
                        edge,
                        hidden_rect,
                        previous_restore_rect,
                        previous_hidden_rect,
                        original_topmost,
                        was_foreground,
                        ..
                    }) if *hidden_rect == rect => Some(EdgeHideState::Collapsed {
                        edge: *edge,
                        restore_rect: *previous_restore_rect,
                        hidden_rect: *previous_hidden_rect,
                        original_topmost: *original_topmost,
                        was_foreground: *was_foreground,
                    }),
                    _ => None,
                };
                if let Some(previous) = previous {
                    self.states.insert(handle, previous);
                    self.relocation_retry_after
                        .insert(handle, now + RELOCATION_RETRY_DELAY);
                    return;
                }
                let cleanup = match self.states.get(&handle) {
                    Some(EdgeHideState::Collapsing {
                        hidden_rect,
                        restore_rect,
                        original_topmost,
                        ..
                    }) if *hidden_rect == rect => Some((*restore_rect, *original_topmost)),
                    _ => None,
                };
                if let Some((rect, original_topmost)) = cleanup {
                    self.states.insert(
                        handle,
                        EdgeHideState::CleaningUp {
                            rect,
                            original_topmost,
                        },
                    );
                    self.relocation_retry_after
                        .insert(handle, now + RELOCATION_RETRY_DELAY);
                }
            }
            EdgeHideCommand::Restore {
                handle,
                rect,
                topmost,
            } => {
                if matches!(
                    self.states.get(&handle),
                    Some(EdgeHideState::CleaningUp {
                        rect: cleanup_rect,
                        original_topmost,
                    }) if *cleanup_rect == rect && *original_topmost == topmost
                ) {
                    self.relocation_retry_after
                        .insert(handle, now + RELOCATION_RETRY_DELAY);
                    return;
                }
                let next_state = match self.states.get(&handle) {
                    Some(EdgeHideState::Expanding {
                        edge,
                        restore_rect,
                        hidden_rect,
                        original_topmost,
                        pointer_entered,
                    }) if *restore_rect == rect && *original_topmost == topmost => {
                        Some(EdgeHideState::Expanding {
                            edge: *edge,
                            restore_rect: *restore_rect,
                            hidden_rect: *hidden_rect,
                            original_topmost: *original_topmost,
                            pointer_entered: *pointer_entered,
                        })
                    }
                    Some(EdgeHideState::Expanded {
                        edge,
                        restore_rect,
                        hidden_rect,
                        original_topmost,
                        pointer_entered,
                        leave_since,
                    }) if *restore_rect == rect && *original_topmost == topmost => {
                        Some(EdgeHideState::Expanded {
                            edge: *edge,
                            restore_rect: *restore_rect,
                            hidden_rect: *hidden_rect,
                            original_topmost: *original_topmost,
                            pointer_entered: *pointer_entered,
                            leave_since: *leave_since,
                        })
                    }
                    None => Some(EdgeHideState::CleaningUp {
                        rect,
                        original_topmost: topmost,
                    }),
                    _ => None,
                };
                if let Some(next_state) = next_state {
                    self.states.insert(handle, next_state);
                    self.relocation_retry_after
                        .insert(handle, now + RELOCATION_RETRY_DELAY);
                }
            }
        }
    }

    #[cfg(test)]
    pub fn tick(
        &mut self,
        now: Instant,
        config: &EdgeHideConfig,
        cursor: Point,
        monitors: &[Monitor],
        foreground: Option<&WindowInfo>,
    ) -> Option<EdgeHideCommand> {
        self.tick_with_input(
            now,
            config,
            cursor,
            monitors,
            foreground,
            EdgeHideInput::default(),
        )
    }

    #[cfg(test)]
    pub fn tick_with_left_button_state(
        &mut self,
        now: Instant,
        config: &EdgeHideConfig,
        cursor: Point,
        monitors: &[Monitor],
        foreground: Option<&WindowInfo>,
        left_button_down: bool,
    ) -> Option<EdgeHideCommand> {
        self.tick_with_input(
            now,
            config,
            cursor,
            monitors,
            foreground,
            EdgeHideInput {
                left_button_down,
                ..Default::default()
            },
        )
    }

    #[cfg(test)]
    pub fn tick_with_input(
        &mut self,
        now: Instant,
        config: &EdgeHideConfig,
        cursor: Point,
        monitors: &[Monitor],
        foreground: Option<&WindowInfo>,
        input: EdgeHideInput,
    ) -> Option<EdgeHideCommand> {
        self.tick_with_live_state(
            now,
            config,
            cursor,
            monitors,
            foreground,
            input,
            |_, hidden_rect| EdgeHideLiveState::Visible(hidden_rect),
        )
    }

    pub fn tick_with_live_state(
        &mut self,
        now: Instant,
        config: &EdgeHideConfig,
        cursor: Point,
        monitors: &[Monitor],
        foreground: Option<&WindowInfo>,
        input: EdgeHideInput,
        mut window_state: impl FnMut(WindowHandle, Rect) -> EdgeHideLiveState,
    ) -> Option<EdgeHideCommand> {
        self.pointer_expansion = None;
        if self.released_side_intent.as_ref().is_some_and(|intent| {
            intent.released_at.is_some_and(|at| {
                now.saturating_duration_since(at)
                    > Duration::from_millis(config.collapse_delay_ms.saturating_add(500))
            })
        }) {
            self.released_side_intent = None;
        }
        self.relocation_retry_after
            .retain(|_, retry_after| now < *retry_after);
        if let Some(command) = self.restore_queue.pop_front() {
            return Some(command);
        }

        if !config.enabled {
            self.reconcile_for_restore(monitors, config.strip_size);
            return self.disable();
        }

        if let Some(command) =
            self.reconcile_monitors(monitors, config.strip_size, &mut window_state)
        {
            return Some(command);
        }
        let active_collapsed = self
            .states
            .iter()
            .filter_map(|(handle, state)| {
                let EdgeHideState::Collapsed {
                    edge,
                    restore_rect,
                    hidden_rect,
                    ..
                } = state
                else {
                    return None;
                };
                (!self.relocation_retry_after.contains_key(handle)
                    && exposed_monitor_for_restore(*restore_rect, *edge, monitors).is_some()
                    && live_window_matches_hidden_rect(
                        *hidden_rect,
                        window_state(*handle, *hidden_rect),
                    ))
                .then_some(*handle)
            })
            .collect::<Vec<_>>();

        if input.context_menu_dismissed || input.left_button_down {
            self.context_menu_guard = None;
        }

        if input.right_button_pressed {
            if let Some(window) = foreground.filter(|window| !window.transient) {
                self.context_menu_guard = Some(window.handle);
            }
            self.suspend_new_collapses();
            return None;
        }

        if let Some(command) = self.handle_collapsed(
            cursor,
            config,
            monitors,
            foreground,
            !input.suppress_foreground_restore,
            &active_collapsed,
            &mut window_state,
        ) {
            return Some(command);
        }

        if input.left_button_down {
            self.suspend_new_collapses();
            return None;
        }

        if let Some(command) = self.handle_expanded(now, config, cursor, monitors, foreground) {
            return Some(command);
        }

        let Some(window) = foreground else {
            self.clear_pending();
            return None;
        };

        self.states.retain(|handle, state| {
            !matches!(state, EdgeHideState::Pending { .. }) || *handle == window.handle
        });

        if self.context_menu_guard == Some(window.handle) {
            self.clear_pending();
            return None;
        }

        if matches!(
            self.states.get(&window.handle),
            Some(
                EdgeHideState::Collapsing { .. }
                    | EdgeHideState::Expanding { .. }
                    | EdgeHideState::Collapsed { .. }
                    | EdgeHideState::Relocating { .. }
                    | EdgeHideState::Expanded { .. }
                    | EdgeHideState::CleaningUp { .. }
            )
        ) {
            return None;
        }

        if !is_candidate_window(window, config) {
            self.states.remove(&window.handle);
            return None;
        }

        let release_edge = self
            .released_side_intent
            .as_ref()
            .filter(|intent| {
                intent.handle == window.handle && rects_roughly_equal(intent.rect, window.rect)
            })
            .and_then(|intent| {
                monitors
                    .iter()
                    .find(|monitor| {
                        monitor.id() == intent.monitor_id
                            && edges_for_monitor(config, monitor).contains(&intent.edge)
                            && is_edge_exposed_for_rect(monitor, intent.edge, window.rect, monitors)
                    })
                    .map(|monitor| (intent.edge, monitor))
            });
        let Some((edge, monitor)) = release_edge
            .or_else(|| detect_window_edge(window.rect, monitors, config))
            .filter(|(edge, _)| *edge != Edge::Top)
        else {
            if matches!(
                self.states.get(&window.handle),
                Some(EdgeHideState::Pending { .. })
            ) {
                self.states.remove(&window.handle);
            }
            return None;
        };

        match self.states.get(&window.handle) {
            Some(EdgeHideState::Pending {
                edge: pending_edge,
                observed_rect,
                restore_rect,
                original_topmost,
                since,
                ..
            }) if *pending_edge == edge && rects_roughly_equal(*observed_rect, window.rect) => {
                if now.duration_since(*since) >= Duration::from_millis(config.collapse_delay_ms) {
                    let hidden_rect =
                        hidden_rect_for(*restore_rect, monitor.work_area, edge, config.strip_size);
                    self.states.insert(
                        window.handle,
                        EdgeHideState::Collapsing {
                            edge,
                            restore_rect: *restore_rect,
                            hidden_rect,
                            original_topmost: *original_topmost,
                            was_foreground: true,
                        },
                    );
                    Some(EdgeHideCommand::Collapse {
                        handle: window.handle,
                        rect: hidden_rect,
                    })
                } else {
                    None
                }
            }
            _ => {
                self.states.insert(
                    window.handle,
                    EdgeHideState::Pending {
                        edge,
                        observed_rect: window.rect,
                        restore_rect: restore_rect_for(window.rect, monitor.work_area),
                        original_topmost: window.topmost,
                        since: now,
                    },
                );
                None
            }
        }
    }

    /// Only direct pointer intent can redirect a pending edge move. Relocation,
    /// layout cleanup and foreground activation always keep their original goal.
    pub(crate) fn redirect_motion(
        &mut self,
        command: EdgeHideCommand,
        pointer: &mut MotionPointer,
        cursor: Point,
        now: Instant,
        config: &EdgeHideConfig,
        monitors: &[Monitor],
        safe_foreground: impl FnOnce(WindowHandle) -> Option<bool>,
    ) -> Option<EdgeHideCommand> {
        let previous = std::mem::replace(&mut pointer.last, cursor);
        match command {
            EdgeHideCommand::Collapse { handle, rect } => {
                if cursor == previous {
                    return None;
                }
                let EdgeHideState::Collapsing {
                    edge,
                    restore_rect,
                    hidden_rect,
                    original_topmost,
                    ..
                } = *self.states.get(&handle)?
                else {
                    return None;
                };
                let hit = reveal_target(restore_rect, hidden_rect, edge, monitors)?;
                if rect != hidden_rect || !hit.contains(cursor) || hit.contains(previous) {
                    return None;
                }
                safe_foreground(handle)?;
                pointer.left_at = None;
                self.pointer_expansion = Some(handle);
                self.states.insert(
                    handle,
                    EdgeHideState::Expanding {
                        edge,
                        restore_rect,
                        hidden_rect,
                        original_topmost,
                        pointer_entered: true,
                    },
                );
                Some(EdgeHideCommand::Restore {
                    handle,
                    rect: restore_rect,
                    topmost: original_topmost,
                })
            }
            EdgeHideCommand::Restore {
                handle,
                rect,
                topmost,
            } => {
                if self.pointer_expansion != Some(handle) {
                    return None;
                }
                let EdgeHideState::Expanding {
                    edge,
                    restore_rect,
                    hidden_rect,
                    original_topmost,
                    ..
                } = *self.states.get(&handle)?
                else {
                    return None;
                };
                if rect != restore_rect
                    || topmost != original_topmost
                    || restore_rect
                        .inflate(config.trigger_distance.max(1))
                        .contains(cursor)
                {
                    pointer.left_at = None;
                    return None;
                }
                let since = *pointer.left_at.get_or_insert(now);
                if now.saturating_duration_since(since)
                    < Duration::from_millis(config.restore_delay_ms)
                {
                    return None;
                }
                pointer.left_at = None;
                let was_foreground = safe_foreground(handle)?;
                if was_foreground && config.keep_expanded_when_foreground {
                    return None;
                }
                self.pointer_expansion = None;
                self.states.insert(
                    handle,
                    EdgeHideState::Collapsing {
                        edge,
                        restore_rect,
                        hidden_rect,
                        original_topmost,
                        was_foreground,
                    },
                );
                Some(EdgeHideCommand::Collapse {
                    handle,
                    rect: hidden_rect,
                })
            }
        }
    }

    fn handle_collapsed(
        &mut self,
        cursor: Point,
        config: &EdgeHideConfig,
        monitors: &[Monitor],
        foreground: Option<&WindowInfo>,
        allow_foreground_restore: bool,
        active_collapsed: &[WindowHandle],
        window_state: &mut impl FnMut(WindowHandle, Rect) -> EdgeHideLiveState,
    ) -> Option<EdgeHideCommand> {
        let manually_moved = foreground.and_then(|window| {
            let EdgeHideState::Collapsed {
                hidden_rect,
                original_topmost,
                ..
            } = self.states.get(&window.handle)?
            else {
                return None;
            };

            (!rects_roughly_equal(window.rect, *hidden_rect) && window.rect.contains(cursor))
                .then_some((window.handle, window.rect, *original_topmost))
        });
        if let Some((handle, rect, topmost)) = manually_moved {
            self.states.remove(&handle);
            return Some(EdgeHideCommand::Restore {
                handle,
                rect,
                topmost,
            });
        }

        let foreground_handle = foreground.map(|window| window.handle);
        let mut activated = None;
        for (handle, state) in &mut self.states {
            if let EdgeHideState::Collapsed {
                edge,
                restore_rect,
                hidden_rect,
                original_topmost,
                was_foreground,
            } = state
            {
                let is_foreground = foreground_handle == Some(*handle);
                if !active_collapsed.contains(handle) {
                    // Explorer can restore the window's foreground status when we
                    // return to its desktop. Keep that transition from opening it.
                    *was_foreground = is_foreground
                        || window_state(*handle, *hidden_rect) == EdgeHideLiveState::Cloaked;
                    continue;
                }
                if allow_foreground_restore && is_foreground && !*was_foreground {
                    activated = Some((
                        *handle,
                        *edge,
                        *restore_rect,
                        *hidden_rect,
                        *original_topmost,
                    ));
                }
                *was_foreground = is_foreground;
            }
        }

        let target = self.states.iter().find_map(|(handle, state)| {
            if let EdgeHideState::Collapsed {
                edge,
                restore_rect,
                hidden_rect,
                original_topmost,
                ..
            } = state
            {
                if !active_collapsed.contains(handle) {
                    return None;
                }
                if reveal_target(*restore_rect, *hidden_rect, *edge, monitors)?.contains(cursor) {
                    return Some((
                        *handle,
                        *edge,
                        *restore_rect,
                        *hidden_rect,
                        *original_topmost,
                    ));
                }
            }
            None
        });

        let (handle, edge, restore_rect, hidden_rect, original_topmost, pointer_entered) =
            if let Some((handle, edge, restore_rect, hidden_rect, original_topmost)) = activated {
                (
                    handle,
                    edge,
                    restore_rect,
                    hidden_rect,
                    original_topmost,
                    restore_rect
                        .inflate(config.trigger_distance.max(1))
                        .contains(cursor),
                )
            } else {
                let (handle, edge, restore_rect, hidden_rect, original_topmost) = target?;
                (
                    handle,
                    edge,
                    restore_rect,
                    hidden_rect,
                    original_topmost,
                    restore_rect
                        .inflate(config.trigger_distance.max(1))
                        .contains(cursor),
                )
            };
        self.states.insert(
            handle,
            EdgeHideState::Expanding {
                edge,
                restore_rect,
                hidden_rect,
                original_topmost,
                pointer_entered,
            },
        );
        if target.is_some_and(|(pointer_target, ..)| pointer_target == handle) {
            self.pointer_expansion = Some(handle);
        }
        Some(EdgeHideCommand::Restore {
            handle,
            rect: restore_rect,
            topmost: original_topmost,
        })
    }

    fn handle_expanded(
        &mut self,
        now: Instant,
        config: &EdgeHideConfig,
        cursor: Point,
        monitors: &[Monitor],
        foreground: Option<&WindowInfo>,
    ) -> Option<EdgeHideCommand> {
        let mut remove_handle = None;
        if let Some(window) = foreground {
            if let Some(EdgeHideState::Expanded {
                restore_rect,
                hidden_rect,
                original_topmost,
                ..
            }) = self.states.get_mut(&window.handle)
            {
                *original_topmost = window.topmost;
                if !rects_roughly_equal(window.rect, *restore_rect)
                    && !rects_roughly_equal(window.rect, *hidden_rect)
                {
                    remove_handle = Some(window.handle);
                }
            }
        }
        if let Some(handle) = remove_handle {
            self.states.remove(&handle);
        }

        // Temporary and full-screen foreground surfaces (for example a screenshot
        // selection overlay) are not a user's intent to leave the expanded window.
        // They often steal the foreground while the pointer is being moved over
        // the capture surface. Keep the edge-hidden window expanded until a normal
        // foreground window is observed again.
        let foreground_is_overlay =
            foreground.is_some_and(|window| is_temporary_overlay(window, monitors));

        let target = self.states.iter_mut().find_map(|(handle, state)| {
            if let EdgeHideState::Expanded {
                edge,
                restore_rect,
                hidden_rect,
                original_topmost,
                pointer_entered,
                leave_since,
            } = state
            {
                let cursor_in_expanded_window = foreground
                    .is_some_and(|window| window.handle == *handle && window.rect.contains(cursor));
                if cursor_in_expanded_window
                    || restore_rect
                        .inflate(config.trigger_distance.max(1))
                        .contains(cursor)
                {
                    *pointer_entered = true;
                    *leave_since = None;
                    return None;
                }

                if foreground_is_overlay
                    || (config.keep_expanded_when_foreground
                        && foreground.is_some_and(|window| window.handle == *handle))
                {
                    *leave_since = None;
                    return None;
                }

                if !*pointer_entered {
                    *leave_since = None;
                    return None;
                }

                if let Some(since) = leave_since {
                    if now.duration_since(*since) >= Duration::from_millis(config.restore_delay_ms)
                    {
                        return Some((
                            *handle,
                            *edge,
                            *restore_rect,
                            *hidden_rect,
                            *original_topmost,
                        ));
                    }
                } else {
                    *leave_since = Some(now);
                }
            }
            None
        });

        let (handle, edge, restore_rect, hidden_rect, original_topmost) = target?;
        self.states.insert(
            handle,
            EdgeHideState::Collapsing {
                edge,
                restore_rect,
                hidden_rect,
                original_topmost,
                was_foreground: foreground.is_some_and(|window| window.handle == handle),
            },
        );
        Some(EdgeHideCommand::Collapse {
            handle,
            rect: hidden_rect,
        })
    }

    fn queue_restore_all(&mut self) {
        self.relocation_retry_after.clear();
        for (handle, state) in self.states.drain() {
            match state {
                EdgeHideState::Collapsing {
                    restore_rect,
                    original_topmost,
                    ..
                } => {
                    self.restore_queue.push_back(EdgeHideCommand::Restore {
                        handle,
                        rect: restore_rect,
                        topmost: original_topmost,
                    });
                }
                EdgeHideState::Collapsed {
                    restore_rect,
                    original_topmost,
                    ..
                } => {
                    self.restore_queue.push_back(EdgeHideCommand::Restore {
                        handle,
                        rect: restore_rect,
                        topmost: original_topmost,
                    });
                }
                EdgeHideState::Expanded {
                    restore_rect,
                    original_topmost,
                    ..
                }
                | EdgeHideState::Expanding {
                    restore_rect,
                    original_topmost,
                    ..
                }
                | EdgeHideState::Relocating {
                    restore_rect,
                    original_topmost,
                    ..
                } => {
                    self.restore_queue.push_back(EdgeHideCommand::Restore {
                        handle,
                        rect: restore_rect,
                        topmost: original_topmost,
                    });
                }
                EdgeHideState::CleaningUp {
                    rect,
                    original_topmost,
                } => {
                    self.restore_queue.push_back(EdgeHideCommand::Restore {
                        handle,
                        rect,
                        topmost: original_topmost,
                    });
                }
                EdgeHideState::Pending { .. } => {}
            }
        }
    }

    fn suspend_new_collapses(&mut self) {
        self.states.retain(|_, state| {
            if let EdgeHideState::Expanded { leave_since, .. } = state {
                *leave_since = None;
            }
            !matches!(state, EdgeHideState::Pending { .. })
        });
    }

    fn clear_pending(&mut self) {
        self.states
            .retain(|_, state| !matches!(state, EdgeHideState::Pending { .. }));
    }

    fn reconcile_monitors(
        &mut self,
        monitors: &[Monitor],
        strip_size: i32,
        window_state: &mut impl FnMut(WindowHandle, Rect) -> EdgeHideLiveState,
    ) -> Option<EdgeHideCommand> {
        for state in self.states.values_mut() {
            let (EdgeHideState::Expanded {
                edge,
                restore_rect,
                hidden_rect,
                ..
            }
            | EdgeHideState::Expanding {
                edge,
                restore_rect,
                hidden_rect,
                ..
            }) = state
            else {
                continue;
            };
            let Some(monitor) = monitor_for_edge_restore(*restore_rect, *edge, monitors) else {
                continue;
            };
            let adjusted_restore = restore_rect_for(*restore_rect, monitor.work_area);
            *restore_rect = adjusted_restore;
            *hidden_rect = hidden_rect_for(adjusted_restore, monitor.work_area, *edge, strip_size);
        }

        let handles = self.states.keys().copied().collect::<Vec<_>>();
        for handle in handles {
            if self.relocation_retry_after.contains_key(&handle) {
                continue;
            }
            match self.states.get(&handle).cloned() {
                Some(EdgeHideState::Expanding {
                    edge,
                    restore_rect,
                    hidden_rect,
                    original_topmost,
                    pointer_entered,
                }) => match window_state(handle, restore_rect) {
                    EdgeHideLiveState::Visible(actual)
                        if rects_roughly_equal(actual, restore_rect) =>
                    {
                        self.states.insert(
                            handle,
                            EdgeHideState::Expanded {
                                edge,
                                restore_rect,
                                hidden_rect,
                                original_topmost,
                                pointer_entered,
                                leave_since: None,
                            },
                        );
                    }
                    EdgeHideLiveState::Visible(actual)
                        if rects_roughly_equal(actual, hidden_rect) =>
                    {
                        self.states.insert(
                            handle,
                            EdgeHideState::Collapsed {
                                edge,
                                restore_rect,
                                hidden_rect,
                                original_topmost,
                                was_foreground: false,
                            },
                        );
                    }
                    EdgeHideLiveState::Visible(_) => {
                        self.states.remove(&handle);
                    }
                    EdgeHideLiveState::Cloaked
                    | EdgeHideLiveState::Minimized
                    | EdgeHideLiveState::Unavailable => {}
                },
                Some(EdgeHideState::Collapsing {
                    edge,
                    restore_rect,
                    hidden_rect,
                    original_topmost,
                    was_foreground,
                }) => match window_state(handle, hidden_rect) {
                    EdgeHideLiveState::Visible(actual)
                        if rects_roughly_equal(actual, hidden_rect) =>
                    {
                        self.states.insert(
                            handle,
                            EdgeHideState::Collapsed {
                                edge,
                                restore_rect,
                                hidden_rect,
                                original_topmost,
                                was_foreground,
                            },
                        );
                    }
                    EdgeHideLiveState::Visible(actual) => {
                        self.states.insert(
                            handle,
                            EdgeHideState::CleaningUp {
                                rect: actual,
                                original_topmost,
                            },
                        );
                        return Some(EdgeHideCommand::Restore {
                            handle,
                            rect: actual,
                            topmost: original_topmost,
                        });
                    }
                    EdgeHideLiveState::Cloaked
                    | EdgeHideLiveState::Minimized
                    | EdgeHideLiveState::Unavailable => {}
                },
                Some(EdgeHideState::CleaningUp {
                    rect,
                    original_topmost,
                }) => {
                    return Some(EdgeHideCommand::Restore {
                        handle,
                        rect,
                        topmost: original_topmost,
                    });
                }
                _ => {}
            }
            let Some(EdgeHideState::Collapsed {
                edge,
                restore_rect,
                hidden_rect,
                original_topmost,
                was_foreground,
            }) = self.states.get(&handle).cloned()
            else {
                continue;
            };
            let Some(monitor) = monitor_for_edge_restore(restore_rect, edge, monitors) else {
                continue;
            };
            let adjusted_restore = restore_rect_for(restore_rect, monitor.work_area);
            let adjusted_hidden =
                hidden_rect_for(adjusted_restore, monitor.work_area, edge, strip_size);
            if adjusted_restore == restore_rect && adjusted_hidden == hidden_rect {
                continue;
            }

            let live_state = window_state(handle, hidden_rect);
            if live_window_matches_hidden_rect(adjusted_hidden, live_state) {
                self.states.insert(
                    handle,
                    EdgeHideState::Collapsed {
                        edge,
                        restore_rect: adjusted_restore,
                        hidden_rect: adjusted_hidden,
                        original_topmost,
                        was_foreground,
                    },
                );
                continue;
            }
            if !live_window_matches_hidden_rect(hidden_rect, live_state) {
                continue;
            }

            self.states.insert(
                handle,
                EdgeHideState::Relocating {
                    edge,
                    restore_rect: adjusted_restore,
                    hidden_rect: adjusted_hidden,
                    previous_restore_rect: restore_rect,
                    previous_hidden_rect: hidden_rect,
                    original_topmost,
                    was_foreground,
                },
            );
            return Some(EdgeHideCommand::Collapse {
                handle,
                rect: adjusted_hidden,
            });
        }
        None
    }

    fn reconcile_for_restore(&mut self, monitors: &[Monitor], strip_size: i32) {
        for state in self.states.values_mut() {
            let (edge, restore_rect, hidden_rect) = match state {
                EdgeHideState::Collapsed {
                    edge,
                    restore_rect,
                    hidden_rect,
                    ..
                }
                | EdgeHideState::Expanded {
                    edge,
                    restore_rect,
                    hidden_rect,
                    ..
                }
                | EdgeHideState::Expanding {
                    edge,
                    restore_rect,
                    hidden_rect,
                    ..
                }
                | EdgeHideState::Relocating {
                    edge,
                    restore_rect,
                    hidden_rect,
                    ..
                } => (edge, restore_rect, hidden_rect),
                EdgeHideState::Collapsing {
                    edge,
                    restore_rect,
                    hidden_rect,
                    ..
                } => (edge, restore_rect, hidden_rect),
                EdgeHideState::Pending { .. } | EdgeHideState::CleaningUp { .. } => continue,
            };
            let Some(monitor) = monitor_for_rect(*restore_rect, monitors) else {
                continue;
            };
            let adjusted_restore = restore_rect_for(*restore_rect, monitor.work_area);
            *restore_rect = adjusted_restore;
            *hidden_rect = hidden_rect_for(adjusted_restore, monitor.work_area, *edge, strip_size);
        }
    }

    fn disable(&mut self) -> Option<EdgeHideCommand> {
        self.cancel_drag_preview();
        self.context_menu_guard = None;
        if self.restore_queue.is_empty() {
            self.queue_restore_all();
        }
        self.restore_queue.pop_front()
    }
}

/// A window the controller currently keeps hidden at a screen edge.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CollapsedWindow {
    pub handle: WindowHandle,
    pub edge: Edge,
    pub restore_rect: Rect,
    pub hidden_rect: Rect,
    pub original_topmost: bool,
}

fn is_candidate_window(window: &WindowInfo, config: &EdgeHideConfig) -> bool {
    is_candidate_window_at(window, window.rect, config)
}

fn is_candidate_window_at(window: &WindowInfo, rect: Rect, config: &EdgeHideConfig) -> bool {
    if window.transient
        || window.arranged
        || window.maximized
        || rect.width() < 120
        || rect.height() < 80
    {
        return false;
    }

    let process = window.process_name.to_lowercase();
    let title = window.title.to_lowercase();
    let class_name = window.class_name.to_lowercase();

    if is_system_shell_surface(&process, &title, &class_name) {
        return false;
    }

    !config.excluded_apps.iter().any(|item| {
        let item = item.to_lowercase();
        !item.is_empty()
            && (process.contains(&item) || title.contains(&item) || class_name.contains(&item))
    })
}

fn is_system_shell_surface(process: &str, title: &str, class_name: &str) -> bool {
    if matches!(
        process,
        "shellexperiencehost.exe"
            | "shellexperiencehost"
            | "startmenuexperiencehost.exe"
            | "startmenuexperiencehost"
            | "searchhost.exe"
            | "searchhost"
            | "textinputhost.exe"
            | "textinputhost"
            | "widgets.exe"
            | "widgets"
            | "lockapp.exe"
            | "lockapp"
    ) {
        return true;
    }

    matches!(
        class_name,
        "progman"
            | "workerw"
            | "shell_traywnd"
            | "shell_secondarytraywnd"
            | "controlcenterwindow"
            | "xamlexplorerhostislandwindow_wasdk"
            | "notifyiconoverflowwindow"
            | "toplevelwindowforoverflowxamlisland"
            | "edgeuiinputtopwndclass"
    ) || (process == "explorer.exe" || process == "explorer")
        && class_name == "applicationframewindow"
        && title.trim().is_empty()
}

fn detect_window_edge<'a>(
    rect: Rect,
    monitors: &'a [Monitor],
    config: &EdgeHideConfig,
) -> Option<(Edge, &'a Monitor)> {
    let monitor = monitor_for_rect(rect, monitors)?;
    for edge in edges_for_monitor(config, monitor) {
        let near = edge_triggered(rect, monitor.work_area, *edge, config, 0);
        if near && is_edge_exposed_for_rect(monitor, *edge, rect, monitors) {
            return Some((*edge, monitor));
        }
    }

    None
}

fn edge_triggered(
    rect: Rect,
    area: Rect,
    edge: Edge,
    config: &EdgeHideConfig,
    tolerance: i32,
) -> bool {
    if edge == Edge::Top {
        return (rect.top - area.top).abs() <= config.top_trigger_distance + tolerance
            || ratio_triggered(rect, area, edge, config, i32::from(tolerance > 0));
    }
    let distance = config.trigger_distance.max(1) + tolerance;
    let offset = match edge {
        Edge::Left => rect.left - area.left,
        Edge::Right => rect.right - area.right,
        Edge::Bottom => rect.bottom - area.bottom,
        Edge::Top => unreachable!(),
    };
    (config.distance_trigger_enabled && offset.abs() <= distance)
        || ratio_triggered(rect, area, edge, config, i32::from(tolerance > 0))
}

fn edges_for_monitor<'a>(config: &'a EdgeHideConfig, monitor: &Monitor) -> &'a [Edge] {
    let monitor_id = monitor.id();
    config
        .monitor_profiles
        .iter()
        .find(|profile| profile.monitor_id == monitor_id)
        .map(|profile| profile.edges.as_slice())
        .unwrap_or(config.edges.as_slice())
}

fn is_edge_exposed_for_rect(
    monitor: &Monitor,
    edge: Edge,
    rect: Rect,
    monitors: &[Monitor],
) -> bool {
    const ADJACENCY_TOLERANCE: i32 = 1;

    !monitors.iter().any(|other| {
        if std::ptr::eq(other, monitor) {
            return false;
        }

        let perpendicular_overlap = match edge {
            Edge::Left | Edge::Right => {
                rect.bottom.min(other.bounds.bottom) - rect.top.max(other.bounds.top) > 0
            }
            Edge::Top | Edge::Bottom => {
                rect.right.min(other.bounds.right) - rect.left.max(other.bounds.left) > 0
            }
        };
        if !perpendicular_overlap {
            return false;
        }

        match edge {
            Edge::Left => {
                other.bounds.left < monitor.bounds.left
                    && other.bounds.right >= monitor.bounds.left - ADJACENCY_TOLERANCE
            }
            Edge::Right => {
                other.bounds.right > monitor.bounds.right
                    && other.bounds.left <= monitor.bounds.right + ADJACENCY_TOLERANCE
            }
            Edge::Top => {
                other.bounds.top < monitor.bounds.top
                    && other.bounds.bottom >= monitor.bounds.top - ADJACENCY_TOLERANCE
            }
            Edge::Bottom => {
                other.bounds.bottom > monitor.bounds.bottom
                    && other.bounds.top <= monitor.bounds.bottom + ADJACENCY_TOLERANCE
            }
        }
    })
}

pub(crate) fn is_temporary_overlay(window: &WindowInfo, monitors: &[Monitor]) -> bool {
    // A desktop click is a normal leave action, even when the shell fills a monitor.
    let desktop = window.class_name.eq_ignore_ascii_case("Progman")
        || window.class_name.eq_ignore_ascii_case("WorkerW");
    !desktop && (window.transient || is_fullscreen_surface(window.rect, monitors, window.maximized))
}

fn is_fullscreen_surface(rect: Rect, monitors: &[Monitor], maximized: bool) -> bool {
    if maximized {
        return false;
    }
    monitors.iter().any(|monitor| {
        let bounds = monitor.bounds;
        rect.left <= bounds.left + 2
            && rect.top <= bounds.top + 2
            && rect.right >= bounds.right - 2
            && rect.bottom >= bounds.bottom - 2
    })
}

fn monitor_for_rect(rect: Rect, monitors: &[Monitor]) -> Option<&Monitor> {
    monitors
        .iter()
        .max_by_key(|monitor| monitor_rect_score(rect, monitor.bounds))
}

fn monitor_for_edge_restore(
    restore_rect: Rect,
    edge: Edge,
    monitors: &[Monitor],
) -> Option<&Monitor> {
    if let Some(monitor) = monitor_for_rect(restore_rect, monitors) {
        let adjusted = restore_rect_for(restore_rect, monitor.work_area);
        if is_edge_exposed_for_rect(monitor, edge, adjusted, monitors) {
            return Some(monitor);
        }
    }

    monitors
        .iter()
        .filter(|monitor| {
            let adjusted = restore_rect_for(restore_rect, monitor.work_area);
            is_edge_exposed_for_rect(monitor, edge, adjusted, monitors)
        })
        .max_by_key(|monitor| monitor_rect_score(restore_rect, monitor.bounds))
}

fn monitor_rect_score(rect: Rect, area: Rect) -> (bool, i64, i64) {
    let overlap_width = (rect.right.min(area.right) - rect.left.max(area.left)).max(0) as i64;
    let overlap_height = (rect.bottom.min(area.bottom) - rect.top.max(area.top)).max(0) as i64;
    let overlap_area = overlap_width * overlap_height;

    let dx = if rect.right < area.left {
        (area.left - rect.right) as i64
    } else if rect.left > area.right {
        (rect.left - area.right) as i64
    } else {
        0
    };
    let dy = if rect.bottom < area.top {
        (area.top - rect.bottom) as i64
    } else if rect.top > area.bottom {
        (rect.top - area.bottom) as i64
    } else {
        0
    };
    let distance_squared = dx * dx + dy * dy;

    (overlap_area > 0, overlap_area, -distance_squared)
}

fn render_monitor_for_rect(rect: Rect, monitors: &[Monitor]) -> Option<&Monitor> {
    let monitor = monitor_for_rect(rect, monitors)?;
    let overlap_width = rect.right.min(monitor.bounds.right) - rect.left.max(monitor.bounds.left);
    let overlap_height = rect.bottom.min(monitor.bounds.bottom) - rect.top.max(monitor.bounds.top);
    (overlap_width > 0 && overlap_height > 0).then_some(monitor)
}

fn exposed_monitor_for_restore(
    restore_rect: Rect,
    edge: Edge,
    monitors: &[Monitor],
) -> Option<&Monitor> {
    let monitor = render_monitor_for_rect(restore_rect, monitors)?;
    is_edge_exposed_for_rect(monitor, edge, restore_rect, monitors).then_some(monitor)
}

fn outside_amount(rect: Rect, area: Rect, edge: Edge) -> i32 {
    match edge {
        Edge::Left => (area.left - rect.left).max(0),
        Edge::Top => (area.top - rect.top).max(0),
        Edge::Right => (rect.right - area.right).max(0),
        Edge::Bottom => (rect.bottom - area.bottom).max(0),
    }
}

fn ratio_triggered(
    rect: Rect,
    area: Rect,
    edge: Edge,
    config: &EdgeHideConfig,
    tolerance: i32,
) -> bool {
    if !config.ratio_trigger_enabled {
        return false;
    }

    let outside = outside_amount(rect, area, edge) as i64;
    let dimension = match edge {
        Edge::Left | Edge::Right => rect.width(),
        Edge::Top | Edge::Bottom => rect.height(),
    }
    .max(1) as i64;
    outside > 0
        && outside * 100 >= dimension * (config.trigger_ratio - tolerance).clamp(1, 100) as i64
}

fn rects_roughly_equal(a: Rect, b: Rect) -> bool {
    (a.left - b.left).abs() <= 2
        && (a.top - b.top).abs() <= 2
        && (a.right - b.right).abs() <= 2
        && (a.bottom - b.bottom).abs() <= 2
}

fn live_window_matches_hidden_rect(hidden_rect: Rect, state: EdgeHideLiveState) -> bool {
    matches!(state, EdgeHideLiveState::Visible(rect) if rects_roughly_equal(rect, hidden_rect))
}

fn live_window_matches_rect(rect: Rect, state: EdgeHideLiveState) -> bool {
    matches!(state, EdgeHideLiveState::Visible(actual) if rects_roughly_equal(actual, rect))
}

fn restore_rect_for(original: Rect, work_area: Rect) -> Rect {
    let width = original.width();
    let height = original.height();
    let area_width = work_area.width();
    let area_height = work_area.height();

    let left = if width >= area_width {
        work_area.left
    } else {
        original.left.clamp(work_area.left, work_area.right - width)
    };
    let top = if height >= area_height {
        work_area.top
    } else {
        original.top.clamp(work_area.top, work_area.bottom - height)
    };

    Rect {
        left,
        top,
        right: (left + width).min(work_area.right),
        bottom: (top + height).min(work_area.bottom),
    }
}

fn hidden_rect_for(restore_rect: Rect, work_area: Rect, edge: Edge, strip_size: i32) -> Rect {
    let strip = strip_size.max(0);
    let w = restore_rect.width();
    let h = restore_rect.height();
    match edge {
        Edge::Left => Rect {
            left: work_area.left - (w - strip),
            top: restore_rect.top,
            right: work_area.left + strip,
            bottom: restore_rect.top + h,
        },
        Edge::Right => Rect {
            left: work_area.right - strip,
            top: restore_rect.top,
            right: work_area.right + (w - strip),
            bottom: restore_rect.top + h,
        },
        Edge::Top => Rect {
            left: restore_rect.left,
            top: work_area.top - (h - strip),
            right: restore_rect.left + w,
            bottom: work_area.top + strip,
        },
        Edge::Bottom => Rect {
            left: restore_rect.left,
            top: work_area.bottom - strip,
            right: restore_rect.left + w,
            bottom: work_area.bottom + (h - strip),
        },
    }
}

fn edge_preview_rect(rect: Rect, work_area: Rect, edge: Edge, strip_size: i32) -> Rect {
    let restore_rect = restore_rect_for(rect, work_area);
    let hidden_rect = hidden_rect_for(restore_rect, work_area, edge, strip_size);
    let visible_strip = strip_rect(hidden_rect, work_area);
    let thickness = EDGE_HIDE_PREVIEW_THICKNESS.max(1);

    match edge {
        Edge::Left => Rect {
            left: work_area.left,
            top: visible_strip.top,
            right: (work_area.left + thickness).min(work_area.right),
            bottom: visible_strip.bottom,
        },
        Edge::Top => Rect {
            left: visible_strip.left,
            top: work_area.top,
            right: visible_strip.right,
            bottom: (work_area.top + thickness).min(work_area.bottom),
        },
        Edge::Right => Rect {
            left: (work_area.right - thickness).max(work_area.left),
            top: visible_strip.top,
            right: work_area.right,
            bottom: visible_strip.bottom,
        },
        Edge::Bottom => Rect {
            left: visible_strip.left,
            top: (work_area.bottom - thickness).max(work_area.top),
            right: visible_strip.right,
            bottom: work_area.bottom,
        },
    }
}

fn strip_rect(hidden_rect: Rect, work_area: Rect) -> Rect {
    Rect {
        left: hidden_rect.left.max(work_area.left),
        top: hidden_rect.top.max(work_area.top),
        right: hidden_rect.right.min(work_area.right),
        bottom: hidden_rect.bottom.min(work_area.bottom),
    }
}

fn reveal_target(restore: Rect, hidden: Rect, edge: Edge, monitors: &[Monitor]) -> Option<Rect> {
    let work = exposed_monitor_for_restore(restore, edge, monitors)?.work_area;
    let visible = strip_rect(hidden, work);
    Some(
        if visible.left >= visible.right || visible.top >= visible.bottom {
            edge_sense_rect(restore, work, edge)
        } else {
            visible
        },
    )
}

// A zero-width hidden window still needs a small hit target for reveal.
fn edge_sense_rect(restore_rect: Rect, work_area: Rect, edge: Edge) -> Rect {
    const SENSE: i32 = 2;
    match edge {
        Edge::Left => Rect {
            left: work_area.left,
            top: restore_rect.top.max(work_area.top),
            right: (work_area.left + SENSE).min(work_area.right),
            bottom: restore_rect.bottom.min(work_area.bottom),
        },
        Edge::Right => Rect {
            left: (work_area.right - SENSE).max(work_area.left),
            top: restore_rect.top.max(work_area.top),
            right: work_area.right,
            bottom: restore_rect.bottom.min(work_area.bottom),
        },
        Edge::Top => Rect {
            left: restore_rect.left.max(work_area.left),
            top: work_area.top,
            right: restore_rect.right.min(work_area.right),
            bottom: (work_area.top + SENSE).min(work_area.bottom),
        },
        Edge::Bottom => Rect {
            left: restore_rect.left.max(work_area.left),
            top: (work_area.bottom - SENSE).max(work_area.top),
            right: restore_rect.right.min(work_area.right),
            bottom: work_area.bottom,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{EdgeHideConfig, EdgeHideMonitorProfile};

    #[test]
    fn pointer_redirects_preserve_delay_hit_target_and_topmost_without_committing_a_stale_goal() {
        let monitors = [monitor()];
        let config = EdgeHideConfig {
            enabled: true,
            restore_delay_ms: 90,
            ..Default::default()
        };
        let inside = Point { x: 3, y: 330 };
        let outside = Point { x: 900, y: 900 };
        let handle = WindowHandle(42);
        let hidden = Rect {
            left: -592,
            top: 120,
            right: 8,
            bottom: 700,
        };
        let restore = Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        };
        let now = Instant::now();
        for topmost in [true, false] {
            let mut controller = collapsed_controller_on_left_monitor();
            let collapsed = EdgeHideCommand::Collapse {
                handle,
                rect: hidden,
            };
            let expanded = EdgeHideCommand::Restore {
                handle,
                rect: restore,
                topmost,
            };
            controller.states.insert(
                handle,
                EdgeHideState::Collapsing {
                    edge: Edge::Left,
                    restore_rect: restore,
                    hidden_rect: hidden,
                    original_topmost: topmost,
                    was_foreground: false,
                },
            );
            let mut pointer = MotionPointer::new(inside);
            let mut sample = |command, cursor, ms, safe| {
                controller.redirect_motion(
                    command,
                    &mut pointer,
                    cursor,
                    now + Duration::from_millis(ms),
                    &config,
                    &monitors,
                    |_| safe,
                )
            };
            // Dropping inside the original strip does not immediately reopen it.
            assert_eq!(sample(collapsed, inside, 0, Some(false)), None);
            assert_eq!(sample(collapsed, outside, 10, Some(false)), None);
            assert_eq!(sample(collapsed, inside, 20, None), None);
            assert_eq!(sample(collapsed, outside, 30, Some(false)), None);
            assert_eq!(sample(collapsed, inside, 40, Some(false)), Some(expanded));
            assert_eq!(sample(expanded, outside, 50, Some(false)), None);
            assert_eq!(sample(expanded, inside, 110, Some(false)), None);
            assert_eq!(sample(expanded, outside, 120, Some(false)), None);
            assert_eq!(sample(expanded, outside, 209, Some(false)), None);
            assert_eq!(sample(expanded, outside, 210, Some(false)), Some(collapsed));
            assert_eq!(sample(collapsed, inside, 230, Some(false)), Some(expanded));
            controller.command_succeeded(expanded, EdgeHideLiveState::Visible(restore), now);
            assert_eq!(controller.original_topmost(handle), Some(topmost));
            assert!(matches!(
                controller.states[&handle],
                EdgeHideState::Expanded { .. }
            ));
        }
    }

    #[test]
    fn foreground_protection_and_non_pointer_restore_cannot_be_reversed_by_leaving() {
        let monitors = [monitor()];
        let config = EdgeHideConfig {
            enabled: true,
            restore_delay_ms: 0,
            keep_expanded_when_foreground: true,
            ..Default::default()
        };
        let inside = Point { x: 3, y: 330 };
        let outside = Point { x: 900, y: 900 };
        let now = Instant::now();
        let mut controller = collapsed_controller_on_left_monitor();
        let restore = controller
            .tick(now, &config, inside, &monitors, None)
            .unwrap();
        let mut pointer = MotionPointer::new(inside);
        assert_eq!(
            controller.redirect_motion(
                restore,
                &mut pointer,
                outside,
                now,
                &config,
                &monitors,
                |_| Some(true)
            ),
            None
        );
        controller.pointer_expansion = None;
        assert_eq!(
            controller.redirect_motion(
                restore,
                &mut pointer,
                outside,
                now,
                &config,
                &monitors,
                |_| Some(false)
            ),
            None
        );
    }

    #[test]
    fn zero_strip_keeps_a_two_pixel_reveal_hit_target() {
        let work = Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let restore = Rect {
            left: 1400,
            top: 120,
            right: 1920,
            bottom: 720,
        };
        let hidden = hidden_rect_for(restore, work, Edge::Right, 0);
        assert!(strip_rect(hidden, work).right <= strip_rect(hidden, work).left);
        let hit = edge_sense_rect(restore, work, Edge::Right);
        assert_eq!(
            hit,
            Rect {
                left: 1918,
                top: 120,
                right: 1920,
                bottom: 720
            }
        );
        assert!(hit.contains(Point { x: 1919, y: 400 }));
    }

    fn monitor() -> Monitor {
        Monitor {
            bounds: Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            work_area: Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            },
            primary: true,
            device_id: [0; 128],
        }
    }

    fn window(rect: Rect) -> WindowInfo {
        window_with_handle(WindowHandle(42), rect)
    }

    #[test]
    fn view_counts_repeated_pointer_expansions_but_not_short_or_cleanup_expansions() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let monitors = [monitor()];
        let config = EdgeHideConfig::default();
        let target = WindowHandle(42);
        let restore_rect = Rect {
            left: 0,
            top: 100,
            right: 400,
            bottom: 500,
        };
        let hidden_rect = hidden_rect_for(restore_rect, monitors[0].work_area, Edge::Left, 4);
        let collapsed = || EdgeHideState::Collapsed {
            edge: Edge::Left,
            restore_rect,
            hidden_rect,
            original_topmost: false,
            was_foreground: false,
        };
        let pointer = Point { x: 1, y: 200 };
        let outside = Point { x: 800, y: 600 };
        let mut controller = EdgeHideController::new();
        let open =
            |controller: &mut EdgeHideController, cursor, foreground: Option<&WindowInfo>| {
                controller.states.insert(target, collapsed());
                controller
                    .handle_collapsed(
                        cursor,
                        &config,
                        &monitors,
                        foreground,
                        true,
                        &[target],
                        &mut |_, _| EdgeHideLiveState::Visible(hidden_rect),
                    )
                    .unwrap()
            };
        let sample = |controller: &mut EdgeHideController, ms, clicked| {
            controller.sample_views(at(ms), |_, _| true, |_| clicked)
        };
        let restore = open(&mut controller, pointer, None);
        controller.command_succeeded(restore, EdgeHideLiveState::Visible(restore_rect), at(0));
        assert_eq!(sample(&mut controller, 0, false), 0);
        assert_eq!(sample(&mut controller, 100, false), 0);
        let collapse = controller.handle_expanded(at(101), &config, outside, &monitors, None);
        assert!(collapse.is_none());
        let when = 102 + config.restore_delay_ms;
        let collapse = controller
            .handle_expanded(at(when), &config, outside, &monitors, None)
            .unwrap();
        controller.command_succeeded(collapse, EdgeHideLiveState::Visible(hidden_rect), at(when));
        assert_eq!(sample(&mut controller, when, true), 0);

        let restore = open(&mut controller, pointer, None);
        controller.command_succeeded(restore, EdgeHideLiveState::Visible(restore_rect), at(2000));
        assert_eq!(sample(&mut controller, 2000, false), 0);
        assert_eq!(sample(&mut controller, 2250, false), 0);
        assert_eq!(sample(&mut controller, 2500, false), 1);
        assert_eq!(sample(&mut controller, 2501, true), 0);

        let restore = open(&mut controller, pointer, None);
        controller.command_succeeded(restore, EdgeHideLiveState::Visible(restore_rect), at(3000));
        assert_eq!(sample(&mut controller, 3010, true), 1);
        assert_eq!(sample(&mut controller, 3011, true), 0);

        let foreground = window_with_handle(target, hidden_rect);
        let restore = open(&mut controller, outside, Some(&foreground));
        controller.command_succeeded(restore, EdgeHideLiveState::Visible(restore_rect), at(4000));
        assert_eq!(sample(&mut controller, 4001, true), 0);

        controller.states.insert(target, collapsed());
        controller.prepare_restore_all(&monitors, config.strip_size);
        let restore = controller.restore_if_needed().unwrap();
        controller.command_succeeded(restore, EdgeHideLiveState::Visible(restore_rect), at(5000));
        assert_eq!(sample(&mut controller, 5001, true), 0);
    }

    fn window_with_handle(handle: WindowHandle, rect: Rect) -> WindowInfo {
        WindowInfo {
            handle,
            rect,
            title: "Editor".to_string(),
            class_name: "Window".to_string(),
            process_name: "editor.exe".to_string(),
            maximized: false,
            transient: false,
            arranged: false,
            topmost: false,
        }
    }

    fn left_and_primary_monitors() -> [Monitor; 2] {
        [
            monitor(),
            Monitor {
                bounds: Rect {
                    left: -1920,
                    top: 0,
                    right: 0,
                    bottom: 1080,
                },
                work_area: Rect {
                    left: -1920,
                    top: 0,
                    right: 0,
                    bottom: 1040,
                },
                primary: false,
                device_id: [0; 128],
            },
        ]
    }

    fn collapsed_controller_on_left_monitor() -> EdgeHideController {
        let mut controller = EdgeHideController::new();
        controller.states.insert(
            WindowHandle(42),
            EdgeHideState::Collapsed {
                edge: Edge::Left,
                restore_rect: Rect {
                    left: 0,
                    top: 120,
                    right: 600,
                    bottom: 700,
                },
                hidden_rect: Rect {
                    left: -592,
                    top: 120,
                    right: 8,
                    bottom: 700,
                },
                original_topmost: false,
                was_foreground: false,
            },
        );
        controller
    }

    fn collapsed_controller_on_removed_left_monitor() -> EdgeHideController {
        let mut controller = EdgeHideController::new();
        controller.states.insert(
            WindowHandle(42),
            EdgeHideState::Collapsed {
                edge: Edge::Left,
                restore_rect: Rect {
                    left: -1920,
                    top: 120,
                    right: -1320,
                    bottom: 700,
                },
                hidden_rect: Rect {
                    left: -2504,
                    top: 120,
                    right: -1904,
                    bottom: 700,
                },
                original_topmost: false,
                was_foreground: false,
            },
        );
        controller
    }

    #[test]
    fn desktop_click_then_hover_restore_still_recollapses_at_every_animation_speed() {
        let monitors = [monitor()];
        for ms in [80, 160, 260, 400, 800] {
            for class_name in ["Progman", "WorkerW"] {
                let config = EdgeHideConfig {
                    enabled: true,
                    animation_duration_ms: ms,
                    restore_delay_ms: 100,
                    strip_size: 8,
                    ..Default::default()
                };
                let mut controller = collapsed_controller_on_left_monitor();
                let mut desktop = window_with_handle(WindowHandle(99), monitors[0].bounds);
                desktop.process_name = "explorer.exe".into();
                desktop.class_name = class_name.into();
                desktop.title = "Program Manager".into();
                let start = Instant::now();
                let outside = Point { x: 1200, y: 900 };
                assert!(controller
                    .tick(start, &config, outside, &monitors, Some(&desktop))
                    .is_none());
                let restore = controller
                    .tick(
                        start + Duration::from_millis(1),
                        &config,
                        Point { x: 2, y: 200 },
                        &monitors,
                        Some(&desktop),
                    )
                    .unwrap();
                let EdgeHideCommand::Restore { rect, .. } = restore else {
                    panic!("expected restore");
                };
                let finished = start + Duration::from_millis(ms + 1);
                controller.command_succeeded(restore, EdgeHideLiveState::Visible(rect), finished);
                assert!(controller
                    .tick(finished, &config, outside, &monitors, Some(&desktop))
                    .is_none());
                assert!(
                    matches!(
                        controller.tick(
                            finished + Duration::from_millis(100),
                            &config,
                            outside,
                            &monitors,
                            Some(&desktop)
                        ),
                        Some(EdgeHideCommand::Collapse { .. })
                    ),
                    "desktop foreground must not suppress auto-hide at {ms}ms ({class_name})"
                );
            }
        }
    }

    #[test]
    fn activation_restore_with_pointer_already_inside_arms_auto_hide_before_slow_animation() {
        let monitors = [monitor()];
        let config = EdgeHideConfig {
            enabled: true,
            animation_duration_ms: 800,
            restore_delay_ms: 100,
            strip_size: 8,
            ..Default::default()
        };
        let mut controller = collapsed_controller_on_left_monitor();
        let mut target = window_with_handle(
            WindowHandle(42),
            Rect {
                left: -592,
                top: 120,
                right: 8,
                bottom: 700,
            },
        );
        let start = Instant::now();
        let restore = controller
            .tick(
                start,
                &config,
                Point { x: 2, y: 200 },
                &monitors,
                Some(&target),
            )
            .unwrap();
        let EdgeHideCommand::Restore { rect, .. } = restore else {
            panic!("expected restore");
        };
        controller.command_succeeded(
            restore,
            EdgeHideLiveState::Visible(rect),
            start + Duration::from_millis(800),
        );
        target.rect = rect;
        let outside = Point { x: 1200, y: 900 };
        controller.tick(
            start + Duration::from_millis(801),
            &config,
            outside,
            &monitors,
            Some(&target),
        );
        assert!(matches!(controller.tick(start + Duration::from_millis(901), &config,
            outside, &monitors, Some(&target)), Some(EdgeHideCommand::Collapse { .. })),
            "entering the strip before an activation restore must arm auto-hide even if the pointer leaves during the animation");
    }

    #[test]
    fn top_hover_progress_grows_and_commits_only_after_the_line_is_full() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        let monitors = [monitor()];
        let now = Instant::now();
        let target = window(Rect {
            left: 400,
            top: 24,
            right: 1000,
            bottom: 424,
        });
        let mut controller = EdgeHideController::new();
        let begin = controller
            .update_drag_preview(now, &config, &monitors, Some(&target), true)
            .unwrap();
        let middle = controller
            .update_drag_preview(
                now + Duration::from_millis(300),
                &config,
                &monitors,
                Some(&target),
                true,
            )
            .unwrap();
        let end = controller
            .update_drag_preview(
                now + Duration::from_millis(600),
                &config,
                &monitors,
                Some(&target),
                true,
            )
            .unwrap();
        assert_eq!(begin.width(), 4);
        assert_eq!(middle.width(), 300);
        assert_eq!(end.width(), 600);
        controller.update_drag_preview(
            now + Duration::from_millis(610),
            &config,
            &monitors,
            None,
            false,
        );
        assert!(controller
            .take_top_drop(
                now + Duration::from_millis(620),
                &config,
                &monitors,
                Some(&target),
                true
            )
            .is_none());
        assert!(matches!(
            controller.take_top_drop(
                now + Duration::from_millis(630),
                &config,
                &monitors,
                Some(&target),
                false
            ),
            Some(EdgeHideCommand::Collapse { .. })
        ));
        assert!(controller
            .take_top_drop(
                now + Duration::from_millis(640),
                &config,
                &monitors,
                Some(&target),
                false
            )
            .is_none());
    }

    #[test]
    fn early_top_release_or_leaving_the_band_never_overrides_system_snap() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        let monitors = [monitor()];
        let now = Instant::now();
        let target = window(Rect {
            left: 400,
            top: 24,
            right: 1000,
            bottom: 424,
        });
        let mut controller = EdgeHideController::new();
        controller.update_drag_preview(now, &config, &monitors, Some(&target), true);
        controller.update_drag_preview(
            now + Duration::from_millis(200),
            &config,
            &monitors,
            None,
            false,
        );
        let mut snapped = target.clone();
        snapped.maximized = true;
        snapped.arranged = true;
        assert!(controller
            .take_top_drop(
                now + Duration::from_millis(220),
                &config,
                &monitors,
                Some(&snapped),
                false
            )
            .is_none());
        controller.update_drag_preview(now, &config, &monitors, Some(&target), true);
        controller.update_drag_preview(
            now + Duration::from_millis(610),
            &config,
            &monitors,
            Some(&target),
            true,
        );
        let center = window(Rect {
            left: 400,
            top: 200,
            right: 1000,
            bottom: 600,
        });
        assert!(controller
            .update_drag_preview(
                now + Duration::from_millis(620),
                &config,
                &monitors,
                Some(&center),
                true
            )
            .is_none());
        controller.update_drag_preview(
            now + Duration::from_millis(630),
            &config,
            &monitors,
            None,
            false,
        );
        assert!(controller
            .take_top_drop(
                now + Duration::from_millis(640),
                &config,
                &monitors,
                Some(&target),
                false
            )
            .is_none());
    }

    #[test]
    fn top_ratio_drag_past_the_off_screen_ratio_previews_and_collapses_without_dwell() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        let monitors = [monitor()];
        let now = Instant::now();
        // 400px tall window with its top 200px above the work area = 50% > 33% default ratio.
        let target = window(Rect {
            left: 400,
            top: -200,
            right: 1000,
            bottom: 200,
        });
        assert_eq!(
            detect_window_edge(target.rect, &monitors, &config).map(|(edge, _)| edge),
            Some(Edge::Top)
        );
        let mut controller = EdgeHideController::new();
        let begin = controller
            .update_drag_preview(now, &config, &monitors, Some(&target), true)
            .expect("an off-screen top drag past the ratio must preview the blue line");
        assert_eq!(begin.width(), target.rect.width());
        // Moving further up changes the anchor and would restart the hover dwell; the ratio
        // trigger alone must keep the intent ready.
        let mut higher = target.clone();
        higher.rect.top = -300;
        higher.rect.bottom = 100;
        let moved = controller
            .update_drag_preview(
                now + Duration::from_millis(100),
                &config,
                &monitors,
                Some(&higher),
                true,
            )
            .expect("an upward move must not reset a ratio-qualified top intent");
        assert_eq!(moved.width(), higher.rect.width());
        controller.update_drag_preview(
            now + Duration::from_millis(110),
            &config,
            &monitors,
            None,
            false,
        );
        assert_eq!(controller.released_top_handle(), Some(target.handle));
        assert!(matches!(
            controller.take_top_drop(
                now + Duration::from_millis(120),
                &config,
                &monitors,
                Some(&higher),
                false
            ),
            Some(EdgeHideCommand::Collapse { .. })
        ));
    }

    #[test]
    fn top_ratio_below_threshold_and_outside_the_top_band_does_not_trigger() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.top_trigger_distance = 8;
        let monitors = [monitor()];
        // 40 / 400 = 10% outside, still 40px away from the top trigger band.
        let target = window(Rect {
            left: 400,
            top: -40,
            right: 1000,
            bottom: 360,
        });
        assert!(detect_window_edge(target.rect, &monitors, &config).is_none());
        let mut controller = EdgeHideController::new();
        assert!(controller
            .update_drag_preview(Instant::now(), &config, &monitors, Some(&target), true)
            .is_none());
        assert_eq!(controller.released_top_handle(), None);
    }

    #[test]
    fn top_ratio_trigger_requires_the_ratio_setting() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.ratio_trigger_enabled = false;
        let monitors = [monitor()];
        let target = window(Rect {
            left: 400,
            top: -200,
            right: 1000,
            bottom: 200,
        });
        assert!(detect_window_edge(target.rect, &monitors, &config).is_none());
        let mut controller = EdgeHideController::new();
        assert!(controller
            .update_drag_preview(Instant::now(), &config, &monitors, Some(&target), true)
            .is_none());
        assert_eq!(controller.released_top_handle(), None);
    }

    #[test]
    fn top_ratio_ready_intent_clears_when_the_window_returns_below_the_ratio() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        let monitors = [monitor()];
        let now = Instant::now();
        let mut target = window(Rect {
            left: 400,
            top: -200,
            right: 1000,
            bottom: 200,
        });
        let mut controller = EdgeHideController::new();
        assert!(controller
            .update_drag_preview(now, &config, &monitors, Some(&target), true)
            .is_some());
        target.rect.top = -80;
        target.rect.bottom = 320;
        assert!(controller
            .update_drag_preview(
                now + Duration::from_millis(50),
                &config,
                &monitors,
                Some(&target),
                true
            )
            .is_none());
        controller.update_drag_preview(
            now + Duration::from_millis(60),
            &config,
            &monitors,
            None,
            false,
        );
        assert_eq!(controller.released_top_handle(), None);
        assert!(controller
            .take_top_drop(
                now + Duration::from_millis(70),
                &config,
                &monitors,
                Some(&target),
                false
            )
            .is_none());
    }

    #[test]
    fn top_ratio_ready_release_can_replace_its_own_just_released_snap() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        let monitors = [monitor()];
        let now = Instant::now();
        let target = window(Rect {
            left: 400,
            top: -200,
            right: 1000,
            bottom: 200,
        });
        let mut controller = EdgeHideController::new();
        controller.update_drag_preview(now, &config, &monitors, Some(&target), true);
        controller.update_drag_preview(
            now + Duration::from_millis(10),
            &config,
            &monitors,
            None,
            false,
        );
        assert_eq!(controller.released_top_handle(), Some(target.handle));
        let mut snapped = target.clone();
        snapped.maximized = true;
        snapped.arranged = true;
        snapped.rect = monitors[0].work_area;
        let command = controller
            .take_top_drop(
                now + Duration::from_millis(20),
                &config,
                &monitors,
                Some(&snapped),
                false,
            )
            .unwrap();
        let EdgeHideCommand::Collapse { rect, .. } = command else {
            panic!("expected collapse");
        };
        assert_eq!(rect.width(), target.rect.width());
        assert_eq!(rect.height(), target.rect.height());
    }

    #[test]
    fn earned_top_intent_can_replace_only_its_own_just_released_maximized_window() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        let monitors = [monitor()];
        let now = Instant::now();
        let target = window(Rect {
            left: 400,
            top: 12,
            right: 1000,
            bottom: 412,
        });
        let mut controller = EdgeHideController::new();
        controller.update_drag_preview(now, &config, &monitors, Some(&target), true);
        controller.update_drag_preview(
            now + Duration::from_millis(610),
            &config,
            &monitors,
            Some(&target),
            true,
        );
        controller.update_drag_preview(
            now + Duration::from_millis(620),
            &config,
            &monitors,
            None,
            false,
        );
        let mut snapped = target.clone();
        snapped.maximized = true;
        snapped.arranged = true;
        snapped.rect = monitors[0].work_area;
        let command = controller
            .take_top_drop(
                now + Duration::from_millis(630),
                &config,
                &monitors,
                Some(&snapped),
                false,
            )
            .unwrap();
        let EdgeHideCommand::Collapse { rect, .. } = command else {
            panic!("expected collapse");
        };
        assert_eq!(rect.width(), target.rect.width());
        assert_eq!(rect.height(), target.rect.height());
    }

    #[test]
    fn qualified_side_hint_survives_rounding_jitter_but_clears_when_moved_away() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.ratio_trigger_enabled = false;
        let monitors = [monitor()];
        let now = Instant::now();
        let mut target = window(Rect {
            left: 15,
            top: 120,
            right: 615,
            bottom: 620,
        });
        let mut controller = EdgeHideController::new();
        assert!(controller
            .update_drag_preview(now, &config, &monitors, Some(&target), true)
            .is_some());
        for i in 0..100 {
            target.rect.left = 15 + i % 4;
            target.rect.right = target.rect.left + 600;
            assert!(controller
                .update_drag_preview(now, &config, &monitors, Some(&target), true)
                .is_some());
        }
        target.rect.left = 100;
        target.rect.right = 700;
        assert!(controller
            .update_drag_preview(now, &config, &monitors, Some(&target), true)
            .is_none());
    }

    #[test]
    fn moving_along_the_top_restarts_dwell_but_small_jitter_keeps_progress() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        let monitors = [monitor()];
        let now = Instant::now();
        let mut target = window(Rect {
            left: 400,
            top: 24,
            right: 1000,
            bottom: 424,
        });
        let mut controller = EdgeHideController::new();
        controller.update_drag_preview(now, &config, &monitors, Some(&target), true);
        target.rect.left += 3;
        target.rect.right += 3;
        assert!(
            controller
                .update_drag_preview(
                    now + Duration::from_millis(300),
                    &config,
                    &monitors,
                    Some(&target),
                    true
                )
                .unwrap()
                .width()
                >= 300
        );
        target.rect.left += 30;
        target.rect.right += 30;
        assert_eq!(
            controller
                .update_drag_preview(
                    now + Duration::from_millis(400),
                    &config,
                    &monitors,
                    Some(&target),
                    true
                )
                .unwrap()
                .width(),
            4
        );
    }

    #[test]
    fn qualified_side_release_uses_the_same_jitter_tolerance_as_its_blue_line() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.ratio_trigger_enabled = false;
        let monitors = [monitor()];
        let now = Instant::now();
        let mut target = window(Rect {
            left: 15,
            top: 120,
            right: 615,
            bottom: 620,
        });
        let mut controller = EdgeHideController::new();
        controller.update_drag_preview(now, &config, &monitors, Some(&target), true);
        target.rect.left = 18;
        target.rect.right = 618;
        controller.update_drag_preview(now, &config, &monitors, Some(&target), true);
        controller.update_drag_preview(now, &config, &monitors, None, false);
        let cursor = Point { x: 300, y: 200 };
        assert!(controller
            .tick(now, &config, cursor, &monitors, Some(&target))
            .is_none());
        assert!(matches!(
            controller.tick(
                now + Duration::from_millis(config.collapse_delay_ms),
                &config,
                cursor,
                &monitors,
                Some(&target)
            ),
            Some(EdgeHideCommand::Collapse { .. })
        ));
    }

    #[test]
    fn top_distance_does_not_expand_side_trigger_distance() {
        let mut config = EdgeHideConfig::default();
        config.top_trigger_distance = 96;
        config.trigger_distance = 8;
        config.ratio_trigger_enabled = false;
        let monitors = [monitor()];
        let side = Rect {
            left: 50,
            top: 150,
            right: 650,
            bottom: 550,
        };
        assert!(detect_window_edge(side, &monitors, &config).is_none());
        let top = Rect {
            left: 400,
            top: 70,
            right: 1000,
            bottom: 470,
        };
        assert_eq!(
            detect_window_edge(top, &monitors, &config).map(|(edge, _)| edge),
            Some(Edge::Top)
        );
    }

    #[test]
    fn collapse_preview_uses_the_eventual_visible_strip_length() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        let mut controller = EdgeHideController::new();
        let monitors = [monitor()];
        let target = window(Rect {
            left: 0,
            top: 120,
            right: 640,
            bottom: 620,
        });

        assert_eq!(
            controller.update_drag_preview(Instant::now(), &config, &monitors, Some(&target), true),
            Some(Rect {
                left: 0,
                top: 120,
                right: 4,
                bottom: 620,
            })
        );
    }

    #[test]
    fn collapse_preview_remains_available_after_edge_hide_state_changes() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.collapse_delay_ms = 0;
        let monitors = [monitor()];
        let start = Instant::now();
        let original = window(Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        });
        let moved = window(Rect {
            left: 1320,
            top: 120,
            right: 1920,
            bottom: 700,
        });
        let mut controller = EdgeHideController::new();

        let _ = controller.tick(
            start,
            &config,
            Point { x: 900, y: 500 },
            &monitors,
            Some(&original),
        );
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(1),
                &config,
                Point { x: 900, y: 500 },
                &monitors,
                Some(&original),
            ),
            Some(EdgeHideCommand::Collapse {
                handle: original.handle,
                rect: Rect {
                    left: -584,
                    top: 120,
                    right: 16,
                    bottom: 700,
                },
            })
        );
        assert_eq!(
            controller.update_drag_preview(Instant::now(), &config, &monitors, Some(&moved), true),
            Some(Rect {
                left: 1916,
                top: 120,
                right: 1920,
                bottom: 700,
            })
        );

        assert_eq!(
            controller.tick(
                start + Duration::from_millis(2),
                &config,
                Point { x: 2, y: 200 },
                &monitors,
                None,
            ),
            Some(EdgeHideCommand::Restore {
                handle: original.handle,
                rect: original.rect,
                topmost: false,
            })
        );
        assert_eq!(
            controller.update_drag_preview(Instant::now(), &config, &monitors, Some(&moved), true),
            Some(Rect {
                left: 1916,
                top: 120,
                right: 1920,
                bottom: 700,
            })
        );
    }

    #[test]
    fn collapse_preview_switch_defaults_on_and_hides_when_disabled() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        let mut controller = EdgeHideController::new();
        let monitors = [monitor()];
        let target = window(Rect {
            left: 300,
            top: 540,
            right: 900,
            bottom: 1040,
        });

        assert!(config.show_preview);
        assert_eq!(
            controller.update_drag_preview(Instant::now(), &config, &monitors, Some(&target), true),
            Some(Rect {
                left: 300,
                top: 1036,
                right: 900,
                bottom: 1040,
            })
        );

        config.show_preview = false;
        assert_eq!(
            controller.update_drag_preview(Instant::now(), &config, &monitors, Some(&target), true),
            None
        );
    }

    #[test]
    fn chooses_edge_directions_from_the_window_monitor_profile() {
        let mut config = EdgeHideConfig::default();
        config.monitor_profiles = vec![
            EdgeHideMonitorProfile {
                monitor_id: "display:0:0:1920:1080".to_string(),
                edges: vec![Edge::Top],
            },
            EdgeHideMonitorProfile {
                monitor_id: "display:-1920:0:0:1080".to_string(),
                edges: vec![],
            },
        ];
        let monitors = left_and_primary_monitors();

        assert_eq!(
            detect_window_edge(
                Rect {
                    left: 400,
                    top: 0,
                    right: 1000,
                    bottom: 500,
                },
                &monitors,
                &config,
            )
            .map(|(edge, _)| edge),
            Some(Edge::Top)
        );
        assert!(detect_window_edge(
            Rect {
                left: -1600,
                top: 0,
                right: -1000,
                bottom: 500,
            },
            &monitors,
            &config,
        )
        .is_none());
    }

    #[test]
    fn collapses_after_delay() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.collapse_delay_ms = 100;

        let mut controller = EdgeHideController::new();
        let start = Instant::now();
        let window = window(Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        });

        assert_eq!(
            controller.tick(
                start,
                &config,
                Point { x: 800, y: 500 },
                &[monitor()],
                Some(&window)
            ),
            None
        );
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(101),
                &config,
                Point { x: 800, y: 500 },
                &[monitor()],
                Some(&window),
            ),
            Some(EdgeHideCommand::Collapse {
                handle: WindowHandle(42),
                rect: Rect {
                    left: -584,
                    top: 120,
                    right: 16,
                    bottom: 700,
                },
            })
        );
    }

    #[test]
    fn restores_when_cursor_reaches_strip() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.collapse_delay_ms = 0;

        let mut controller = EdgeHideController::new();
        let start = Instant::now();
        let window = window(Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        });

        let _ = controller.tick(
            start,
            &config,
            Point { x: 900, y: 500 },
            &[monitor()],
            Some(&window),
        );
        let _ = controller.tick(
            start + Duration::from_millis(1),
            &config,
            Point { x: 900, y: 500 },
            &[monitor()],
            Some(&window),
        );

        assert_eq!(
            controller.tick(
                start + Duration::from_millis(2),
                &config,
                Point { x: 2, y: 200 },
                &[monitor()],
                None,
            ),
            Some(EdgeHideCommand::Restore {
                handle: WindowHandle(42),
                rect: window.rect,
                topmost: false,
            })
        );
    }

    #[test]
    fn restores_when_disabled_after_collapse() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.collapse_delay_ms = 0;

        let mut controller = EdgeHideController::new();
        let start = Instant::now();
        let window = window(Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        });

        let _ = controller.tick(
            start,
            &config,
            Point { x: 900, y: 500 },
            &[monitor()],
            Some(&window),
        );
        let _ = controller.tick(
            start + Duration::from_millis(1),
            &config,
            Point { x: 900, y: 500 },
            &[monitor()],
            Some(&window),
        );

        config.enabled = false;
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(2),
                &config,
                Point { x: 900, y: 500 },
                &[monitor()],
                None,
            ),
            Some(EdgeHideCommand::Restore {
                handle: WindowHandle(42),
                rect: window.rect,
                topmost: false,
            })
        );
    }

    #[test]
    fn collapses_when_window_is_one_third_outside_screen() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.collapse_delay_ms = 0;

        let mut controller = EdgeHideController::new();
        let start = Instant::now();
        let window = window(Rect {
            left: -220,
            top: 120,
            right: 380,
            bottom: 700,
        });

        let _ = controller.tick(
            start,
            &config,
            Point { x: 900, y: 500 },
            &[monitor()],
            Some(&window),
        );

        assert_eq!(
            controller.tick(
                start + Duration::from_millis(1),
                &config,
                Point { x: 900, y: 500 },
                &[monitor()],
                Some(&window),
            ),
            Some(EdgeHideCommand::Collapse {
                handle: WindowHandle(42),
                rect: Rect {
                    left: -584,
                    top: 120,
                    right: 16,
                    bottom: 700,
                },
            })
        );
    }

    #[test]
    fn restores_outside_window_to_a_fully_visible_rect() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.collapse_delay_ms = 0;

        let mut controller = EdgeHideController::new();
        let start = Instant::now();
        let window = window(Rect {
            left: -220,
            top: 120,
            right: 380,
            bottom: 700,
        });

        let _ = controller.tick(
            start,
            &config,
            Point { x: 900, y: 500 },
            &[monitor()],
            Some(&window),
        );
        let _ = controller.tick(
            start + Duration::from_millis(1),
            &config,
            Point { x: 900, y: 500 },
            &[monitor()],
            Some(&window),
        );

        assert_eq!(
            controller.tick(
                start + Duration::from_millis(2),
                &config,
                Point { x: 2, y: 200 },
                &[monitor()],
                None,
            ),
            Some(EdgeHideCommand::Restore {
                handle: WindowHandle(42),
                rect: Rect {
                    left: 0,
                    top: 120,
                    right: 600,
                    bottom: 700,
                },
                topmost: false,
            })
        );
    }

    #[test]
    fn multiple_windows_can_stay_collapsed_and_restore_independently() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.collapse_delay_ms = 0;

        let mut controller = EdgeHideController::new();
        let start = Instant::now();
        let left_window = window_with_handle(
            WindowHandle(42),
            Rect {
                left: 0,
                top: 120,
                right: 600,
                bottom: 700,
            },
        );
        let right_window = window_with_handle(
            WindowHandle(43),
            Rect {
                left: 1320,
                top: 220,
                right: 1920,
                bottom: 800,
            },
        );

        let _ = controller.tick(
            start,
            &config,
            Point { x: 900, y: 500 },
            &[monitor()],
            Some(&left_window),
        );
        assert!(matches!(
            controller.tick(
                start + Duration::from_millis(1),
                &config,
                Point { x: 900, y: 500 },
                &[monitor()],
                Some(&left_window),
            ),
            Some(EdgeHideCommand::Collapse {
                handle: WindowHandle(42),
                ..
            })
        ));

        let _ = controller.tick(
            start + Duration::from_millis(2),
            &config,
            Point { x: 900, y: 500 },
            &[monitor()],
            Some(&right_window),
        );
        assert!(matches!(
            controller.tick(
                start + Duration::from_millis(3),
                &config,
                Point { x: 900, y: 500 },
                &[monitor()],
                Some(&right_window),
            ),
            Some(EdgeHideCommand::Collapse {
                handle: WindowHandle(43),
                ..
            })
        ));

        assert_eq!(
            controller.tick(
                start + Duration::from_millis(4),
                &config,
                Point { x: 1918, y: 240 },
                &[monitor()],
                None,
            ),
            Some(EdgeHideCommand::Restore {
                handle: WindowHandle(43),
                rect: right_window.rect,
                topmost: false,
            })
        );

        assert_eq!(
            controller.tick(
                start + Duration::from_millis(5),
                &config,
                Point { x: 2, y: 140 },
                &[monitor()],
                None,
            ),
            Some(EdgeHideCommand::Restore {
                handle: WindowHandle(42),
                rect: left_window.rect,
                topmost: false,
            })
        );
    }

    #[test]
    fn cancels_pending_when_window_moves_back_to_center() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.collapse_delay_ms = 100;

        let mut controller = EdgeHideController::new();
        let start = Instant::now();
        let edge_window = window(Rect {
            left: -220,
            top: 120,
            right: 380,
            bottom: 700,
        });
        let centered_window = window(Rect {
            left: 500,
            top: 120,
            right: 1100,
            bottom: 700,
        });

        let _ = controller.tick(
            start,
            &config,
            Point { x: 900, y: 500 },
            &[monitor()],
            Some(&edge_window),
        );

        assert_eq!(
            controller.tick(
                start + Duration::from_millis(101),
                &config,
                Point { x: 900, y: 500 },
                &[monitor()],
                Some(&centered_window),
            ),
            None
        );
    }

    #[test]
    fn moving_expanded_window_to_center_prevents_recollapse() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.collapse_delay_ms = 0;
        config.restore_delay_ms = 10;

        let mut controller = EdgeHideController::new();
        let start = Instant::now();
        let edge_window = window(Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        });
        let centered_window = window(Rect {
            left: 500,
            top: 120,
            right: 1100,
            bottom: 700,
        });

        let _ = controller.tick(
            start,
            &config,
            Point { x: 900, y: 500 },
            &[monitor()],
            Some(&edge_window),
        );
        let _ = controller.tick(
            start + Duration::from_millis(1),
            &config,
            Point { x: 900, y: 500 },
            &[monitor()],
            Some(&edge_window),
        );
        let _ = controller.tick(
            start + Duration::from_millis(2),
            &config,
            Point { x: 2, y: 200 },
            &[monitor()],
            None,
        );

        assert_eq!(
            controller.tick(
                start + Duration::from_millis(20),
                &config,
                Point { x: 1300, y: 800 },
                &[monitor()],
                Some(&centered_window),
            ),
            None
        );
    }

    #[test]
    fn manually_dragged_out_collapsed_window_can_collapse_again() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.collapse_delay_ms = 0;

        let mut controller = EdgeHideController::new();
        let start = Instant::now();
        let edge_window = window(Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        });
        let centered_window = window(Rect {
            left: 500,
            top: 120,
            right: 1100,
            bottom: 700,
        });

        controller.tick(
            start,
            &config,
            Point { x: 900, y: 500 },
            &[monitor()],
            Some(&edge_window),
        );
        assert!(matches!(
            controller.tick(
                start + Duration::from_millis(1),
                &config,
                Point { x: 900, y: 500 },
                &[monitor()],
                Some(&edge_window),
            ),
            Some(EdgeHideCommand::Collapse { .. })
        ));

        // The user grabs the visible strip and drags the actual window to the center.
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(2),
                &config,
                Point { x: 700, y: 140 },
                &[monitor()],
                Some(&centered_window),
            ),
            Some(EdgeHideCommand::Restore {
                handle: WindowHandle(42),
                rect: centered_window.rect,
                topmost: false,
            })
        );

        controller.tick(
            start + Duration::from_millis(3),
            &config,
            Point { x: 300, y: 140 },
            &[monitor()],
            Some(&edge_window),
        );
        assert!(matches!(
            controller.tick(
                start + Duration::from_millis(4),
                &config,
                Point { x: 300, y: 140 },
                &[monitor()],
                Some(&edge_window),
            ),
            Some(EdgeHideCommand::Collapse {
                handle: WindowHandle(42),
                ..
            })
        ));
    }

    #[test]
    fn far_left_window_uses_left_monitor_instead_of_primary_fallback() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.collapse_delay_ms = 0;

        let mut controller = EdgeHideController::new();
        let start = Instant::now();
        let window = window(Rect {
            left: -2300,
            top: 120,
            right: -1700,
            bottom: 700,
        });
        let monitors = left_and_primary_monitors();

        controller.tick(
            start,
            &config,
            Point { x: -1800, y: 500 },
            &monitors,
            Some(&window),
        );
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(1),
                &config,
                Point { x: -1800, y: 500 },
                &monitors,
                Some(&window),
            ),
            Some(EdgeHideCommand::Collapse {
                handle: WindowHandle(42),
                rect: Rect {
                    left: -2504,
                    top: 120,
                    right: -1904,
                    bottom: 700,
                },
            })
        );
    }

    #[test]
    fn does_not_collapse_at_vertical_seam_between_monitors() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.collapse_delay_ms = 0;
        let monitors = left_and_primary_monitors();
        let start = Instant::now();

        for (index, rect) in [
            Rect {
                left: 0,
                top: 120,
                right: 600,
                bottom: 700,
            },
            Rect {
                left: -600,
                top: 120,
                right: 0,
                bottom: 700,
            },
        ]
        .into_iter()
        .enumerate()
        {
            let mut controller = EdgeHideController::new();
            let seam_window = window_with_handle(WindowHandle(50 + index as isize), rect);
            assert_eq!(
                controller.tick(
                    start,
                    &config,
                    Point { x: -10, y: 500 },
                    &monitors,
                    Some(&seam_window),
                ),
                None
            );
            assert_eq!(
                controller.tick(
                    start + Duration::from_millis(1),
                    &config,
                    Point { x: -10, y: 500 },
                    &monitors,
                    Some(&seam_window),
                ),
                None
            );
        }
    }

    #[test]
    fn partially_covered_monitor_edge_only_collapses_on_exposed_segment() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.collapse_delay_ms = 0;
        let monitors = [
            monitor(),
            Monitor {
                bounds: Rect {
                    left: -1280,
                    top: 300,
                    right: 0,
                    bottom: 1024,
                },
                work_area: Rect {
                    left: -1280,
                    top: 300,
                    right: 0,
                    bottom: 984,
                },
                primary: false,
                device_id: [0; 128],
            },
        ];
        let start = Instant::now();

        let covered = window_with_handle(
            WindowHandle(60),
            Rect {
                left: 0,
                top: 400,
                right: 600,
                bottom: 800,
            },
        );
        let exposed = window_with_handle(
            WindowHandle(61),
            Rect {
                left: 0,
                top: 20,
                right: 600,
                bottom: 250,
            },
        );

        let mut covered_controller = EdgeHideController::new();
        covered_controller.tick(
            start,
            &config,
            Point { x: 300, y: 500 },
            &monitors,
            Some(&covered),
        );
        assert_eq!(
            covered_controller.tick(
                start + Duration::from_millis(1),
                &config,
                Point { x: 300, y: 500 },
                &monitors,
                Some(&covered),
            ),
            None
        );

        let mut exposed_controller = EdgeHideController::new();
        exposed_controller.tick(
            start,
            &config,
            Point { x: 300, y: 100 },
            &monitors,
            Some(&exposed),
        );
        assert!(matches!(
            exposed_controller.tick(
                start + Duration::from_millis(1),
                &config,
                Point { x: 300, y: 100 },
                &monitors,
                Some(&exposed),
            ),
            Some(EdgeHideCommand::Collapse { .. })
        ));
    }

    #[test]
    fn does_not_collapse_at_horizontal_seam_between_monitors() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.collapse_delay_ms = 0;
        let monitors = [
            monitor(),
            Monitor {
                bounds: Rect {
                    left: 0,
                    top: -1080,
                    right: 1920,
                    bottom: 0,
                },
                work_area: Rect {
                    left: 0,
                    top: -1080,
                    right: 1920,
                    bottom: 0,
                },
                primary: false,
                device_id: [0; 128],
            },
        ];
        let start = Instant::now();

        for (index, rect) in [
            Rect {
                left: 400,
                top: 0,
                right: 1000,
                bottom: 500,
            },
            Rect {
                left: 400,
                top: -500,
                right: 1000,
                bottom: 0,
            },
        ]
        .into_iter()
        .enumerate()
        {
            let mut controller = EdgeHideController::new();
            let seam_window = window_with_handle(WindowHandle(70 + index as isize), rect);
            controller.tick(
                start,
                &config,
                Point { x: 600, y: -10 },
                &monitors,
                Some(&seam_window),
            );
            assert_eq!(
                controller.tick(
                    start + Duration::from_millis(1),
                    &config,
                    Point { x: 600, y: -10 },
                    &monitors,
                    Some(&seam_window),
                ),
                None
            );
        }
    }

    #[test]
    fn restores_expanded_window_when_disabled() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.collapse_delay_ms = 0;
        config.restore_delay_ms = 99999; // will not collapse back on its own

        let mut controller = EdgeHideController::new();
        let start = Instant::now();
        let win = window(Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        });

        // tick once to enter Pending, once to Collapse
        controller.tick(
            start,
            &config,
            Point { x: 900, y: 500 },
            &[monitor()],
            Some(&win),
        );
        controller.tick(
            start + Duration::from_millis(1),
            &config,
            Point { x: 900, y: 500 },
            &[monitor()],
            Some(&win),
        );
        // cursor near strip => Expand
        controller.tick(
            start + Duration::from_millis(2),
            &config,
            Point { x: 2, y: 200 },
            &[monitor()],
            None,
        );

        // now disable
        config.enabled = false;
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(3),
                &config,
                Point { x: 900, y: 500 },
                &[monitor()],
                None
            ),
            Some(EdgeHideCommand::Restore {
                handle: WindowHandle(42),
                rect: win.rect,
                topmost: false,
            })
        );
    }

    #[test]
    fn waits_for_left_button_release_before_starting_collapse_delay() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.collapse_delay_ms = 100;

        let mut controller = EdgeHideController::new();
        let start = Instant::now();
        let edge_window = window(Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        });

        assert_eq!(
            controller.tick_with_left_button_state(
                start,
                &config,
                Point { x: 20, y: 200 },
                &[monitor()],
                Some(&edge_window),
                true,
            ),
            None
        );
        assert_eq!(
            controller.tick_with_left_button_state(
                start + Duration::from_millis(500),
                &config,
                Point { x: 20, y: 200 },
                &[monitor()],
                Some(&edge_window),
                true,
            ),
            None
        );

        assert_eq!(
            controller.tick_with_left_button_state(
                start + Duration::from_millis(501),
                &config,
                Point { x: 20, y: 200 },
                &[monitor()],
                Some(&edge_window),
                false,
            ),
            None
        );
        assert!(matches!(
            controller.tick_with_left_button_state(
                start + Duration::from_millis(602),
                &config,
                Point { x: 20, y: 200 },
                &[monitor()],
                Some(&edge_window),
                false,
            ),
            Some(EdgeHideCommand::Collapse { .. })
        ));
    }

    #[test]
    fn distance_and_ratio_triggers_can_be_controlled_independently() {
        let monitors = [monitor()];
        let near_edge = Rect {
            left: 12,
            top: 120,
            right: 612,
            bottom: 700,
        };
        let partly_outside = Rect {
            left: -180,
            top: 120,
            right: 420,
            bottom: 700,
        };
        let mut config = EdgeHideConfig::default();
        config.distance_trigger_enabled = true;
        config.ratio_trigger_enabled = false;

        assert_eq!(
            detect_window_edge(near_edge, &monitors, &config).map(|(edge, _)| edge),
            Some(Edge::Left)
        );
        assert!(detect_window_edge(partly_outside, &monitors, &config).is_none());

        config.distance_trigger_enabled = false;
        config.ratio_trigger_enabled = true;
        config.trigger_ratio = 30;

        assert!(detect_window_edge(near_edge, &monitors, &config).is_none());
        assert_eq!(
            detect_window_edge(partly_outside, &monitors, &config).map(|(edge, _)| edge),
            Some(Edge::Left)
        );
    }

    #[test]
    fn transient_owned_windows_are_never_edge_hide_candidates() {
        let config = EdgeHideConfig::default();
        let mut popup = window(Rect {
            left: 0,
            top: 700,
            right: 360,
            bottom: 1000,
        });
        popup.transient = true;

        assert!(!is_candidate_window(&popup, &config));
    }

    #[test]
    fn windows_shell_flyouts_are_never_edge_hide_candidates() {
        let config = EdgeHideConfig::default();
        let mut notification_center = window(Rect {
            left: 1500,
            top: 0,
            right: 1920,
            bottom: 1000,
        });
        notification_center.process_name = "explorer.exe".to_string();
        notification_center.class_name = "XamlExplorerHostIslandWindow_WASDK".to_string();
        notification_center.title.clear();

        assert!(!is_candidate_window(&notification_center, &config));

        notification_center.process_name = "ShellExperienceHost.exe".to_string();
        notification_center.class_name = "Windows.UI.Core.CoreWindow".to_string();
        assert!(!is_candidate_window(&notification_center, &config));

        notification_center.process_name = "explorer.exe".to_string();
        notification_center.class_name = "ApplicationFrameWindow".to_string();
        notification_center.title.clear();
        assert!(!is_candidate_window(&notification_center, &config));

        notification_center.class_name = "CabinetWClass".to_string();
        notification_center.title = "Downloads".to_string();
        assert!(is_candidate_window(&notification_center, &config));
    }

    #[test]
    fn pruning_destroyed_windows_removes_their_strip_hints() {
        let mut controller = EdgeHideController::new();
        controller.states.insert(
            WindowHandle(42),
            EdgeHideState::Collapsed {
                edge: Edge::Left,
                restore_rect: Rect {
                    left: 0,
                    top: 120,
                    right: 600,
                    bottom: 700,
                },
                hidden_rect: Rect {
                    left: -592,
                    top: 120,
                    right: 8,
                    bottom: 700,
                },
                original_topmost: false,
                was_foreground: false,
            },
        );
        assert_eq!(
            controller
                .collapsed_strips_with_live_state(&[monitor()], |_, hidden| {
                    EdgeHideLiveState::Visible(hidden)
                })
                .len(),
            1
        );

        controller.prune_invalid_windows(|_| false);

        assert!(controller
            .collapsed_strips_with_live_state(&[monitor()], |_, hidden| {
                EdgeHideLiveState::Visible(hidden)
            })
            .is_empty());
    }

    #[test]
    fn moved_collapsed_windows_no_longer_render_stale_strip_hints() {
        let mut controller = EdgeHideController::new();
        controller.states.insert(
            WindowHandle(42),
            EdgeHideState::Collapsed {
                edge: Edge::Left,
                restore_rect: Rect {
                    left: 0,
                    top: 120,
                    right: 600,
                    bottom: 700,
                },
                hidden_rect: Rect {
                    left: -592,
                    top: 120,
                    right: 8,
                    bottom: 700,
                },
                original_topmost: false,
                was_foreground: false,
            },
        );
        assert!(controller
            .collapsed_strips_with_live_state(&[monitor()], |_, _| {
                EdgeHideLiveState::Visible(Rect {
                    left: 240,
                    top: 180,
                    right: 840,
                    bottom: 780,
                })
            })
            .is_empty());
    }

    #[test]
    fn collapsed_windows_do_not_render_strips_without_a_current_monitor() {
        let mut controller = EdgeHideController::new();
        controller.states.insert(
            WindowHandle(42),
            EdgeHideState::Collapsed {
                edge: Edge::Left,
                restore_rect: Rect {
                    left: 0,
                    top: 120,
                    right: 600,
                    bottom: 700,
                },
                hidden_rect: Rect {
                    left: -592,
                    top: 120,
                    right: 8,
                    bottom: 700,
                },
                original_topmost: false,
                was_foreground: false,
            },
        );

        assert!(controller
            .collapsed_strips_with_live_state(&[], |_, hidden| {
                EdgeHideLiveState::Visible(hidden)
            })
            .is_empty());
    }

    #[test]
    fn collapsed_windows_do_not_render_strips_for_a_removed_monitor() {
        let mut controller = EdgeHideController::new();
        controller.states.insert(
            WindowHandle(42),
            EdgeHideState::Collapsed {
                edge: Edge::Left,
                restore_rect: Rect {
                    left: -1920,
                    top: 120,
                    right: -1320,
                    bottom: 700,
                },
                hidden_rect: Rect {
                    left: -2504,
                    top: 120,
                    right: -1904,
                    bottom: 700,
                },
                original_topmost: false,
                was_foreground: false,
            },
        );

        assert!(controller
            .collapsed_strips_with_live_state(&[monitor()], |_, hidden| {
                EdgeHideLiveState::Visible(hidden)
            })
            .is_empty());
    }

    #[test]
    fn adding_an_adjacent_monitor_relocates_before_showing_the_new_outer_edge_hint() {
        let mut controller = collapsed_controller_on_left_monitor();
        let config = EdgeHideConfig {
            enabled: true,
            ..EdgeHideConfig::default()
        };
        let adjacent_monitors = [
            monitor(),
            Monitor {
                bounds: Rect {
                    left: -1920,
                    top: 0,
                    right: 0,
                    bottom: 1080,
                },
                work_area: Rect {
                    left: -1920,
                    top: 0,
                    right: 0,
                    bottom: 1040,
                },
                primary: false,
                device_id: [1; 128],
            },
        ];
        let hidden = Rect {
            left: -592,
            top: 120,
            right: 8,
            bottom: 700,
        };

        assert_eq!(
            controller.tick_with_live_state(
                Instant::now(),
                &config,
                Point { x: 1000, y: 900 },
                &adjacent_monitors,
                None,
                EdgeHideInput::default(),
                |_, _| EdgeHideLiveState::Visible(hidden),
            ),
            Some(EdgeHideCommand::Collapse {
                handle: WindowHandle(42),
                rect: Rect {
                    left: -2504,
                    top: 120,
                    right: -1904,
                    bottom: 700,
                },
            })
        );
        assert!(controller
            .collapsed_strips_with_live_state(&adjacent_monitors, |_, _| {
                EdgeHideLiveState::Visible(hidden)
            })
            .is_empty());
    }

    #[test]
    fn hidden_collapsed_windows_do_not_render_stale_strip_hints() {
        let mut controller = EdgeHideController::new();
        controller.states.insert(
            WindowHandle(42),
            EdgeHideState::Collapsed {
                edge: Edge::Left,
                restore_rect: Rect {
                    left: 0,
                    top: 120,
                    right: 600,
                    bottom: 700,
                },
                hidden_rect: Rect {
                    left: -592,
                    top: 120,
                    right: 8,
                    bottom: 700,
                },
                original_topmost: false,
                was_foreground: false,
            },
        );

        assert!(controller
            .collapsed_strips_with_live_state(&[monitor()], |_, _| {
                EdgeHideLiveState::Unavailable
            })
            .is_empty());
    }

    #[test]
    fn minimized_collapsed_windows_do_not_render_restore_strips() {
        let mut controller = EdgeHideController::new();
        controller.states.insert(
            WindowHandle(42),
            EdgeHideState::Collapsed {
                edge: Edge::Left,
                restore_rect: Rect {
                    left: 0,
                    top: 120,
                    right: 600,
                    bottom: 700,
                },
                hidden_rect: Rect {
                    left: -592,
                    top: 120,
                    right: 8,
                    bottom: 700,
                },
                original_topmost: false,
                was_foreground: false,
            },
        );

        assert!(controller
            .collapsed_strips_with_live_state(&[monitor()], |_, _| EdgeHideLiveState::Minimized)
            .is_empty());
    }

    #[test]
    fn inactive_collapsed_windows_have_no_invisible_restore_hotzone() {
        let config = EdgeHideConfig {
            enabled: true,
            strip_size: 8,
            ..EdgeHideConfig::default()
        };
        for live_state in [
            EdgeHideLiveState::Unavailable,
            EdgeHideLiveState::Minimized,
            EdgeHideLiveState::Visible(Rect {
                left: 240,
                top: 180,
                right: 840,
                bottom: 780,
            }),
        ] {
            let mut controller = collapsed_controller_on_left_monitor();
            assert_eq!(
                controller.tick_with_live_state(
                    Instant::now(),
                    &config,
                    Point { x: 1, y: 300 },
                    &[monitor()],
                    None,
                    EdgeHideInput::default(),
                    |_, _| live_state,
                ),
                None
            );
            assert!(matches!(
                controller.states.get(&WindowHandle(42)),
                Some(EdgeHideState::Collapsed { .. })
            ));
        }
    }

    #[test]
    fn transient_live_query_failure_does_not_fake_a_foreground_activation() {
        let config = EdgeHideConfig {
            enabled: true,
            strip_size: 8,
            ..EdgeHideConfig::default()
        };
        let hidden_rect = Rect {
            left: -592,
            top: 120,
            right: 8,
            bottom: 700,
        };
        let foreground = window(hidden_rect);
        let mut controller = collapsed_controller_on_left_monitor();

        assert_eq!(
            controller.tick_with_live_state(
                Instant::now(),
                &config,
                Point { x: 1000, y: 900 },
                &[monitor()],
                Some(&foreground),
                EdgeHideInput::default(),
                |_, _| EdgeHideLiveState::Unavailable,
            ),
            None
        );
        assert_eq!(
            controller.tick_with_live_state(
                Instant::now(),
                &config,
                Point { x: 1000, y: 900 },
                &[monitor()],
                Some(&foreground),
                EdgeHideInput::default(),
                |_, _| EdgeHideLiveState::Visible(hidden_rect),
            ),
            None
        );
    }

    #[test]
    fn monitor_reconciliation_moves_the_window_before_reenabling_its_strip() {
        let config = EdgeHideConfig {
            enabled: true,
            ..EdgeHideConfig::default()
        };
        let old_hidden_rect = Rect {
            left: -2504,
            top: 120,
            right: -1904,
            bottom: 700,
        };
        let mut controller = collapsed_controller_on_removed_left_monitor();

        let relocation = controller
            .tick_with_live_state(
                Instant::now(),
                &config,
                Point { x: 1, y: 300 },
                &[monitor()],
                None,
                EdgeHideInput::default(),
                |_, _| EdgeHideLiveState::Visible(old_hidden_rect),
            )
            .expect("the collapsed window should move to the current monitor");
        let EdgeHideCommand::Collapse {
            rect: relocated_hidden,
            ..
        } = relocation
        else {
            panic!("monitor reconciliation should issue a collapse relocation")
        };
        assert!(controller
            .collapsed_strips_with_live_state(&[monitor()], |_, _| {
                EdgeHideLiveState::Visible(old_hidden_rect)
            })
            .is_empty());

        controller.command_succeeded(
            relocation,
            EdgeHideLiveState::Visible(relocated_hidden),
            Instant::now(),
        );

        assert_eq!(
            controller
                .collapsed_strips_with_live_state(&[monitor()], |_, _| {
                    EdgeHideLiveState::Visible(relocated_hidden)
                })
                .len(),
            1
        );
        assert!(matches!(
            controller.tick_with_live_state(
                Instant::now(),
                &config,
                Point { x: 1, y: 300 },
                &[monitor()],
                None,
                EdgeHideInput::default(),
                |_, _| EdgeHideLiveState::Visible(relocated_hidden),
            ),
            Some(EdgeHideCommand::Restore { .. })
        ));
    }

    #[test]
    fn monitor_reconciliation_adopts_a_window_already_moved_by_windows() {
        let config = EdgeHideConfig {
            enabled: true,
            ..EdgeHideConfig::default()
        };
        let relocated_hidden = Rect {
            left: -584,
            top: 120,
            right: 16,
            bottom: 700,
        };
        let mut controller = collapsed_controller_on_removed_left_monitor();

        assert_eq!(
            controller.tick_with_live_state(
                Instant::now(),
                &config,
                Point { x: 1000, y: 900 },
                &[monitor()],
                None,
                EdgeHideInput::default(),
                |_, _| EdgeHideLiveState::Visible(relocated_hidden),
            ),
            None
        );
        assert!(matches!(
            controller.states.get(&WindowHandle(42)),
            Some(EdgeHideState::Collapsed {
                restore_rect,
                hidden_rect,
                ..
            }) if *restore_rect == Rect {
                left: 0,
                top: 120,
                right: 600,
                bottom: 700,
            } && *hidden_rect == relocated_hidden
        ));
        assert_eq!(
            controller
                .collapsed_strips_with_live_state(&[monitor()], |_, _| {
                    EdgeHideLiveState::Visible(relocated_hidden)
                })
                .len(),
            1
        );
    }

    #[test]
    fn relocation_success_is_not_committed_without_matching_live_geometry() {
        let config = EdgeHideConfig {
            enabled: true,
            ..EdgeHideConfig::default()
        };
        let old_hidden_rect = Rect {
            left: -2504,
            top: 120,
            right: -1904,
            bottom: 700,
        };
        let actual_rect = Rect {
            left: 200,
            top: 160,
            right: 800,
            bottom: 740,
        };
        let mut controller = collapsed_controller_on_removed_left_monitor();
        let relocation = controller
            .tick_with_live_state(
                Instant::now(),
                &config,
                Point { x: 1000, y: 900 },
                &[monitor()],
                None,
                EdgeHideInput::default(),
                |_, _| EdgeHideLiveState::Visible(old_hidden_rect),
            )
            .expect("relocation command");

        let cleanup = controller
            .command_succeeded(
                relocation,
                EdgeHideLiveState::Visible(actual_rect),
                Instant::now(),
            )
            .expect("unexpected relocation geometry should be cleaned up");
        assert_eq!(
            cleanup,
            EdgeHideCommand::Restore {
                handle: WindowHandle(42),
                rect: actual_rect,
                topmost: false,
            }
        );
        assert!(matches!(
            controller.states.get(&WindowHandle(42)),
            Some(EdgeHideState::CleaningUp { .. })
        ));
        assert!(controller
            .collapsed_strips_with_live_state(&[monitor()], |_, _| {
                EdgeHideLiveState::Visible(actual_rect)
            })
            .is_empty());

        controller.command_succeeded(
            cleanup,
            EdgeHideLiveState::Visible(actual_rect),
            Instant::now(),
        );

        assert!(!controller.states.contains_key(&WindowHandle(42)));
    }

    #[test]
    fn failed_monitor_relocation_rolls_back_and_can_retry() {
        let config = EdgeHideConfig {
            enabled: true,
            ..EdgeHideConfig::default()
        };
        let old_hidden_rect = Rect {
            left: -2504,
            top: 120,
            right: -1904,
            bottom: 700,
        };
        let mut controller = collapsed_controller_on_removed_left_monitor();
        let relocation = controller
            .tick_with_live_state(
                Instant::now(),
                &config,
                Point { x: 1, y: 300 },
                &[monitor()],
                None,
                EdgeHideInput::default(),
                |_, _| EdgeHideLiveState::Visible(old_hidden_rect),
            )
            .expect("first relocation attempt");

        let failed_at = Instant::now();
        controller.command_failed(relocation, failed_at);

        assert!(matches!(
            controller.states.get(&WindowHandle(42)),
            Some(EdgeHideState::Collapsed { hidden_rect, .. }) if *hidden_rect == old_hidden_rect
        ));
        assert!(matches!(
            controller.tick_with_live_state(
                failed_at + RELOCATION_RETRY_DELAY,
                &config,
                Point { x: 1, y: 300 },
                &[monitor()],
                None,
                EdgeHideInput::default(),
                |_, _| EdgeHideLiveState::Visible(old_hidden_rect),
            ),
            Some(EdgeHideCommand::Collapse { .. })
        ));
    }

    #[test]
    fn failed_monitor_relocation_does_not_block_other_restore_hotzones() {
        let config = EdgeHideConfig {
            enabled: true,
            ..EdgeHideConfig::default()
        };
        let old_hidden_rect = Rect {
            left: -2504,
            top: 120,
            right: -1904,
            bottom: 700,
        };
        let other_hidden_rect = Rect {
            left: -584,
            top: 720,
            right: 16,
            bottom: 1000,
        };
        let mut controller = collapsed_controller_on_removed_left_monitor();
        controller.states.insert(
            WindowHandle(43),
            EdgeHideState::Collapsed {
                edge: Edge::Left,
                restore_rect: Rect {
                    left: 0,
                    top: 720,
                    right: 600,
                    bottom: 1000,
                },
                hidden_rect: other_hidden_rect,
                original_topmost: false,
                was_foreground: false,
            },
        );
        let started_at = Instant::now();
        let relocation = controller
            .tick_with_live_state(
                started_at,
                &config,
                Point { x: 1000, y: 900 },
                &[monitor()],
                None,
                EdgeHideInput::default(),
                |handle, _| {
                    EdgeHideLiveState::Visible(if handle == WindowHandle(42) {
                        old_hidden_rect
                    } else {
                        other_hidden_rect
                    })
                },
            )
            .expect("first window relocation");
        controller.command_failed(relocation, started_at);

        assert_eq!(
            controller.tick_with_live_state(
                started_at + Duration::from_millis(1),
                &config,
                Point { x: 1, y: 800 },
                &[monitor()],
                None,
                EdgeHideInput::default(),
                |handle, _| {
                    EdgeHideLiveState::Visible(if handle == WindowHandle(42) {
                        old_hidden_rect
                    } else {
                        other_hidden_rect
                    })
                },
            ),
            Some(EdgeHideCommand::Restore {
                handle: WindowHandle(43),
                rect: Rect {
                    left: 0,
                    top: 720,
                    right: 600,
                    bottom: 1000,
                },
                topmost: false,
            })
        );
    }

    #[test]
    fn transient_popup_interrupts_the_parent_window_collapse_delay() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.collapse_delay_ms = 100;
        let mut controller = EdgeHideController::new();
        let start = Instant::now();
        let parent = window(Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        });
        let mut popup = window_with_handle(
            WindowHandle(43),
            Rect {
                left: 0,
                top: 700,
                right: 360,
                bottom: 1000,
            },
        );
        popup.transient = true;

        assert_eq!(
            controller.tick(
                start,
                &config,
                Point { x: 20, y: 200 },
                &[monitor()],
                Some(&parent),
            ),
            None
        );
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(50),
                &config,
                Point { x: 20, y: 800 },
                &[monitor()],
                Some(&popup),
            ),
            None
        );
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(200),
                &config,
                Point { x: 20, y: 200 },
                &[monitor()],
                Some(&parent),
            ),
            None
        );
    }

    #[test]
    fn windows_snap_arranged_windows_are_never_edge_hide_candidates() {
        let config = EdgeHideConfig::default();
        let mut snapped = window(Rect {
            left: 0,
            top: 0,
            right: 960,
            bottom: 1040,
        });
        snapped.arranged = true;

        assert!(!is_candidate_window(&snapped, &config));
    }

    #[test]
    fn in_window_context_menu_suspends_collapse_until_dismissed() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.collapse_delay_ms = 100;
        let mut controller = EdgeHideController::new();
        let start = Instant::now();
        let edge_window = window(Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        });

        assert_eq!(
            controller.tick_with_input(
                start,
                &config,
                Point { x: 20, y: 200 },
                &[monitor()],
                Some(&edge_window),
                EdgeHideInput {
                    right_button_pressed: true,
                    ..Default::default()
                },
            ),
            None
        );
        assert_eq!(
            controller.tick_with_input(
                start + Duration::from_secs(5),
                &config,
                Point { x: 20, y: 200 },
                &[monitor()],
                Some(&edge_window),
                EdgeHideInput::default(),
            ),
            None
        );
        assert_eq!(
            controller.tick_with_input(
                start + Duration::from_secs(5) + Duration::from_millis(1),
                &config,
                Point { x: 20, y: 200 },
                &[monitor()],
                Some(&edge_window),
                EdgeHideInput {
                    context_menu_dismissed: true,
                    ..Default::default()
                },
            ),
            None
        );
        assert!(matches!(
            controller.tick_with_input(
                start + Duration::from_secs(5) + Duration::from_millis(102),
                &config,
                Point { x: 20, y: 200 },
                &[monitor()],
                Some(&edge_window),
                EdgeHideInput::default(),
            ),
            Some(EdgeHideCommand::Collapse { .. })
        ));
    }

    #[test]
    fn expanded_window_moved_to_another_edge_collapses_at_the_new_edge() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.edges = vec![Edge::Right, Edge::Bottom];
        config.collapse_delay_ms = 0;
        config.restore_delay_ms = 0;
        let mut controller = EdgeHideController::new();
        let start = Instant::now();
        let right_window = window(Rect {
            left: 1320,
            top: 120,
            right: 1920,
            bottom: 700,
        });

        controller.tick(
            start,
            &config,
            Point { x: 1500, y: 500 },
            &[monitor()],
            Some(&right_window),
        );
        controller.tick(
            start + Duration::from_millis(1),
            &config,
            Point { x: 1500, y: 500 },
            &[monitor()],
            Some(&right_window),
        );
        controller.tick(
            start + Duration::from_millis(2),
            &config,
            Point { x: 1910, y: 200 },
            &[monitor()],
            None,
        );

        let bottom_window = window(Rect {
            left: 600,
            top: 460,
            right: 1200,
            bottom: 1040,
        });
        assert_eq!(
            controller.tick_with_left_button_state(
                start + Duration::from_millis(3),
                &config,
                Point { x: 800, y: 1000 },
                &[monitor()],
                Some(&bottom_window),
                true,
            ),
            None
        );
        assert_eq!(
            controller.tick_with_left_button_state(
                start + Duration::from_millis(4),
                &config,
                Point { x: 800, y: 1000 },
                &[monitor()],
                Some(&bottom_window),
                false,
            ),
            None
        );
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(5),
                &config,
                Point { x: 800, y: 1000 },
                &[monitor()],
                Some(&bottom_window),
            ),
            Some(EdgeHideCommand::Collapse {
                handle: WindowHandle(42),
                rect: Rect {
                    left: 600,
                    top: 1024,
                    right: 1200,
                    bottom: 1604,
                },
            })
        );
    }

    #[test]
    fn foreground_activation_restores_and_only_rearms_after_focus_is_lost() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.keep_expanded_when_foreground = true;
        config.edges = vec![Edge::Right];
        config.collapse_delay_ms = 0;
        config.restore_delay_ms = 50;
        let mut controller = EdgeHideController::new();
        let start = Instant::now();
        let visible = window(Rect {
            left: 1320,
            top: 120,
            right: 1920,
            bottom: 700,
        });
        controller.tick(
            start,
            &config,
            Point { x: 1500, y: 500 },
            &[monitor()],
            Some(&visible),
        );
        let collapse = controller.tick(
            start + Duration::from_millis(1),
            &config,
            Point { x: 1500, y: 500 },
            &[monitor()],
            Some(&visible),
        );
        let Some(EdgeHideCommand::Collapse { rect: hidden, .. }) = collapse else {
            panic!("window should collapse first");
        };

        let other = window_with_handle(
            WindowHandle(99),
            Rect {
                left: 200,
                top: 200,
                right: 800,
                bottom: 700,
            },
        );
        controller.tick(
            start + Duration::from_millis(2),
            &config,
            Point { x: 1000, y: 1000 },
            &[monitor()],
            Some(&other),
        );
        let collapsed_foreground = window(hidden);
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(3),
                &config,
                Point { x: 1000, y: 1060 },
                &[monitor()],
                Some(&collapsed_foreground),
            ),
            Some(EdgeHideCommand::Restore {
                handle: WindowHandle(42),
                rect: visible.rect,
                topmost: false,
            })
        );

        assert_eq!(
            controller.tick(
                start + Duration::from_millis(100),
                &config,
                Point { x: 1000, y: 1060 },
                &[monitor()],
                Some(&visible),
            ),
            None
        );
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(101),
                &config,
                Point { x: 1500, y: 500 },
                &[monitor()],
                Some(&visible),
            ),
            None
        );
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(102),
                &config,
                Point { x: 1000, y: 1000 },
                &[monitor()],
                Some(&visible),
            ),
            None
        );
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(153),
                &config,
                Point { x: 1000, y: 1000 },
                &[monitor()],
                Some(&visible),
            ),
            None
        );
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(154),
                &config,
                Point { x: 1000, y: 1000 },
                &[monitor()],
                None,
            ),
            None
        );
        assert!(matches!(
            controller.tick(
                start + Duration::from_millis(205),
                &config,
                Point { x: 1000, y: 1000 },
                &[monitor()],
                None,
            ),
            Some(EdgeHideCommand::Collapse { rect, .. }) if rect == hidden
        ));
    }

    #[test]
    fn minimized_window_focus_fallback_does_not_restore_a_collapsed_window() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.edges = vec![Edge::Right];
        config.collapse_delay_ms = 0;
        let mut controller = EdgeHideController::new();
        let start = Instant::now();
        let visible = window(Rect {
            left: 1320,
            top: 120,
            right: 1920,
            bottom: 700,
        });

        controller.tick(
            start,
            &config,
            Point { x: 1500, y: 500 },
            &[monitor()],
            Some(&visible),
        );
        let Some(EdgeHideCommand::Collapse { rect: hidden, .. }) = controller.tick(
            start + Duration::from_millis(1),
            &config,
            Point { x: 1500, y: 500 },
            &[monitor()],
            Some(&visible),
        ) else {
            panic!("window should collapse first");
        };

        let other = window_with_handle(
            WindowHandle(99),
            Rect {
                left: 200,
                top: 200,
                right: 800,
                bottom: 700,
            },
        );
        controller.tick(
            start + Duration::from_millis(2),
            &config,
            Point { x: 1000, y: 1000 },
            &[monitor()],
            Some(&other),
        );

        let collapsed_foreground = window(hidden);
        assert_eq!(
            controller.tick_with_input(
                start + Duration::from_millis(3),
                &config,
                Point { x: 1000, y: 1000 },
                &[monitor()],
                Some(&collapsed_foreground),
                EdgeHideInput {
                    suppress_foreground_restore: true,
                    ..Default::default()
                },
            ),
            None
        );
        assert_eq!(
            controller
                .collapsed_strips_with_live_state(&[monitor()], |_, hidden| {
                    EdgeHideLiveState::Visible(hidden)
                })
                .len(),
            1
        );

        assert_eq!(
            controller.tick(
                start + Duration::from_millis(4),
                &config,
                Point { x: 1000, y: 1000 },
                &[monitor()],
                Some(&collapsed_foreground),
            ),
            None
        );
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(5),
                &config,
                Point { x: 1918, y: 200 },
                &[monitor()],
                Some(&collapsed_foreground),
            ),
            Some(EdgeHideCommand::Restore {
                handle: WindowHandle(42),
                rect: visible.rect,
                topmost: false,
            })
        );
    }

    #[test]
    fn restoring_a_collapsed_window_preserves_its_original_topmost_state() {
        let mut config = EdgeHideConfig::default();
        config.enabled = true;
        config.edges = vec![Edge::Right];
        config.collapse_delay_ms = 0;
        let mut controller = EdgeHideController::new();
        let start = Instant::now();
        let mut visible = window(Rect {
            left: 1320,
            top: 120,
            right: 1920,
            bottom: 700,
        });
        visible.topmost = true;

        controller.tick(
            start,
            &config,
            Point { x: 1500, y: 500 },
            &[monitor()],
            Some(&visible),
        );
        assert!(matches!(
            controller.tick(
                start + Duration::from_millis(1),
                &config,
                Point { x: 1500, y: 500 },
                &[monitor()],
                Some(&visible),
            ),
            Some(EdgeHideCommand::Collapse { .. })
        ));
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(2),
                &config,
                Point { x: 1910, y: 200 },
                &[monitor()],
                None,
            ),
            Some(EdgeHideCommand::Restore {
                handle: WindowHandle(42),
                rect: visible.rect,
                topmost: true,
            })
        );
    }

    #[test]
    fn failed_collapse_keeps_cleanup_state_until_restore_succeeds() {
        let config = EdgeHideConfig {
            enabled: true,
            collapse_delay_ms: 0,
            ..EdgeHideConfig::default()
        };
        let mut controller = EdgeHideController::new();
        let visible = window(Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        });
        let start = Instant::now();

        assert_eq!(
            controller.tick(
                start,
                &config,
                Point { x: 300, y: 300 },
                &[monitor()],
                Some(&visible),
            ),
            None
        );
        let command = controller
            .tick(
                start + Duration::from_millis(1),
                &config,
                Point { x: 300, y: 300 },
                &[monitor()],
                Some(&visible),
            )
            .expect("collapse command");
        assert!(controller
            .collapsed_strips_with_live_state(&[monitor()], |_, hidden| {
                EdgeHideLiveState::Visible(hidden)
            })
            .is_empty());

        let failed_at = start + Duration::from_millis(2);
        controller.command_failed(command, failed_at);

        assert!(controller
            .collapsed_strips_with_live_state(&[monitor()], |_, hidden| {
                EdgeHideLiveState::Visible(hidden)
            })
            .is_empty());
        assert!(matches!(
            controller.states.get(&visible.handle),
            Some(EdgeHideState::CleaningUp { .. })
        ));
        assert_eq!(
            controller.tick_with_live_state(
                failed_at + RELOCATION_RETRY_DELAY - Duration::from_millis(1),
                &config,
                Point { x: 300, y: 300 },
                &[monitor()],
                None,
                EdgeHideInput::default(),
                |_, _| EdgeHideLiveState::Visible(visible.rect),
            ),
            None
        );
        let cleanup = controller
            .tick_with_live_state(
                failed_at + RELOCATION_RETRY_DELAY,
                &config,
                Point { x: 300, y: 300 },
                &[monitor()],
                None,
                EdgeHideInput::default(),
                |_, _| EdgeHideLiveState::Visible(visible.rect),
            )
            .expect("cleanup restore should retry");
        assert_eq!(
            cleanup,
            EdgeHideCommand::Restore {
                handle: visible.handle,
                rect: visible.rect,
                topmost: false,
            }
        );

        controller.command_succeeded(
            cleanup,
            EdgeHideLiveState::Visible(visible.rect),
            failed_at + RELOCATION_RETRY_DELAY,
        );

        assert!(!controller.states.contains_key(&visible.handle));
    }

    #[test]
    fn successful_collapse_is_cleaned_up_when_live_geometry_did_not_move() {
        let config = EdgeHideConfig {
            enabled: true,
            collapse_delay_ms: 0,
            ..EdgeHideConfig::default()
        };
        let mut controller = EdgeHideController::new();
        let visible = window(Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        });
        let start = Instant::now();
        controller.tick(
            start,
            &config,
            Point { x: 300, y: 300 },
            &[monitor()],
            Some(&visible),
        );
        let command = controller
            .tick(
                start + Duration::from_millis(1),
                &config,
                Point { x: 300, y: 300 },
                &[monitor()],
                Some(&visible),
            )
            .expect("collapse command");

        let cleanup = controller
            .command_succeeded(
                command,
                EdgeHideLiveState::Visible(visible.rect),
                start + Duration::from_millis(1),
            )
            .expect("mismatched geometry should be restored");
        assert_eq!(
            cleanup,
            EdgeHideCommand::Restore {
                handle: visible.handle,
                rect: visible.rect,
                topmost: false,
            }
        );
        assert!(matches!(
            controller.states.get(&visible.handle),
            Some(EdgeHideState::CleaningUp { .. })
        ));
        assert!(controller
            .collapsed_strips_with_live_state(&[monitor()], |_, hidden| {
                EdgeHideLiveState::Visible(hidden)
            })
            .is_empty());

        let failed_at = start + Duration::from_millis(2);
        controller.command_failed(cleanup, failed_at);
        let retry = controller
            .tick_with_live_state(
                failed_at + RELOCATION_RETRY_DELAY,
                &config,
                Point { x: 300, y: 300 },
                &[monitor()],
                None,
                EdgeHideInput::default(),
                |_, _| EdgeHideLiveState::Visible(visible.rect),
            )
            .expect("failed cleanup should retry");
        assert_eq!(retry, cleanup);
        controller.command_succeeded(
            retry,
            EdgeHideLiveState::Visible(visible.rect),
            failed_at + RELOCATION_RETRY_DELAY,
        );

        assert!(!controller.states.contains_key(&visible.handle));
    }

    #[test]
    fn unavailable_collapse_never_exposes_hint_and_cleans_up_after_query_recovers() {
        let config = EdgeHideConfig {
            enabled: true,
            collapse_delay_ms: 0,
            ..EdgeHideConfig::default()
        };
        let mut controller = EdgeHideController::new();
        let visible = window(Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        });
        let start = Instant::now();
        controller.tick(
            start,
            &config,
            Point { x: 300, y: 300 },
            &[monitor()],
            Some(&visible),
        );
        let command = controller
            .tick(
                start + Duration::from_millis(1),
                &config,
                Point { x: 300, y: 300 },
                &[monitor()],
                Some(&visible),
            )
            .expect("collapse command");

        assert_eq!(
            controller.command_succeeded(
                command,
                EdgeHideLiveState::Unavailable,
                start + Duration::from_millis(1),
            ),
            None
        );
        assert!(matches!(
            controller.states.get(&visible.handle),
            Some(EdgeHideState::Collapsing { .. })
        ));
        assert!(controller
            .collapsed_strips_with_live_state(&[monitor()], |_, hidden| {
                EdgeHideLiveState::Visible(hidden)
            })
            .is_empty());

        let cleanup = controller
            .tick_with_live_state(
                start + Duration::from_millis(2),
                &config,
                Point { x: 300, y: 300 },
                &[monitor()],
                None,
                EdgeHideInput::default(),
                |_, _| EdgeHideLiveState::Visible(visible.rect),
            )
            .expect("recovered query should clean up the mismatched window");
        assert_eq!(
            cleanup,
            EdgeHideCommand::Restore {
                handle: visible.handle,
                rect: visible.rect,
                topmost: false,
            }
        );
        assert!(matches!(
            controller.states.get(&visible.handle),
            Some(EdgeHideState::CleaningUp { .. })
        ));
        assert!(controller
            .collapsed_strips_with_live_state(&[monitor()], |_, hidden| {
                EdgeHideLiveState::Visible(hidden)
            })
            .is_empty());

        controller.command_succeeded(
            cleanup,
            EdgeHideLiveState::Visible(visible.rect),
            start + Duration::from_millis(2),
        );

        assert!(!controller.states.contains_key(&visible.handle));
    }

    #[test]
    fn failed_restore_returns_to_the_collapsed_state() {
        let config = EdgeHideConfig {
            enabled: true,
            collapse_delay_ms: 0,
            ..EdgeHideConfig::default()
        };
        let mut controller = EdgeHideController::new();
        let visible = window(Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        });
        let start = Instant::now();
        controller.tick(
            start,
            &config,
            Point { x: 300, y: 300 },
            &[monitor()],
            Some(&visible),
        );
        controller.tick(
            start + Duration::from_millis(1),
            &config,
            Point { x: 300, y: 300 },
            &[monitor()],
            Some(&visible),
        );
        let command = controller
            .tick(
                start + Duration::from_millis(2),
                &config,
                Point { x: 1, y: 300 },
                &[monitor()],
                None,
            )
            .expect("restore command");

        let failed_at = start + Duration::from_millis(3);
        controller.command_failed(command, failed_at);

        assert!(matches!(
            controller.states.get(&visible.handle),
            Some(EdgeHideState::Expanding { .. })
        ));
        assert_eq!(
            controller
                .collapsed_strips_with_live_state(&[monitor()], |_, hidden| {
                    EdgeHideLiveState::Visible(hidden)
                })
                .len(),
            0
        );
        controller.tick_with_live_state(
            failed_at + RELOCATION_RETRY_DELAY,
            &config,
            Point { x: 500, y: 500 },
            &[monitor()],
            None,
            EdgeHideInput::default(),
            |_, _| {
                EdgeHideLiveState::Visible(Rect {
                    left: -584,
                    top: 120,
                    right: 16,
                    bottom: 700,
                })
            },
        );
        assert_eq!(
            controller
                .collapsed_strips_with_live_state(&[monitor()], |_, hidden| {
                    EdgeHideLiveState::Visible(hidden)
                })
                .len(),
            1
        );
    }

    #[test]
    fn restore_success_requires_live_geometry_before_expanding() {
        let config = EdgeHideConfig {
            enabled: true,
            ..EdgeHideConfig::default()
        };
        let visible_rect = Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        };
        let hidden_rect = Rect {
            left: -584,
            top: 120,
            right: 16,
            bottom: 700,
        };
        let mut controller = EdgeHideController::new();
        controller.states.insert(
            WindowHandle(42),
            EdgeHideState::Collapsed {
                edge: Edge::Left,
                restore_rect: visible_rect,
                hidden_rect,
                original_topmost: false,
                was_foreground: false,
            },
        );
        let start = Instant::now();
        let command = controller
            .tick_with_live_state(
                start,
                &config,
                Point { x: 1, y: 300 },
                &[monitor()],
                None,
                EdgeHideInput::default(),
                |_, _| EdgeHideLiveState::Visible(hidden_rect),
            )
            .expect("restore command");
        assert_eq!(
            command,
            EdgeHideCommand::Restore {
                handle: WindowHandle(42),
                rect: visible_rect,
                topmost: false,
            }
        );
        assert!(matches!(
            controller.states.get(&WindowHandle(42)),
            Some(EdgeHideState::Expanding { .. })
        ));

        controller.command_succeeded(command, EdgeHideLiveState::Visible(hidden_rect), start);
        assert!(matches!(
            controller.states.get(&WindowHandle(42)),
            Some(EdgeHideState::Collapsed { .. })
        ));
        assert_eq!(
            controller
                .collapsed_strips_with_live_state(&[monitor()], |_, _| {
                    EdgeHideLiveState::Visible(hidden_rect)
                })
                .len(),
            1
        );

        let command = controller
            .tick_with_live_state(
                start + Duration::from_millis(1),
                &config,
                Point { x: 1, y: 300 },
                &[monitor()],
                None,
                EdgeHideInput::default(),
                |_, _| EdgeHideLiveState::Visible(hidden_rect),
            )
            .expect("second restore command");
        controller.command_succeeded(command, EdgeHideLiveState::Unavailable, start);
        assert!(matches!(
            controller.states.get(&WindowHandle(42)),
            Some(EdgeHideState::Expanding { .. })
        ));
        assert!(controller
            .collapsed_strips_with_live_state(&[monitor()], |_, _| {
                EdgeHideLiveState::Visible(hidden_rect)
            })
            .is_empty());

        controller.tick_with_live_state(
            start + RELOCATION_RETRY_DELAY,
            &config,
            Point { x: 500, y: 500 },
            &[monitor()],
            None,
            EdgeHideInput::default(),
            |_, _| EdgeHideLiveState::Visible(visible_rect),
        );
        assert!(matches!(
            controller.states.get(&WindowHandle(42)),
            Some(EdgeHideState::Expanded { .. })
        ));
    }

    #[test]
    fn failed_batch_restore_keeps_state_for_a_later_retry() {
        let mut controller = EdgeHideController::new();
        let restore_rect = Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        };
        controller.states.insert(
            WindowHandle(42),
            EdgeHideState::Collapsed {
                edge: Edge::Left,
                restore_rect,
                hidden_rect: Rect {
                    left: -584,
                    top: 120,
                    right: 16,
                    bottom: 700,
                },
                original_topmost: true,
                was_foreground: false,
            },
        );

        controller.prepare_restore_all(&[monitor()], 16);
        let command = controller.restore_if_needed().expect("batch restore");
        assert_eq!(
            command,
            EdgeHideCommand::Restore {
                handle: WindowHandle(42),
                rect: restore_rect,
                topmost: true,
            }
        );
        assert!(controller.states.is_empty());

        let failed_at = Instant::now();
        controller.command_failed(command, failed_at);
        assert!(matches!(
            controller.states.get(&WindowHandle(42)),
            Some(EdgeHideState::CleaningUp { .. })
        ));
        let retry = controller.restore_if_needed().expect("batch restore retry");
        assert_eq!(retry, command);
        controller.command_succeeded(
            retry,
            EdgeHideLiveState::Visible(restore_rect),
            failed_at + RELOCATION_RETRY_DELAY,
        );
        assert!(controller.states.is_empty());
    }

    #[test]
    fn invalid_window_handles_are_pruned_with_their_hints() {
        let mut controller = EdgeHideController::new();
        controller.states.insert(
            WindowHandle(42),
            EdgeHideState::Collapsed {
                edge: Edge::Left,
                restore_rect: Rect {
                    left: 0,
                    top: 120,
                    right: 600,
                    bottom: 700,
                },
                hidden_rect: Rect {
                    left: -584,
                    top: 120,
                    right: 16,
                    bottom: 700,
                },
                original_topmost: false,
                was_foreground: false,
            },
        );

        controller.prune_invalid_windows(|_| false);

        assert!(controller.states.is_empty());
        assert!(controller
            .collapsed_strips_with_live_state(&[monitor()], |_, hidden| {
                EdgeHideLiveState::Visible(hidden)
            })
            .is_empty());
    }

    #[test]
    fn disabled_restore_reclamps_collapsed_window_to_current_work_area() {
        let mut controller = EdgeHideController::new();
        controller.states.insert(
            WindowHandle(42),
            EdgeHideState::Collapsed {
                edge: Edge::Left,
                restore_rect: Rect {
                    left: -1920,
                    top: 120,
                    right: -1320,
                    bottom: 700,
                },
                hidden_rect: Rect {
                    left: -2504,
                    top: 120,
                    right: -1904,
                    bottom: 700,
                },
                original_topmost: false,
                was_foreground: false,
            },
        );

        controller.prepare_restore_all(&[monitor()], 16);

        assert_eq!(
            controller.restore_if_needed(),
            Some(EdgeHideCommand::Restore {
                handle: WindowHandle(42),
                rect: Rect {
                    left: 0,
                    top: 120,
                    right: 600,
                    bottom: 700,
                },
                topmost: false,
            })
        );
    }

    #[test]
    fn expanded_window_does_not_recollapse_when_same_app_overlay_is_foreground() {
        let config = EdgeHideConfig {
            enabled: true,
            keep_expanded_when_foreground: false,
            collapse_delay_ms: 0,
            restore_delay_ms: 10,
            ..EdgeHideConfig::default()
        };
        let mut controller = EdgeHideController::new();
        let visible = window(Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        });
        let start = Instant::now();

        controller.tick(
            start,
            &config,
            Point { x: 900, y: 500 },
            &[monitor()],
            Some(&visible),
        );
        let collapse = controller.tick(
            start + Duration::from_millis(1),
            &config,
            Point { x: 900, y: 500 },
            &[monitor()],
            Some(&visible),
        );
        let Some(EdgeHideCommand::Collapse { rect: hidden, .. }) = collapse else {
            panic!("window should collapse first");
        };
        controller.command_succeeded(
            collapse.expect("collapse command was checked above"),
            EdgeHideLiveState::Visible(hidden),
            start + Duration::from_millis(1),
        );

        let restore = controller.tick(
            start + Duration::from_millis(2),
            &config,
            Point { x: 2, y: 200 },
            &[monitor()],
            None,
        );
        let Some(EdgeHideCommand::Restore { rect, .. }) = restore else {
            panic!("window should restore from the exposed strip");
        };
        assert_eq!(rect, visible.rect);
        controller.command_succeeded(
            restore.expect("restore command was checked above"),
            EdgeHideLiveState::Visible(visible.rect),
            start + Duration::from_millis(2),
        );

        let mut screenshot_overlay = window_with_handle(
            WindowHandle(99),
            Rect {
                left: 700,
                top: 100,
                right: 1200,
                bottom: 900,
            },
        );
        screenshot_overlay.process_name = visible.process_name.clone();
        screenshot_overlay.transient = true;
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(3),
                &config,
                Point { x: 1200, y: 900 },
                &[monitor()],
                Some(&screenshot_overlay),
            ),
            None
        );
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(20),
                &config,
                Point { x: 1200, y: 900 },
                &[monitor()],
                Some(&screenshot_overlay),
            ),
            None
        );
        assert!(matches!(
            controller.states.get(&visible.handle),
            Some(EdgeHideState::Expanded {
                leave_since: None,
                ..
            })
        ));
    }

    #[test]
    fn foreground_expanded_window_does_not_recollapse_while_in_use() {
        let config = EdgeHideConfig {
            enabled: true,
            keep_expanded_when_foreground: true,
            collapse_delay_ms: 0,
            restore_delay_ms: 10,
            ..EdgeHideConfig::default()
        };
        let mut controller = EdgeHideController::new();
        let visible = window(Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        });
        let start = Instant::now();
        controller.tick(
            start,
            &config,
            Point { x: 300, y: 300 },
            &[monitor()],
            Some(&visible),
        );
        controller.tick(
            start + Duration::from_millis(1),
            &config,
            Point { x: 300, y: 300 },
            &[monitor()],
            Some(&visible),
        );
        controller.tick(
            start + Duration::from_millis(2),
            &config,
            Point { x: 1, y: 300 },
            &[monitor()],
            None,
        );

        assert_eq!(
            controller.tick(
                start + Duration::from_millis(30),
                &config,
                Point { x: 1200, y: 900 },
                &[monitor()],
                Some(&visible),
            ),
            None
        );
        assert!(matches!(
            controller.states.get(&visible.handle),
            Some(EdgeHideState::Expanded {
                leave_since: None,
                ..
            })
        ));
    }

    #[test]
    fn expanded_window_stays_open_while_cursor_is_inside_it() {
        let config = EdgeHideConfig {
            enabled: true,
            keep_expanded_when_foreground: false,
            collapse_delay_ms: 0,
            restore_delay_ms: 10,
            ..EdgeHideConfig::default()
        };
        let mut controller = EdgeHideController::new();
        let visible = window(Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        });
        let start = Instant::now();
        controller.tick(
            start,
            &config,
            Point { x: 300, y: 300 },
            &[monitor()],
            Some(&visible),
        );
        let Some(collapse) = controller.tick(
            start + Duration::from_millis(1),
            &config,
            Point { x: 300, y: 300 },
            &[monitor()],
            Some(&visible),
        ) else {
            panic!("window should collapse first");
        };
        let hidden = match collapse {
            EdgeHideCommand::Collapse { rect, .. } => rect,
            _ => unreachable!(),
        };
        assert!(matches!(
            controller.tick(
                start + Duration::from_millis(2),
                &config,
                Point { x: 1, y: 300 },
                &[monitor()],
                None,
            ),
            Some(EdgeHideCommand::Restore { .. })
        ));

        assert_eq!(
            controller.tick(
                start + Duration::from_millis(3),
                &config,
                Point { x: 300, y: 300 },
                &[monitor()],
                Some(&visible),
            ),
            None
        );
        assert!(matches!(
            controller.states.get(&visible.handle),
            Some(EdgeHideState::Expanded {
                pointer_entered: true,
                leave_since: None,
                ..
            })
        ));

        assert_eq!(
            controller.tick(
                start + Duration::from_millis(4),
                &config,
                Point { x: 1200, y: 900 },
                &[monitor()],
                Some(&visible),
            ),
            None
        );
        assert!(matches!(
            controller.tick(
                start + Duration::from_millis(14),
                &config,
                Point { x: 1200, y: 900 },
                &[monitor()],
                Some(&visible),
            ),
            Some(EdgeHideCommand::Collapse { rect, .. }) if rect == hidden
        ));
    }

    #[test]
    fn foreground_expanded_window_recollapses_when_hold_is_disabled() {
        let config = EdgeHideConfig {
            enabled: true,
            keep_expanded_when_foreground: false,
            collapse_delay_ms: 0,
            restore_delay_ms: 10,
            ..EdgeHideConfig::default()
        };
        let mut controller = EdgeHideController::new();
        let visible = window(Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        });
        let start = Instant::now();
        controller.tick(
            start,
            &config,
            Point { x: 300, y: 300 },
            &[monitor()],
            Some(&visible),
        );
        let Some(EdgeHideCommand::Collapse { rect: hidden, .. }) = controller.tick(
            start + Duration::from_millis(1),
            &config,
            Point { x: 300, y: 300 },
            &[monitor()],
            Some(&visible),
        ) else {
            panic!("window should collapse first");
        };
        assert!(matches!(
            controller.tick(
                start + Duration::from_millis(2),
                &config,
                Point { x: 1, y: 300 },
                &[monitor()],
                None,
            ),
            Some(EdgeHideCommand::Restore { .. })
        ));

        assert_eq!(
            controller.tick(
                start + Duration::from_millis(3),
                &config,
                Point { x: 1200, y: 900 },
                &[monitor()],
                Some(&visible),
            ),
            None
        );
        assert_eq!(
            controller.tick(
                start + Duration::from_millis(14),
                &config,
                Point { x: 1200, y: 900 },
                &[monitor()],
                Some(&visible),
            ),
            Some(EdgeHideCommand::Collapse {
                handle: visible.handle,
                rect: hidden,
            })
        );
    }

    #[test]
    fn expanded_window_adopts_an_explicit_topmost_change() {
        let config = EdgeHideConfig {
            enabled: true,
            ..EdgeHideConfig::default()
        };
        let mut controller = EdgeHideController::new();
        let mut visible = window(Rect {
            left: 200,
            top: 120,
            right: 800,
            bottom: 700,
        });
        visible.topmost = true;
        controller.states.insert(
            visible.handle,
            EdgeHideState::Expanded {
                edge: Edge::Left,
                restore_rect: visible.rect,
                hidden_rect: Rect {
                    left: -584,
                    top: 120,
                    right: 16,
                    bottom: 700,
                },
                original_topmost: false,
                pointer_entered: true,
                leave_since: None,
            },
        );

        assert_eq!(
            controller.tick(
                Instant::now(),
                &config,
                Point { x: 400, y: 300 },
                &[monitor()],
                Some(&visible),
            ),
            None
        );
        assert_eq!(
            controller.restore_if_needed(),
            Some(EdgeHideCommand::Restore {
                handle: visible.handle,
                rect: visible.rect,
                topmost: true,
            })
        );
    }

    #[test]
    fn collapsed_windows_report_only_the_collapsed_state() {
        let mut controller = collapsed_controller_on_left_monitor();
        controller.states.insert(
            WindowHandle(7),
            EdgeHideState::Expanded {
                edge: Edge::Right,
                restore_rect: Rect {
                    left: 900,
                    top: 100,
                    right: 1500,
                    bottom: 700,
                },
                hidden_rect: Rect {
                    left: 1500,
                    top: 100,
                    right: 2100,
                    bottom: 700,
                },
                original_topmost: false,
                pointer_entered: false,
                leave_since: None,
            },
        );

        assert_eq!(
            controller.collapsed_windows(),
            vec![CollapsedWindow {
                original_topmost: false,
                handle: WindowHandle(42),
                edge: Edge::Left,
                restore_rect: Rect {
                    left: 0,
                    top: 120,
                    right: 600,
                    bottom: 700,
                },
                hidden_rect: Rect {
                    left: -592,
                    top: 120,
                    right: 8,
                    bottom: 700,
                },
            }]
        );
    }

    #[test]
    fn layout_recollapse_preserves_original_topmost_across_existing_states() {
        let config = EdgeHideConfig {
            enabled: true,
            ..EdgeHideConfig::default()
        };
        let now = Instant::now();
        let monitors = [monitor()];
        let restore_rect = Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        };
        let hidden_rect = hidden_rect_for(
            restore_rect,
            monitors[0].work_area,
            Edge::Left,
            config.strip_size,
        );
        // Layout restoration observes the temporary topmost bit applied by edge
        // hiding. It must not replace the controller's original window state.
        for original_topmost in [false, true] {
            let states = [
                EdgeHideState::Pending {
                    edge: Edge::Left,
                    observed_rect: restore_rect,
                    restore_rect,
                    original_topmost,
                    since: now,
                },
                EdgeHideState::Collapsing {
                    edge: Edge::Left,
                    restore_rect,
                    hidden_rect,
                    original_topmost,
                    was_foreground: false,
                },
                EdgeHideState::Collapsed {
                    edge: Edge::Left,
                    restore_rect,
                    hidden_rect,
                    original_topmost,
                    was_foreground: false,
                },
                EdgeHideState::Expanding {
                    edge: Edge::Left,
                    restore_rect,
                    hidden_rect,
                    original_topmost,
                    pointer_entered: false,
                },
                EdgeHideState::Expanded {
                    edge: Edge::Left,
                    restore_rect,
                    hidden_rect,
                    original_topmost,
                    pointer_entered: false,
                    leave_since: None,
                },
                EdgeHideState::Relocating {
                    edge: Edge::Left,
                    restore_rect,
                    hidden_rect,
                    previous_restore_rect: restore_rect,
                    previous_hidden_rect: hidden_rect,
                    original_topmost,
                    was_foreground: false,
                },
                EdgeHideState::CleaningUp {
                    rect: restore_rect,
                    original_topmost,
                },
            ];
            for previous in states {
                let context = format!("{previous:?}");
                let mut controller = EdgeHideController::new();
                let mut live = window(restore_rect);
                live.topmost = true;
                let mut preparing = EdgeHideController::new();
                preparing.states.insert(live.handle, previous.clone());
                let cleanup = preparing.prepare_layout_restore(live.handle).unwrap();
                assert_eq!(
                    cleanup,
                    EdgeHideCommand::Restore {
                        handle: live.handle,
                        rect: restore_rect,
                        topmost: original_topmost,
                    },
                    "prepare must preserve ownership for {context}"
                );
                assert_eq!(
                    preparing.original_topmost(live.handle),
                    Some(original_topmost)
                );
                preparing.command_succeeded(cleanup, EdgeHideLiveState::Visible(restore_rect), now);
                assert_eq!(preparing.original_topmost(live.handle), None);
                controller.states.insert(live.handle, previous);
                let collapse = controller
                    .collapse_now(
                        now,
                        &config,
                        &monitors,
                        &live,
                        Edge::Left,
                        restore_rect,
                        hidden_rect,
                    )
                    .expect("a valid layout restore can replace an existing edge-hide lifecycle");
                controller.command_succeeded(
                    collapse,
                    EdgeHideLiveState::Visible(hidden_rect),
                    now,
                );
                assert_eq!(
                    controller.restore_if_needed(),
                    Some(EdgeHideCommand::Restore {
                        handle: live.handle,
                        rect: restore_rect,
                        topmost: original_topmost,
                    }),
                    "layout restore must preserve original topmost for {context}"
                );
            }
        }
    }

    #[test]
    fn layout_prepare_preserves_cleanup_ownership_until_verified_success() {
        let mut controller = collapsed_controller_on_left_monitor();
        let handle = WindowHandle(42);
        let now = Instant::now();
        let cleanup = controller.prepare_layout_restore(handle).unwrap();
        let EdgeHideCommand::Restore { rect, topmost, .. } = cleanup else {
            panic!("expected cleanup");
        };
        assert!(!topmost);
        assert!(controller.collapsed_windows().is_empty());
        assert_eq!(controller.original_topmost(handle), Some(false));
        controller.command_failed(cleanup, now);
        assert_eq!(controller.original_topmost(handle), Some(false));
        let config = EdgeHideConfig {
            enabled: true,
            ..EdgeHideConfig::default()
        };
        let retry = controller.tick_with_live_state(
            now + RELOCATION_RETRY_DELAY,
            &config,
            Point { x: 900, y: 900 },
            &[monitor()],
            None,
            EdgeHideInput::default(),
            |_, _| {
                EdgeHideLiveState::Visible(Rect {
                    left: -592,
                    top: 120,
                    right: 8,
                    bottom: 700,
                })
            },
        );
        assert_eq!(retry, Some(cleanup));
        // A platform success without the requested geometry must retain ownership.
        controller.command_succeeded(
            cleanup,
            EdgeHideLiveState::Visible(Rect {
                left: -592,
                top: 120,
                right: 8,
                bottom: 700,
            }),
            now,
        );
        assert_eq!(controller.original_topmost(handle), Some(false));
        controller.command_succeeded(cleanup, EdgeHideLiveState::Visible(rect), now);
        assert_eq!(controller.original_topmost(handle), None);
        assert!(!controller.has_restore_work());
    }

    #[test]
    fn layout_prepare_isolates_target_from_other_queued_windows() {
        let mut controller = collapsed_controller_on_left_monitor();
        let target = WindowHandle(42);
        let other = WindowHandle(43);
        let other_rect = Rect {
            left: 1320,
            top: 100,
            right: 1920,
            bottom: 700,
        };
        let other_cleanup = EdgeHideCommand::Restore {
            handle: other,
            rect: other_rect,
            topmost: true,
        };
        let state = controller.states.get(&target).unwrap().clone();
        controller.states.insert(other, state);
        controller.queue_restore_all();
        controller.restore_queue.retain(|command| matches!(command, EdgeHideCommand::Restore { handle, .. } if *handle == target));
        controller.restore_queue.push_back(other_cleanup);
        let duplicate = *controller.restore_queue.front().unwrap();
        controller.restore_queue.push_back(duplicate);
        assert_eq!(controller.restore_work_count(), 2);
        controller.context_menu_guard = Some(other);
        let cleanup = controller.prepare_layout_restore(target).unwrap();
        assert_eq!(controller.restore_work_count(), 2);
        assert_eq!(controller.original_topmost(target), Some(false));
        assert_eq!(controller.original_topmost(other), Some(true));
        assert_eq!(controller.context_menu_guard, Some(other));
        assert_eq!(
            controller.restore_queue.iter().copied().collect::<Vec<_>>(),
            vec![other_cleanup]
        );
        let EdgeHideCommand::Restore { rect, .. } = cleanup else {
            panic!("expected cleanup");
        };
        controller.command_succeeded(cleanup, EdgeHideLiveState::Visible(rect), Instant::now());
        assert_eq!(controller.restore_if_needed(), Some(other_cleanup));
        assert_eq!(controller.restore_if_needed(), None);
    }

    #[test]
    fn collapse_now_reissues_the_recorded_collapse_after_a_restore() {
        let config = EdgeHideConfig {
            enabled: true,
            ..EdgeHideConfig::default()
        };
        let monitors = [monitor()];
        let now = Instant::now();
        let restore_rect = Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        };
        let hidden_rect = Rect {
            left: -584,
            top: 120,
            right: 16,
            bottom: 700,
        };
        let live = window(restore_rect);
        let mut controller = EdgeHideController::new();

        let command = controller
            .collapse_now(
                now,
                &config,
                &monitors,
                &live,
                Edge::Left,
                restore_rect,
                hidden_rect,
            )
            .expect("a restored window on an enabled edge must collapse again");
        assert_eq!(
            command,
            EdgeHideCommand::Collapse {
                handle: live.handle,
                rect: hidden_rect,
            }
        );
        // The pending collapse is not reported as collapsed until the move
        // actually lands on the hidden rectangle.
        assert!(controller.collapsed_windows().is_empty());
        assert_eq!(
            controller.command_succeeded(command, EdgeHideLiveState::Visible(hidden_rect), now),
            None
        );
        assert_eq!(
            controller.collapsed_windows(),
            vec![CollapsedWindow {
                original_topmost: false,
                handle: live.handle,
                edge: Edge::Left,
                restore_rect,
                hidden_rect,
            }]
        );
    }

    #[test]
    fn collapse_now_rejects_stale_or_unsupported_layouts() {
        let monitors = [monitor()];
        let now = Instant::now();
        let restore_rect = Rect {
            left: 0,
            top: 120,
            right: 600,
            bottom: 700,
        };
        let hidden_rect = Rect {
            left: -584,
            top: 120,
            right: 16,
            bottom: 700,
        };
        let mut controller = EdgeHideController::new();
        let enabled = EdgeHideConfig {
            enabled: true,
            ..EdgeHideConfig::default()
        };

        // The restore did not actually land on the recorded rectangle.
        let mut moved = window(restore_rect);
        moved.rect.left = 240;
        assert_eq!(
            controller.collapse_now(
                now,
                &enabled,
                &monitors,
                &moved,
                Edge::Left,
                restore_rect,
                hidden_rect,
            ),
            None
        );

        // The recorded edge is no longer part of the monitor profile.
        let right_only = EdgeHideConfig {
            enabled: true,
            edges: vec![Edge::Right],
            ..EdgeHideConfig::default()
        };
        assert_eq!(
            controller.collapse_now(
                now,
                &right_only,
                &monitors,
                &window(restore_rect),
                Edge::Left,
                restore_rect,
                hidden_rect,
            ),
            None
        );

        // Edge hiding itself is off: a restored snapshot must stay expanded.
        let disabled = EdgeHideConfig {
            enabled: false,
            ..EdgeHideConfig::default()
        };
        assert_eq!(
            controller.collapse_now(
                now,
                &disabled,
                &monitors,
                &window(restore_rect),
                Edge::Left,
                restore_rect,
                hidden_rect,
            ),
            None
        );

        // The window stopped being an edge-hide candidate.
        let mut maximized = window(restore_rect);
        maximized.maximized = true;
        assert_eq!(
            controller.collapse_now(
                now,
                &enabled,
                &monitors,
                &maximized,
                Edge::Left,
                restore_rect,
                hidden_rect,
            ),
            None
        );

        // The recorded hidden rectangle is inconsistent with the restore rect.
        let stretched = Rect {
            left: -684,
            top: 120,
            right: 16,
            bottom: 700,
        };
        assert_eq!(
            controller.collapse_now(
                now,
                &enabled,
                &monitors,
                &window(restore_rect),
                Edge::Left,
                restore_rect,
                stretched,
            ),
            None
        );

        // The edge is covered by an adjacent monitor, so it never collapses.
        let stacked = [
            monitor(),
            Monitor {
                bounds: Rect {
                    left: 0,
                    top: -1080,
                    right: 1920,
                    bottom: 0,
                },
                work_area: Rect {
                    left: 0,
                    top: -1040,
                    right: 1920,
                    bottom: 0,
                },
                primary: false,
                device_id: [0; 128],
            },
        ];
        let top_restore = Rect {
            left: 300,
            top: 0,
            right: 900,
            bottom: 580,
        };
        let top_hidden = Rect {
            left: 300,
            top: -564,
            right: 900,
            bottom: 16,
        };
        assert_eq!(
            controller.collapse_now(
                now,
                &enabled,
                &stacked,
                &window(top_restore),
                Edge::Top,
                top_restore,
                top_hidden,
            ),
            None
        );
        assert!(controller.collapsed_windows().is_empty());
    }
}
