use std::cell::{Cell, RefCell};

use jtb_core::buttons::{
    bar_layout_with_plan, close_rect, hit_test, plan_widgets, row_rect, tray_icon_rect, BarLayout,
};
use jtb_core::config::{BarConfig, Button, Config, RendererKind, TitleScroll};
use jtb_core::layout::{corner_insets, edge_offsets, Slot};
use jtb_core::lens::{drag_block_range, overhang_px, DragSprings, SphericalLens};
use jtb_core::scene::{
    build_scene_with_widgets, hot_tint, start_art_size, ButtonView, Color, Drag, StartView,
    HOT_PLAIN,
};
use jtb_core::scroll::TitleScroller;
use jtb_core::tray::{Mouse, Side};
use jtb_core::Edge;
use jtb_ui::{D2dRenderer, D3dRenderer, Renderer};
use jtb_win::appbar::AppBar;
use jtb_win::dragdrop::DropEvents;
use windows::core::{w, Result};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, CombineRgn, CreateRectRgn, DeleteObject, InvalidateRect, ScreenToClient,
    SetWindowRgn, ValidateRect, RGN_OR,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VK_CONTROL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowRect, KillTimer,
    LoadCursorW, RegisterClassW, RegisterWindowMessageW, SetTimer, SetWindowPos, ShowWindow,
    HTCLIENT, HTNOWHERE, HWND_TOPMOST, IDC_ARROW, MA_NOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SW_SHOWNOACTIVATE, WM_ACTIVATE, WM_CAPTURECHANGED, WM_ERASEBKGND, WM_KEYDOWN,
    WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEACTIVATE,
    WM_MOUSEMOVE, WM_NCHITTEST, WM_PAINT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SIZE, WM_TIMER,
    WM_WINDOWPOSCHANGED, WNDCLASSW, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};

use crate::{log, reveal};

const WM_MOUSELEAVE: u32 = 0x02A3;

/// Repaints the Start button while its hot frame fades in or out.
const VK_ESCAPE: usize = 0x1B;
const TIMER_START_FADE: usize = 1;
const FADE_TICK_MS: u32 = 30;
/// Fraction of the fade done per tick: 30 ms of 300 ms, as in Open-Shell.
const FADE_STEP: f32 = 0.1;
/// Slides the close button of the hovered window button in and out.
const TIMER_CLOSE_SLIDE: usize = 2;
const CLOSE_TICK_MS: u32 = 15;
/// Fraction of the slide done per tick.
const CLOSE_STEP: f32 = 0.2;
/// The close button takes clicks and highlights once this much of it has slid in.
const CLOSE_ACTIVE_FROM: f32 = 0.5;
/// Times a drag from another program resting on a button, and then the revealed window.
const TIMER_DROP_HOVER: usize = 3;
const TIMER_REVEAL_WATCH: usize = 4;
/// How long a drag rests on a button before its window is brought up.
const DROP_HOVER_MS: u32 = 500;
/// Advances scrolling titles on task buttons.
const TIMER_TITLE_SCROLL: usize = 5;
const SCROLL_TICK_MS: u32 = 30;
/// Drives the 3D spherical zoom and sticky rebounce spring.
const TIMER_LENS: usize = 6;
const LENS_TICK_MS: u32 = 16;
/// Drives the push-aside wobble-rebounce springs during button drag-and-drop.
const TIMER_DRAG_SPRING: usize = 7;
const DRAG_TICK_MS: u32 = 16;

struct BarWindow {
    hwnd: HWND,
    /// Position in `Config::bars`.
    index: usize,
    bar: AppBar,
    background: Color,
    aero: bool,
    /// The blurred window under an Aero bar that is larger than the bar itself.
    backdrop: Option<HWND>,
    /// The pointer over the bar, in bar pixels; the hot-track glow follows it.
    pointer: Option<(f32, f32)>,
    /// Show only the windows on this monitor; `None` shows all.
    task_monitor: Option<RECT>,
    /// Button under the mouse, and whether a `WM_MOUSELEAVE` is already requested.
    hover: Option<usize>,
    /// Notification area icon under the mouse.
    tray_hover: Option<usize>,
    tracking: bool,
    /// Button index and position where the left button went down, and whether it became a drag.
    press: Option<(usize, i32, i32)>,
    drag_pos: Option<(i32, i32)>,
    dragging: bool,
    link_drag: bool,
    /// Button under a drag coming from another program.
    drop_over: Option<usize>,
    /// How much of the Start button's hot frame is mixed in, 0 to 1.
    start_blend: f32,
    /// The button the close button is on (or sliding out of), and how far it has slid in, 0 to 1.
    close_row: Option<usize>,
    close_slide: f32,
    /// The button the close button should be on: the hovered one, when it is a window.
    close_want: Option<usize>,
    close_hot: bool,
    /// The button whose close button the left button went down on.
    close_press: Option<usize>,
    title_scroll: TitleScroll,
    scroller: TitleScroller,
    scroll_timer: bool,
    scroll_last_tick: Option<std::time::Instant>,
    overhang: i32,
    region_rects: Vec<(i32, i32, i32, i32)>,
    renderer_kind: RendererKind,
    lens: SphericalLens,
    lens_timer: bool,
    lens_last_tick: Option<std::time::Instant>,
    drag_springs: DragSprings,
    drag_timer: bool,
    drag_last_tick: Option<std::time::Instant>,
    renderer: Option<Box<dyn Renderer>>,
}

thread_local! {
    static BARS: RefCell<Vec<BarWindow>> = const { RefCell::new(Vec::new()) };
    static BEHIND_FULLSCREEN: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
    static LAST_FULLSCREEN: Cell<Option<std::time::Instant>> = const { Cell::new(None) };
    static RESERVE_TICKS: Cell<u32> = const { Cell::new(0) };
    static RESERVE_TRIES: Cell<u32> = const { Cell::new(0) };
    /// The bar whose window polls a revealed window; one reveal runs at a time.
    static WATCH: Cell<Option<HWND>> = const { Cell::new(None) };
}

/// A bar to create: its config, the monitor index it resolved to, and that monitor's rect.
pub struct Planned {
    /// Position in `Config::bars`.
    pub index: usize,
    pub config: BarConfig,
    pub monitor_index: usize,
    pub monitor_rect: RECT,
}

pub fn register_class() -> Result<()> {
    unsafe {
        let class = WNDCLASSW {
            hInstance: GetModuleHandleW(None)?.into(),
            lpszClassName: w!("JustTheBar"),
            lpfnWndProc: Some(wnd_proc),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassW(&class);
    }
    Ok(())
}

/// Creates all bars. Windows are made first, at their monitor's origin, so each one reports that
/// monitor's dpi; only then are thicknesses known and the corners can be shared out.
/// With `flush`, bars sit at the monitor edge even though the system keeps Explorer's hidden
/// taskbar space reserved there; that strip cannot be reclaimed (SPI_SETWORKAREA is refused).
pub fn build(planned: Vec<Planned>, flush: bool, config: &Config) {
    let renderer_kind = config.appearance.renderer;
    let mut windows = Vec::new();
    for plan in planned {
        match create_window(&plan, renderer_kind) {
            Ok(hwnd) => {
                let dpi = unsafe { GetDpiForWindow(hwnd) } as i32;
                let thickness = plan.config.size as i32 * dpi / 96;
                let overhang = match renderer_kind {
                    RendererKind::D2d => 0,
                    RendererKind::D3d => overhang_px(dpi as f32 / 96.0),
                };
                windows.push((hwnd, plan, thickness, overhang));
            }
            Err(e) => log(&format!("create bar window failed: {e}")),
        }
    }
    let slots: Vec<Slot> = windows
        .iter()
        .map(|(_, plan, thickness, _)| Slot {
            monitor: plan.monitor_index,
            edge: plan.config.edge,
            thickness: *thickness,
        })
        .collect();
    let insets = corner_insets(&slots);
    let offsets = edge_offsets(&slots);
    for (((hwnd, plan, thickness, overhang), insets), offset) in
        windows.into_iter().zip(insets).zip(offsets)
    {
        let (bar, info) = AppBar::register(
            hwnd,
            plan.config.edge,
            thickness,
            overhang,
            plan.monitor_rect,
            insets,
            flush.then_some(offset),
        );
        log(&format!(
            "bar monitor={} edge={:?} thickness={thickness} overhang={overhang} {info} work={:?}",
            plan.monitor_index,
            plan.config.edge,
            jtb_win::explorer::work_area()
        ));
        // Without the blur the bar stays opaque: clear glass would leave the titles unreadable.
        let mut backdrop = None;
        let aero = config.appearance.aero
            && if overhang > 0 {
                jtb_win::glass::create_backdrop().map(|w| backdrop = Some(w))
            } else {
                jtb_win::glass::blur_behind(hwnd)
            }
            .map_err(|e| log(&format!("aero: {e}")))
            .is_ok();
        let (width, height) = client_size(hwnd);
        let created: Result<Box<dyn Renderer>> = match renderer_kind {
            RendererKind::D2d => D2dRenderer::new(hwnd, width, height, aero)
                .map(|r| Box::new(r) as Box<dyn Renderer>),
            RendererKind::D3d => D3dRenderer::new(hwnd, width, height, plan.config.edge, overhang)
                .map(|r| Box::new(r) as Box<dyn Renderer>),
        };
        let renderer = match created {
            Ok(renderer) => Some(renderer),
            Err(e) => {
                log(&format!("renderer init failed: {e}"));
                None
            }
        };
        BARS.with_borrow_mut(|bars| {
            bars.push(BarWindow {
                hwnd,
                index: plan.index,
                bar,
                background: config.appearance.bar_color.0,
                aero,
                backdrop,
                pointer: None,
                task_monitor: config.tasks.per_monitor.then_some(plan.monitor_rect),
                hover: None,
                tray_hover: None,
                tracking: false,
                press: None,
                drag_pos: None,
                dragging: false,
                link_drag: false,
                drop_over: None,
                start_blend: 0.0,
                close_row: None,
                close_slide: 0.0,
                close_want: None,
                close_hot: false,
                close_press: None,
                title_scroll: config.tasks.title_scroll,
                scroller: TitleScroller::default(),
                scroll_timer: false,
                scroll_last_tick: None,
                overhang,
                region_rects: Vec::new(),
                renderer_kind,
                lens: SphericalLens::default(),
                lens_timer: false,
                lens_last_tick: None,
                drag_springs: DragSprings::default(),
                drag_timer: false,
                drag_last_tick: None,
                renderer,
            })
        });
        let events = DropEvents {
            over: drag_over,
            leave: drag_left,
            dropped: files_dropped,
        };
        if let Err(e) = jtb_win::dragdrop::register(hwnd, events) {
            log(&format!("drop target not registered: {e}"));
        }
        sync_window_region(hwnd, bar);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        follow_backdrop(hwnd);
    }
}

/// Keeps the backdrop on the bar's own strip and right under its window.
fn follow_backdrop(hwnd: HWND) {
    let found = BARS.with_borrow(|bars| {
        let entry = bars.iter().find(|b| b.hwnd == hwnd)?;
        Some((entry.backdrop?, entry.bar.edge(), entry.overhang))
    });
    let Some((backdrop, edge, overhang)) = found else {
        return;
    };
    let origin = bar_screen_origin(hwnd, edge);
    let (width, height) = bar_client_size(hwnd, edge, overhang);
    let rect = RECT {
        left: origin.x,
        top: origin.y,
        right: origin.x + width as i32,
        bottom: origin.y + height as i32,
    };
    jtb_win::glass::place_backdrop(backdrop, hwnd, rect);
}

fn create_window(plan: &Planned, renderer_kind: RendererKind) -> Result<HWND> {
    let mut ex_style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    if renderer_kind == RendererKind::D3d {
        ex_style |= WS_EX_NOREDIRECTIONBITMAP;
    }
    unsafe {
        CreateWindowExW(
            ex_style,
            w!("JustTheBar"),
            w!("justthebar"),
            WS_POPUP,
            plan.monitor_rect.left,
            plan.monitor_rect.top,
            1,
            1,
            None,
            None,
            Some(GetModuleHandleW(None)?.into()),
            None,
        )
    }
}

pub fn any() -> bool {
    BARS.with_borrow(|bars| !bars.is_empty())
}

/// Unregisters every appbar and closes its window.
pub fn destroy_all() {
    let bars = BARS.take();
    WATCH.set(None);
    reveal::forget();
    for BarWindow {
        hwnd,
        bar,
        renderer,
        backdrop,
        ..
    } in bars
    {
        drop(renderer);
        if let Some(backdrop) = backdrop {
            jtb_win::glass::destroy_backdrop(backdrop);
        }
        jtb_win::dragdrop::revoke(hwnd);
        bar.remove();
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
}

/// Explorer's taskbar and our bars are all topmost, so touching the taskbar raises it over a bar.
pub fn keep_above_explorer() {
    let hwnds: Vec<HWND> = BARS.with_borrow(|bars| bars.iter().map(|b| b.hwnd).collect());
    for &hwnd in &hwnds {
        if BEHIND_FULLSCREEN.with_borrow(|hidden| hidden.contains(&hwnd)) {
            continue;
        }
        if jtb_win::explorer::tray_above(hwnd, &hwnds) {
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }
}

/// Puts the bars on a monitor that a fullscreen window covers behind it, and back on top when
/// the window goes. Returns a line for the log when a bar changed sides.
pub fn follow_fullscreen() -> Option<String> {
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, GWL_EXSTYLE, HWND_BOTTOM, WS_EX_TOPMOST,
    };
    let hwnds: Vec<HWND> = BARS.with_borrow(|bars| bars.iter().map(|b| b.hwnd).collect());
    let covered = jtb_win::fullscreen::covered_monitor(&hwnds);
    let mut line = None;
    for &hwnd in &hwnds {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
        if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            continue;
        }
        let behind = covered == Some(info.rcMonitor);
        let was = BEHIND_FULLSCREEN.with_borrow(|hidden| hidden.contains(&hwnd));
        let topmost = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0 != 0;
        // Recorded before the window moves so the z-order change itself is not reported to Explorer.
        if behind && !was {
            BEHIND_FULLSCREEN.with_borrow_mut(|hidden| hidden.push(hwnd));
        }
        if behind && (!was || topmost) {
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_BOTTOM),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        } else if !behind && was {
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
        if behind != was {
            if !behind {
                BEHIND_FULLSCREEN.with_borrow_mut(|hidden| hidden.retain(|h| *h != hwnd));
            }
            line = Some(format!(
                "fullscreen: bar {:#x} {} on monitor {:?}; {}",
                hwnd.0 as usize,
                if behind {
                    "stepped back"
                } else {
                    "back on top"
                },
                info.rcMonitor,
                jtb_win::fullscreen::describe_foreground()
            ));
        }
    }
    line
}

/// True while a fullscreen window covers a monitor that has a bar, and for a few seconds after:
/// a game's window keeps losing and regaining the foreground while it starts, and shell changes
/// made in those gaps (new work areas, bars made again) upset it.
pub fn fullscreen_active() -> bool {
    let now = BEHIND_FULLSCREEN.with_borrow(|hidden| !hidden.is_empty());
    if now {
        LAST_FULLSCREEN.set(Some(std::time::Instant::now()));
    }
    now || LAST_FULLSCREEN
        .get()
        .is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(6))
}

/// Windows can reset the work area behind the bars' backs (a display change makes Explorer
/// recompute it), after which maximized windows cover the bars. Checks every few seconds that each
/// bar's strip is outside its monitor's work area; if not, reserves it again, first with a new
/// position and, when that did not help, by removing the registration and making it again. Returns a line for the log.
pub fn ensure_reserved() -> Option<String> {
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    const CHECK_EVERY_TICKS: u32 = 10;
    if fullscreen_active() {
        return None;
    }
    let ticks = RESERVE_TICKS.get() + 1;
    RESERVE_TICKS.set(ticks % CHECK_EVERY_TICKS);
    if !ticks.is_multiple_of(CHECK_EVERY_TICKS) {
        return None;
    }
    let bars: Vec<(HWND, AppBar)> =
        BARS.with_borrow(|bars| bars.iter().map(|b| (b.hwnd, b.bar)).collect());
    let mut unreserved = Vec::new();
    for (hwnd, bar) in bars {
        let mut rect = RECT::default();
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
        if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err()
            || !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool()
        {
            continue;
        }
        let rect = bar.reserved_rect(rect);
        let work = info.rcWork;
        let overlap_x = rect.right.min(work.right) - rect.left.max(work.left);
        let overlap_y = rect.bottom.min(work.bottom) - rect.top.max(work.top);
        if overlap_x > 8 && overlap_y > 8 {
            unreserved.push((bar, rect, work, info.rcMonitor));
        }
    }
    if unreserved.is_empty() {
        RESERVE_TRIES.set(0);
        return None;
    }
    let tries = RESERVE_TRIES.get();
    RESERVE_TRIES.set(tries + 1);
    // After a few failures, only look again every 30 s.
    if tries >= 6 && !tries.is_multiple_of(15) {
        return None;
    }
    let probe_window = BARS.with_borrow(|bars| bars.iter().map(|b| b.hwnd).collect::<Vec<_>>());
    let mut lines = Vec::new();
    for (bar, rect, work, monitor) in unreserved {
        let done = if tries == 0 {
            bar.set_pos()
        } else {
            bar.rebuild()
        };
        // Another window asks for the same edge: Explorer answers with a smaller rectangle only
        // when it holds this bar's registration.
        let other = probe_window
            .iter()
            .copied()
            .find(|w| *w != bar.window())
            .unwrap_or_default();
        let seen = bar.probe(other);
        lines.push(format!(
            "reserve: bar {rect:?} lies inside the work area {work:?}, reserved again (try {}): {done}; monitor {monitor:?}, another window asking for the edge gets {seen:?}",
            tries + 1
        ));
    }
    Some(lines.join("\n"))
}

pub fn invalidate_all() {
    let hwnds: Vec<HWND> = BARS.with_borrow(|bars| bars.iter().map(|b| b.hwnd).collect());
    for hwnd in hwnds {
        if BEHIND_FULLSCREEN.with_borrow(|hidden| hidden.contains(&hwnd)) {
            continue;
        }
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

/// Where the flyout of a widget clicked just now belongs: the bar under the cursor.
pub fn flyout_anchor() -> Option<jtb_win::flyout::Anchor> {
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect};
    let mut click = POINT::default();
    unsafe { GetCursorPos(&mut click) }.ok()?;
    BARS.with_borrow(|bars| {
        bars.iter().find_map(|b| {
            let mut bar = RECT::default();
            unsafe { GetWindowRect(b.hwnd, &mut bar) }.ok()?;
            let bar = b.bar.reserved_rect(bar);
            let inside = click.x >= bar.left
                && click.x < bar.right
                && click.y >= bar.top
                && click.y < bar.bottom;
            if !inside {
                return None;
            }
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let monitor = unsafe { MonitorFromWindow(b.hwnd, MONITOR_DEFAULTTONEAREST) };
            unsafe { GetMonitorInfoW(monitor, &mut info) }.ok().ok()?;
            Some(jtb_win::flyout::Anchor {
                window: b.hwnd,
                edge: b.bar.edge(),
                bar,
                monitor: info.rcMonitor,
                click,
            })
        })
    })
}

/// A lone press of the Windows key: opens the Start menu from the Start button of the bar on the
/// monitor under the cursor, or of the first bar when none is there.
pub fn press_start_at_cursor() {
    use windows::Win32::Graphics::Gdi::{
        MonitorFromPoint, MonitorFromWindow, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut cursor = POINT::default();
    let _ = unsafe { GetCursorPos(&mut cursor) };
    let monitor = unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST) };
    let Some((hwnd, bar)) = BARS.with_borrow(|bars| {
        bars.iter()
            .find(|b| unsafe { MonitorFromWindow(b.hwnd, MONITOR_DEFAULTTONEAREST) } == monitor)
            .or(bars.first())
            .map(|b| (b.hwnd, b.bar))
    }) else {
        return;
    };
    if crate::start_enabled() {
        crate::note_start_press(false);
        note_start_rect(hwnd, bar);
        crate::click_row(task_monitor_of(hwnd), 0, Button::Left);
    }
}

fn bar_for(hwnd: HWND) -> Option<AppBar> {
    BARS.with_borrow(|bars| bars.iter().find(|b| b.hwnd == hwnd).map(|b| b.bar))
}

fn task_monitor_of(hwnd: HWND) -> Option<RECT> {
    BARS.with_borrow(|bars| {
        bars.iter()
            .find(|b| b.hwnd == hwnd)
            .and_then(|b| b.task_monitor)
    })
}

fn background_of(hwnd: HWND) -> Color {
    BARS.with_borrow(|bars| {
        bars.iter()
            .find(|b| b.hwnd == hwnd)
            .map_or(Color::rgb(0.0, 0.0, 0.0), |b| b.background)
    })
}

fn client_size(hwnd: HWND) -> (u32, u32) {
    let mut rc = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut rc);
    }
    (
        (rc.right - rc.left).max(1) as u32,
        (rc.bottom - rc.top).max(1) as u32,
    )
}

fn overhang_of(hwnd: HWND) -> i32 {
    BARS.with_borrow(|bars| {
        bars.iter()
            .find(|b| b.hwnd == hwnd)
            .map_or(0, |b| b.overhang)
    })
}

fn bar_origin(edge: Edge, overhang: i32) -> (i32, i32) {
    match edge {
        Edge::Bottom => (0, overhang),
        Edge::Right => (overhang, 0),
        Edge::Top | Edge::Left => (0, 0),
    }
}

fn apply_window_region(hwnd: HWND, rects: &[(i32, i32, i32, i32)]) {
    let Some(&(x1, y1, x2, y2)) = rects.first() else {
        return;
    };
    unsafe {
        let total = CreateRectRgn(x1, y1, x2, y2);
        if total.is_invalid() {
            return;
        }
        for &(rx1, ry1, rx2, ry2) in &rects[1..] {
            let part = CreateRectRgn(rx1, ry1, rx2, ry2);
            if !part.is_invalid() {
                let _ = CombineRgn(Some(total), Some(total), Some(part), RGN_OR);
                let _ = DeleteObject(part.into());
            }
        }
        // On success SetWindowRgn transfers ownership of `total` to the system.
        if SetWindowRgn(hwnd, Some(total), false) == 0 {
            let _ = DeleteObject(total.into());
        }
    }
}

fn sync_window_region(hwnd: HWND, bar: AppBar) {
    let overhang = overhang_of(hwnd);
    if overhang <= 0 {
        return;
    }
    let (bar_w, bar_h) = bar_client_size(hwnd, bar.edge(), overhang);
    let (ox, oy) = bar_origin(bar.edge(), overhang);
    let next = BARS.with_borrow_mut(|bars| {
        let entry = bars.iter_mut().find(|b| b.hwnd == hwnd)?;
        let rects = entry.lens.window_region_rects(
            bar.edge(),
            bar_w as f32,
            bar_h as f32,
            overhang as f32,
            ox,
            oy,
        );
        if rects == entry.region_rects {
            None
        } else {
            entry.region_rects = rects.clone();
            Some(rects)
        }
    });
    if let Some(rects) = next {
        apply_window_region(hwnd, &rects);
    }
}

fn bar_client_size(hwnd: HWND, edge: Edge, overhang: i32) -> (u32, u32) {
    let (w, h) = client_size(hwnd);
    let over = overhang.max(0) as u32;
    if edge.is_horizontal() {
        (w, h.saturating_sub(over).max(1))
    } else {
        (w.saturating_sub(over).max(1), h)
    }
}

fn bar_screen_origin(hwnd: HWND, edge: Edge) -> POINT {
    let mut origin = POINT { x: 0, y: 0 };
    unsafe {
        let _ = ClientToScreen(hwnd, &mut origin);
    }
    let (ox, oy) = bar_origin(edge, overhang_of(hwnd));
    POINT {
        x: origin.x + ox,
        y: origin.y + oy,
    }
}

fn bar_point_of(hwnd: HWND, edge: Edge, lparam: LPARAM) -> (i32, i32) {
    let (x, y) = point_of(lparam);
    let (ox, oy) = bar_origin(edge, overhang_of(hwnd));
    (x - ox, y - oy)
}

/// Runs `f` on the bar's renderer. The renderer is taken out of `BARS` meanwhile, because drawing
/// can dispatch nested messages (appbar notifications) that borrow `BARS` again.
fn with_renderer(hwnd: HWND, f: impl FnOnce(&mut dyn Renderer) -> Result<()>) {
    let taken = BARS.with_borrow_mut(|bars| {
        bars.iter_mut()
            .find(|b| b.hwnd == hwnd)
            .and_then(|b| b.renderer.take())
    });
    let Some(mut renderer) = taken else {
        return;
    };
    let result = f(&mut *renderer);
    BARS.with_borrow_mut(|bars| {
        if let Some(bar) = bars.iter_mut().find(|b| b.hwnd == hwnd) {
            bar.renderer = Some(renderer);
        }
    });
    if let Err(e) = result {
        log(&format!("render failed: {e}"));
    }
}

fn paint(hwnd: HWND, bar: AppBar) {
    let overhang = overhang_of(hwnd);
    let (width, height) = bar_client_size(hwnd, bar.edge(), overhang);
    let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    let time = unsafe { GetLocalTime() };
    let clock_time = jtb_core::clock::Time {
        year: time.wYear,
        month: time.wMonth,
        weekday: time.wDayOfWeek,
        day: time.wDay,
        hour: time.wHour,
        minute: time.wMinute,
        second: time.wSecond,
    };
    let clock_fmt = crate::clock_format();
    let clock_lines = jtb_core::clock::render(&clock_fmt, &clock_time);
    let clock_extent = jtb_core::clock::extent(&clock_fmt, bar.edge().is_horizontal());
    let (hover, press, dragging, link_drag, drag_pos, blend, index, tray_hover, close) = BARS
        .with_borrow(|bars| {
            bars.iter()
                .find(|b| b.hwnd == hwnd)
                .map(|b| {
                    (
                        b.hover.or(b.drop_over),
                        b.press,
                        b.dragging,
                        b.link_drag,
                        b.drag_pos,
                        b.start_blend,
                        b.index,
                        b.tray_hover,
                        (b.close_row, b.close_slide, b.close_hot),
                    )
                })
                .unwrap_or((
                    None,
                    None,
                    false,
                    false,
                    None,
                    0.0,
                    0,
                    None,
                    (None, 0.0, false),
                ))
        });
    let dragged_from = press.filter(|_| dragging).map(|(from, _, _)| from);
    let link_drag = dragging && link_drag;
    let pressed = press.is_some_and(|(index, _, _)| index == 0);
    let monitor = task_monitor_of(hwnd);
    let link_target = dragged_from
        .filter(|_| link_drag)
        .and_then(|from| hover.filter(|to| crate::can_link(monitor, from, *to)));
    let tray_views = crate::tray_views(index, tray_hover);
    let widget_views = crate::widget_views(index, tray_views.len(), tray_hover);
    let row_rects = layout_of(hwnd, bar).rows;
    let raw_views = crate::bar_views(monitor);
    let drag_block = dragged_from
        .filter(|_| !link_drag)
        .map(|from| drag_block_range(&raw_views, from))
        .unwrap_or(0..0);
    let (start_drag_timer, start_lens_from_drag, drag_offsets) = BARS.with_borrow_mut(|bars| {
        let Some(entry) = bars.iter_mut().find(|b| b.hwnd == hwnd) else {
            return (false, false, Vec::new());
        };
        let nudged = entry.drag_springs.sync(
            &raw_views,
            &row_rects,
            bar.edge(),
            dragged_from,
            hover,
            link_drag,
        );
        let mut kick_lens = false;
        if entry.renderer_kind == RendererKind::D3d {
            for (idx, delta) in nudged {
                if raw_views.get(idx).is_some_and(|v| v.header) {
                    continue;
                }
                if let Some(rect) = row_rects.get(idx) {
                    let (dx, dy) = if bar.edge().is_horizontal() {
                        (delta.signum(), 0.0)
                    } else {
                        (0.0, delta.signum())
                    };
                    entry.lens.nudge_button(idx, *rect, dx, dy, 0.85, scale);
                    kick_lens = true;
                }
            }
        }
        let mut arm_drag = false;
        if entry.drag_springs.needs_tick() && !entry.drag_timer {
            entry.drag_timer = true;
            entry.drag_last_tick = Some(std::time::Instant::now());
            arm_drag = true;
        }
        let mut arm_lens = false;
        if kick_lens && entry.lens.needs_tick() && !entry.lens_timer {
            entry.lens_timer = true;
            entry.lens_last_tick = Some(std::time::Instant::now());
            arm_lens = true;
        }
        let offsets: Vec<(f32, f32, bool)> = (0..row_rects.len())
            .map(|i| {
                if drag_block.contains(&i) {
                    let (dx, dy) = match (press, drag_pos) {
                        (Some((_, px, py)), Some((mx, my))) => ((mx - px) as f32, (my - py) as f32),
                        _ => (0.0, 0.0),
                    };
                    let lift = match bar.edge() {
                        Edge::Bottom => (
                            dx,
                            -3.0 * scale + (dy * 0.2).clamp(-8.0 * scale, 4.0 * scale),
                        ),
                        Edge::Top => (
                            dx,
                            3.0 * scale + (dy * 0.2).clamp(-4.0 * scale, 8.0 * scale),
                        ),
                        Edge::Right => (
                            -3.0 * scale + (dx * 0.2).clamp(-8.0 * scale, 4.0 * scale),
                            dy,
                        ),
                        Edge::Left => (
                            3.0 * scale + (dx * 0.2).clamp(-4.0 * scale, 8.0 * scale),
                            dy,
                        ),
                    };
                    (lift.0, lift.1, true)
                } else {
                    let shift = entry.drag_springs.shift_for(i);
                    if bar.edge().is_horizontal() {
                        (shift, 0.0, false)
                    } else {
                        (0.0, shift, false)
                    }
                }
            })
            .collect();
        (arm_drag, arm_lens, offsets)
    });
    if start_drag_timer {
        unsafe {
            SetTimer(Some(hwnd), TIMER_DRAG_SPRING, DRAG_TICK_MS, None);
        }
    }
    let views: Vec<ButtonView> = raw_views
        .into_iter()
        .enumerate()
        .map(|(i, view)| {
            let is_start = view.start.is_some();
            let on_close = close.0 == Some(i);
            let (offset_x, offset_y, lifted) =
                drag_offsets.get(i).copied().unwrap_or((0.0, 0.0, false));
            ButtonView {
                close_slide: if on_close { close.1 } else { 0.0 },
                close_hot: on_close && close.2,
                hovered: hover == Some(i),
                active: view.active || (is_start && pressed),
                drag: if is_start && !link_drag {
                    Drag::None
                } else if let Some(from) = dragged_from {
                    if link_drag {
                        Drag::of_link(i, from, link_target)
                    } else if lifted {
                        Drag::Source
                    } else {
                        Drag::of(i, from, hover)
                    }
                } else {
                    Drag::None
                },
                offset_x,
                offset_y,
                lifted,
                start: view.start.map(|s| StartView {
                    blend,
                    pressed,
                    ..s
                }),
                ..view
            }
        })
        .collect();
    let button_count = views.len();
    let mut scene = build_scene_with_widgets(
        bar.edge(),
        width as f32,
        height as f32,
        scale,
        background_of(hwnd),
        &clock_lines,
        clock_extent,
        &views,
        &tray_views,
        &widget_views,
    );
    if BARS.with_borrow(|bars| bars.iter().any(|b| b.hwnd == hwnd && b.aero)) {
        scene.apply_aero(bar.edge(), width as f32, height as f32, scale);
    }
    let lit = hover.filter(|_| !dragging).and_then(|i| {
        let view = views.get(i).filter(|v| v.start.is_none())?;
        Some((view, row_rects.get(i)?))
    });
    if let Some((view, row)) = lit {
        let at = BARS.with_borrow(|bars| {
            // A drag from another program hovers a button without a pointer of ours.
            let entry = bars.iter().find(|b| b.hwnd == hwnd && b.hover.is_some());
            entry.and_then(|b| b.pointer)
        });
        let tint = view.icon.as_deref().map(hot_tint);
        let bounds = row_rect(bar.edge(), *row, view.child, scale);
        scene.hot_track(bounds, at, tint.unwrap_or(HOT_PLAIN), scale);
    }
    let mut timer_edge = None;
    let mut start_lens = start_lens_from_drag;
    with_renderer(hwnd, |r| {
        let mut overflows = Vec::new();
        for (label_idx, label) in scene.labels.iter().enumerate() {
            let Some(button_idx) = label.button else {
                continue;
            };
            let text_w = r.measure_text_width(scene.font_px * label.font_scale, &label.text)?;
            let box_w = (label.rect.right - label.rect.left).max(0.0);
            overflows.push((label_idx, button_idx, (text_w - box_w).max(0.0)));
        }
        timer_edge = BARS.with_borrow_mut(|bars| {
            let bar = bars.iter_mut().find(|b| b.hwnd == hwnd)?;
            bar.scroller.truncate(button_count);
            for (label_idx, button_idx, overflow) in overflows {
                let offset = bar.scroller.sync_button(
                    button_idx,
                    &scene.labels[label_idx].text,
                    overflow,
                    bar.hover == Some(button_idx),
                    bar.title_scroll,
                );
                scene.labels[label_idx].scroll_x = offset;
            }
            let want = bar.scroller.needs_timer(bar.title_scroll, bar.hover);
            if bar.renderer_kind == RendererKind::D3d {
                bar.lens.sync_states(&views, &row_rects, scale);
                if bar.lens.needs_tick() && !bar.lens_timer {
                    bar.lens_timer = true;
                    bar.lens_last_tick = Some(std::time::Instant::now());
                    start_lens = true;
                }
                scene.lenses = bar.lens.snapshots();
            }
            if want && !bar.scroll_timer {
                bar.scroll_timer = true;
                bar.scroll_last_tick = Some(std::time::Instant::now());
                Some(true)
            } else if !want && bar.scroll_timer {
                bar.scroll_timer = false;
                bar.scroll_last_tick = None;
                Some(false)
            } else {
                None
            }
        });
        r.draw(&scene)
    });
    match timer_edge {
        Some(true) => unsafe {
            SetTimer(Some(hwnd), TIMER_TITLE_SCROLL, SCROLL_TICK_MS, None);
        },
        Some(false) => unsafe {
            let _ = KillTimer(Some(hwnd), TIMER_TITLE_SCROLL);
        },
        None => {}
    }
    if start_lens {
        unsafe {
            SetTimer(Some(hwnd), TIMER_LENS, LENS_TICK_MS, None);
        }
    }
    sync_window_region(hwnd, bar);
}

/// Repaints as the pointer moves over a button, so that its glow keeps up.
fn follow_pointer(hwnd: HWND, bar: AppBar, button: Option<usize>, lparam: LPARAM) {
    let (x, y) = bar_point_of(hwnd, bar.edge(), lparam);
    let at = Some((x as f32, y as f32));
    let moved = BARS.with_borrow_mut(|bars| {
        let entry = bars.iter_mut().find(|b| b.hwnd == hwnd)?;
        Some(std::mem::replace(&mut entry.pointer, at) != at)
    });
    if button.is_some() && moved == Some(true) {
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

/// Updates the 3D spherical lens target on hover change/move and arms its 60fps timer.
fn update_lens_hover(hwnd: HWND, bar: AppBar, button: Option<usize>, lparam: LPARAM) {
    let button = button.filter(|&i| {
        !crate::bar_views(task_monitor_of(hwnd))
            .get(i)
            .is_some_and(|v| v.header)
    });
    let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    let (bx, by) = bar_point_of(hwnd, bar.edge(), lparam);
    let button_rect = button.and_then(|i| layout_of(hwnd, bar).rows.get(i).copied());
    let start_timer = BARS.with_borrow_mut(|bars| {
        let Some(entry) = bars.iter_mut().find(|b| b.hwnd == hwnd) else {
            return false;
        };
        if entry.renderer_kind != RendererKind::D3d {
            return false;
        }
        entry
            .lens
            .set_hover(button, button_rect, bx as f32, by as f32, scale);
        if entry.lens.needs_tick() && !entry.lens_timer {
            entry.lens_timer = true;
            entry.lens_last_tick = Some(std::time::Instant::now());
            true
        } else {
            false
        }
    });
    if start_timer {
        unsafe {
            SetTimer(Some(hwnd), TIMER_LENS, LENS_TICK_MS, None);
        }
    }
}

/// Advances push-aside drag springs and repaints until settled.
fn drag_spring_tick(hwnd: HWND) {
    let (repaint, stop_timer) = BARS.with_borrow_mut(|bars| {
        let Some(bar) = bars.iter_mut().find(|b| b.hwnd == hwnd) else {
            return (false, true);
        };
        if !bar.drag_timer {
            return (false, false);
        }
        let now = std::time::Instant::now();
        let dt = bar
            .drag_last_tick
            .replace(now)
            .map_or(0.0, |prev| now.duration_since(prev).as_secs_f32().min(0.25));
        let active = bar.drag_springs.step(dt);
        if !active {
            bar.drag_timer = false;
            bar.drag_last_tick = None;
        }
        (true, !active)
    });
    unsafe {
        if stop_timer {
            let _ = KillTimer(Some(hwnd), TIMER_DRAG_SPRING);
        }
        if repaint {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

/// Advances the 3D spherical lens spring physics and repaints until settled.
fn lens_tick(hwnd: HWND) {
    let (repaint, stop_timer) = BARS.with_borrow_mut(|bars| {
        let Some(bar) = bars.iter_mut().find(|b| b.hwnd == hwnd) else {
            return (false, true);
        };
        if !bar.lens_timer {
            return (false, false);
        }
        let now = std::time::Instant::now();
        let dt = bar
            .lens_last_tick
            .replace(now)
            .map_or(0.0, |prev| now.duration_since(prev).as_secs_f32().min(0.25));
        let active = bar.lens.step(dt);
        if !active {
            bar.lens_timer = false;
            bar.lens_last_tick = None;
        }
        (true, !active)
    });
    if let Some(bar) = bar_for(hwnd) {
        sync_window_region(hwnd, bar);
    }
    unsafe {
        if stop_timer {
            let _ = KillTimer(Some(hwnd), TIMER_LENS);
        }
        if repaint {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

/// Advances idle 15s ripple cooldowns on 3D bars and arms the lens timer when a stone ripple starts.
pub fn tick_ripples(dt_secs: f32) {
    let mut to_wake = Vec::new();
    BARS.with_borrow_mut(|bars| {
        for entry in bars.iter_mut() {
            if entry.renderer_kind == RendererKind::D3d
                && !entry.lens_timer
                && entry.lens.advance_ripples(dt_secs)
            {
                entry.lens_timer = true;
                entry.lens_last_tick = Some(std::time::Instant::now());
                to_wake.push(entry.hwnd);
            }
        }
    });
    for hwnd in to_wake {
        unsafe {
            SetTimer(Some(hwnd), TIMER_LENS, LENS_TICK_MS, None);
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

/// Advances scrolling button titles one tick and triggers a repaint when an offset moves.
fn scroll_tick(hwnd: HWND) {
    let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    let (changed, stop_timer) = BARS.with_borrow_mut(|bars| {
        let Some(bar) = bars.iter_mut().find(|b| b.hwnd == hwnd) else {
            return (false, true);
        };
        if !bar.scroll_timer {
            return (false, false);
        }
        let now = std::time::Instant::now();
        let dt = bar
            .scroll_last_tick
            .replace(now)
            .map_or(0.0, |prev| now.duration_since(prev).as_secs_f32().min(0.25));
        let changed = bar.scroller.tick(dt, bar.title_scroll, bar.hover, scale);
        let stop = !bar.scroller.needs_timer(bar.title_scroll, bar.hover);
        if stop {
            bar.scroll_timer = false;
            bar.scroll_last_tick = None;
        }
        (changed, stop)
    });
    unsafe {
        if stop_timer {
            let _ = KillTimer(Some(hwnd), TIMER_TITLE_SCROLL);
        }
        if changed {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

/// Moves the Start button's blend one tick toward hot (pointer on it) or normal, and stops the
/// timer once it got there.
fn fade_step(hwnd: HWND) {
    let settled = BARS.with_borrow_mut(|bars| {
        let Some(bar) = bars.iter_mut().find(|b| b.hwnd == hwnd) else {
            return true;
        };
        let target = if bar.hover == Some(0) { 1.0 } else { 0.0 };
        let next = if bar.start_blend < target {
            (bar.start_blend + FADE_STEP).min(target)
        } else {
            (bar.start_blend - FADE_STEP).max(target)
        };
        bar.start_blend = next;
        next == target
    });
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
        if settled {
            let _ = KillTimer(Some(hwnd), TIMER_START_FADE);
        }
    }
}

fn point_of(lparam: LPARAM) -> (i32, i32) {
    (
        (lparam.0 & 0xFFFF) as i16 as i32,
        ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
    )
}

/// What is under the mouse: a button, or an icon of the notification area.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Nothing,
    Button(usize),
    Tray(usize),
    Clock,
}

fn layout_of(hwnd: HWND, bar: AppBar) -> BarLayout {
    let (width, height) = bar_client_size(hwnd, bar.edge(), overhang_of(hwnd));
    let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    let views = crate::bar_views(task_monitor_of(hwnd));
    let index = bar_index(hwnd);
    let tray = crate::tray_views(index, None);
    let sizes: Vec<[f32; 3]> = crate::widget_views(index, tray.len(), None)
        .iter()
        .map(|w| w.sizes.array())
        .collect();
    let plan = plan_widgets(bar.edge(), width as f32, scale, &sizes);
    let clock_fmt = crate::clock_format();
    let clock_extent = jtb_core::clock::extent(&clock_fmt, bar.edge().is_horizontal());
    bar_layout_with_plan(
        bar.edge(),
        width as f32,
        height as f32,
        scale,
        views.len(),
        start_art_size(&views),
        tray.len(),
        &plan,
        clock_extent,
    )
}

fn clock_anchor(hwnd: HWND, bar: AppBar) -> Option<jtb_win::flyout::Anchor> {
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect};
    flyout_anchor().or_else(|| {
        let mut bar_rect = RECT::default();
        unsafe { GetWindowRect(hwnd, &mut bar_rect) }.ok()?;
        let bar_rect = bar.reserved_rect(bar_rect);
        let mut click = POINT::default();
        unsafe { GetCursorPos(&mut click) }.ok()?;
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
        unsafe { GetMonitorInfoW(monitor, &mut info) }.ok().ok()?;
        Some(jtb_win::flyout::Anchor {
            window: hwnd,
            edge: bar.edge(),
            bar: bar_rect,
            monitor: info.rcMonitor,
            click,
        })
    })
}

/// The screen rectangle of the icon drawn in cell `at` of the notification area on the bar with
/// config index `index`.
pub fn tray_icon_screen_rect(index: usize, at: usize) -> Option<RECT> {
    let (hwnd, bar) = BARS.with_borrow(|bars| {
        bars.iter()
            .find(|b| b.index == index)
            .map(|b| (b.hwnd, b.bar))
    })?;
    let cell = layout_of(hwnd, bar).tray.get(at).copied()?;
    let icon = tray_icon_rect(cell, unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0);
    let origin = bar_screen_origin(hwnd, bar.edge());
    Some(RECT {
        left: origin.x + icon.left as i32,
        top: origin.y + icon.top as i32,
        right: origin.x + icon.right as i32,
        bottom: origin.y + icon.bottom as i32,
    })
}

/// Tells the app where the Start button is on screen, so the menu can be opened next to it.
fn note_start_rect(hwnd: HWND, bar: AppBar) {
    let Some(rect) = layout_of(hwnd, bar).rows.first().copied() else {
        return;
    };
    let origin = bar_screen_origin(hwnd, bar.edge());
    let mut window = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut window);
    }
    crate::note_start_bar(bar.edge(), bar.reserved_rect(window), hwnd);
    crate::note_start_rect(RECT {
        left: origin.x + rect.left as i32,
        top: origin.y + rect.top as i32,
        right: origin.x + rect.right as i32,
        bottom: origin.y + rect.bottom as i32,
    });
}

fn hit_at(hwnd: HWND, bar: AppBar, lparam: LPARAM) -> Hit {
    let overhang = overhang_of(hwnd);
    let (width, height) = bar_client_size(hwnd, bar.edge(), overhang);
    let (bx, by) = bar_point_of(hwnd, bar.edge(), lparam);
    let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    let in_overhang =
        overhang > 0 && (bx < 0 || by < 0 || bx >= width as i32 || by >= height as i32);
    let (x, y) = if in_overhang {
        // Points inside the active inner-edge bulge still belong to the adjacent button.
        let inset = 5.0 * scale;
        (
            (bx as f32).clamp(inset, (width as f32 - inset).max(inset)),
            (by as f32).clamp(inset, (height as f32 - inset).max(inset)),
        )
    } else {
        (bx as f32, by as f32)
    };
    let layout = layout_of(hwnd, bar);
    if let Some(at) = hit_test(&layout.tray, x, y) {
        Hit::Tray(at)
    } else if let Some(at) = hit_test(&layout.rows, x, y) {
        Hit::Button(at)
    } else {
        let clock_fmt = crate::clock_format();
        let clock_extent = jtb_core::clock::extent(&clock_fmt, bar.edge().is_horizontal());
        let clock = jtb_core::buttons::clock_rect_sized(
            bar.edge(),
            width as f32,
            height as f32,
            scale,
            clock_extent,
        );
        if x >= clock.left && x <= clock.right && y >= clock.top && y <= clock.bottom {
            Hit::Clock
        } else {
            Hit::Nothing
        }
    }
}

/// Shows the tooltip of tray icon `at` on the side of its cell that faces into the screen.
fn show_tray_tip(hwnd: HWND, bar: AppBar, at: usize) {
    let Some(text) = crate::tray_tooltip(at) else {
        jtb_win::tooltip::hide();
        return;
    };
    let Some(cell) = layout_of(hwnd, bar).tray.get(at).copied() else {
        return;
    };
    let origin = bar_screen_origin(hwnd, bar.edge());
    let (left, right) = (origin.x + cell.left as i32, origin.x + cell.right as i32);
    let (top, bottom) = (origin.y + cell.top as i32, origin.y + cell.bottom as i32);
    const GAP: i32 = 6;
    let shown = jtb_win::tooltip::show(hwnd, &text, |w, h| match bar.edge() {
        Edge::Bottom => ((left + right - w) / 2, top - h - GAP),
        Edge::Top => ((left + right - w) / 2, bottom + GAP),
        Edge::Left => (right + GAP, (top + bottom - h) / 2),
        Edge::Right => (left - w - GAP, (top + bottom - h) / 2),
    });
    if !shown {
        log("tray: tooltip window could not be created");
    }
}

fn button_at(hwnd: HWND, bar: AppBar, lparam: LPARAM) -> Option<usize> {
    match hit_at(hwnd, bar, lparam) {
        Hit::Button(at) => Some(at),
        _ => None,
    }
}

/// Drop target during a button drag: leading/trailing edges for multi-row groups,
/// else direct hit or nearest task row when inside the bar corridor.
fn drag_target_at(
    hwnd: HWND,
    bar: AppBar,
    lparam: LPARAM,
    press: Option<(usize, i32, i32)>,
    link_drag: bool,
) -> Option<usize> {
    let overhang = overhang_of(hwnd);
    let (width, height) = bar_client_size(hwnd, bar.edge(), overhang);
    let (bx, by) = bar_point_of(hwnd, bar.edge(), lparam);
    let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    let margin = 64.0 * scale;
    let (px, py) = (bx as f32, by as f32);
    let in_corridor = px >= -margin
        && px <= width as f32 + margin
        && py >= -margin
        && py <= height as f32 + margin;
    let first = usize::from(crate::start_enabled());
    let rows = layout_of(hwnd, bar).rows;
    let nearest_pos = |pos: f32| -> Option<usize> {
        let task_rows = rows.get(first..)?;
        let last = task_rows.last()?;
        let (start_edge, end_edge) = if bar.edge().is_horizontal() {
            (task_rows[0].left, last.right + 48.0 * scale)
        } else {
            (task_rows[0].top, last.bottom + 48.0 * scale)
        };
        if pos < start_edge - 16.0 * scale || pos > end_edge {
            return None;
        }
        task_rows
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let da = if bar.edge().is_horizontal() {
                    (pos - (a.left + a.right) * 0.5).abs()
                } else {
                    (pos - (a.top + a.bottom) * 0.5).abs()
                };
                let db = if bar.edge().is_horizontal() {
                    (pos - (b.left + b.right) * 0.5).abs()
                } else {
                    (pos - (b.top + b.bottom) * 0.5).abs()
                };
                da.total_cmp(&db)
            })
            .map(|(offset, _)| first + offset)
    };
    if let Some((from, press_x, press_y)) = press.filter(|_| !link_drag) {
        let views = crate::bar_views(task_monitor_of(hwnd));
        let block = drag_block_range(&views, from);
        if block.len() > 1 {
            if !in_corridor {
                return None;
            }
            let (mx, my) = point_of(lparam);
            let delta = if bar.edge().is_horizontal() {
                (mx - press_x) as f32
            } else {
                (my - press_y) as f32
            };
            if delta == 0.0 {
                return Some(from);
            }
            let (lead, trail) = (rows.get(block.start)?, rows.get(block.end - 1)?);
            let pos = if bar.edge().is_horizontal() {
                if delta < 0.0 {
                    lead.left + delta + (lead.right - lead.left) * 0.5
                } else {
                    trail.right + delta - (trail.right - trail.left) * 0.5
                }
            } else if delta < 0.0 {
                lead.top + delta + (lead.bottom - lead.top) * 0.5
            } else {
                trail.bottom + delta - (trail.bottom - trail.top) * 0.5
            };
            let idx = nearest_pos(pos)?;
            return Some(if block.contains(&idx) { from } else { idx });
        }
    }
    if let Some(hit) = button_at(hwnd, bar, lparam) {
        return Some(hit);
    }
    if !in_corridor {
        return None;
    }
    let pos = if bar.edge().is_horizontal() { px } else { py };
    nearest_pos(pos)
}

fn bar_index(hwnd: HWND) -> usize {
    BARS.with_borrow(|bars| bars.iter().find(|b| b.hwnd == hwnd).map_or(0, |b| b.index))
}

fn ctrl_down() -> bool {
    unsafe { GetKeyState(i32::from(VK_CONTROL.0)) < 0 }
}

/// Records or clears the left-button press; returns what was recorded before.
fn set_press(hwnd: HWND, press: Option<(usize, i32, i32)>) -> (Option<(usize, i32, i32)>, bool) {
    BARS.with_borrow_mut(|bars| {
        let Some(bar) = bars.iter_mut().find(|b| b.hwnd == hwnd) else {
            return (None, false);
        };
        let before = (bar.press, bar.dragging);
        bar.press = press;
        bar.drag_pos = press.map(|(_, x, y)| (x, y));
        bar.dragging = false;
        bar.link_drag = false;
        before
    })
}

/// A press that moved a few pixels is a drag, not a click.
fn note_drag(hwnd: HWND, lparam: LPARAM) {
    let (x, y) = point_of(lparam);
    let link = ctrl_down();
    BARS.with_borrow_mut(|bars| {
        if let Some(bar) = bars.iter_mut().find(|b| b.hwnd == hwnd) {
            if let Some((_, px, py)) = bar.press {
                bar.drag_pos = Some((x, y));
                if !bar.dragging && ((x - px).abs() > 6 || (y - py).abs() > 6) {
                    bar.dragging = true;
                    bar.link_drag = link;
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                } else if bar.dragging {
                    if bar.link_drag != link {
                        bar.link_drag = link;
                    }
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
            }
        }
    });
}

fn update_drag_cursor(hwnd: HWND, over: Option<usize>) {
    let drag = BARS.with_borrow(|bars| {
        bars.iter()
            .find(|b| b.hwnd == hwnd)
            .filter(|b| b.dragging)
            .and_then(|b| b.press.map(|(from, _, _)| (from, b.link_drag)))
    });
    let Some((from, link_drag)) = drag else {
        return;
    };
    if !link_drag {
        jtb_win::shell::set_arrow_cursor();
    } else if over.is_some_and(|to| crate::can_link(task_monitor_of(hwnd), from, to)) {
        jtb_win::shell::set_link_cursor();
    } else {
        jtb_win::shell::set_no_cursor();
    }
}

fn lparam_at(x: i32, y: i32) -> LPARAM {
    LPARAM(((y as u16 as isize) << 16) | x as u16 as isize)
}

/// A drag from another program is at screen point `at`: marks the button under it, and arms the
/// timer that brings that button's window up if the drag stays.
fn drag_over(hwnd: HWND, at: POINT) {
    let Some(bar) = bar_for(hwnd) else {
        return;
    };
    let mut client = at;
    unsafe {
        let _ = ScreenToClient(hwnd, &mut client);
    }
    let over = button_at(hwnd, bar, lparam_at(client.x, client.y));
    let changed = BARS.with_borrow_mut(|bars| {
        bars.iter_mut()
            .find(|b| b.hwnd == hwnd)
            .is_some_and(|b| std::mem::replace(&mut b.drop_over, over) != over)
    });
    if !changed {
        return;
    }
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
        let _ = KillTimer(Some(hwnd), TIMER_DROP_HOVER);
        if over.is_some() {
            SetTimer(Some(hwnd), TIMER_DROP_HOVER, DROP_HOVER_MS, None);
        }
    }
}

/// The drag left the bar, was cancelled, or ended on it.
fn drag_left(hwnd: HWND) {
    let marked = BARS.with_borrow_mut(|bars| {
        bars.iter_mut()
            .find(|b| b.hwnd == hwnd)
            .is_some_and(|b| b.drop_over.take().is_some())
    });
    unsafe {
        let _ = KillTimer(Some(hwnd), TIMER_DROP_HOVER);
        if marked {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

fn files_dropped(_hwnd: HWND, files: Vec<String>) {
    crate::pin_files(files);
}

/// A drag has rested on a button: brings its window up and starts watching for the drag to end.
fn drag_rested(hwnd: HWND) {
    unsafe {
        let _ = KillTimer(Some(hwnd), TIMER_DROP_HOVER);
    }
    let over = BARS.with_borrow(|bars| {
        bars.iter()
            .find(|b| b.hwnd == hwnd)
            .and_then(|b| b.drop_over)
    });
    let Some(id) = over.and_then(|index| crate::row_window(task_monitor_of(hwnd), index)) else {
        return;
    };
    if !reveal::begin(id) {
        return;
    }
    if let Some(old) = WATCH.replace(Some(hwnd)).filter(|old| *old != hwnd) {
        unsafe {
            let _ = KillTimer(Some(old), TIMER_REVEAL_WATCH);
        }
    }
    unsafe {
        SetTimer(Some(hwnd), TIMER_REVEAL_WATCH, reveal::POLL_MS, None);
    }
}

fn click(hwnd: HWND, bar: AppBar, lparam: LPARAM, button: Button) {
    if let Some(index) = button_at(hwnd, bar, lparam) {
        crate::click_row(task_monitor_of(hwnd), index, button);
    }
}

fn row_is_closable(hwnd: HWND, index: usize) -> bool {
    crate::bar_views(task_monitor_of(hwnd))
        .get(index)
        .is_some_and(|view| view.closable)
}

/// The button whose close button the point is on, once enough of it has slid in.
fn close_hit(hwnd: HWND, bar: AppBar, lparam: LPARAM) -> Option<usize> {
    let (row, slide) = BARS.with_borrow(|bars| {
        bars.iter().find(|b| b.hwnd == hwnd).and_then(|b| {
            b.close_row
                .filter(|r| b.close_want == Some(*r))
                .map(|r| (r, b.close_slide))
        })
    })?;
    if slide < CLOSE_ACTIVE_FROM {
        return None;
    }
    let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    let rect = *layout_of(hwnd, bar).rows.get(row)?;
    let child = crate::bar_views(task_monitor_of(hwnd))
        .get(row)
        .is_some_and(|view| view.child);
    let close = close_rect(bar.edge(), row_rect(bar.edge(), rect, child, scale), slide);
    let (x, y) = bar_point_of(hwnd, bar.edge(), lparam);
    let (x, y) = (x as f32, y as f32);
    (x >= close.left && x < close.right && y >= close.top && y < close.bottom).then_some(row)
}

fn set_close_hot(hwnd: HWND, hot: bool) {
    let changed = BARS.with_borrow_mut(|bars| {
        bars.iter_mut()
            .find(|b| b.hwnd == hwnd)
            .is_some_and(|b| std::mem::replace(&mut b.close_hot, hot) != hot)
    });
    if changed {
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

fn set_close_press(hwnd: HWND, row: Option<usize>) -> Option<usize> {
    BARS.with_borrow_mut(|bars| {
        bars.iter_mut()
            .find(|b| b.hwnd == hwnd)
            .and_then(|b| std::mem::replace(&mut b.close_press, row))
    })
}

/// After a window was closed the pointer rests on the button that took its place, so its close
/// button slides in again instead of being there at once for a second click.
fn restart_close_slide(hwnd: HWND) {
    let slide = BARS.with_borrow_mut(|bars| {
        bars.iter_mut().find(|b| b.hwnd == hwnd).is_some_and(|b| {
            b.close_row = b.close_want;
            b.close_slide = 0.0;
            b.close_hot = false;
            b.close_row.is_some()
        })
    });
    if slide {
        unsafe {
            SetTimer(Some(hwnd), TIMER_CLOSE_SLIDE, CLOSE_TICK_MS, None);
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

/// Moves the close button of the hovered window button one tick in, or out once the pointer left.
fn close_step(hwnd: HWND) {
    let settled = BARS.with_borrow_mut(|bars| {
        let Some(bar) = bars.iter_mut().find(|b| b.hwnd == hwnd) else {
            return true;
        };
        let Some(row) = bar.close_row else {
            return true;
        };
        if bar.close_want == Some(row) {
            bar.close_slide = (bar.close_slide + CLOSE_STEP).min(1.0);
            bar.close_slide >= 1.0
        } else {
            bar.close_slide = (bar.close_slide - CLOSE_STEP).max(0.0);
            let gone = bar.close_slide <= 0.0;
            if gone {
                bar.close_row = None;
                bar.close_hot = false;
            }
            gone
        }
    });
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
        if settled {
            let _ = KillTimer(Some(hwnd), TIMER_CLOSE_SLIDE);
        }
    }
}

/// Moves the hover highlight, and asks for `WM_MOUSELEAVE` once per entry into the window.
fn hover_to(hwnd: HWND, hover: Option<usize>, tray: Option<usize>) -> Option<usize> {
    let moved = BARS.with_borrow(|bars| {
        bars.iter()
            .find(|b| b.hwnd == hwnd)
            .is_some_and(|b| b.hover != hover)
    });
    let closable = moved.then(|| hover.is_some_and(|i| row_is_closable(hwnd, i)));
    let (changed, start_tracking, hot_changed, before, slide, stop_scroll) =
        BARS.with_borrow_mut(|bars| {
            let Some(bar) = bars.iter_mut().find(|b| b.hwnd == hwnd) else {
                return (false, false, false, None, false, false);
            };
            let start = (hover.is_some() || tray.is_some()) && !bar.tracking;
            bar.tracking |= start;
            let changed = bar.hover != hover || bar.tray_hover != tray;
            let hot_changed = (bar.hover == Some(0)) != (hover == Some(0));
            let before = bar.tray_hover;
            bar.hover = hover;
            bar.tray_hover = tray;
            let mut slide = false;
            if let Some(closable) = closable {
                bar.close_want = hover.filter(|_| closable);
                if let Some(want) = bar.close_want.filter(|w| bar.close_row != Some(*w)) {
                    bar.close_row = Some(want);
                    bar.close_slide = 0.0;
                }
                slide = bar.close_row.is_some();
            }
            let mut stop_scroll = false;
            if moved {
                bar.scroller.on_hover(hover, bar.title_scroll);
                if bar.scroll_timer && !bar.scroller.needs_timer(bar.title_scroll, hover) {
                    bar.scroll_timer = false;
                    bar.scroll_last_tick = None;
                    stop_scroll = true;
                }
            }
            (changed, start, hot_changed, before, slide, stop_scroll)
        });
    if stop_scroll {
        unsafe {
            let _ = KillTimer(Some(hwnd), TIMER_TITLE_SCROLL);
        }
    }
    if slide {
        unsafe {
            SetTimer(Some(hwnd), TIMER_CLOSE_SLIDE, CLOSE_TICK_MS, None);
        }
    }
    // Re-arming the timer on every mouse move would keep it from ever firing.
    if hot_changed && crate::start_enabled() {
        unsafe {
            SetTimer(Some(hwnd), TIMER_START_FADE, FADE_TICK_MS, None);
        }
    }
    if start_tracking {
        let mut track = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: hwnd,
            dwHoverTime: 0,
        };
        unsafe {
            let _ = TrackMouseEvent(&mut track);
        }
    }
    if changed {
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
    before
}

fn taskbar_created_message() -> u32 {
    static MESSAGE: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let bar = bar_for(hwnd);
    unsafe {
        match msg {
            _ if msg == taskbar_created_message() => {
                if let Some(bar) = bar {
                    log(&format!(
                        "TaskbarCreated: bar registered again {}",
                        bar.reregister()
                    ));
                    log(&jtb_win::explorer::hide_minimized_windows());
                }
                LRESULT(0)
            }
            _ if bar.is_some_and(|b| b.callback_message() == msg) => {
                if let Some(bar) = bar {
                    if let Some(note) = bar.on_callback(wparam.0, lparam.0, fullscreen_active()) {
                        log(&format!("appbar: notification {}: {note}", wparam.0));
                    }
                }
                LRESULT(0)
            }
            WM_NCHITTEST => {
                if let Some(bar) = bar {
                    let overhang = overhang_of(hwnd);
                    if overhang > 0 {
                        let (sx, sy) = point_of(lparam);
                        let mut pt = POINT { x: sx, y: sy };
                        let _ = ScreenToClient(hwnd, &mut pt);
                        let (ox, oy) = bar_origin(bar.edge(), overhang);
                        let (bx, by) = (pt.x - ox, pt.y - oy);
                        let (bw, bh) = bar_client_size(hwnd, bar.edge(), overhang);
                        let inside = BARS.with_borrow(|bars| {
                            bars.iter().find(|b| b.hwnd == hwnd).is_some_and(|b| {
                                b.lens.contains_point(
                                    bx as f32,
                                    by as f32,
                                    bar.edge(),
                                    bw as f32,
                                    bh as f32,
                                    overhang as f32,
                                )
                            })
                        });
                        return LRESULT(if inside {
                            HTCLIENT as isize
                        } else {
                            HTNOWHERE as isize
                        });
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            // A click must not take the foreground from the window the button stands for, or
            // clicking the active window's button could never minimize it.
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_ACTIVATE => {
                if let Some(bar) = bar.filter(|_| !fullscreen_active()) {
                    bar.activate();
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_WINDOWPOSCHANGED => {
                if let Some(bar) = bar.filter(|_| !fullscreen_active()) {
                    bar.window_pos_changed();
                }
                follow_backdrop(hwnd);
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_LBUTTONDOWN => {
                if let Some(bar) = bar {
                    if let Hit::Tray(at) = hit_at(hwnd, bar, lparam) {
                        jtb_win::tooltip::hide();
                        crate::tray_press(at, Side::Left);
                        return LRESULT(0);
                    }
                    if let Some(row) = close_hit(hwnd, bar, lparam) {
                        set_close_press(hwnd, Some(row));
                        SetCapture(hwnd);
                        return LRESULT(0);
                    }
                    let index = button_at(hwnd, bar, lparam);
                    if index == Some(0) && crate::start_enabled() {
                        crate::note_start_press(true);
                    }
                    let (x, y) = point_of(lparam);
                    set_press(hwnd, index.map(|i| (i, x, y)));
                    if index.is_some() {
                        SetCapture(hwnd);
                    }
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let close_row = set_close_press(hwnd, None);
                let (press, dragging) = set_press(hwnd, None);
                let _ = ReleaseCapture();
                if let Some(bar) = bar {
                    if let Some(row) = close_row {
                        if close_hit(hwnd, bar, lparam) == Some(row) {
                            crate::close_row(task_monitor_of(hwnd), row);
                            restart_close_slide(hwnd);
                        }
                        return LRESULT(0);
                    }
                    match hit_at(hwnd, bar, lparam) {
                        Hit::Tray(at) => {
                            crate::tray_mouse(at, Mouse::Up(Side::Left));
                            return LRESULT(0);
                        }
                        Hit::Clock => {
                            if let Some(anchor) = clock_anchor(hwnd, bar) {
                                jtb_win::calendar::toggle(&anchor, crate::clock_months());
                            }
                            return LRESULT(0);
                        }
                        _ => {}
                    }
                    if dragging {
                        jtb_win::shell::set_arrow_cursor();
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                    let linking = ctrl_down();
                    let target = if dragging {
                        drag_target_at(hwnd, bar, lparam, press, linking)
                    } else {
                        button_at(hwnd, bar, lparam)
                    };
                    let monitor = task_monitor_of(hwnd);
                    match press {
                        Some((from, _, _)) if dragging => {
                            let (bx, by) = bar_point_of(hwnd, bar.edge(), lparam);
                            log(&format!(
                                "drag from button {from} to {target:?} at ({bx}, {by}) (link={linking})"
                            ));
                            if let Some(to) = target {
                                if linking {
                                    crate::link(monitor, from, to);
                                } else {
                                    BARS.with_borrow_mut(|bars| {
                                        if let Some(entry) =
                                            bars.iter_mut().find(|b| b.hwnd == hwnd)
                                        {
                                            entry.drag_springs.reset();
                                        }
                                    });
                                    let block_len =
                                        drag_block_range(&crate::bar_views(monitor), from)
                                            .len()
                                            .max(1);
                                    crate::reorder(monitor, from, to);
                                    let nudge_idx = if from < to {
                                        to.saturating_sub(block_len - 1)
                                    } else {
                                        to
                                    };
                                    let scale = GetDpiForWindow(hwnd) as f32 / 96.0;
                                    let nudge_is_header = crate::bar_views(monitor)
                                        .get(nudge_idx)
                                        .is_some_and(|v| v.header);
                                    if !nudge_is_header {
                                        if let Some(rect) =
                                            layout_of(hwnd, bar).rows.get(nudge_idx).copied()
                                        {
                                            let start_lens = BARS.with_borrow_mut(|bars| {
                                                let Some(entry) =
                                                    bars.iter_mut().find(|b| b.hwnd == hwnd)
                                                else {
                                                    return false;
                                                };
                                                if entry.renderer_kind != RendererKind::D3d {
                                                    return false;
                                                }
                                                entry.lens.nudge_button(
                                                    nudge_idx, rect, 0.0, 0.0, 1.1, scale,
                                                );
                                                if entry.lens.needs_tick() && !entry.lens_timer {
                                                    entry.lens_timer = true;
                                                    entry.lens_last_tick =
                                                        Some(std::time::Instant::now());
                                                    true
                                                } else {
                                                    false
                                                }
                                            });
                                            if start_lens {
                                                SetTimer(
                                                    Some(hwnd),
                                                    TIMER_LENS,
                                                    LENS_TICK_MS,
                                                    None,
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        Some((from, _, _)) if Some(from) == target => {
                            if from == 0 && crate::start_enabled() {
                                note_start_rect(hwnd, bar);
                            }
                            crate::click_row(monitor, from, Button::Left);
                        }
                        _ => {}
                    }
                }
                LRESULT(0)
            }
            WM_RBUTTONDOWN => {
                if let Some(bar) = bar {
                    if let Hit::Tray(at) = hit_at(hwnd, bar, lparam) {
                        jtb_win::tooltip::hide();
                        crate::tray_press(at, Side::Right);
                    }
                }
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                if let Some(bar) = bar {
                    match hit_at(hwnd, bar, lparam) {
                        Hit::Tray(at) => crate::tray_mouse(at, Mouse::Up(Side::Right)),
                        Hit::Button(index) => {
                            crate::context_menu(task_monitor_of(hwnd), index, hwnd);
                        }
                        Hit::Nothing | Hit::Clock => crate::bar_menu(hwnd),
                    }
                }
                LRESULT(0)
            }
            WM_MBUTTONUP => {
                if let Some(bar) = bar {
                    if let Hit::Tray(at) = hit_at(hwnd, bar, lparam) {
                        crate::tray_mouse(at, Mouse::Up(Side::Middle));
                    }
                }
                LRESULT(0)
            }
            WM_MBUTTONDOWN => {
                if let Some(bar) = bar {
                    if let Hit::Tray(at) = hit_at(hwnd, bar, lparam) {
                        crate::tray_press(at, Side::Middle);
                    } else {
                        click(hwnd, bar, lparam, Button::Middle);
                    }
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                note_drag(hwnd, lparam);
                if let Some(bar) = bar {
                    let (is_dragging, drag_press, drag_link) = BARS.with_borrow(|bars| {
                        bars.iter()
                            .find(|b| b.hwnd == hwnd)
                            .map(|b| (b.dragging, b.press, b.link_drag))
                            .unwrap_or((false, None, false))
                    });
                    let (button, tray) = if is_dragging {
                        (
                            drag_target_at(hwnd, bar, lparam, drag_press, drag_link),
                            None,
                        )
                    } else {
                        match hit_at(hwnd, bar, lparam) {
                            Hit::Button(at) => (Some(at), None),
                            Hit::Tray(at) => (None, Some(at)),
                            Hit::Nothing | Hit::Clock => (None, None),
                        }
                    };
                    update_drag_cursor(hwnd, button);
                    let before = hover_to(hwnd, button, tray);
                    follow_pointer(hwnd, bar, button, lparam);
                    update_lens_hover(hwnd, bar, button, lparam);
                    set_close_hot(hwnd, close_hit(hwnd, bar, lparam).is_some());
                    crate::tray_hover_events(before, tray);
                    if before != tray {
                        match tray {
                            Some(at) => show_tray_tip(hwnd, bar, at),
                            None => jtb_win::tooltip::hide(),
                        }
                    }
                }
                LRESULT(0)
            }
            WM_CAPTURECHANGED => {
                let _ = set_close_press(hwnd, None);
                let (_, dragging) = set_press(hwnd, None);
                if dragging {
                    jtb_win::shell::set_arrow_cursor();
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_KEYDOWN | WM_KEYUP if wparam.0 == usize::from(VK_CONTROL.0) => {
                let changed = BARS.with_borrow_mut(|bars| {
                    bars.iter_mut()
                        .find(|b| b.hwnd == hwnd && b.dragging)
                        .is_some_and(|b| {
                            let link = ctrl_down();
                            let diff = b.link_drag != link;
                            b.link_drag = link;
                            diff
                        })
                });
                if changed {
                    let hover = BARS.with_borrow(|bars| {
                        bars.iter().find(|b| b.hwnd == hwnd).and_then(|b| b.hover)
                    });
                    update_drag_cursor(hwnd, hover);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                BARS.with_borrow_mut(|bars| {
                    if let Some(bar) = bars.iter_mut().find(|b| b.hwnd == hwnd) {
                        bar.tracking = false;
                    }
                });
                let before = hover_to(hwnd, None, None);
                if let Some(bar) = bar {
                    update_lens_hover(hwnd, bar, None, LPARAM(0));
                }
                crate::tray_hover_events(before, None);
                jtb_win::tooltip::hide();
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_START_FADE => {
                fade_step(hwnd);
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_CLOSE_SLIDE => {
                close_step(hwnd);
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_DROP_HOVER => {
                drag_rested(hwnd);
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_REVEAL_WATCH => {
                if !reveal::tick() {
                    let _ = KillTimer(Some(hwnd), TIMER_REVEAL_WATCH);
                    WATCH.set(None);
                }
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_TITLE_SCROLL => {
                scroll_tick(hwnd);
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_LENS => {
                lens_tick(hwnd);
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_DRAG_SPRING => {
                drag_spring_tick(hwnd);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_SIZE => {
                let (width, height) = client_size(hwnd);
                with_renderer(hwnd, |r| r.resize(width, height));
                if let Some(bar) = bar {
                    sync_window_region(hwnd, bar);
                }
                LRESULT(0)
            }
            WM_PAINT => {
                if let Some(bar) = bar {
                    paint(hwnd, bar);
                }
                let _ = ValidateRect(Some(hwnd), None);
                LRESULT(0)
            }
            WM_KEYDOWN if wparam.0 == VK_ESCAPE => {
                crate::quit();
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
