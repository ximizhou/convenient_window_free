use crate::core::floating_stash;
use crate::platform::{Point, Rect, WindowHandle};
use anyhow::{Context, Result};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, COLORREF, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC, GetMonitorInfoW,
    MonitorFromPoint, ReleaseDC, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBRUSH, HDC, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::Shell::ExtractIconExW;
use windows::Win32::UI::WindowsAndMessaging::*;

const CONTROL_CLASS: PCWSTR = w!("ConvenientWindowFloatingStashControl");
const ICON_CLASS: PCWSTR = w!("ConvenientWindowFloatingStashIcon");
const COMMAND_MESSAGE: u32 = WM_APP + 41;
const CREATED_TIMEOUT: Duration = Duration::from_secs(2);
const INSET: i32 = 12;
const GAP: i32 = 7;
const DRAG_DISTANCE: i32 = 4;
const WM_MOUSELEAVE_MESSAGE: u32 = 0x02a3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Key {
    pub target: WindowHandle,
    pub generation: usize,
}

#[derive(Clone, Copy)]
pub(super) enum Event {
    Activate(Key),
    Restore(Key),
    Dragged(Key),
    RestoreAll,
}

enum Command {
    Create {
        key: Key,
        hit: IconHit,
        anchor: Rect,
        size: i32,
        title: String,
        reply: mpsc::Sender<Result<WindowHandle>>,
    },
    Show(WindowHandle, bool),
    Follow(WindowHandle, Rect, Rect),
    Remove(WindowHandle),
    Relayout(i32),
    Opacity(u8, u8),
    Stop,
}

#[derive(Default)]
struct UiState {
    opacity: Option<(u8, u8)>,
    commands: Arc<Mutex<Vec<Command>>>,
    events: Option<mpsc::Sender<Event>>,
    icons: HashMap<isize, Icon>,
}

// The hover poller and the icon's mouse handler share the same painted shape.
#[derive(Clone, Default)]
pub(super) struct IconHit(Arc<Mutex<HitRegion>>);

#[derive(Default)]
struct HitRegion {
    whole_tile: bool,
    artwork: Vec<bool>,
}

impl IconHit {
    pub fn set_center_only(&self, enabled: bool) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).whole_tile = !enabled;
    }

    fn replace_artwork(&self, artwork: Vec<bool>) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).artwork = artwork;
    }

    pub fn opens(&self, point: Point, size: i32) -> bool {
        if !(0..size).contains(&point.x) || !(0..size).contains(&point.y) || close_hit(point, size)
        {
            return false;
        }
        let region = self.0.lock().unwrap_or_else(|e| e.into_inner());
        region.whole_tile
            || (region.artwork.len() == (size * size) as usize
                && region.artwork[(point.y * size + point.x) as usize])
    }
}

struct Icon {
    key: Key,
    hit: IconHit,
    image: AppIcon,
    rect: Rect,
    size_dip: i32,
    dpi: u32,
    dock: Option<Edge>,
    revealed: bool,
    close_pressed: bool,
    drag: Option<Drag>,
}

#[derive(Clone, Copy)]
struct Drag {
    start: Point,
    origin: Point,
    can_open: bool,
    active: bool,
}

thread_local! {
    static UI: RefCell<UiState> = RefCell::new(UiState::default());
}

pub(super) struct IconUi {
    control: WindowHandle,
    commands: Arc<Mutex<Vec<Command>>>,
    events: mpsc::Receiver<Event>,
}

impl IconUi {
    pub fn start() -> Result<Self> {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let worker_commands = Arc::clone(&commands);
        let (ready, startup) = mpsc::channel();
        let (event_tx, events) = mpsc::channel();
        #[cfg(test)]
        let desktop = super::native_test_windows::current_desktop();
        std::thread::Builder::new()
            .name("floating-stash-ui".into())
            .spawn(move || {
                #[cfg(test)]
                super::native_test_windows::attach_desktop(desktop);
                run_ui(ready, worker_commands, event_tx);
            })?;
        let control = startup
            .recv_timeout(CREATED_TIMEOUT)
            .context("floating icon UI did not start")??;
        Ok(Self {
            control,
            commands,
            events,
        })
    }

    fn send(&self, command: Command) -> Result<()> {
        let mut commands = self.commands.lock().unwrap_or_else(|e| e.into_inner());
        commands.push(command);
        if let Err(error) =
            unsafe { PostMessageW(hwnd(self.control), COMMAND_MESSAGE, WPARAM(0), LPARAM(0)) }
        {
            commands.pop();
            return Err(error.into());
        }
        Ok(())
    }

    pub fn create(
        &self,
        key: Key,
        anchor: Rect,
        size: i32,
        title: String,
        hit: IconHit,
    ) -> Result<WindowHandle> {
        let (reply, response) = mpsc::channel();
        self.send(Command::Create {
            key,
            hit,
            anchor,
            size,
            title,
            reply,
        })?;
        response
            .recv_timeout(CREATED_TIMEOUT)
            .context("could not create floating icon in time")?
    }

    pub fn show(&self, icon: WindowHandle, visible: bool) {
        let _ = self.send(Command::Show(icon, visible));
    }

    pub fn follow(&self, icon: WindowHandle, from: Rect, to: Rect) {
        let _ = self.send(Command::Follow(icon, from, to));
    }

    pub fn remove(&self, icon: WindowHandle) {
        let _ = self.send(Command::Remove(icon));
    }

    pub fn relayout(&self, size: i32) {
        let _ = self.send(Command::Relayout(size));
    }

    pub fn set_opacity(&self, free: u8, docked: u8) {
        let _ = self.send(Command::Opacity(free, docked));
    }

    pub fn events(&self) -> Vec<Event> {
        self.events.try_iter().collect()
    }
}

impl Drop for IconUi {
    fn drop(&mut self) {
        let _ = self.send(Command::Stop);
    }
}

fn run_ui(
    ready: mpsc::Sender<Result<WindowHandle>>,
    commands: Arc<Mutex<Vec<Command>>>,
    events: mpsc::Sender<Event>,
) {
    UI.with(|ui| {
        let mut ui = ui.borrow_mut();
        ui.commands = commands;
        ui.events = Some(events);
    });
    let control = create_control();
    let running = control.is_ok();
    if ready.send(control.map(handle)).is_err() || !running {
        return;
    }
    unsafe {
        let mut message = MSG::default();
        while GetMessageW(&mut message, HWND::default(), 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn create_control() -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let cursor = LoadCursorW(None, IDC_ARROW)?;
        for (class, callback) in [
            (
                CONTROL_CLASS,
                Some(control_proc as unsafe extern "system" fn(_, _, _, _) -> _),
            ),
            (
                ICON_CLASS,
                Some(icon_proc as unsafe extern "system" fn(_, _, _, _) -> _),
            ),
        ] {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: callback,
                hInstance: instance.into(),
                hCursor: cursor,
                lpszClassName: class,
                ..Default::default()
            });
        }
        Ok(CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CONTROL_CLASS,
            None,
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            None,
            instance,
            None,
        )?)
    }
}

unsafe extern "system" fn control_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == COMMAND_MESSAGE {
        let commands = UI.with(|ui| {
            let ui = ui.borrow();
            let mut commands = ui.commands.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *commands)
        });
        for command in commands {
            match command {
                Command::Create {
                    key,
                    hit,
                    anchor,
                    size,
                    title,
                    reply,
                } => {
                    let result = create_icon(key, anchor, size, &title, hit);
                    if let Err(mpsc::SendError(Ok(icon))) = reply.send(result) {
                        remove_icon(icon);
                    }
                }
                Command::Show(icon, visible) => {
                    if !visible {
                        reveal(icon, false);
                    }
                    let icon = hwnd(icon);
                    if !visible && GetCapture() == icon {
                        let _ = ReleaseCapture();
                    }
                    let _ = ShowWindow(icon, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
                }
                Command::Follow(icon, from, to) => {
                    if let Some((rect, size)) = with_icon(icon, |i| (i.rect, i.size_dip)) {
                        let moved = follow_rect(rect, from, to);
                        let _ = place_existing(icon, moved, size, None);
                    }
                }
                Command::Remove(icon) => remove_icon(icon),
                Command::Relayout(size) => refresh_icon_positions(size),
                Command::Opacity(free, docked) => {
                    UI.with(|ui| {
                        let mut ui = ui.borrow_mut();
                        ui.opacity = Some((free, docked));
                    });
                    for icon in icon_handles() {
                        redraw_icon(icon);
                    }
                }
                Command::Stop => {
                    for icon in icon_handles() {
                        remove_icon(icon);
                    }
                    let _ = DestroyWindow(window);
                    PostQuitMessage(0);
                    break;
                }
            }
        }
        return LRESULT(0);
    }
    DefWindowProcW(window, message, wparam, lparam)
}

fn create_icon(
    key: Key,
    anchor: Rect,
    size_dip: i32,
    title: &str,
    hit: IconHit,
) -> Result<WindowHandle> {
    let center = Point {
        x: anchor.left + anchor.width() / 2,
        y: anchor.top + anchor.height() / 2,
    };
    let (area, dpi) = display_at(center)?;
    let size = scale(size_dip, dpi);
    let occupied = occupied(None);
    let preferred = Point {
        x: anchor.left + scale(INSET, dpi),
        y: anchor.top + scale(INSET, dpi),
    };
    let safe_area = Rect {
        left: anchor.left.max(area.left),
        top: anchor.top.max(area.top),
        right: anchor.right.min(area.right),
        bottom: anchor.bottom.min(area.bottom),
    };
    let rect = available_rect(preferred, size, dpi, safe_area, &occupied)
        .or_else(|| available_rect(preferred, size, dpi, area, &occupied))
        .context("no room for a floating icon on this display")?;
    let image = app_icon(hwnd(key.target), dpi)?;
    let title: Vec<_> = title
        .encode_utf16()
        .filter(|unit| *unit != 0)
        .chain(Some(0))
        .collect();
    unsafe {
        let icon = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            ICON_CLASS,
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            rect.left,
            rect.top,
            size,
            size,
            HWND::default(),
            None,
            GetModuleHandleW(None)?,
            None,
        )?;
        match paint_icon(icon, rect, image.hicon, None, icon_alpha(false)) {
            Ok(artwork) => hit.replace_artwork(artwork),
            Err(error) => {
                let _ = DestroyWindow(icon);
                return Err(error);
            }
        }
        UI.with(|ui| {
            ui.borrow_mut().icons.insert(
                handle(icon).0,
                Icon {
                    key,
                    hit,
                    image,
                    rect,
                    size_dip,
                    dpi,
                    dock: None,
                    revealed: false,
                    close_pressed: false,
                    drag: None,
                },
            )
        });
        super::floating_stash::icon_added();
        Ok(handle(icon))
    }
}

fn remove_icon(icon: WindowHandle) {
    let owned = UI.with(|ui| ui.borrow_mut().icons.remove(&icon.0));
    if owned.is_some() {
        unsafe {
            if GetCapture() == hwnd(icon) {
                let _ = ReleaseCapture();
            }
            let _ = DestroyWindow(hwnd(icon));
        }
        super::floating_stash::icon_removed();
    }
}

fn icon_handles() -> Vec<WindowHandle> {
    UI.with(|ui| {
        ui.borrow()
            .icons
            .keys()
            .copied()
            .map(WindowHandle)
            .collect()
    })
}

fn occupied(except: Option<WindowHandle>) -> Vec<Rect> {
    UI.with(|ui| {
        ui.borrow()
            .icons
            .iter()
            .filter(|(handle, _)| Some(WindowHandle(**handle)) != except)
            .map(|(_, entry)| entry.rect)
            .collect()
    })
}

fn notify(event: Event) {
    UI.with(|ui| {
        if let Some(events) = &ui.borrow().events {
            let _ = events.send(event);
        }
    });
    floating_stash::wake().notify_one();
}

unsafe extern "system" fn icon_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let icon = handle(window);
    let local = Point {
        x: lparam.0 as i16 as i32,
        y: (lparam.0 >> 16) as i16 as i32,
    };
    match message {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONDOWN => {
            if with_icon(icon, |item| {
                item.close_pressed =
                    (item.dock.is_none() || item.revealed) && close_hit(local, item.rect.width());
                item.close_pressed
            }) == Some(true)
            {
                let _ = SetCapture(window);
                return LRESULT(0);
            }
            with_icon(icon, |item| {
                item.drag = Some(Drag {
                    start: screen_point(item.rect, local),
                    origin: origin(item.rect),
                    can_open: item.hit.opens(local, item.rect.width()),
                    active: false,
                });
            });
            let _ = SetCapture(window);
        }
        WM_MOUSEMOVE => {
            if with_icon(icon, |item| {
                item.dock.is_some() && !item.revealed && item.drag.is_none()
            }) == Some(true)
            {
                reveal(icon, true);
                let mut tracking = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: window,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tracking);
            }
            let drag = with_icon(icon, |item| {
                let drag = item.drag.as_mut()?;
                let cursor = screen_point(item.rect, local);
                let moved = (cursor.x - drag.start.x)
                    .abs()
                    .max((cursor.y - drag.start.y).abs());
                drag.active |= moved >= scale(DRAG_DISTANCE, item.dpi);
                drag.active.then_some((*drag, item.rect.width(), cursor))
            })
            .flatten();
            if let Some((drag, size, cursor)) = drag {
                let point = Point {
                    x: drag.origin.x + cursor.x - drag.start.x,
                    y: drag.origin.y + cursor.y - drag.start.y,
                };
                if SetWindowPos(
                    window,
                    HWND::default(),
                    point.x,
                    point.y,
                    0,
                    0,
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSIZE,
                )
                .is_ok()
                {
                    with_icon(icon, |item| item.rect = rect_at(point, size));
                }
            }
        }
        WM_MOUSELEAVE_MESSAGE => {
            if GetCapture() != window {
                reveal(icon, false);
            }
        }
        WM_LBUTTONUP => {
            if let Some((key, hit)) = with_icon(icon, |item| {
                std::mem::take(&mut item.close_pressed)
                    .then_some((item.key, close_hit(local, item.rect.width())))
            })
            .flatten()
            {
                if GetCapture() == window {
                    let _ = ReleaseCapture();
                }
                if hit {
                    notify(Event::Restore(key));
                } else {
                    reveal(icon, false);
                }
                return LRESULT(0);
            }
            let released = with_icon(icon, |item| {
                item.drag
                    .take()
                    .map(|drag| (drag, item.key, item.rect, item.size_dip))
            })
            .flatten();
            if GetCapture() == window {
                let _ = ReleaseCapture();
            }
            if let Some((drag, key, rect, size)) = released {
                if drag.active {
                    let drop_at = screen_point(rect, local);
                    if place_existing(icon, rect, size, Some(drop_at)).is_err() {
                        let _ =
                            place_existing(icon, rect_at(drag.origin, rect.width()), size, None);
                    }
                    notify(Event::Dragged(key));
                } else if drag.can_open
                    && with_icon(icon, |item| item.hit.opens(local, rect.width())) == Some(true)
                {
                    let _ = SetForegroundWindow(window);
                    notify(Event::Activate(key));
                }
            }
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            let cancelled = with_icon(icon, |item| {
                item.close_pressed = false;
                item.drag
                    .take()
                    .map(|drag| (drag, item.rect.width(), item.size_dip))
            })
            .flatten();
            if let Some((drag, size, size_dip)) = cancelled.filter(|(drag, _, _)| drag.active) {
                let _ = place_existing(icon, rect_at(drag.origin, size), size_dip, None);
            }
        }
        WM_RBUTTONUP => {
            if let Some(key) = with_icon(icon, |item| item.key) {
                show_context_menu(window, key);
            }
        }
        _ => return DefWindowProcW(window, message, wparam, lparam),
    }
    LRESULT(0)
}

fn with_icon<T>(icon: WindowHandle, f: impl FnOnce(&mut Icon) -> T) -> Option<T> {
    UI.with(|ui| ui.borrow_mut().icons.get_mut(&icon.0).map(f))
}

unsafe fn show_context_menu(window: HWND, key: Key) {
    let mut cursor = POINT::default();
    if GetCursorPos(&mut cursor).is_err() {
        return;
    }
    let Ok(menu) = CreatePopupMenu() else {
        return;
    };
    let previous = GetForegroundWindow();
    let _ = SetForegroundWindow(window);
    let _ = AppendMenuW(menu, MF_STRING, 1, w!("恢复此窗口"));
    let _ = AppendMenuW(menu, MF_STRING, 2, w!("恢复全部窗口"));
    let choice = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
        cursor.x,
        cursor.y,
        0,
        window,
        None,
    )
    .0;
    let _ = PostMessageW(window, WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);
    if previous != window && GetForegroundWindow() == window && IsWindow(previous).as_bool() {
        let _ = SetForegroundWindow(previous);
    }
    match choice {
        1 => notify(Event::Restore(key)),
        2 => notify(Event::RestoreAll),
        _ => {}
    }
}

fn refresh_icon_positions(size: i32) {
    let mut handles = icon_handles();
    handles.sort_by_key(|icon| with_icon(*icon, |item| item.key.generation));
    for icon in handles {
        let Some(rect) = with_icon(icon, |item| item.drag.is_none().then_some(item.rect)).flatten()
        else {
            continue;
        };
        let _ = place_existing(icon, rect, size, None);
    }
}

fn center_of(rect: Rect) -> Point {
    Point {
        x: rect.left + rect.width() / 2,
        y: rect.top + rect.height() / 2,
    }
}

// The borderless icon's client origin is its screen origin. Use the position
// from the mouse message, not a later cursor sample taken as the queue drains.
fn screen_point(rect: Rect, local: Point) -> Point {
    Point {
        x: rect.left + local.x,
        y: rect.top + local.y,
    }
}

fn follow_rect(icon: Rect, from: Rect, to: Rect) -> Rect {
    let size = icon.width();
    let offset = |d: i32, extent: i32| d.clamp(0, (extent - size).max(0));
    rect_at(
        Point {
            x: to.left + offset(icon.left - from.left, to.width()),
            y: to.top + offset(icon.top - from.top, to.height()),
        },
        size,
    )
}

// Only one edge wins at a corner, so at least half the target remains usable.
fn snap(rect: Rect, area: Rect) -> (Point, Option<Edge>) {
    let mut point = origin(rect);
    let (distance, edge) = [
        (rect.left - area.left, Edge::Left),
        (area.right - rect.right, Edge::Right),
        (rect.top - area.top, Edge::Top),
        (area.bottom - rect.bottom, Edge::Bottom),
    ]
    .into_iter()
    .min_by_key(|(distance, _)| *distance)
    .unwrap();
    if distance > 0 {
        return (point, None);
    }
    match edge {
        Edge::Left => point.x = area.left,
        Edge::Right => point.x = area.right - rect.width(),
        Edge::Top => point.y = area.top,
        Edge::Bottom => point.y = area.bottom - rect.height(),
    }
    (point, Some(edge))
}

fn reveal(icon: WindowHandle, visible: bool) {
    let changed = with_icon(icon, |item| {
        if item.dock.is_none() || item.revealed == visible {
            return false;
        }
        item.revealed = visible;
        true
    });
    if changed == Some(true) {
        redraw_icon(icon);
    }
}

pub(super) fn percent_alpha(percent: u8) -> u8 {
    ((u16::from(percent.clamp(10, 100)) * 255 + 50) / 100) as u8
}

fn icon_alpha(docked: bool) -> u8 {
    UI.with(|ui| {
        let (free, tucked) = ui.borrow().opacity.unwrap_or_else(|| {
            let defaults = crate::config::FloatingStashConfig::default();
            (defaults.icon_opacity, defaults.docked_opacity)
        });
        percent_alpha(if docked { tucked } else { free })
    })
}

fn redraw_icon(icon: WindowHandle) {
    if let Some((rect, image, dock, revealed)) =
        with_icon(icon, |i| (i.rect, i.image.hicon, i.dock, i.revealed))
    {
        let tucked = if revealed { None } else { dock };
        let _ = paint_icon(hwnd(icon), rect, image, tucked, icon_alpha(dock.is_some()));
    }
}

fn place_existing(
    icon: WindowHandle,
    old_rect: Rect,
    size_dip: i32,
    drop_at: Option<Point>,
) -> Result<()> {
    let center = center_of(old_rect);
    let (area, dpi) = display_at(drop_at.unwrap_or(center))?;
    let size = scale(size_dip, dpi);
    let desired = Point {
        x: center.x - size / 2,
        y: center.y - size / 2,
    };
    let (previous, image, old_dock) =
        with_icon(icon, |item| (item.rect, item.image.hicon, item.dock))
            .context("floating icon was removed")?;
    let (preferred, edge) = if drop_at.is_some() {
        snap(rect_at(desired, size), area)
    } else if let Some(edge) = old_dock.filter(|_| previous == old_rect) {
        // Keep an existing dock anchored when the icon shrinks or the DPI changes.
        let mut pinned = desired;
        match edge {
            Edge::Left => pinned.x = area.left,
            Edge::Right => pinned.x = area.right - size,
            Edge::Top => pinned.y = area.top,
            Edge::Bottom => pinned.y = area.bottom - size,
        }
        (pinned, Some(edge))
    } else if old_dock.is_some() {
        snap(rect_at(desired, size), area)
    } else {
        (desired, None)
    };
    let rect = available_rect(preferred, size, dpi, area, &occupied(Some(icon)))
        .context("no room for the floating icon")?;
    let dock = edge.filter(|edge| match edge {
        Edge::Left => rect.left == area.left,
        Edge::Right => rect.right == area.right,
        Edge::Top => rect.top == area.top,
        Edge::Bottom => rect.bottom == area.bottom,
    });
    if previous.width() != rect.width() || old_dock.is_some() || dock.is_some() {
        let artwork = paint_icon(hwnd(icon), rect, image, dock, icon_alpha(dock.is_some()))?;
        with_icon(icon, |item| item.hit.replace_artwork(artwork));
    } else if previous != rect {
        unsafe {
            SetWindowPos(
                hwnd(icon),
                HWND::default(),
                rect.left,
                rect.top,
                0,
                0,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSIZE,
            )?;
        }
    }
    with_icon(icon, |item| {
        item.rect = rect;
        item.dock = dock;
        item.revealed = false;
        item.size_dip = size_dip;
        item.dpi = dpi;
    });
    Ok(())
}

fn display_at(point: Point) -> Result<(Rect, u32)> {
    unsafe {
        let monitor = MonitorFromPoint(
            POINT {
                x: point.x,
                y: point.y,
            },
            MONITOR_DEFAULTTONEAREST,
        );
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(monitor, &mut info).ok()?;
        let (mut xdpi, mut ydpi) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut xdpi, &mut ydpi);
        let RECT {
            left,
            top,
            right,
            bottom,
        } = info.rcWork;
        Ok((
            Rect {
                left,
                top,
                right,
                bottom,
            },
            xdpi.clamp(72, 768),
        ))
    }
}

fn default_origin(area: Rect, dpi: u32) -> Point {
    let inset = scale(INSET, dpi);
    Point {
        x: area.left + inset,
        y: area.top + inset,
    }
}

fn available_rect(
    preferred: Point,
    size: i32,
    dpi: u32,
    area: Rect,
    occupied: &[Rect],
) -> Option<Rect> {
    if area.width() < size || area.height() < size {
        return None;
    }
    let clamp = |point: Point| Point {
        x: point.x.clamp(area.left, area.right - size),
        y: point.y.clamp(area.top, area.bottom - size),
    };
    let gap = scale(GAP, dpi);
    let free = |rect: Rect| {
        occupied.iter().all(|item| {
            let item = item.inflate(gap);
            rect.right <= item.left
                || rect.left >= item.right
                || rect.bottom <= item.top
                || rect.top >= item.bottom
        })
    };
    let first = rect_at(clamp(preferred), size);
    if free(first) {
        return Some(first);
    }
    let start = default_origin(area, dpi);
    let stride = size + gap;
    let columns = (area.width() / stride + 1).min(24);
    let rows = (area.height() / stride + 1).min(24);
    (0..columns)
        .flat_map(|column| {
            (0..rows).map(move |row| {
                rect_at(
                    clamp(Point {
                        x: start.x + column * stride,
                        y: start.y + row * stride,
                    }),
                    size,
                )
            })
        })
        .find(|rect| free(*rect))
}

pub(super) fn is_icon_window(window: HWND) -> bool {
    if window.0.is_null() {
        return false;
    }
    let mut class = [0u16; 64];
    let length = unsafe { GetClassNameW(window, &mut class) }.max(0) as usize;
    class[..length]
        .iter()
        .copied()
        .eq("ConvenientWindowFloatingStashIcon".encode_utf16())
}

fn origin(rect: Rect) -> Point {
    Point {
        x: rect.left,
        y: rect.top,
    }
}
fn rect_at(point: Point, size: i32) -> Rect {
    Rect {
        left: point.x,
        top: point.y,
        right: point.x + size,
        bottom: point.y + size,
    }
}
fn scale(dips: i32, dpi: u32) -> i32 {
    (dips * dpi as i32 + 48) / 96
}

pub(super) fn hwnd(handle: WindowHandle) -> HWND {
    HWND(handle.0 as *mut c_void)
}
pub(super) fn handle(window: HWND) -> WindowHandle {
    WindowHandle(window.0 as isize)
}

struct AppIcon {
    hicon: HICON,
    owned: bool,
}
impl Drop for AppIcon {
    fn drop(&mut self) {
        if self.owned {
            let _ = unsafe { DestroyIcon(self.hicon) };
        }
    }
}

fn app_icon(target: HWND, dpi: u32) -> Result<AppIcon> {
    for index in [ICON_BIG, ICON_SMALL2, ICON_SMALL] {
        let mut icon = 0usize;
        unsafe {
            SendMessageTimeoutW(
                target,
                WM_GETICON,
                WPARAM(index as usize),
                LPARAM(dpi as isize),
                SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT,
                35,
                Some(&mut icon),
            );
            if let Ok(hicon) = CopyIcon(HICON(icon as *mut c_void)) {
                return Ok(AppIcon { hicon, owned: true });
            }
        }
    }
    for index in [GCLP_HICON, GCLP_HICONSM] {
        unsafe {
            let icon = HICON(GetClassLongPtrW(target, index) as *mut c_void);
            if let Ok(hicon) = CopyIcon(icon) {
                return Ok(AppIcon { hicon, owned: true });
            }
        }
    }
    if let Some(hicon) = executable_icon(target) {
        return Ok(AppIcon { hicon, owned: true });
    }
    Ok(AppIcon {
        hicon: unsafe { LoadIconW(None, IDI_APPLICATION)? },
        owned: false,
    })
}

fn executable_icon(window: HWND) -> Option<HICON> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut name = vec![0u16; 32768];
        let mut length = name.len() as u32 - 1;
        let path = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(name.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(process);
        path.ok()?;
        let mut icon = HICON::default();
        let found = ExtractIconExW(PCWSTR(name.as_ptr()), 0, Some(&mut icon), None, 1);
        (found == 1 && !icon.0.is_null()).then_some(icon)
    }
}

fn paint_icon(
    window: HWND,
    rect: Rect,
    icon: HICON,
    tucked: Option<Edge>,
    alpha: u8,
) -> Result<Vec<bool>> {
    unsafe {
        let screen = GetDC(HWND::default());
        let result = paint_with_screen_dc(window, rect, icon, screen, tucked, alpha);
        let _ = ReleaseDC(HWND::default(), screen);
        result
    }
}

unsafe fn paint_with_screen_dc(
    window: HWND,
    rect: Rect,
    icon: HICON,
    screen: HDC,
    tucked: Option<Edge>,
    alpha: u8,
) -> Result<Vec<bool>> {
    let memory = CreateCompatibleDC(screen);
    anyhow::ensure!(!memory.0.is_null(), "create floating icon drawing surface");
    let size = rect.width();
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let bitmap = match CreateDIBSection(
        memory,
        &info,
        DIB_RGB_COLORS,
        &mut bits,
        HANDLE::default(),
        0,
    ) {
        Ok(bitmap) => bitmap,
        Err(error) => {
            let _ = DeleteDC(memory);
            return Err(error.into());
        }
    };
    let previous = SelectObject(memory, bitmap);
    let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), (size * size) as usize);
    // Draw on two opaque grounds. The RGB difference recovers coverage for
    // both modern alpha icons and legacy mask icons without dark fringes.
    let image_size = (size * 61 / 100).max(1);
    let icon_start = (size - image_size) / 2;
    pixels.fill(0);
    let _ = DrawIconEx(
        memory,
        icon_start,
        icon_start,
        icon,
        image_size,
        image_size,
        0,
        HBRUSH::default(),
        DI_NORMAL,
    );
    let _ = GdiFlush();
    let dark = pixels.to_vec();
    pixels.fill(0x00FF_FFFF);
    let _ = DrawIconEx(
        memory,
        icon_start,
        icon_start,
        icon,
        image_size,
        image_size,
        0,
        HBRUSH::default(),
        DI_NORMAL,
    );
    let _ = GdiFlush();
    let light = pixels.to_vec();
    let artwork = draw_badge(pixels, &dark, &light, size);
    if let Some(edge) = tucked {
        tuck_pixels(pixels, size as usize, edge);
    } else {
        draw_close(pixels, size);
        // A fully transparent corner would lose the pointer on reveal at the
        // monitor edge, immediately tucking and revealing the icon again.
        for pixel in pixels.iter_mut().filter(|p| **p == 0) {
            *pixel = 0x0100_0000;
        }
    }
    let position = POINT {
        x: rect.left,
        y: rect.top,
    };
    let result = UpdateLayeredWindow(
        window,
        screen,
        Some(&position),
        Some(&SIZE { cx: size, cy: size }),
        memory,
        Some(&POINT::default()),
        COLORREF(0),
        Some(&BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: AC_SRC_ALPHA as u8,
        }),
        ULW_ALPHA,
    );
    SelectObject(memory, previous);
    let _ = DeleteObject(bitmap);
    let _ = DeleteDC(memory);
    result?;
    Ok(artwork)
}

// Keep the HWND in its work area. Alpha-zero pixels pass through to the desktop,
// even on a shared edge between two displays or above a taskbar.
fn tuck_pixels(pixels: &mut [u32], size: usize, edge: Edge) {
    let half = size / 2;
    match edge {
        Edge::Left | Edge::Right => {
            for row in pixels.chunks_exact_mut(size) {
                if edge == Edge::Left {
                    row.copy_within(half.., 0);
                    row[size - half..].fill(0);
                } else {
                    row.copy_within(..size - half, half);
                    row[..half].fill(0);
                }
            }
        }
        Edge::Top => {
            pixels.copy_within(half * size.., 0);
            pixels[(size - half) * size..].fill(0);
        }
        Edge::Bottom => {
            pixels.copy_within(..(size - half) * size, half * size);
            pixels[..half * size].fill(0);
        }
    }
}

fn close_center(size: i32) -> Point {
    let inset = (size * 19 + 50) / 100;
    Point {
        x: size - inset,
        y: inset,
    }
}

pub(super) fn close_hit(point: Point, size: i32) -> bool {
    let center = close_center(size);
    let dx = point.x - center.x;
    let dy = point.y - center.y;
    dx.abs() <= size && dy.abs() <= size && dx * dx + dy * dy <= (size / 5).pow(2)
}

fn draw_close(pixels: &mut [u32], size: i32) {
    let center = close_center(size);
    let radius = size as f32 * 0.175;
    for (idx, pixel) in pixels.iter_mut().enumerate() {
        let dx = (idx as i32 % size - center.x) as f32 + 0.5;
        let dy = (idx as i32 / size - center.y) as f32 + 0.5;
        let distance = dx.hypot(dy);
        let alpha = (radius + 0.5 - distance).clamp(0., 1.);
        if alpha == 0. {
            continue;
        }
        let stroke = (radius * 0.15 + 0.5 - (dx.abs() - dy.abs()).abs()).clamp(0., 1.)
            * (radius * 0.52 + 0.5 - distance).clamp(0., 1.);
        let white = stroke.max((distance - radius + 1.5).clamp(0., 1.));
        let mut result = 0;
        for (shift, dark) in [(0, 103.), (8, 82.), (16, 66.), (24, 255.)] {
            let under = ((*pixel >> shift) & 255) as f32;
            let value = under * (1. - alpha) + (dark + (255. - dark) * white) * alpha;
            result |= (value.round() as u32) << shift;
        }
        *pixel = result;
    }
}

fn draw_badge(pixels: &mut [u32], dark: &[u32], light: &[u32], size: i32) -> Vec<bool> {
    let mut artwork = Vec::with_capacity(pixels.len());
    let half = size as f32 / 2.0;
    for (index, output) in pixels.iter_mut().enumerate() {
        let x = index as i32 % size;
        let y = index as i32 / size;
        let dx = (x as f32 + 0.5 - half).abs();
        let dy = (y as f32 + 0.5 - half).abs();
        let rounded = |x: f32, y: f32, half_side: f32| {
            let radius = half * 0.32;
            let qx = x - half_side + radius;
            let qy = y - half_side + radius;
            qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius
        };
        let coverage = (0.5 - rounded(dx, dy, half * 0.86)).clamp(0.0, 1.0);
        let highlight = (0.5 - rounded(dx, dy, half * 0.81)).clamp(0.0, 1.0);
        let shadow_y = (y as f32 + 0.5 - half * 1.07).abs();
        let shadow =
            ((half * 0.12 - rounded(dx, shadow_y, half * 0.86)) / (half * 0.20)).clamp(0.0, 1.0);
        let background_alpha = coverage * 250.0 + (1.0 - coverage) * shadow * 58.0;
        let background_gray = (highlight * (252.0 - 13.0 * y as f32 / size as f32)
            + (coverage - highlight) * 187.0)
            * 250.0
            / 255.0;
        let icon_coverage =
            255 - ((light[index] & 255) as i32 - (dark[index] & 255) as i32).clamp(0, 255);
        // Test opacity before adding the white tile. A white logo is still artwork.
        artwork.push(icon_coverage >= 64);
        let behind = (255 - icon_coverage) as f32 / 255.0;
        let alpha = (icon_coverage as f32 + behind * background_alpha).round() as u32;
        let mut premultiplied = alpha.min(255) << 24;
        for shift in [0, 8, 16] {
            let foreground = (dark[index] >> shift) & 255;
            let channel = foreground + (behind * background_gray).round() as u32;
            premultiplied |= channel.min(alpha).min(255) << shift;
        }
        *output = premultiplied;
    }
    artwork
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapped_icon_occupies_only_one_half_and_never_spills_onto_another_monitor() {
        let area = Rect {
            left: -1280,
            top: 0,
            right: 0,
            bottom: 900,
        };
        for (x, y, edge) in [
            (-1280, 200, Edge::Left),
            (-44, 300, Edge::Right),
            (-500, 0, Edge::Top),
            (-300, 857, Edge::Bottom),
            (-1280, 0, Edge::Left),
        ] {
            let (p, dock) = snap(rect_at(Point { x, y }, 44), area);
            assert_eq!(dock, Some(edge));
            assert!(area.contains(center_of(rect_at(p, 44))));
            let mut pixels = vec![1; 44 * 44];
            tuck_pixels(&mut pixels, 44, edge);
            assert_eq!(pixels.iter().sum::<u32>(), 44 * 22);
            let visible = match edge {
                Edge::Left | Edge::Top => 0,
                _ => pixels.len() - 1,
            };
            assert_eq!(pixels[visible], 1);
        }
        for size in [40, 44, 48, 66, 96] {
            for (x, y) in [
                (-1279, 200),
                (-size - 1, 300),
                (-500, 1),
                (-300, 899 - size),
            ] {
                assert_eq!(snap(rect_at(Point { x, y }, size), area).1, None);
            }
        }
        assert_eq!([10, 50, 100].map(percent_alpha), [26, 128, 255]);
        assert!(close_hit(Point { x: 36, y: 8 }, 44));
        assert!(!close_hit(Point { x: 22, y: 22 }, 44));
    }

    #[test]
    fn parking_uses_separate_slots_and_clamps_negative_monitors() {
        let area = Rect {
            left: -1920,
            top: 50,
            right: 0,
            bottom: 580,
        };
        let size = scale(44, 144);
        let anchor = default_origin(area, 144);
        let first = available_rect(anchor, size, 144, area, &[]).unwrap();
        let second = available_rect(anchor, size, 144, area, &[first]).unwrap();
        assert!(second.top >= first.bottom + scale(GAP, 144));
        let unplugged = available_rect(
            Point { x: -2000, y: 2400 },
            size,
            144,
            area,
            &[first, second],
        )
        .unwrap();
        assert_eq!(unplugged.left, area.left);
        assert_eq!(unplugged.bottom, area.bottom);
    }

    #[test]
    fn layered_pixels_keep_premultiplied_alpha_and_real_icon_color() {
        let size = 44;
        let length = (size * size) as usize;
        let center = (size as usize / 2) * size as usize + size as usize / 2;
        let mut black = vec![0; length];
        let mut white = vec![0x00FF_FFFF; length];
        black[center] = 0x0000_AA22;
        white[center] = black[center];
        let mut rendered = vec![0; length];
        black[center + 1] = 0x00FF_FFFF;
        let hit = IconHit::default();
        hit.replace_artwork(draw_badge(&mut rendered, &black, &white, size));
        assert!(hit.opens(Point { x: 22, y: 22 }, size));
        assert!(hit.opens(Point { x: 23, y: 22 }, size), "white artwork");
        assert!(!hit.opens(Point { x: 5, y: 22 }, size), "white tile");
        assert!(
            !hit.opens(Point { x: 20, y: 22 }, size),
            "transparent margin"
        );
        hit.set_center_only(false);
        assert!(hit.opens(Point { x: 5, y: 22 }, size));
        assert!(!hit.opens(close_center(size), size));
        assert!(!hit.opens(Point { x: -1, y: 22 }, size));
        draw_close(&mut rendered, size);
        assert_eq!(rendered[center], 0xFF00_AA22);
        assert_eq!(rendered[0], 0);
        assert!(rendered.iter().all(|pixel| [0, 8, 16]
            .into_iter()
            .all(|shift| (pixel >> shift) & 255 <= pixel >> 24)));
    }
}
