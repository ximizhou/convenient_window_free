use crate::core::floating_stash;
use crate::platform::{Point, Rect, WindowHandle};
use anyhow::{Context, Result};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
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
use windows::Win32::UI::Controls::{
    InitCommonControls, TOOLTIPS_CLASSW, TTF_ABSOLUTE, TTF_TRACK, TTM_ADDTOOLW, TTM_SETMAXTIPWIDTH,
    TTM_TRACKACTIVATE, TTM_TRACKPOSITION, TTS_ALWAYSTIP, TTS_NOPREFIX, TTTOOLINFOW,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, ReleaseCapture, SetCapture, TrackMouseEvent, TME_CANCEL, TME_HOVER, TME_LEAVE,
    TRACKMOUSEEVENT, TRACKMOUSEEVENT_FLAGS,
};
use windows::Win32::UI::Shell::ExtractIconExW;
use windows::Win32::UI::WindowsAndMessaging::*;

const CONTROL_CLASS: PCWSTR = w!("ConvenientWindowFloatingStashControl");
const ICON_CLASS: PCWSTR = w!("ConvenientWindowFloatingStashIcon");
const COMMAND_MESSAGE: u32 = WM_APP + 41;
const CREATED_TIMEOUT: Duration = Duration::from_secs(2);
const INSET: i32 = 12;
const GAP: i32 = 6;
const DRAG_DISTANCE: i32 = 4;
const WM_MOUSELEAVE_MESSAGE: u32 = 0x02a3;
const WM_MOUSEHOVER_MESSAGE: u32 = 0x02a1;
const FADE_TIMER: usize = 1;
const FADE_IN: Duration = Duration::from_millis(100);
const FADE_OUT: Duration = Duration::from_millis(150);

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

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct IconConfig {
    free: u8,
    docked: u8,
    auto_avoid: bool,
    english: bool,
}

impl From<&crate::config::FloatingStashConfig> for IconConfig {
    fn from(config: &crate::config::FloatingStashConfig) -> Self {
        Self {
            free: percent_alpha(config.icon_opacity),
            docked: percent_alpha(config.docked_opacity),
            auto_avoid: config.auto_avoid,
            english: config.english.unwrap_or(false),
        }
    }
}

impl Default for IconConfig {
    fn default() -> Self {
        Self::from(&crate::config::FloatingStashConfig::default())
    }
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
    Configure(IconConfig),
    Stop,
}

#[derive(Default)]
struct UiState {
    config: IconConfig,
    commands: Arc<Mutex<Vec<Command>>>,
    events: Option<mpsc::Sender<Event>>,
    icons: HashMap<isize, Icon>,
    tooltip: Option<TitleTip>,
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
        region.whole_tile || region.artwork_at(point, size)
    }

    fn title_at(&self, point: Point, size: i32) -> bool {
        tile_distance(point, size) <= 0.0
            && !close_hit(point, size)
            && !self
                .0
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .artwork_at(point, size)
    }
}

impl HitRegion {
    fn artwork_at(&self, point: Point, size: i32) -> bool {
        (0..size).contains(&point.x)
            && (0..size).contains(&point.y)
            && self.artwork.len() == (size * size) as usize
            && self.artwork[(point.y * size + point.x) as usize]
    }
}

struct Icon {
    key: Key,
    app: AppIdentity,
    ordinal: u32,
    badge: Option<u32>,
    hit: IconHit,
    image: AppIcon,
    rect: Rect,
    size_dip: i32,
    dpi: u32,
    dock: Option<Edge>,
    revealed: bool,
    visible: bool,
    alpha: u8,
    fade: Option<Fade>,
    title_hover: bool,
    close_pressed: bool,
    drag: Option<Drag>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum AppIdentity {
    Executable(String),
    Process(u32),
    Window(WindowHandle),
}

struct TitleTip {
    window: HWND,
    owner: WindowHandle,
    // Keep the tool's UTF-16 buffer alive until the control is destroyed.
    _text: Vec<u16>,
}

#[derive(Clone, Copy)]
struct Fade {
    from: u8,
    to: u8,
    start: Instant,
    duration: Duration,
}

#[derive(Clone, Copy)]
struct Appearance {
    dock: Option<Edge>,
    revealed: bool,
    badge: Option<u32>,
    alpha: u8,
}

impl Icon {
    fn appearance(&self) -> Appearance {
        Appearance {
            dock: self.dock,
            revealed: self.revealed,
            badge: self.badge,
            alpha: self.alpha,
        }
    }
}

impl Fade {
    fn sample(self, now: Instant) -> (u8, bool) {
        let elapsed = now.saturating_duration_since(self.start);
        if elapsed >= self.duration {
            return (self.to, true);
        }
        let mix = elapsed.as_secs_f64() / self.duration.as_secs_f64();
        (
            (f64::from(self.from) + (f64::from(self.to) - f64::from(self.from)) * mix).round()
                as u8,
            false,
        )
    }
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

    pub fn configure(&self, config: IconConfig) {
        let _ = self.send(Command::Configure(config));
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
        InitCommonControls();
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
                    set_visibility(icon, visible);
                    let icon = hwnd(icon);
                    if !visible && GetCapture() == icon {
                        let _ = ReleaseCapture();
                    }
                    let _ = ShowWindow(icon, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
                }
                Command::Follow(icon, from, to) => {
                    if let Some((rect, size)) = with_icon(icon, |i| (i.rect, i.size_dip)) {
                        let moved = follow_rect(rect, from, to);
                        let _ = place_existing(icon, moved, size, Placement::Follow);
                    }
                }
                Command::Remove(icon) => remove_icon(icon),
                Command::Relayout(size) => refresh_icon_positions(size),
                Command::Configure(config) => {
                    let previous =
                        UI.with(|ui| std::mem::replace(&mut ui.borrow_mut().config, config));
                    if (previous.free, previous.docked) != (config.free, config.docked) {
                        for icon in icon_handles() {
                            reset_fade(icon);
                            redraw_icon(icon);
                        }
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
    let config = icon_config();
    let occupied = if config.auto_avoid {
        occupied(None)
    } else {
        Vec::new()
    };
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
    let preferred = clamped_icon(preferred, size, safe_area)
        .or_else(|| clamped_icon(preferred, size, area))
        .context("no room for a floating icon on this display")?;
    let rect = avoid_overlap(preferred, None, area, scale(GAP, dpi), &occupied);
    let (pid, path) = executable(hwnd(key.target));
    let app = app_identity(key.target, pid, path.as_deref());
    let image = app_icon(hwnd(key.target), dpi, path.as_deref())?;
    let ordinal = next_ordinal(&app);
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
        match paint_icon(
            icon,
            rect,
            image.hicon,
            Appearance {
                dock: None,
                revealed: false,
                badge: None,
                alpha: config.free,
            },
        ) {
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
                    app: app.clone(),
                    ordinal,
                    badge: None,
                    hit,
                    image,
                    rect,
                    size_dip,
                    dpi,
                    dock: None,
                    revealed: false,
                    visible: false,
                    alpha: config.free,
                    fade: None,
                    title_hover: false,
                    close_pressed: false,
                    drag: None,
                },
            )
        });
        super::floating_stash::icon_added();
        refresh_badges(&app);
        Ok(handle(icon))
    }
}

fn remove_icon(icon: WindowHandle) {
    hide_title(icon);
    unsafe {
        let _ = KillTimer(hwnd(icon), FADE_TIMER);
    }
    let owned = UI.with(|ui| ui.borrow_mut().icons.remove(&icon.0));
    if let Some(owned) = owned {
        unsafe {
            if GetCapture() == hwnd(icon) {
                let _ = ReleaseCapture();
            }
            let _ = DestroyWindow(hwnd(icon));
        }
        super::floating_stash::icon_removed();
        refresh_badges(&owned.app);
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

fn hide_title(icon: WindowHandle) {
    let tooltip = UI.with(|ui| {
        let mut ui = ui.borrow_mut();
        if let Some(item) = ui.icons.get_mut(&icon.0) {
            item.title_hover = false;
        }
        if ui.tooltip.as_ref().is_some_and(|tip| tip.owner == icon) {
            ui.tooltip.take()
        } else {
            None
        }
    });
    if let Some(tip) = tooltip {
        unsafe {
            let _ = DestroyWindow(tip.window);
        }
    }
}

fn track_pointer(icon: WindowHandle, flags: TRACKMOUSEEVENT_FLAGS) {
    unsafe {
        let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: flags,
            hwndTrack: hwnd(icon),
            dwHoverTime: 500,
        });
    }
}

fn update_title_hover(icon: WindowHandle, local: Point) {
    let in_border = with_icon(icon, |item| {
        item.visible
            && item.drag.is_none()
            && !item.close_pressed
            && (item.dock.is_none() || item.revealed)
            && item.hit.title_at(local, item.rect.width())
    }) == Some(true);
    let was_in_border = with_icon(icon, |item| item.title_hover) == Some(true);
    if in_border && !was_in_border {
        with_icon(icon, |item| item.title_hover = true);
        track_pointer(icon, TME_HOVER);
    } else if !in_border && was_in_border {
        hide_title(icon);
        track_pointer(icon, TME_CANCEL | TME_HOVER);
    }
}

unsafe fn show_title(icon: WindowHandle, local: Point) -> Result<()> {
    let Some((rect, dpi)) = with_icon(icon, |item| {
        (item.visible
            && item.title_hover
            && item.drag.is_none()
            && !item.close_pressed
            && item.hit.title_at(local, item.rect.width()))
        .then_some((item.rect, item.dpi))
    })
    .flatten() else {
        return Ok(());
    };
    let owner = hwnd(icon);
    let mut cursor = POINT::default();
    GetCursorPos(&mut cursor)?;
    if WindowFromPoint(cursor) != owner {
        return Ok(());
    }
    let mut text = vec![0u16; 512];
    let len = GetWindowTextW(owner, &mut text);
    if len <= 0 {
        return Ok(());
    }
    text.truncate(len as usize + 1);
    let other = UI.with(|ui| ui.borrow().tooltip.as_ref().map(|tip| tip.owner));
    if let Some(other) = other {
        hide_title(other);
    }
    let window = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
        TOOLTIPS_CLASSW,
        None,
        WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX),
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        owner,
        None,
        None,
        None,
    )?;
    let info = TTTOOLINFOW {
        cbSize: size_of::<TTTOOLINFOW>() as u32,
        uFlags: TTF_TRACK | TTF_ABSOLUTE,
        hwnd: owner,
        uId: 1,
        lpszText: PWSTR(text.as_mut_ptr()),
        ..Default::default()
    };
    let tool = LPARAM((&info as *const TTTOOLINFOW) as isize);
    if SendMessageW(window, TTM_ADDTOOLW, WPARAM(0), tool).0 == 0 {
        let _ = DestroyWindow(window);
        anyhow::bail!("could not register floating icon title");
    }
    let gap = scale(4, dpi);
    let y = match display_at(center_of(rect)) {
        Ok((area, _)) if rect.bottom + scale(60, dpi) > area.bottom => rect.top - scale(30, dpi),
        _ => rect.bottom + gap,
    };
    let packed = u32::from(rect.left as u16) | (u32::from(y as u16) << 16);
    SendMessageW(
        window,
        TTM_SETMAXTIPWIDTH,
        WPARAM(0),
        LPARAM(scale(320, dpi) as isize),
    );
    SendMessageW(
        window,
        TTM_TRACKPOSITION,
        WPARAM(0),
        LPARAM(packed as isize),
    );
    SendMessageW(window, TTM_TRACKACTIVATE, WPARAM(1), tool);
    UI.with(|ui| {
        ui.borrow_mut().tooltip = Some(TitleTip {
            window,
            owner: icon,
            _text: text,
        })
    });
    Ok(())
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
            hide_title(icon);
            track_pointer(icon, TME_CANCEL | TME_HOVER);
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
            if GetCapture() != window {
                reveal(icon, true);
                track_pointer(icon, TME_LEAVE);
                update_title_hover(icon, local);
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
            hide_title(icon);
            if GetCapture() != window {
                reveal(icon, false);
            }
        }
        WM_MOUSEHOVER_MESSAGE => {
            let _ = show_title(icon, local);
        }
        WM_TIMER if wparam.0 == FADE_TIMER => advance_fade(icon),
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
                    if place_existing(icon, rect, size, Placement::Drop(drop_at)).is_err() {
                        let _ = place_existing(
                            icon,
                            rect_at(drag.origin, rect.width()),
                            size,
                            Placement::Cancel,
                        );
                    }
                    refresh_pointer(icon);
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
                let _ = place_existing(
                    icon,
                    rect_at(drag.origin, size),
                    size_dip,
                    Placement::Cancel,
                );
            }
            if GetCapture() != window {
                refresh_pointer(icon);
            }
        }
        WM_RBUTTONUP => {
            hide_title(icon);
            track_pointer(icon, TME_CANCEL | TME_HOVER);
            if let Some(key) = with_icon(icon, |item| item.key) {
                show_context_menu(window, key);
            }
            refresh_pointer(icon);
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
    let [restore, restore_all] = menu_labels(icon_config().english);
    let _ = AppendMenuW(menu, MF_STRING, 1, restore);
    let _ = AppendMenuW(menu, MF_STRING, 2, restore_all);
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

fn menu_labels(english: bool) -> [PCWSTR; 2] {
    if english {
        [w!("Restore this window"), w!("Restore all windows")]
    } else {
        [w!("恢复此窗口"), w!("恢复全部窗口")]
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
        let _ = place_existing(icon, rect, size, Placement::Resize);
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

fn reveal(icon: WindowHandle, revealed: bool) {
    let config = icon_config();
    let changed = with_icon(icon, |item| {
        if !item.visible || item.dock.is_none() || item.revealed == revealed {
            return false;
        }
        item.revealed = revealed;
        let target = if revealed { config.free } else { config.docked };
        item.fade = (item.alpha != target).then(|| Fade {
            from: item.alpha,
            to: target,
            start: Instant::now(),
            duration: if revealed { FADE_IN } else { FADE_OUT },
        });
        true
    });
    if changed == Some(true) {
        redraw_icon(icon);
        if with_icon(icon, |item| item.fade.is_some()) == Some(true) {
            if unsafe { SetTimer(hwnd(icon), FADE_TIMER, 15, None) } == 0 {
                reset_fade(icon);
                redraw_icon(icon);
            }
        } else {
            unsafe {
                let _ = KillTimer(hwnd(icon), FADE_TIMER);
            }
        }
    }
}

fn advance_fade(icon: WindowHandle) {
    let changed = with_icon(icon, |item| {
        let (alpha, done) = item.fade?.sample(Instant::now());
        if done {
            item.fade = None;
        }
        Some(std::mem::replace(&mut item.alpha, alpha) != alpha)
    })
    .flatten();
    if changed == Some(true) {
        redraw_icon(icon);
    }
    if with_icon(icon, |item| item.fade.is_none()) != Some(false) {
        unsafe {
            let _ = KillTimer(hwnd(icon), FADE_TIMER);
        }
    }
}

fn set_visibility(icon: WindowHandle, visible: bool) {
    with_icon(icon, |item| {
        item.visible = visible;
        if !visible {
            item.revealed = false;
        }
    });
    if !visible {
        hide_title(icon);
        track_pointer(icon, TME_CANCEL | TME_HOVER | TME_LEAVE);
        reset_fade(icon);
        redraw_icon(icon);
    }
}

fn refresh_pointer(icon: WindowHandle) {
    let mut cursor = POINT::default();
    if unsafe { GetCursorPos(&mut cursor).is_ok() && WindowFromPoint(cursor) == hwnd(icon) } {
        reveal(icon, true);
        track_pointer(icon, TME_LEAVE);
        if let Some(rect) = with_icon(icon, |item| item.rect) {
            update_title_hover(
                icon,
                Point {
                    x: cursor.x - rect.left,
                    y: cursor.y - rect.top,
                },
            );
        }
    } else {
        hide_title(icon);
        reveal(icon, false);
    }
}

fn reset_fade(icon: WindowHandle) {
    unsafe {
        let _ = KillTimer(hwnd(icon), FADE_TIMER);
    }
    let config = icon_config();
    with_icon(icon, |item| {
        item.fade = None;
        item.alpha = if item.dock.is_some() && !item.revealed {
            config.docked
        } else {
            config.free
        };
    });
}

pub(super) fn percent_alpha(percent: u8) -> u8 {
    ((u16::from(percent.clamp(10, 100)) * 255 + 50) / 100) as u8
}

fn icon_config() -> IconConfig {
    UI.with(|ui| ui.borrow().config)
}

fn redraw_icon(icon: WindowHandle) {
    if let Some((rect, image, look)) = with_icon(icon, |i| (i.rect, i.image.hicon, i.appearance()))
    {
        let _ = paint_icon(hwnd(icon), rect, image, look);
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Placement {
    Drop(Point),
    Follow,
    Resize,
    Cancel,
}

fn place_existing(
    icon: WindowHandle,
    old_rect: Rect,
    size_dip: i32,
    placement: Placement,
) -> Result<()> {
    let center = center_of(old_rect);
    let (area, dpi) = display_at(match placement {
        Placement::Drop(point) => point,
        _ => center,
    })?;
    let size = scale(size_dip, dpi);
    let desired = Point {
        x: center.x - size / 2,
        y: center.y - size / 2,
    };
    let (previous, image, old_dock, badge) = with_icon(icon, |item| {
        (item.rect, item.image.hicon, item.dock, item.badge)
    })
    .context("floating icon was removed")?;
    let (preferred, edge) = if matches!(placement, Placement::Drop(_)) {
        snap(rect_at(desired, size), area)
    } else if let Some(edge) = old_dock.filter(|_| placement != Placement::Follow) {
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
    let config = icon_config();
    let preferred = clamped_icon(preferred, size, area).context("no room for the floating icon")?;
    let rect = if config.auto_avoid && placement != Placement::Cancel {
        avoid_overlap(
            preferred,
            edge,
            area,
            scale(GAP, dpi),
            &occupied(Some(icon)),
        )
    } else {
        preferred
    };
    let dock = edge.and_then(|edge| {
        if on_edge(rect, area, edge) {
            Some(edge)
        } else {
            snap(rect, area).1
        }
    });
    let alpha = if dock.is_some() {
        config.docked
    } else {
        config.free
    };
    if previous == rect
        && old_dock == dock
        && matches!(placement, Placement::Resize | Placement::Follow)
    {
        with_icon(icon, |item| {
            item.dpi = dpi;
            item.size_dip = size_dip;
        });
        return Ok(());
    }
    if previous.width() != rect.width() || old_dock.is_some() || dock.is_some() {
        let artwork = paint_icon(
            hwnd(icon),
            rect,
            image,
            Appearance {
                dock,
                revealed: false,
                badge,
                alpha,
            },
        )?;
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
    hide_title(icon);
    track_pointer(icon, TME_CANCEL | TME_HOVER);
    unsafe {
        let _ = KillTimer(hwnd(icon), FADE_TIMER);
    }
    with_icon(icon, |item| {
        item.rect = rect;
        item.dock = dock;
        item.revealed = false;
        item.alpha = alpha;
        item.fade = None;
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

fn clamped_icon(preferred: Point, size: i32, area: Rect) -> Option<Rect> {
    (area.width() >= size && area.height() >= size).then(|| {
        rect_at(
            Point {
                x: preferred.x.clamp(area.left, area.right - size),
                y: preferred.y.clamp(area.top, area.bottom - size),
            },
            size,
        )
    })
}

fn substantially_overlaps(a: Rect, b: Rect) -> bool {
    let area = |w: i32, h: i32| i64::from(w.max(0)) * i64::from(h.max(0));
    let smaller = area(a.width(), a.height()).min(area(b.width(), b.height()));
    let overlap = area(
        a.right.min(b.right) - a.left.max(b.left),
        a.bottom.min(b.bottom) - a.top.max(b.top),
    );
    smaller > 0 && overlap * 10 >= smaller * 7
}

fn avoid_overlap(
    preferred: Rect,
    edge: Option<Edge>,
    area: Rect,
    gap: i32,
    occupied: &[Rect],
) -> Rect {
    if !occupied
        .iter()
        .any(|&other| substantially_overlaps(preferred, other))
    {
        return preferred;
    }
    let obstacles: Vec<_> = occupied.iter().map(|r| r.inflate(gap)).collect();
    let size = preferred.width();
    let mut xs = vec![preferred.left];
    let mut ys = vec![preferred.top];
    // The nearest free integer origin is the preferred coordinate or lies on
    // a clearance boundary. Try their intersections instead of a coarse grid.
    for r in &obstacles {
        xs.extend([r.left - size, r.right].map(|x| x.clamp(area.left, area.right - size)));
        ys.extend([r.top - size, r.bottom].map(|y| y.clamp(area.top, area.bottom - size)));
    }
    xs.sort_unstable();
    xs.dedup();
    ys.sort_unstable();
    ys.dedup();
    let mut best = None;
    for y in ys {
        for &x in &xs {
            let r = rect_at(Point { x, y }, size);
            let same_edge = edge.is_none_or(|edge| on_edge(r, area, edge));
            let dx = i64::from(x) - i64::from(preferred.left);
            let dy = i64::from(y) - i64::from(preferred.top);
            let score = (!same_edge, dx * dx + dy * dy, y, x);
            if best.is_none_or(|(previous, _)| score < previous)
                && obstacles.iter().all(|o| {
                    r.right <= o.left || r.left >= o.right || r.bottom <= o.top || r.top >= o.bottom
                })
            {
                best = Some((score, r));
            }
        }
    }
    best.map_or(preferred, |(_, rect)| rect)
}

fn on_edge(rect: Rect, area: Rect, edge: Edge) -> bool {
    match edge {
        Edge::Left => rect.left == area.left,
        Edge::Right => rect.right == area.right,
        Edge::Top => rect.top == area.top,
        Edge::Bottom => rect.bottom == area.bottom,
    }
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

fn app_icon(target: HWND, dpi: u32, path: Option<&[u16]>) -> Result<AppIcon> {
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
    if let Some(hicon) = path.and_then(executable_icon) {
        return Ok(AppIcon { hicon, owned: true });
    }
    Ok(AppIcon {
        hicon: unsafe { LoadIconW(None, IDI_APPLICATION)? },
        owned: false,
    })
}

fn executable(window: HWND) -> (u32, Option<Vec<u16>>) {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut pid));
    }
    let path = (|| unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut name = vec![0u16; 32768];
        let mut length = name.len() as u32;
        let result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(name.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(process);
        result.ok()?;
        if length == 0 {
            return None;
        }
        name.truncate(length as usize);
        name.push(0);
        Some(name)
    })();
    (pid, path)
}

fn executable_icon(path: &[u16]) -> Option<HICON> {
    let mut icon = HICON::default();
    let found = unsafe { ExtractIconExW(PCWSTR(path.as_ptr()), 0, Some(&mut icon), None, 1) };
    (found == 1 && !icon.0.is_null()).then_some(icon)
}

fn app_identity(target: WindowHandle, pid: u32, path: Option<&[u16]>) -> AppIdentity {
    if let Some(path) = path {
        AppIdentity::Executable(String::from_utf16_lossy(&path[..path.len() - 1]).to_lowercase())
    } else if pid > 0 {
        AppIdentity::Process(pid)
    } else {
        AppIdentity::Window(target)
    }
}

fn next_ordinal(app: &AppIdentity) -> u32 {
    UI.with(|ui| {
        ui.borrow()
            .icons
            .values()
            .filter(|i| &i.app == app)
            .map(|i| i.ordinal)
            .max()
            .unwrap_or(0)
            + 1
    })
}

fn refresh_badges(app: &AppIdentity) {
    let changed = UI.with(|ui| {
        let mut ui = ui.borrow_mut();
        let multiple = ui.icons.values().filter(|i| &i.app == app).take(2).count() > 1;
        ui.icons
            .iter_mut()
            .filter_map(|(&handle, i)| {
                if &i.app != app {
                    return None;
                }
                let badge = multiple.then_some(i.ordinal);
                (std::mem::replace(&mut i.badge, badge) != badge).then_some(WindowHandle(handle))
            })
            .collect::<Vec<_>>()
    });
    for icon in changed {
        redraw_icon(icon);
    }
}

fn paint_icon(window: HWND, rect: Rect, icon: HICON, look: Appearance) -> Result<Vec<bool>> {
    unsafe {
        let screen = GetDC(HWND::default());
        let result = paint_with_screen_dc(window, rect, icon, screen, look);
        let _ = ReleaseDC(HWND::default(), screen);
        result
    }
}

unsafe fn paint_with_screen_dc(
    window: HWND,
    rect: Rect,
    icon: HICON,
    screen: HDC,
    look: Appearance,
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
    if let Some(ordinal) = look.badge {
        draw_number(pixels, size, look.dock, ordinal);
    }
    if let Some(edge) = look.dock.filter(|_| !look.revealed) {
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
            SourceConstantAlpha: look.alpha,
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

fn rounded(dx: f32, dy: f32, half: f32, ratio: f32) -> f32 {
    let radius = half * 0.32;
    let qx = dx - half * ratio + radius;
    let qy = dy - half * ratio + radius;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius
}

fn tile_distance(point: Point, size: i32) -> f32 {
    let half = size as f32 / 2.0;
    rounded(
        (point.x as f32 + 0.5 - half).abs(),
        (point.y as f32 + 0.5 - half).abs(),
        half,
        0.86,
    )
}

// Small opaque badge with a DPI-scaled digit raster. Draw before tucking: the
// chosen corner is on the retained half, so the entire badge moves with it.
fn draw_number(pixels: &mut [u32], size: i32, edge: Option<Edge>, ordinal: u32) {
    const DIGITS: [[u8; 5]; 10] = [
        [7, 5, 5, 5, 7],
        [2, 6, 2, 2, 7],
        [7, 1, 7, 4, 7],
        [7, 1, 7, 1, 7],
        [5, 5, 7, 1, 1],
        [7, 4, 7, 1, 7],
        [7, 4, 7, 5, 7],
        [7, 1, 1, 1, 1],
        [7, 5, 7, 5, 7],
        [7, 5, 7, 1, 7],
    ];
    let text = ordinal.to_string();
    let glyph_width = text.len() as i32 * 4 + 1;
    let unit = (size / 32).max(1).min((size / 2 - 2) / glyph_width);
    if unit == 0 {
        return;
    }
    let width = glyph_width * unit;
    let height = 7 * unit;
    let left = match edge {
        Some(Edge::Left) => size * 73 / 100 - width / 2,
        _ => size * 27 / 100 - width / 2,
    };
    let top = match edge {
        Some(Edge::Bottom) => size * 27 / 100 - height / 2,
        _ => size * 74 / 100 - height / 2,
    };
    for y in 0..height {
        for x in 0..width {
            if (y == 0 || y == height - 1) && (x == 0 || x == width - 1) {
                continue;
            }
            let column = x / unit - 1;
            let row = y / unit - 1;
            let white = column >= 0
                && (0..5).contains(&row)
                && column % 4 < 3
                && text
                    .as_bytes()
                    .get((column / 4) as usize)
                    .is_some_and(|digit| {
                        DIGITS[(digit - b'0') as usize][row as usize] & (4 >> (column % 4)) != 0
                    });
            pixels[((top + y) * size + left + x) as usize] =
                if white { 0xFFFF_FFFF } else { 0xFF23_2932 };
        }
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
        let coverage = (0.5 - rounded(dx, dy, half, 0.86)).clamp(0.0, 1.0);
        let highlight = (0.5 - rounded(dx, dy, half, 0.81)).clamp(0.0, 1.0);
        let shadow_y = (y as f32 + 0.5 - half * 1.07).abs();
        let shadow =
            ((half * 0.12 - rounded(dx, shadow_y, half, 0.86)) / (half * 0.20)).clamp(0.0, 1.0);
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
    fn avoidance_uses_the_smaller_tile_and_only_triggers_at_seventy_percent() {
        let large = rect_at(Point { x: 0, y: 0 }, 40);
        let below = rect_at(Point { x: 27, y: 0 }, 20);
        let exactly = rect_at(Point { x: 26, y: 0 }, 20);
        assert!(!substantially_overlaps(large, below));
        assert!(substantially_overlaps(large, exactly));
        assert!(substantially_overlaps(exactly, large));
        let area = rect_at(Point { x: 0, y: 0 }, 160);
        assert_eq!(avoid_overlap(large, None, area, 6, &[below]), large);
        assert_eq!(avoid_overlap(large, None, area, 6, &[]), large);
    }

    #[test]
    #[ignore = "manual release-mode latency measurement"]
    fn measure_avoidance_with_thirty_icons() {
        let area = Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let icons: Vec<_> = (0..30)
            .map(|i| {
                rect_at(
                    Point {
                        x: 200 + i * 43,
                        y: 150 + (i * 71) % 750,
                    },
                    44,
                )
            })
            .collect();
        let mut times = Vec::with_capacity(1000);
        for i in 0..1100 {
            let preferred = icons[i % icons.len()];
            let start = Instant::now();
            let placed = std::hint::black_box(avoid_overlap(preferred, None, area, 6, &icons));
            let ns = start.elapsed().as_nanos();
            assert!(!icons.iter().any(|&r| substantially_overlaps(placed, r)));
            if i >= 100 {
                times.push(ns);
            }
        }
        times.sort_unstable();
        println!(
            "30 icons / 1000 collisions: median {} ns, p95 {} ns",
            times[499], times[949]
        );
    }

    #[test]
    fn avoidance_prefers_same_edge_then_uses_the_nearest_slot_on_the_same_monitor() {
        let area = Rect {
            left: -1920,
            top: 50,
            right: 0,
            bottom: 580,
        };
        let size = scale(44, 144);
        let gap = scale(GAP, 144);
        assert_eq!(gap, 9);
        let placed = rect_at(
            Point {
                x: area.left,
                y: 180,
            },
            size,
        );
        let preferred = rect_at(
            Point {
                x: area.left,
                y: 190,
            },
            size,
        );
        let second = avoid_overlap(preferred, Some(Edge::Left), area, gap, &[placed]);
        assert_eq!(second.left, area.left);
        assert_eq!(second.top, placed.bottom + gap);
        let wide_blocker = Rect {
            left: area.left,
            top: area.top,
            right: area.left + size,
            bottom: area.bottom,
        };
        let second = avoid_overlap(preferred, Some(Edge::Left), area, gap, &[wide_blocker]);
        assert_eq!(second.left, wide_blocker.right + gap);
        assert_eq!(second.top, preferred.top);
        // A completely full monitor keeps the chosen position instead of
        // moving another icon, crossing monitors, or refusing to stash.
        assert_eq!(
            avoid_overlap(preferred, Some(Edge::Left), area, gap, &[area]),
            preferred
        );
        let unplugged = clamped_icon(Point { x: -2000, y: 2400 }, size, area).unwrap();
        assert_eq!(unplugged.left, area.left);
        assert_eq!(unplugged.bottom, area.bottom);
    }

    #[test]
    fn opacity_reverses_from_the_presented_alpha_and_reaches_each_exact_endpoint() {
        let start = Instant::now();
        let fade_in = Fade {
            from: 128,
            to: 255,
            start,
            duration: FADE_IN,
        };
        let halfway = start + Duration::from_millis(50);
        assert_eq!(fade_in.sample(halfway), (192, false));
        assert_eq!(
            fade_in.sample(start + Duration::from_millis(100)),
            (255, true)
        );
        let fade_out = Fade {
            from: fade_in.sample(halfway).0,
            to: 128,
            start: halfway,
            duration: FADE_OUT,
        };
        assert_eq!(fade_out.sample(halfway), (192, false));
        assert_eq!(
            fade_out.sample(halfway + Duration::from_millis(75)),
            (160, false)
        );
        assert_eq!(
            fade_out.sample(halfway + Duration::from_millis(150)),
            (128, true)
        );
    }

    #[test]
    fn app_identity_is_case_insensitive_and_does_not_merge_different_executable_paths() {
        let name = |path: &str| path.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
        let identity =
            |handle, pid, path: &str| app_identity(WindowHandle(handle), pid, Some(&name(path)));
        assert_eq!(
            identity(1, 1, r"C:\Apps\Example.exe"),
            identity(2, 2, r"c:\apps\example.EXE")
        );
        assert_ne!(
            identity(1, 1, r"C:\Apps\Example.exe"),
            identity(2, 2, r"D:\Apps\Example.exe")
        );
        assert_eq!(
            app_identity(WindowHandle(1), 20, None),
            app_identity(WindowHandle(2), 20, None)
        );
        assert_ne!(
            app_identity(WindowHandle(1), 0, None),
            app_identity(WindowHandle(2), 0, None)
        );
    }

    #[test]
    fn isolated_native_icons_keep_ordinals_and_only_move_the_new_icon() {
        use super::super::native_test_windows::{IsolatedDesktop, TestWindow};
        let _desktop = IsolatedDesktop::new();
        struct IconHost(HWND);
        impl Drop for IconHost {
            fn drop(&mut self) {
                for icon in icon_handles() {
                    remove_icon(icon);
                }
                unsafe {
                    let _ = DestroyWindow(self.0);
                }
            }
        }
        let _host = IconHost(create_control().unwrap());
        let anchor = Rect {
            left: 110,
            top: 150,
            right: 410,
            bottom: 280,
        };
        let targets = [
            TestWindow::new("first"),
            TestWindow::new("second"),
            TestWindow::new("third"),
        ];
        let create = |index: usize| {
            create_icon(
                Key {
                    target: targets[index].handle(),
                    generation: index + 1,
                },
                anchor,
                44,
                "example",
                IconHit::default(),
            )
            .unwrap()
        };
        let status = |icon| with_icon(icon, |i| (i.rect, i.badge)).unwrap();
        let first = create(0);
        let (original, badge) = status(first);
        assert_eq!(badge, None);
        let second = create(1);
        assert_eq!(status(first), (original, Some(1)));
        let (second_position, number) = status(second);
        assert_eq!(number, Some(2));
        assert_ne!(second_position, original);
        remove_icon(first);
        assert_eq!(status(second), (second_position, None));

        UI.with(|ui| ui.borrow_mut().config.auto_avoid = false);
        let first = create(0);
        let third = create(2);
        assert_eq!(status(second), (second_position, Some(2)));
        assert_eq!(status(first), (original, Some(3)));
        assert_eq!(status(third), (original, Some(4)));
        assert!(targets
            .iter()
            .all(|target| unsafe { !IsIconic(hwnd(target.handle())).as_bool() }));
    }

    #[test]
    fn number_survives_each_tuck_without_touching_the_close_target() {
        for size in [40, 44, 66, 95, 144] {
            for edge in [
                None,
                Some(Edge::Left),
                Some(Edge::Right),
                Some(Edge::Top),
                Some(Edge::Bottom),
            ] {
                let mut pixels = vec![0; (size * size) as usize];
                draw_number(&mut pixels, size, edge, 48);
                let points = pixels.iter().enumerate().filter(|(_, pixel)| **pixel != 0);
                assert!(points.clone().all(|(i, _)| !close_hit(
                    Point {
                        x: i as i32 % size,
                        y: i as i32 / size
                    },
                    size
                )));
                let count = points.count();
                assert!(count > 0);
                if let Some(edge) = edge {
                    tuck_pixels(&mut pixels, size as usize, edge);
                    assert_eq!(pixels.iter().filter(|pixel| **pixel != 0).count(), count);
                }
            }
        }
    }

    #[test]
    fn native_menu_does_not_mix_languages() {
        let labels =
            |english| menu_labels(english).map(|label| unsafe { label.to_string().unwrap() });
        assert_eq!(labels(false), ["恢复此窗口", "恢复全部窗口"]);
        assert_eq!(labels(true), ["Restore this window", "Restore all windows"]);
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
        assert!(hit.title_at(Point { x: 5, y: 22 }, size));
        assert!(!hit.title_at(Point { x: 22, y: 22 }, size));
        assert!(!hit.title_at(Point { x: 0, y: 0 }, size));
        assert!(!hit.title_at(close_center(size), size));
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
