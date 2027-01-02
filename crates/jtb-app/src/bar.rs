use std::cell::{Cell, RefCell};
use std::ops::Range;

use jtb_core::buttons::{
    bar_layout_with_plan, close_rect, hit_test, is_tile, row_rect, tile_rows, tray_icon_rect,
    BarLayout,
};
use jtb_core::config::{
    Appearance, BarConfig, Button, ButtonStyle, Config, GlassKind, RendererKind, TitleScroll,
};
use jtb_core::drag::{drag_block_range, DragSprings};
use jtb_core::intro::Motion;
use jtb_core::layout::{corner_insets, edge_offsets, Slot};
use jtb_core::scene::{
    build_scene_with_widgets, hot_tint, start_art_size, widget_plan, ButtonView, Color, Drag, Rect,
    Scene, StartView, HOT_PLAIN,
};
use jtb_core::scroll::{marquee_offset, TitleScroller, MARQUEE_GAP_PX, MARQUEE_SPEED_PX};
use jtb_core::tray::{Mouse, Side};
use jtb_core::Edge;
use jtb_ui::{D2dRenderer, D3dRenderer, Renderer};
use jtb_win::appbar::AppBar;
use jtb_win::dragdrop::DropEvents;
use windows::core::{w, Result};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{ClientToScreen, InvalidateRect, ScreenToClient, ValidateRect};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VK_CONTROL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetForegroundWindow,
    GetWindowRect, IsWindowVisible, KillTimer, LoadCursorW, RegisterClassW, RegisterWindowMessageW,
    SetTimer, SetWindowPos, ShowWindow, HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, MA_NOACTIVATE,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_SHOWNOACTIVATE, WM_ACTIVATE, WM_CAPTURECHANGED,
    WM_ERASEBKGND, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN,
    WM_MBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONDOWN,
    WM_RBUTTONUP, WM_SIZE, WM_TIMER, WM_WINDOWPOSCHANGED, WNDCLASSW, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::{log, reveal};

const WM_MOUSELEAVE: u32 = 0x02A3;

/// Repaints the Start button while its hot frame fades in or out.
const VK_ESCAPE: usize = 0x1B;
const TIMER_START_FADE: usize = 1;
const TIMER_INTRO: usize = 8;
const TIMER_GROUP: usize = 9;
const TIMER_PANEL: usize = 11;
const INTRO_TICK_MS: u32 = 15;
/// The most one tick advances the ripple, so that a stall pauses it instead of skipping ahead.
const INTRO_MAX_STEP_MS: f32 = 30.0;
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
/// Drives the push-aside wobble-rebounce springs during button drag-and-drop.
const TIMER_DRAG_SPRING: usize = 7;
const TIMER_ANIMATE: usize = 10;
/// Redraws a bar with an effect on a title.
const TIMER_EFFECT: usize = 12;
const ANIMATE_TICK_MS: u32 = 33;
const DRAG_TICK_MS: u32 = 16;
/// How long the pointer rests on a button before its window previews open.
const TIMER_PREVIEW: usize = 6;
const PREVIEW_DELAY_MS: u32 = 400;

struct BarWindow {
    hwnd: HWND,
    /// Position in `Config::bars`.
    index: usize,
    bar: AppBar,
    background: Color,
    aero: bool,
    glass: GlassKind,
    style: ButtonStyle,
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
    /// Widget cell and position where the left button went down, and whether it became a drag.
    widget_press: Option<(usize, i32, i32)>,
    widget_dragging: bool,
    /// Button under a drag coming from another program.
    drop_over: Option<usize>,
    /// How much of the Start button's hot frame is mixed in, 0 to 1.
    start_blend: f32,
    /// The button the close button is on (or sliding out of), and how far it has slid in, 0 to 1.
    close_row: Option<usize>,
    close_slide: f32,
    /// When the slide last moved.
    close_stepped: std::time::Instant,
    /// The button the close button should be on: the hovered one, when it is a window.
    close_want: Option<usize>,
    close_hot: bool,
    /// The button whose close button the left button went down on.
    close_press: Option<usize>,
    title_scroll: TitleScroll,
    scroller: TitleScroller,
    /// The texts going round and since when; none while every one fits.
    marquee: Option<(String, std::time::Instant)>,
    scroll_timer: bool,
    scroll_last_tick: Option<std::time::Instant>,
    drag_springs: DragSprings,
    drag_timer: bool,
    drag_last_tick: Option<std::time::Instant>,
    cached_layout: Option<(u64, u32, u32, u32, Vec<ButtonView>, BarLayout)>,
    last_pointer_paint: std::time::Instant,
    renderer_kind: RendererKind,
    renderer: Option<Box<dyn Renderer>>,
}

thread_local! {
    static BARS: RefCell<Vec<BarWindow>> = const { RefCell::new(Vec::new()) };
    static CONTENT_GEN: Cell<u64> = const { Cell::new(1) };
    static BEHIND_FULLSCREEN: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
    static LAST_FULLSCREEN: Cell<Option<std::time::Instant>> = const { Cell::new(None) };
    /// What the tooltip of a tray or widget cell last said.
    static TIP_TEXT: RefCell<String> = const { RefCell::new(String::new()) };
    /// The window that last made a bar step back.
    static FULLSCREEN_WINDOW: Cell<Option<HWND>> = const { Cell::new(None) };
    static RESERVE_TICKS: Cell<u32> = const { Cell::new(0) };
    static RESERVE_TRIES: Cell<u32> = const { Cell::new(0) };
    /// Milliseconds into the ripple, and when its last tick was; `None` when it is not playing.
    static INTRO: Cell<Option<(f32, Option<std::time::Instant>)>> = const { Cell::new(None) };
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
                windows.push((hwnd, plan, thickness));
            }
            Err(e) => log(&format!("create bar window failed: {e}")),
        }
    }
    let slots: Vec<Slot> = windows
        .iter()
        .map(|(_, plan, thickness)| Slot {
            monitor: plan.monitor_index,
            edge: plan.config.edge,
            thickness: *thickness,
        })
        .collect();
    let insets = corner_insets(&slots);
    let offsets = edge_offsets(&slots);
    for (((hwnd, plan, thickness), insets), offset) in windows.into_iter().zip(insets).zip(offsets)
    {
        let (bar, info) = AppBar::register(
            hwnd,
            plan.config.edge,
            thickness,
            plan.monitor_rect,
            insets,
            flush.then_some(offset),
        );
        log(&format!(
            "bar monitor={} edge={:?} thickness={thickness} {info} work={:?}",
            plan.monitor_index,
            plan.config.edge,
            jtb_win::explorer::work_area()
        ));
        // Without the glass the bar stays opaque.
        let aero = config.appearance.aero
            && crate::glass_behind(hwnd, config.appearance.glass)
                .map_err(|e| log(&format!("aero: {e}")))
                .is_ok();
        let (width, height) = client_size(hwnd);
        let created: Result<Box<dyn Renderer>> = match renderer_kind {
            RendererKind::D2d => D2dRenderer::new(hwnd, width, height, aero)
                .map(|r| Box::new(r) as Box<dyn Renderer>),
            RendererKind::D3d => {
                D3dRenderer::new(hwnd, width, height).map(|r| Box::new(r) as Box<dyn Renderer>)
            }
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
                glass: config.appearance.glass,
                style: config.appearance.button_style(),
                pointer: None,
                task_monitor: config.tasks.per_monitor.then_some(plan.monitor_rect),
                hover: None,
                tray_hover: None,
                tracking: false,
                press: None,
                drag_pos: None,
                dragging: false,
                link_drag: false,
                widget_press: None,
                widget_dragging: false,
                drop_over: None,
                start_blend: 0.0,
                close_row: None,
                close_slide: 0.0,
                close_stepped: std::time::Instant::now(),
                close_want: None,
                close_hot: false,
                close_press: None,
                title_scroll: config.tasks.title_scroll,
                scroller: TitleScroller::default(),
                marquee: None,
                scroll_timer: false,
                scroll_last_tick: None,
                drag_springs: DragSprings::default(),
                drag_timer: false,
                drag_last_tick: None,
                cached_layout: None,
                last_pointer_paint: std::time::Instant::now(),
                renderer_kind,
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
        unsafe {
            if INTRO.get().is_some() {
                SetTimer(Some(hwnd), TIMER_INTRO, INTRO_TICK_MS, None);
            }
            // A bar made again in the middle of a fold still has to finish it.
            if !GROUP_MOTIONS.with_borrow(Vec::is_empty) {
                SetTimer(Some(hwnd), TIMER_GROUP, INTRO_TICK_MS, None);
            }
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
    }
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
        ..
    } in bars
    {
        drop(renderer);
        jtb_win::dragdrop::revoke(hwnd);
        bar.remove();
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
}

/// Ticks in a row a bar may stay without the topmost style before raising is given up on.
const TOPMOST_TRIES: u32 = 15;

thread_local! {
    static TOPMOST_FAILED: Cell<u32> = const { Cell::new(0) };
}

fn is_topmost(hwnd: HWND) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, GWL_EXSTYLE};
    unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 }
}

fn order(hwnd: HWND, after: HWND) -> windows::core::Result<()> {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    unsafe { SetWindowPos(hwnd, Some(after), 0, 0, 0, 0, flags) }
}

/// Raises a bar that lost the topmost style, or that Explorer's taskbar (topmost too) went over.
/// Returns a line for the log when the style was lost.
pub fn keep_on_top() -> Option<String> {
    // The fullscreen grace period: the shell may still hold the bar at the bottom on purpose.
    let settled = !fullscreen_active();
    let mut lines = Vec::new();
    let mut failed = false;
    let hwnds: Vec<HWND> = BARS.with_borrow(|bars| bars.iter().map(|b| b.hwnd).collect());
    for &hwnd in &hwnds {
        if BEHIND_FULLSCREEN.with_borrow(|hidden| hidden.contains(&hwnd)) {
            continue;
        }
        let lost = settled && !is_topmost(hwnd);
        if !lost && !jtb_win::explorer::tray_above(hwnd, &hwnds) {
            continue;
        }
        let mut result = order(hwnd, HWND_TOPMOST);
        if lost && !is_topmost(hwnd) {
            // Seen to stay without the style; leaving the topmost band first may reset it.
            result = order(hwnd, HWND_NOTOPMOST).and_then(|()| order(hwnd, HWND_TOPMOST));
        }
        if !lost {
            continue;
        }
        let stuck = !is_topmost(hwnd);
        failed |= stuck;
        // A failure repeats every tick, so only its first is logged.
        if !stuck || TOPMOST_FAILED.get() == 0 {
            lines.push(format!(
                "zorder: bar {:#x} was not topmost, {} ({result:?}); {}",
                hwnd.0 as usize,
                if stuck {
                    "could not raise it"
                } else {
                    "raised it"
                },
                jtb_win::fullscreen::describe_foreground()
            ));
        }
    }
    TOPMOST_FAILED.set(if failed { TOPMOST_FAILED.get() + 1 } else { 0 });
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// A bar has stayed below other windows through every try to raise it.
pub fn topmost_stuck() -> bool {
    TOPMOST_FAILED.get() > TOPMOST_TRIES
}

/// Puts the bars on a monitor that a fullscreen window covers behind it, and back on top when
/// the window goes. Returns a line for the log when a bar changed sides.
pub fn follow_fullscreen() -> Option<String> {
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, GWL_EXSTYLE, HWND_BOTTOM};
    let hwnds: Vec<HWND> = BARS.with_borrow(|bars| bars.iter().map(|b| b.hwnd).collect());
    let covered = jtb_win::fullscreen::covered_monitor(&hwnds);
    if covered.is_some() {
        FULLSCREEN_WINDOW.set(Some(unsafe { GetForegroundWindow() }));
    }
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

/// True while a fullscreen window covers a monitor that has a bar, and for a few seconds after
/// if that window stays: a starting game keeps losing the foreground, and shell changes made in
/// those gaps upset it. A screenshot overlay is gone at once.
pub fn fullscreen_active() -> bool {
    let now = BEHIND_FULLSCREEN.with_borrow(|hidden| !hidden.is_empty());
    if now {
        LAST_FULLSCREEN.set(Some(std::time::Instant::now()));
    }
    let stays = FULLSCREEN_WINDOW
        .get()
        .is_some_and(|window| unsafe { IsWindowVisible(window) }.as_bool());
    now || stays
        && LAST_FULLSCREEN
            .get()
            .is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(6))
}

/// Plays the start-up ripple on the bars made from now on. Its clock starts with their first
/// timer tick, once the message loop is drawing them.
pub fn play_intro() {
    INTRO.set(Some((0.0, None)));
}

fn intro_tick(hwnd: HWND) {
    if let Some((elapsed, last)) = INTRO.get() {
        let now = std::time::Instant::now();
        let step = last.map_or(0.0, |at| now.duration_since(at).as_secs_f32() * 1000.0);
        let elapsed = elapsed + step.min(INTRO_MAX_STEP_MS);
        let playing = elapsed < jtb_core::intro::LONGEST_MS;
        INTRO.set(playing.then_some((elapsed, Some(now))));
    }
    unsafe {
        if INTRO.get().is_none() {
            let _ = KillTimer(Some(hwnd), TIMER_INTRO);
        }
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

/// One group whose buttons are folding or unfolding.
struct GroupMotion {
    key: String,
    /// The index of the bar it moves on.
    bar: usize,
    motion: Motion,
    last: Option<std::time::Instant>,
    /// The group's buttons on that bar.
    count: usize,
}

thread_local! {
    static GROUP_MOTIONS: RefCell<Vec<GroupMotion>> = const { RefCell::new(Vec::new()) };
}

/// A widget's panel opening or closing on one bar.
struct PanelMotion {
    hwnd: HWND,
    bar: usize,
    cell: usize,
    /// The layout the rows slide from.
    before: BarLayout,
    /// The change still to be made, while a closing panel ripples out.
    pending: Option<fn(usize)>,
    closing: bool,
    /// How many strips the ripple runs down.
    strips: usize,
    /// How many rows flip between tile and full row.
    flipped: usize,
    elapsed: f32,
    last: Option<std::time::Instant>,
}

fn count_flipped(edge: Edge, before: &BarLayout, now: &BarLayout) -> usize {
    let n = before.rows.len().min(now.rows.len());
    (0..n)
        .filter(|&i| is_tile(edge, &before.rows, i) != is_tile(edge, &now.rows, i))
        .count()
}

thread_local! {
    static PANELS: RefCell<Vec<PanelMotion>> = const { RefCell::new(Vec::new()) };
}

/// The height of a strip of a panel, in pixels at 100% scale.
const STRIP: f32 = 22.0;

fn take_panel(hwnd: HWND) -> Option<PanelMotion> {
    PANELS.with_borrow_mut(|motions| {
        let at = motions.iter().position(|m| m.hwnd == hwnd)?;
        Some(motions.remove(at))
    })
}

/// What the widget in `cell` shows: its flag, or else the cell itself.
fn panel_of(layout: &BarLayout, cell: usize) -> Option<Rect> {
    let flag = layout.flags.iter().find(|f| f.0 == cell).map(|f| f.1);
    flag.or_else(|| layout.tray.get(cell).copied())
}

fn strips_of(hwnd: HWND, layout: &BarLayout, cell: usize) -> Vec<Rect> {
    let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    panel_of(layout, cell).map_or_else(Vec::new, |rect| {
        jtb_core::intro::slices(rect, STRIP * scale)
    })
}

/// Makes `toggle`'s change with the ripple: a closing panel ripples out and then the rows slide,
/// an opening one ripples in while they do.
fn move_panel(hwnd: HWND, cell: usize, open: bool, toggle: fn(usize), own: usize) {
    if let Some(mut moving) = take_panel(hwnd) {
        if let Some(pending) = moving.pending.take() {
            // A second click on a panel still closing keeps it open.
            if moving.cell == cell {
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                return;
            }
            pending(moving.bar);
        }
    }
    let Some(bar) = BARS.with_borrow(|bars| bars.iter().find(|b| b.hwnd == hwnd).map(|b| b.bar))
    else {
        return;
    };
    let mut before = layout_of(hwnd, bar);
    let mut strips = strips_of(hwnd, &before, cell).len();
    let mut flipped = 0;
    if !open {
        toggle(own);
        let after = layout_of(hwnd, bar);
        strips = strips_of(hwnd, &after, cell).len();
        flipped = count_flipped(bar.edge(), &before, &after);
    } else {
        before.flags.retain(|f| f.0 == cell);
    }
    PANELS.with_borrow_mut(|motions| {
        motions.push(PanelMotion {
            hwnd,
            bar: own,
            cell,
            before,
            pending: open.then_some(toggle),
            closing: open,
            strips,
            flipped,
            elapsed: 0.0,
            last: None,
        });
    });
    unsafe {
        SetTimer(Some(hwnd), TIMER_PANEL, INTRO_TICK_MS, None);
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

fn panel_tick(hwnd: HWND) {
    let Some(mut moving) = take_panel(hwnd) else {
        unsafe {
            let _ = KillTimer(Some(hwnd), TIMER_PANEL);
        }
        return;
    };
    let now = std::time::Instant::now();
    let step = moving
        .last
        .map_or(0.0, |at| now.duration_since(at).as_secs_f32() * 1000.0);
    moving.elapsed += step.min(INTRO_MAX_STEP_MS);
    moving.last = Some(now);
    let wave = jtb_core::intro::wave_ms(moving.strips);
    let done = match moving.pending {
        Some(toggle) if moving.elapsed >= wave => {
            let bar = BARS.with_borrow(|bars| bars.iter().find(|b| b.hwnd == hwnd).map(|b| b.bar));
            if let Some(bar) = bar {
                moving.before = layout_of(hwnd, bar);
            }
            moving.pending = None;
            moving.elapsed = 0.0;
            toggle(moving.bar);
            if let Some(bar) = bar {
                let after = layout_of(hwnd, bar);
                moving.flipped = count_flipped(bar.edge(), &moving.before, &after);
            }
            false
        }
        Some(_) => false,
        None if moving.closing => moving.elapsed >= jtb_core::intro::chain_ms(moving.flipped, true),
        None => {
            let wait = jtb_core::intro::duration_ms(moving.strips)
                .max(jtb_core::intro::chain_ms(moving.flipped, false));
            moving.elapsed >= wait
        }
    };
    if !done {
        PANELS.with_borrow_mut(|motions| motions.push(moving));
    }
    unsafe {
        if done {
            let _ = KillTimer(Some(hwnd), TIMER_PANEL);
        }
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

/// Draws the panel moving on this bar, if one is; true while it does.
fn draw_panel_motion(hwnd: HWND, bar: AppBar, scene: &mut Scene, views: &[ButtonView]) -> bool {
    let state = PANELS.with_borrow(|motions| {
        let m = motions.iter().find(|m| m.hwnd == hwnd)?;
        let closing_out = m.pending.is_some();
        Some((
            m.cell,
            m.before.clone(),
            closing_out,
            m.closing,
            m.strips,
            m.flipped,
            m.elapsed,
        ))
    });
    let Some((cell, before, closing_out, closing, strips, flipped, elapsed)) = state else {
        return false;
    };
    let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    let now = layout_of(hwnd, bar);
    let shown = strips_of(hwnd, &now, cell);
    if closing_out {
        let at = (jtb_core::intro::wave_ms(strips) - elapsed).max(0.0);
        jtb_core::intro::ripple_over(scene, &shown, at, scale);
        return true;
    }
    let (part, bounce_base) = jtb_core::intro::chain_step(flipped, elapsed, closing);
    let mut bounce = bounce_base * scale;
    if !closing {
        jtb_core::intro::ripple_over(scene, &shown, elapsed, scale);
    } else if bounce > 0.0 {
        let (_, client_h) = client_size(hwnd);
        let row_bottom = now
            .rows
            .iter()
            .map(|r| r.bottom)
            .fold(f32::NEG_INFINITY, f32::max);
        // `now.tray` includes upper widgets and the task region cell; only clamp against cells below `rows`.
        let below_top = now
            .tray
            .iter()
            .chain(now.flags.iter().map(|f| &f.1))
            .filter(|r| r.bottom > r.top && r.top >= row_bottom - 0.5)
            .map(|r| r.top)
            .fold(client_h as f32, f32::min);
        if row_bottom.is_finite() {
            let headroom = (below_top - row_bottom).max(0.0);
            bounce = bounce.min(headroom * 0.75);
        }
    }
    let mut from = Vec::new();
    let mut to = Vec::new();
    if before.rows.len() == now.rows.len() && views.len() == now.rows.len() {
        let drawn = |rows: &[Rect], i: usize| {
            let child = views[i].child && !is_tile(bar.edge(), rows, i);
            row_rect(bar.edge(), rows[i], child, scale)
        };
        let before_tiled: Vec<bool> = (0..before.rows.len())
            .map(|i| is_tile(bar.edge(), &before.rows, i))
            .collect();
        let now_tiled: Vec<bool> = (0..now.rows.len())
            .map(|i| is_tile(bar.edge(), &now.rows, i))
            .collect();
        let from_rows: Vec<Rect> = (0..now.rows.len()).map(|i| drawn(&now.rows, i)).collect();
        let before_drawn: Vec<Rect> = (0..before.rows.len())
            .map(|i| drawn(&before.rows, i))
            .collect();
        let to_rows = jtb_core::intro::chain_rows_bounced(
            &before_drawn,
            &from_rows,
            &before_tiled,
            &now_tiled,
            part,
            bounce,
        );
        from.extend(from_rows);
        to.extend(to_rows);
    }
    let mut slide = |new: Rect, old: Rect| {
        from.push(new);
        to.push(jtb_core::intro::between(old, new, part));
    };
    let mut clipped_panes: Vec<(Rect, Rect, f32)> = Vec::new();
    if before.tray.len() == now.tray.len() {
        for (i, (new, old)) in now.tray.iter().zip(&before.tray).enumerate() {
            let flag = now.flags.iter().find(|f| f.0 == i).map(|f| f.1);
            let Some(flag) = flag else {
                slide(*new, *old);
                continue;
            };
            let above = flag.bottom <= new.top;
            // The pole reaches the flag.
            let mut pole = *new;
            if above {
                pole.top = flag.bottom;
            } else {
                pole.bottom = flag.top;
            }
            slide(pole, *old);
            let was = before.flags.iter().find(|f| f.0 == i).map(|f| f.1);
            let edge = if above { old.top } else { old.bottom };
            let closed = Rect {
                top: edge,
                bottom: edge,
                ..flag
            };
            let target = jtb_core::intro::between(was.unwrap_or(closed), flag, part);
            slide(flag, was.unwrap_or(closed));
            let dy = if above {
                target.top - flag.top
            } else {
                target.bottom - flag.bottom
            };
            clipped_panes.push((flag, target, dy));
        }
    }
    for (flag, clip_rect, dy) in clipped_panes {
        extract_flag_pane(scene, flag, clip_rect, dy);
    }
    jtb_core::intro::relayout(scene, &from, &to);
    true
}

/// Moves the inner contents of an expanding/shrinking widget panel out into a clipped pane so text
/// and icons stay full-scale rather than being squashed vertically by `relayout`.
fn extract_flag_pane(scene: &mut Scene, flag: Rect, clip_rect: Rect, dy: f32) {
    let inside_rect = |r: Rect| {
        let cx = (r.left + r.right) * 0.5;
        let cy = (r.top + r.bottom) * 0.5;
        cx >= flag.left && cx < flag.right && cy >= flag.top && cy < flag.bottom
    };
    let is_bg =
        |f: &jtb_core::scene::Fill| f.rect == flag || f.round.is_some_and(|r| r.bounds == flag);
    let shift = |r: Rect| Rect {
        top: r.top + dy,
        bottom: r.bottom + dy,
        ..r
    };
    let mut inner_fills = Vec::new();
    scene.fills.retain(|f| {
        if !is_bg(f) && inside_rect(f.rect) {
            let mut moved = *f;
            moved.rect = shift(moved.rect);
            if let Some(round) = moved.round.as_mut() {
                round.bounds = shift(round.bounds);
            }
            inner_fills.push(moved);
            false
        } else {
            true
        }
    });
    let mut inner_strokes = Vec::new();
    scene.strokes.retain(|s| {
        if inside_rect(s.rect) {
            inner_strokes.push(jtb_core::scene::Stroke {
                rect: shift(s.rect),
                ..*s
            });
            false
        } else {
            true
        }
    });
    let mut inner_icons = Vec::new();
    scene.icons.retain(|d| {
        if inside_rect(d.rect) {
            inner_icons.push(jtb_core::scene::IconDraw {
                rect: shift(d.rect),
                icon: d.icon.clone(),
                opacity: d.opacity,
            });
            false
        } else {
            true
        }
    });
    let mut inner_labels = Vec::new();
    scene.labels.retain(|l| {
        if inside_rect(l.rect) {
            inner_labels.push(jtb_core::scene::Label {
                rect: shift(l.rect),
                ..l.clone()
            });
            false
        } else {
            true
        }
    });
    if clip_rect.bottom > clip_rect.top && clip_rect.right > clip_rect.left {
        scene.panes.push((
            clip_rect,
            Scene {
                background: Color {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                },
                font_px: scene.font_px,
                fills: inner_fills,
                strokes: inner_strokes,
                icons: inner_icons,
                shades: Vec::new(),
                labels: inner_labels,
                hot: None,
                edge_line: scene.edge_line,
                bevel: scene.bevel,
                panels: Vec::new(),
                panes: Vec::new(),
            },
        ));
    }
}

fn button_style(hwnd: HWND) -> ButtonStyle {
    let style = BARS.with_borrow(|bars| bars.iter().find(|b| b.hwnd == hwnd).map(|b| b.style));
    style.unwrap_or_default()
}

fn bar_windows() -> Vec<HWND> {
    BARS.with_borrow(|bars| bars.iter().map(|b| b.hwnd).collect())
}

fn animate_groups() {
    for hwnd in bar_windows() {
        unsafe {
            SetTimer(Some(hwnd), TIMER_GROUP, INTRO_TICK_MS, None);
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

/// Starts the group `key` folding or unfolding on bar `bar`; false when it shows none of its
/// buttons.
pub fn ripple_group(key: &str, bar: usize, folding: bool) -> bool {
    let count = bar_windows()
        .iter()
        .map(|&hwnd| bar_ref(hwnd))
        .find(|at| at.index == bar)
        .map_or(0, |at| crate::group_children(at, key).len());
    if count == 0 {
        return false;
    }
    GROUP_MOTIONS.with_borrow_mut(|motions| {
        motions.push(GroupMotion {
            key: key.to_string(),
            bar,
            motion: Motion::new(folding),
            last: None,
            count,
        });
    });
    animate_groups();
    true
}

/// Turns a moving group around where it is; false when it is not moving.
pub fn reverse_group(key: &str, bar: usize) -> bool {
    let turned = GROUP_MOTIONS.with_borrow_mut(|motions| {
        let group = motions.iter_mut().find(|g| g.key == key && g.bar == bar)?;
        group.motion.reverse(group.count);
        Some(())
    });
    if turned.is_some() {
        animate_groups();
    }
    turned.is_some()
}

fn group_tick(hwnd: HWND) {
    let now = std::time::Instant::now();
    let folded: Vec<(String, usize)> = GROUP_MOTIONS.with_borrow_mut(|motions| {
        let mut folded = Vec::new();
        motions.retain_mut(|group| {
            let step = group
                .last
                .map_or(0.0, |at| now.duration_since(at).as_secs_f32() * 1000.0);
            group.motion.elapsed += step.min(INTRO_MAX_STEP_MS);
            group.last = Some(now);
            let done = group.motion.elapsed >= group.motion.length(group.count);
            if done && group.motion.folding {
                folded.push((group.key.clone(), group.bar));
            }
            !done
        });
        folded
    });
    for (key, bar) in folded {
        crate::finish_fold(&key, bar);
    }
    unsafe {
        if GROUP_MOTIONS.with_borrow(Vec::is_empty) {
            let _ = KillTimer(Some(hwnd), TIMER_GROUP);
        }
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

/// Plays configured glow/ripple/plugin effects on taskbar items requiring attention.
fn attention_effects(
    hwnd: HWND,
    scene: &mut Scene,
    edge: Edge,
    views: &[ButtonView],
    rows: &[Rect],
    moving: &[(Range<usize>, Motion)],
    scale: f32,
) -> Vec<jtb_core::effect::WaterRipple> {
    let theme = crate::theme::current();
    let mut from: Vec<Rect> = (views.iter().zip(rows).enumerate())
        .map(|(i, (view, row))| {
            let child = view.child && !is_tile(edge, rows, i);
            row_rect(edge, *row, child, scale)
        })
        .collect();
    if !moving.is_empty() {
        if let Some(bar) = bar_for(hwnd) {
            from = moved_rows(hwnd, bar, &from, moving);
        }
    }
    let items: Vec<(Rect, &str)> = (views.iter().zip(from))
        .filter(|(view, _)| view.attention && !view.idle)
        .filter_map(|(view, rect)| {
            let name = view
                .effect
                .as_deref()
                .or_else(|| theme.attention_animation())
                .unwrap_or("breathing");
            let moved = Rect {
                left: rect.left + view.offset_x,
                top: rect.top + view.offset_y,
                right: rect.right + view.offset_x,
                bottom: rect.bottom + view.offset_y,
            };
            (name != "none").then_some((moved, name))
        })
        .collect();
    if items.is_empty() {
        let _ = unsafe { KillTimer(Some(hwnd), TIMER_EFFECT) };
        return Vec::new();
    }
    let is_d2d = BARS.with_borrow(|bars| {
        bars.iter()
            .any(|b| b.hwnd == hwnd && b.renderer_kind == RendererKind::D2d)
    });
    let elapsed = crate::effects::elapsed_ms();
    let glow_color = theme.attention_color();
    let mut ripples = Vec::new();
    for (index, &(rect, name)) in items.iter().enumerate() {
        if name == "ripple" {
            if let Some(phase) = jtb_core::effect::water_ripple_phase(elapsed, index) {
                if is_d2d {
                    jtb_core::effect::draw_ripple_rings(scene, rect, phase, glow_color, scale);
                } else {
                    let w = (rect.right - rect.left).max(1.0);
                    let h = (rect.bottom - rect.top).max(1.0);
                    ripples.push(jtb_core::effect::WaterRipple {
                        center_x: (rect.left + rect.right) * 0.5,
                        center_y: (rect.top + rect.bottom) * 0.5,
                        radius_x: (w * 0.6).max(36.0 * scale),
                        radius_y: (h * 1.50).max(56.0 * scale),
                        phase,
                    });
                }
            }
            continue;
        }
        let Some(frame) = crate::effects::frame(name, elapsed, index, items.len()) else {
            continue;
        };
        let outline = jtb_core::effect::apply(scene, rect, &frame, glow_color, scale);
        if frame.light > 0.01 {
            jtb_core::effect::light(scene, outline, scale);
        }
    }
    unsafe {
        SetTimer(Some(hwnd), TIMER_EFFECT, DRAG_TICK_MS, None);
    }
    ripples
}

/// The buttons of the moving groups on one bar, with each group's motion.
fn moving_groups(at: crate::BarRef) -> Vec<(Range<usize>, Motion)> {
    let moving: Vec<(String, Motion)> = GROUP_MOTIONS.with_borrow(|motions| {
        let own = motions.iter().filter(|g| g.bar == at.index);
        let each = own.map(|g| (g.key.clone(), g.motion));
        each.collect()
    });
    moving
        .into_iter()
        .map(|(key, motion)| (crate::group_children(at, &key), motion))
        .filter(|(children, _)| !children.is_empty())
        .collect()
}

/// Where the `rows` of a bar are drawn while the groups of `moving` move.
fn moved_rows(
    hwnd: HWND,
    bar: AppBar,
    rows: &[Rect],
    moving: &[(Range<usize>, Motion)],
) -> Vec<Rect> {
    let (views, layout) = cached_views_and_layout(hwnd, bar);
    if views.len() != rows.len() {
        return rows.to_vec();
    }
    let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    // The rows as drawn: a window that is a whole row is indented.
    let indent = |raw: &[Rect], views: &[ButtonView]| {
        raw.iter()
            .zip(views)
            .enumerate()
            .map(|(i, (row, view))| {
                let child = view.child && !is_tile(bar.edge(), raw, i);
                row_rect(bar.edge(), *row, child, scale)
            })
            .collect::<Vec<_>>()
    };
    let open = indent(&layout.rows, &views);
    let groups: Vec<_> = moving
        .iter()
        .filter(|(g, _)| g.end <= views.len())
        .map(|(g, motion)| {
            let mut rest = views.clone();
            rest.drain(g.clone());
            let raw = layout_with(hwnd, bar, rest.len(), &rest).rows;
            (g.clone(), indent(&raw, &rest), motion.closed(g.len()))
        })
        .collect();
    let moved = jtb_core::intro::squeeze(&open, &groups);
    rows.iter()
        .zip(open.into_iter().zip(moved))
        .map(|(row, (from, to))| jtb_core::intro::carried(*row, from, to))
        .collect()
}

/// True when reserving again has not given a bar its space back.
pub fn reservation_stuck() -> bool {
    !fullscreen_active() && RESERVE_TRIES.get() > 6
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
            bar.reserve_again()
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

pub fn restyle(appearance: &Appearance) {
    BARS.with_borrow_mut(|bars| {
        for bar in bars {
            bar.style = appearance.button_style();
            bar.background = appearance.bar_color.0;
        }
    });
    invalidate_all();
}

pub fn invalidate_all() {
    CONTENT_GEN.set(CONTENT_GEN.get().wrapping_add(1));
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

/// The bar under a point of the screen.
fn window_under(point: POINT) -> Option<(HWND, AppBar)> {
    let bars: Vec<(HWND, AppBar)> =
        BARS.with_borrow(|bars| bars.iter().map(|b| (b.hwnd, b.bar)).collect());
    bars.into_iter().find(|&(hwnd, _)| {
        let mut at = point;
        let _ = unsafe { ScreenToClient(hwnd, &mut at) };
        let (width, height) = client_size(hwnd);
        at.x >= 0 && at.y >= 0 && (at.x as u32) < width && (at.y as u32) < height
    })
}

pub fn over_bar(point: POINT) -> bool {
    window_under(point).is_some()
}

/// The config index of the bar under a point of the screen.
pub fn bar_at(point: POINT) -> Option<usize> {
    window_under(point).map(|(hwnd, _)| bar_index(hwnd))
}

/// The bar under `point`, the screen rectangles of its container cells in order, and whether it
/// lies across the screen.
pub fn slot_rects(point: POINT) -> Option<(usize, Vec<Rect>, bool)> {
    let (hwnd, bar) = window_under(point)?;
    let index = bar_index(hwnd);
    let first = crate::first_slot_cell();
    let origin = bar_screen_origin(hwnd);
    let (x, y) = (origin.x as f32, origin.y as f32);
    let rects = crate::bar_cells(index)
        .into_iter()
        .zip(layout_of(hwnd, bar).tray)
        .filter(|&(at, _)| at >= first)
        .map(|(_, c)| Rect {
            left: c.left + x,
            top: c.top + y,
            right: c.right + x,
            bottom: c.bottom + y,
        })
        .collect();
    Some((index, rects, bar.edge().is_horizontal()))
}

/// The pointer's place on the screen for a mouse message of the bar.
fn screen_point(hwnd: HWND, lparam: LPARAM) -> POINT {
    let (x, y) = point_of(lparam);
    let origin = bar_screen_origin(hwnd);
    POINT {
        x: origin.x + x,
        y: origin.y + y,
    }
}

/// Whether the point of a mouse message is within some bar's block of container cells.
fn over_widgets(hwnd: HWND, lparam: LPARAM) -> bool {
    let point = screen_point(hwnd, lparam);
    let Some((_, cells, _)) = slot_rects(point) else {
        return false;
    };
    let block = cells.into_iter().reduce(|a, b| Rect {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    });
    let (x, y) = (point.x as f32, point.y as f32);
    block.is_some_and(|b| x >= b.left && x < b.right && y >= b.top && y < b.bottom)
}

/// The color of the bar `hwnd` and its glass, for a popup opened from it.
pub fn popup_style(hwnd: HWND) -> (Color, Option<GlassKind>) {
    let style = BARS.with_borrow(|bars| {
        bars.iter()
            .find(|b| b.hwnd == hwnd)
            .map(|b| (b.background, b.aero.then_some(b.glass)))
    });
    style.unwrap_or_else(|| (background_of(hwnd), None))
}

/// The color and glass of a glass bar, else of any bar, for a window that belongs to none.
pub fn window_style() -> (Color, Option<GlassKind>) {
    let hwnd = BARS.with_borrow(|bars| {
        let glass = bars.iter().find(|b| b.aero);
        glass.or(bars.first()).map(|b| b.hwnd)
    });
    popup_style(hwnd.unwrap_or_default())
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
        crate::click_row(bar_ref(hwnd), 0, Button::Left);
        return;
    }
    // The Start widget may be on some bars only: the one on this monitor, else the first.
    let all: Vec<(HWND, AppBar)> =
        BARS.with_borrow(|bars| bars.iter().map(|b| (b.hwnd, b.bar)).collect());
    let mut with_start: Vec<(HWND, AppBar, usize)> = all
        .into_iter()
        .filter_map(|(hwnd, bar)| {
            let cells = crate::bar_cells(bar_index(hwnd));
            let at = cells.into_iter().find(|&at| crate::is_start_cell(at))?;
            Some((hwnd, bar, at))
        })
        .collect();
    with_start.sort_by_key(|&(hwnd, ..)| unsafe {
        MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) != monitor
    });
    if let Some(&(hwnd, bar, at)) = with_start.first() {
        crate::note_start_press(false);
        note_start_cell(hwnd, bar, at);
        crate::open_start();
    }
}

fn bar_for(hwnd: HWND) -> Option<AppBar> {
    BARS.with_borrow(|bars| bars.iter().find(|b| b.hwnd == hwnd).map(|b| b.bar))
}

fn bar_ref(hwnd: HWND) -> crate::BarRef {
    let monitor = BARS.with_borrow(|bars| {
        bars.iter()
            .find(|b| b.hwnd == hwnd)
            .and_then(|b| b.task_monitor)
    });
    crate::BarRef {
        index: bar_index(hwnd),
        monitor,
    }
}

/// Those of the bars `among` that exist, each with the monitor it lists the windows of; none
/// lists all.
pub fn task_monitors(among: &[usize]) -> Vec<(usize, Option<RECT>)> {
    BARS.with_borrow(|bars| {
        bars.iter()
            .filter(|b| among.contains(&b.index))
            .map(|b| (b.index, b.task_monitor))
            .collect()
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

fn bar_screen_origin(hwnd: HWND) -> POINT {
    let mut origin = POINT { x: 0, y: 0 };
    unsafe {
        let _ = ClientToScreen(hwnd, &mut origin);
    }
    origin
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

pub fn local_time() -> jtb_core::clock::Time {
    let time = unsafe { GetLocalTime() };
    jtb_core::clock::Time {
        year: time.wYear,
        month: time.wMonth,
        weekday: time.wDayOfWeek,
        day: time.wDay,
        hour: time.wHour,
        minute: time.wMinute,
        second: time.wSecond,
    }
}

/// Logs the first repaints that took long enough to make the pointer feel slow.
fn note_slow_paint(build: std::time::Duration, draw: std::time::Duration) {
    const SEEN: std::time::Duration = std::time::Duration::from_millis(8);
    const MOST: u32 = 40;
    thread_local! {
        static SAID: Cell<u32> = const { Cell::new(0) };
    }
    if build + draw >= SEEN && SAID.get() < MOST {
        SAID.set(SAID.get() + 1);
        let (build, draw) = (build.as_millis(), draw.as_millis());
        log(&format!("slow: paint: build {build} ms, draw {draw} ms"));
    }
}

fn paint(hwnd: HWND, bar: AppBar) {
    let began = std::time::Instant::now();
    let (width, height) = client_size(hwnd);
    let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    let clock_extent = crate::fixed_clock_extent(bar.edge().is_horizontal());
    let clock_lines = if clock_extent > 0.0 {
        jtb_core::clock::render(&crate::clock_format(), &local_time())
    } else {
        Vec::new()
    };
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
    let at = bar_ref(hwnd);
    let link_target = dragged_from
        .filter(|_| link_drag)
        .and_then(|from| hover.filter(|to| crate::can_link(at, from, *to)));
    let tray_views = crate::tray_views(index, tray_hover);
    let mut widget_views = crate::widget_views(index, tray_views.len(), tray_hover);
    let held = BARS.with_borrow(|bars| bars.iter().find(|b| b.hwnd == hwnd)?.widget_press);
    let held = held.is_some_and(|(cell, ..)| crate::is_start_cell(cell));
    for start in widget_views.iter_mut().filter_map(|v| v.start.as_mut()) {
        start.blend = blend;
        start.pressed = held;
    }
    let (raw_views, layout) = cached_views_and_layout(hwnd, bar);
    let row_rects = layout.rows;
    let drag_block = dragged_from
        .filter(|_| !link_drag)
        .map(|from| drag_block_range(&raw_views, from))
        .unwrap_or(0..0);
    let (start_drag_timer, drag_offsets) = BARS.with_borrow_mut(|bars| {
        let Some(entry) = bars.iter_mut().find(|b| b.hwnd == hwnd) else {
            return (false, Vec::new());
        };
        entry.drag_springs.sync(
            &raw_views,
            &row_rects,
            bar.edge(),
            dragged_from,
            hover,
            link_drag,
        );
        let mut arm_drag = false;
        if entry.drag_springs.needs_tick() && !entry.drag_timer {
            entry.drag_timer = true;
            entry.drag_last_tick = Some(std::time::Instant::now());
            arm_drag = true;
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
        (arm_drag, offsets)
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
        button_style(hwnd),
    );
    scene.apply_theme(
        &crate::theme::current(),
        bar.edge(),
        &row_rects,
        &views,
        scale,
    );
    if BARS.with_borrow(|bars| bars.iter().any(|b| b.hwnd == hwnd && b.aero)) {
        scene.apply_aero(bar.edge(), width as f32, height as f32, scale);
    }
    let intro = INTRO.get().map(|(elapsed, _)| elapsed);
    let sideways = bar.edge().is_horizontal();
    let line_count = jtb_core::intro::lines(&row_rects, sideways).len();
    let intro = intro.filter(|ms| *ms < jtb_core::intro::duration_ms(line_count));
    if let Some(elapsed) = intro {
        let bounds: Vec<_> = views
            .iter()
            .zip(&row_rects)
            .enumerate()
            .map(|(i, (view, row))| {
                let child = view.child && !is_tile(bar.edge(), &row_rects, i);
                row_rect(bar.edge(), *row, child, scale)
            })
            .collect();
        let bounds = jtb_core::intro::lines(&bounds, sideways);
        jtb_core::intro::ripple(&mut scene, &bounds, elapsed, scale);
    }
    let moving = if intro.is_none() {
        moving_groups(at)
    } else {
        Vec::new()
    };
    let mut rippling = intro.is_some();
    if !moving.is_empty() {
        let from: Vec<_> = views
            .iter()
            .zip(&row_rects)
            .enumerate()
            .map(|(i, (view, row))| {
                let child = view.child && !is_tile(bar.edge(), &row_rects, i);
                row_rect(bar.edge(), *row, child, scale)
            })
            .collect();
        for (children, motion) in &moving {
            let Some(bounds) = from.get(children.clone()) else {
                continue;
            };
            let windows = bounds.len();
            let bounds = jtb_core::intro::lines(bounds, sideways);
            let at = motion.at(windows);
            rippling |= motion.folding || at < jtb_core::intro::duration_ms(windows);
            jtb_core::intro::ripple_spread(&mut scene, &bounds, windows, at, scale);
        }
        // After the ripple, which would take anything moved over a group button for a part
        // of it.
        let to = moved_rows(hwnd, bar, &from, &moving);
        jtb_core::intro::relayout(&mut scene, &from, &to);
    }
    let mut ripples = Vec::new();
    if intro.is_none() {
        rippling |= draw_panel_motion(hwnd, bar, &mut scene, &views);
        ripples = attention_effects(
            hwnd,
            &mut scene,
            bar.edge(),
            &views,
            &row_rects,
            &moving,
            scale,
        );
    }
    // The ripple has the hover light while it plays.
    let lit = hover.filter(|_| !dragging && !rippling).and_then(|i| {
        let view = views.get(i).filter(|v| v.start.is_none())?;
        Some((i, view, row_rects.get(i)?))
    });
    if let Some((i, view, row)) = lit {
        let at = BARS.with_borrow(|bars| {
            // A drag from another program hovers a button without a pointer of ours.
            let entry = bars.iter().find(|b| b.hwnd == hwnd && b.hover.is_some());
            entry.and_then(|b| b.pointer)
        });
        let child = view.child && !is_tile(bar.edge(), &row_rects, i);
        let base = row_rect(bar.edge(), *row, child, scale);
        let bounds = Rect {
            left: base.left + view.offset_x,
            top: base.top + view.offset_y,
            right: base.right + view.offset_x,
            bottom: base.bottom + view.offset_y,
        };
        scene.hot_track(bounds, at, tint_of(&views, i), scale);
    }
    if tray_hover.is_some() && !dragging {
        let at =
            BARS.with_borrow(|bars| bars.iter().find(|b| b.hwnd == hwnd).and_then(|b| b.pointer));
        let under = at.and_then(|(x, y)| {
            let holds = |p: &&Rect| x >= p.left && x < p.right && y >= p.top && y < p.bottom;
            scene.panels.iter().find(holds).copied()
        });
        if let Some(panel) = under {
            // Colored by the icon or cover on it, as a task button is by its icon.
            let inside = |r: &Rect| r.left >= panel.left && r.right <= panel.right;
            let level = |r: &Rect| r.top >= panel.top && r.bottom <= panel.bottom;
            let icon = scene
                .icons
                .iter()
                .find(|i| inside(&i.rect) && level(&i.rect));
            let tint = icon.map_or(HOT_PLAIN, |i| hot_tint(&i.icon));
            scene.hot_track(panel, at, tint, scale);
        }
    }
    let mut timer_edge = None;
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
        let mut round = Vec::new();
        for (label_idx, label) in scene.labels.iter().enumerate() {
            if label.marquee.is_none() {
                continue;
            }
            let text_w = r.measure_text_width(scene.font_px * label.font_scale, &label.text)?;
            if text_w > label.rect.right - label.rect.left {
                round.push((label_idx, text_w + MARQUEE_GAP_PX * scale));
            }
        }
        timer_edge = BARS.with_borrow_mut(|bars| {
            let bar = bars.iter_mut().find(|b| b.hwnd == hwnd)?;
            bar.scroller.truncate(button_count);
            let texts: Vec<&str> = round
                .iter()
                .map(|&(i, _)| scene.labels[i].text.as_str())
                .collect();
            let texts = texts.join("\n");
            bar.marquee = match bar.marquee.take() {
                _ if round.is_empty() => None,
                Some(old) if old.0 == texts => Some(old),
                _ => Some((texts, std::time::Instant::now())),
            };
            if let Some((_, since)) = &bar.marquee {
                let secs = since.elapsed().as_secs_f32();
                for &(i, period) in &round {
                    scene.labels[i].scroll_x =
                        marquee_offset(secs, period, MARQUEE_SPEED_PX * scale);
                    scene.labels[i].marquee = Some(period);
                }
            }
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
            let want =
                bar.marquee.is_some() || bar.scroller.needs_timer(bar.title_scroll, bar.hover);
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
        let built = began.elapsed();
        r.set_ripples(bar.edge(), &ripples);
        let drawn = r.draw(&scene);
        note_slow_paint(built, began.elapsed() - built);
        drawn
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
}

/// Repaints as the pointer moves over a button, so that its glow keeps up.
fn follow_pointer(hwnd: HWND, button: Option<usize>, tray: Option<usize>, lparam: LPARAM) {
    let (x, y) = point_of(lparam);
    let at = Some((x as f32, y as f32));
    let rippling = INTRO.get().is_some() || GROUP_MOTIONS.with_borrow(|m| !m.is_empty());
    let want_glow = !rippling && (button.is_some() || tray.is_some_and(crate::is_widget_cell));
    let now = std::time::Instant::now();
    let repaint = BARS.with_borrow_mut(|bars| {
        let entry = bars.iter_mut().find(|b| b.hwnd == hwnd)?;
        let moved = std::mem::replace(&mut entry.pointer, at) != at;
        let due = now.duration_since(entry.last_pointer_paint)
            >= std::time::Duration::from_millis(DRAG_TICK_MS as u64);
        if want_glow && !entry.dragging && moved && due {
            entry.last_pointer_paint = now;
            Some(true)
        } else {
            Some(false)
        }
    });
    if repaint == Some(true) {
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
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
        let moved = bar.scroller.tick(dt, bar.title_scroll, bar.hover, scale);
        let changed = moved || bar.marquee.is_some();
        let stop = bar.marquee.is_none() && !bar.scroller.needs_timer(bar.title_scroll, bar.hover);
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
/// Moves the weather pictures in the hovered `cell` one frame on, or stops them when there are none.
fn animate_under(hwnd: HWND, cell: Option<usize>) {
    let skies = cell.map(crate::animation_at).unwrap_or_default();
    if skies.is_empty() {
        let was_running = unsafe { KillTimer(Some(hwnd), TIMER_ANIMATE) }.is_ok();
        if !was_running {
            return;
        }
        crate::animate::stop();
    } else {
        crate::animate::tick(&skies);
        unsafe {
            SetTimer(Some(hwnd), TIMER_ANIMATE, ANIMATE_TICK_MS, None);
        }
    }
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

fn fade_step(hwnd: HWND) {
    let fixed = crate::start_enabled();
    let cell = BARS.with_borrow(|bars| bars.iter().find(|b| b.hwnd == hwnd)?.tray_hover);
    let on_widget = cell.is_some_and(crate::is_start_cell);
    let settled = BARS.with_borrow_mut(|bars| {
        let Some(bar) = bars.iter_mut().find(|b| b.hwnd == hwnd) else {
            return true;
        };
        let hot = on_widget || (fixed && bar.hover == Some(0));
        let target = if hot { 1.0 } else { 0.0 };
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

fn cached_views_and_layout(hwnd: HWND, bar: AppBar) -> (Vec<ButtonView>, BarLayout) {
    let (width, height) = client_size(hwnd);
    let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    let key = (CONTENT_GEN.get(), width, height, scale.to_bits());
    let hit = BARS.with_borrow(|bars| {
        bars.iter().find(|b| b.hwnd == hwnd).and_then(|b| {
            b.cached_layout
                .as_ref()
                .filter(|(g, w, h, s, _, _)| (*g, *w, *h, *s) == key)
                .map(|(_, _, _, _, views, layout)| (views.clone(), layout.clone()))
        })
    });
    if let Some(pair) = hit {
        return pair;
    }
    let views = crate::bar_views(bar_ref(hwnd));
    let layout = layout_with(hwnd, bar, views.len(), &views);
    BARS.with_borrow_mut(|bars| {
        if let Some(entry) = bars.iter_mut().find(|b| b.hwnd == hwnd) {
            entry.cached_layout = Some((key.0, key.1, key.2, key.3, views.clone(), layout.clone()));
        }
    });
    (views, layout)
}

fn layout_of(hwnd: HWND, bar: AppBar) -> BarLayout {
    cached_views_and_layout(hwnd, bar).1
}

/// `layout_for` with the given buttons.
fn layout_with(hwnd: HWND, bar: AppBar, count: usize, views: &[ButtonView]) -> BarLayout {
    let (width, height) = client_size(hwnd);
    let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    let index = bar_index(hwnd);
    let tray = crate::tray_views(index, None);
    let widgets = crate::widget_views(index, tray.len(), None);
    let plan = widget_plan(bar.edge(), width as f32, scale, &widgets);
    let clock_extent = crate::fixed_clock_extent(bar.edge().is_horizontal());
    let mut layout = bar_layout_with_plan(
        bar.edge(),
        width as f32,
        height as f32,
        scale,
        count,
        start_art_size(views),
        tray.len(),
        &plan,
        clock_extent,
        button_style(hwnd).gap(),
    );
    let children: Vec<bool> = views.iter().map(|v| v.child).collect();
    let fixed = usize::from(start_art_size(views).is_some());
    let gap = button_style(hwnd).gap();
    let tiling: Vec<_> = views.iter().map(|v| v.tiling).collect();
    tile_rows(
        bar.edge(),
        &mut layout.rows,
        &children,
        &tiling,
        fixed,
        scale,
        gap,
    );
    layout
}

fn clock_anchor(hwnd: HWND, bar: AppBar) -> Option<jtb_win::flyout::Anchor> {
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect};
    flyout_anchor().or_else(|| {
        let mut bar_rect = RECT::default();
        unsafe { GetWindowRect(hwnd, &mut bar_rect) }.ok()?;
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
    let origin = bar_screen_origin(hwnd);
    Some(RECT {
        left: origin.x + icon.left as i32,
        top: origin.y + icon.top as i32,
        right: origin.x + icon.right as i32,
        bottom: origin.y + icon.bottom as i32,
    })
}

/// Tells the app where the Start button is on screen, so the menu can be opened next to it.
fn note_start_rect(hwnd: HWND, bar: AppBar) {
    if let Some(rect) = layout_of(hwnd, bar).rows.first().copied() {
        note_start_place(hwnd, bar, rect);
    }
}

/// Like `note_start_rect`, for the Start widget in cell `at`.
fn note_start_cell(hwnd: HWND, bar: AppBar, at: usize) {
    let cells = crate::bar_cells(bar_index(hwnd));
    let local = cells.iter().position(|&c| c == at);
    if let Some(rect) = local.and_then(|i| layout_of(hwnd, bar).tray.get(i).copied()) {
        note_start_place(hwnd, bar, rect);
    }
}

fn note_start_place(hwnd: HWND, bar: AppBar, rect: Rect) {
    let origin = bar_screen_origin(hwnd);
    let mut window = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut window);
    }
    crate::note_start_bar(bar.edge(), window, hwnd);
    crate::note_start_rect(RECT {
        left: origin.x + rect.left as i32,
        top: origin.y + rect.top as i32,
        right: origin.x + rect.right as i32,
        bottom: origin.y + rect.bottom as i32,
    });
}

/// The button under a point, where it is drawn now.
fn hit_row(hwnd: HWND, bar: AppBar, rows: &[Rect], x: f32, y: f32) -> Option<usize> {
    let moving = moving_groups(bar_ref(hwnd));
    if moving.is_empty() {
        return hit_test(rows, x, y);
    }
    // Rows sliding up are drawn over the buttons still going, so the last one wins.
    let mut drawn = moved_rows(hwnd, bar, rows, &moving);
    drawn.reverse();
    hit_test(&drawn, x, y).map(|at| drawn.len() - 1 - at)
}

fn hit_at(hwnd: HWND, bar: AppBar, lparam: LPARAM) -> Hit {
    let (width, height) = client_size(hwnd);
    let (bx, by) = point_of(lparam);
    let (x, y) = (bx as f32, by as f32);
    let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    let layout = layout_of(hwnd, bar);
    let flag = || {
        let flown = layout.flags.iter();
        flown
            .map(|&(at, rect)| (at, hit_test(&[rect], x, y)))
            .find_map(|(at, hit)| hit.map(|_| at))
    };
    let cell = hit_test(&layout.tray, x, y)
        .or_else(flag)
        .and_then(|at| crate::bar_cells(bar_index(hwnd)).get(at).copied())
        // The buttons lie on the task list widget; arranging picks the widget instead.
        .filter(|&at| {
            crate::editing()
                || crate::widget_at(at) != Some(jtb_core::containers::TASKS)
                || hit_row(hwnd, bar, &layout.rows, x, y).is_none()
        });
    if let Some(at) = cell {
        Hit::Tray(at)
    } else if let Some(at) = hit_row(hwnd, bar, &layout.rows, x, y) {
        Hit::Button(at)
    } else {
        let clock_extent = crate::fixed_clock_extent(bar.edge().is_horizontal());
        let clock = jtb_core::buttons::clock_rect_sized(
            bar.edge(),
            width as f32,
            height as f32,
            scale,
            clock_extent,
        );
        let inside = x >= clock.left && x <= clock.right && y >= clock.top && y <= clock.bottom;
        if clock_extent > 0.0 && inside {
            Hit::Clock
        } else {
            Hit::Nothing
        }
    }
}

/// Writes the tooltip again when what it says has changed under the pointer.
pub fn refresh_tip() {
    if !jtb_win::tooltip::visible() {
        return;
    }
    let under = BARS.with_borrow(|bars| {
        bars.iter()
            .find_map(|b| Some((b.hwnd, b.bar, b.tray_hover?)))
    });
    let Some((hwnd, bar, at)) = under else {
        return;
    };
    let changed = crate::tray_tooltip(at).is_some_and(|now| TIP_TEXT.with_borrow(|t| *t != now));
    if changed {
        show_tray_tip(hwnd, bar, at);
    }
}

/// Shows the tooltip of tray icon `at` on the side of its cell that faces into the screen.
fn show_tray_tip(hwnd: HWND, bar: AppBar, at: usize) {
    let Some(text) = crate::tray_tooltip(at) else {
        jtb_win::tooltip::hide();
        return;
    };
    TIP_TEXT.set(text.clone());
    let local = crate::bar_cells(bar_index(hwnd))
        .iter()
        .position(|&c| c == at);
    let Some(cell) = local.and_then(|i| layout_of(hwnd, bar).tray.get(i).copied()) else {
        return;
    };
    let origin = bar_screen_origin(hwnd);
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
    let (width, height) = client_size(hwnd);
    let (bx, by) = point_of(lparam);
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
        let views = crate::bar_views(bar_ref(hwnd));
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

/// Records or clears the press on a widget; returns what was recorded before.
fn set_widget_press(
    hwnd: HWND,
    press: Option<(usize, i32, i32)>,
) -> (Option<(usize, i32, i32)>, bool) {
    BARS.with_borrow_mut(|bars| {
        let Some(bar) = bars.iter_mut().find(|b| b.hwnd == hwnd) else {
            return (None, false);
        };
        let before = (bar.widget_press, bar.widget_dragging);
        bar.widget_press = press;
        bar.widget_dragging = false;
        before
    })
}

/// Whether a widget is being dragged: a press on one that has moved a few pixels.
fn note_widget_drag(hwnd: HWND, lparam: LPARAM) -> bool {
    let (x, y) = point_of(lparam);
    BARS.with_borrow_mut(|bars| {
        let Some(bar) = bars.iter_mut().find(|b| b.hwnd == hwnd) else {
            return false;
        };
        if let Some((_, px, py)) = bar.widget_press {
            bar.widget_dragging |= (x - px).abs() > 6 || (y - py).abs() > 6;
        }
        bar.widget_dragging
    })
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
    } else if over.is_some_and(|to| crate::can_link(bar_ref(hwnd), from, to)) {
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

fn files_dropped(hwnd: HWND, files: Vec<String>) {
    crate::pin_files(bar_index(hwnd), files);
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
    let Some(id) = over.and_then(|index| crate::row_window(bar_ref(hwnd), index)) else {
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
        crate::click_row(bar_ref(hwnd), index, button);
    }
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
    let (views, layout) = cached_views_and_layout(hwnd, bar);
    let rows = layout.rows;
    let rect = *rows.get(row)?;
    let child = views.get(row).is_some_and(|view| view.child) && !is_tile(bar.edge(), &rows, row);
    let close = close_rect(bar.edge(), row_rect(bar.edge(), rect, child, scale), slide);
    let (x, y) = point_of(lparam);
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
        bar.close_stepped = std::time::Instant::now();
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

/// Steps the close button from a mouse move: every move repaints, and a pending paint holds back
/// `WM_TIMER`, so the slide would wait until the pointer rests.
fn close_catch_up(hwnd: HWND) {
    let tick = std::time::Duration::from_millis(CLOSE_TICK_MS.into());
    let due = BARS.with_borrow(|bars| {
        bars.iter().find(|b| b.hwnd == hwnd).is_some_and(|b| {
            let moving = b
                .close_row
                .is_some_and(|row| b.close_want != Some(row) || b.close_slide < 1.0);
            moving && b.close_stepped.elapsed() >= tick
        })
    });
    if due {
        close_step(hwnd);
    }
}

/// Opens the previews of the hovered button, or closes them when it has no windows.
fn show_preview(hwnd: HWND, bar: AppBar) {
    let at = BARS.with_borrow(|bars| {
        bars.iter()
            .find(|b| b.hwnd == hwnd && b.press.is_none())
            .and_then(|b| b.hover)
    });
    let Some(at) = at else { return };
    let windows = crate::row_windows(bar_ref(hwnd), at);
    let (views, layout) = cached_views_and_layout(hwnd, bar);
    let Some(row) = layout.rows.get(at).copied() else {
        return;
    };
    let origin = bar_screen_origin(hwnd);
    let anchor = RECT {
        left: origin.x + row.left as i32,
        top: origin.y + row.top as i32,
        right: origin.x + row.right as i32,
        bottom: origin.y + row.bottom as i32,
    };
    let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    let (background, glass) = popup_style(hwnd);
    let tint = tint_of(&views, at);
    crate::preview::show(&windows, anchor, bar.edge(), scale, background, glass, tint);
}

/// The glow color of the button at `at`. A window whose icon is hidden under its group takes the
/// group header's.
fn tint_of(views: &[ButtonView], at: usize) -> Color {
    let Some(view) = views.get(at) else {
        return HOT_PLAIN;
    };
    let header = || views[..at].iter().rev().find(|v| !v.child);
    let icon = view
        .icon
        .as_ref()
        .or_else(|| header().filter(|_| view.child)?.icon.as_ref());
    icon.map_or(HOT_PLAIN, |icon| hot_tint(icon))
}

/// Restarts the wait for previews; open ones move to the new button at once.
fn follow_preview(hwnd: HWND, bar: AppBar, button: Option<usize>) {
    unsafe {
        let _ = KillTimer(Some(hwnd), TIMER_PREVIEW);
    }
    if button.is_none() {
        return;
    }
    if jtb_win::preview::visible() {
        show_preview(hwnd, bar);
    } else {
        unsafe {
            SetTimer(Some(hwnd), TIMER_PREVIEW, PREVIEW_DELAY_MS, None);
        }
    }
}

fn drop_preview(hwnd: HWND) {
    unsafe {
        let _ = KillTimer(Some(hwnd), TIMER_PREVIEW);
    }
    jtb_win::preview::hide();
}

/// Moves the hover highlight, and asks for `WM_MOUSELEAVE` once per entry into the window.
fn hover_to(hwnd: HWND, hover: Option<usize>, tray: Option<usize>) -> Option<usize> {
    let moved = BARS.with_borrow(|bars| {
        bars.iter()
            .find(|b| b.hwnd == hwnd)
            .is_some_and(|b| b.hover != hover)
    });
    let closable = moved.then(|| {
        hover.is_some_and(|i| {
            let Some(bar) = bar_for(hwnd) else {
                return false;
            };
            let (views, layout) = cached_views_and_layout(hwnd, bar);
            views.get(i).is_some_and(|v| v.closable) && !is_tile(bar.edge(), &layout.rows, i)
        })
    });
    let was = BARS.with_borrow(|bars| bars.iter().find(|b| b.hwnd == hwnd)?.tray_hover);
    let widget_changed =
        was.is_some_and(crate::is_start_cell) != tray.is_some_and(crate::is_start_cell);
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
    if widget_changed || (hot_changed && crate::start_enabled()) {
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
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_LBUTTONDOWN => {
                drop_preview(hwnd);
                if let Some(bar) = bar {
                    if let Hit::Tray(at) = hit_at(hwnd, bar, lparam) {
                        jtb_win::tooltip::hide();
                        if crate::is_widget_cell(at)
                            && (crate::widget_at(at).is_some() || crate::editing())
                        {
                            // The click waits for the release, as the press may start a drag.
                            let (x, y) = point_of(lparam);
                            set_widget_press(hwnd, Some((at, x, y)));
                            SetCapture(hwnd);
                            if crate::is_start_cell(at) {
                                crate::note_start_press(true);
                                let _ = InvalidateRect(Some(hwnd), None, false);
                            }
                        } else {
                            crate::tray_press(at, Side::Left);
                        }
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
                let (widget_press, widget_dragging) = set_widget_press(hwnd, None);
                let _ = ReleaseCapture();
                if let Some(bar) = bar {
                    if let Some(row) = close_row {
                        if close_hit(hwnd, bar, lparam) == Some(row) {
                            crate::close_row(bar_ref(hwnd), row);
                            restart_close_slide(hwnd);
                        }
                        return LRESULT(0);
                    }
                    if let Some((from, _, _)) = widget_press {
                        if crate::is_start_cell(from) {
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                        jtb_win::shell::set_arrow_cursor();
                        crate::arrange_widgets(false);
                        match hit_at(hwnd, bar, lparam) {
                            // Containers drop what their preview shows.
                            _ if widget_dragging && crate::has_containers() => {
                                let placed = crate::drag_end();
                                if !placed && crate::editing() && !over_widgets(hwnd, lparam) {
                                    crate::drag_off(from);
                                }
                            }
                            Hit::Tray(to) if widget_dragging => crate::drop_widget(from, to),
                            Hit::Tray(to) if to == from && crate::is_part_cell(from) => {
                                if crate::is_start_cell(from) {
                                    note_start_cell(hwnd, bar, from);
                                }
                                crate::click_part(from);
                            }
                            Hit::Tray(to) if to == from => {
                                crate::tray_press(from, Side::Left);
                            }
                            Hit::Tray(_) => {}
                            _ => {}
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
                                crate::calendar::toggle(&anchor);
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
                    let at = bar_ref(hwnd);
                    match press {
                        Some((from, _, _)) if dragging => {
                            let (bx, by) = point_of(lparam);
                            log(&format!(
                                "drag from button {from} to {target:?} at ({bx}, {by}) (link={linking})"
                            ));
                            if let Some(to) = target {
                                if linking {
                                    crate::link(at, from, to);
                                } else {
                                    BARS.with_borrow_mut(|bars| {
                                        if let Some(entry) =
                                            bars.iter_mut().find(|b| b.hwnd == hwnd)
                                        {
                                            entry.drag_springs.reset();
                                        }
                                    });
                                    crate::reorder(at, from, to);
                                }
                            }
                        }
                        Some((from, _, _)) if Some(from) == target => {
                            if from == 0 && crate::start_enabled() {
                                note_start_rect(hwnd, bar);
                            }
                            crate::click_row(at, from, Button::Left);
                        }
                        _ => {}
                    }
                }
                LRESULT(0)
            }
            WM_RBUTTONDOWN => {
                drop_preview(hwnd);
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
                        Hit::Tray(at) if crate::is_widget_cell(at) => crate::widget_menu(hwnd, at),
                        Hit::Tray(at) => crate::tray_mouse(at, Mouse::Up(Side::Right)),
                        Hit::Button(index) => {
                            crate::context_menu(bar_ref(hwnd), index, hwnd);
                        }
                        Hit::Nothing | Hit::Clock => crate::bar_menu(hwnd),
                    }
                }
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                if let Some(bar) = bar {
                    let notches = f32::from((wparam.0 >> 16) as u16 as i16) / 120.0;
                    // The wheel's position is on the screen, unlike that of the buttons.
                    let (x, y) = point_of(lparam);
                    let mut at = POINT { x, y };
                    let _ = ScreenToClient(hwnd, &mut at);
                    let local = (at.y as u16 as usize) << 16 | at.x as u16 as usize;
                    if let Hit::Tray(at) = hit_at(hwnd, bar, LPARAM(local as isize)) {
                        crate::wheel_widget(at, notches);
                    }
                }
                LRESULT(0)
            }
            WM_MBUTTONUP => {
                if let Some(bar) = bar {
                    if let Hit::Tray(at) = hit_at(hwnd, bar, lparam) {
                        if crate::widget_input(at, jtb_win::plugin::Input::Middle) {
                            return LRESULT(0);
                        }
                        let toggle: Option<fn(usize)> = match crate::widget_at(at) {
                            Some("media") => Some(crate::toggle_big_cover),
                            Some("weather") => Some(crate::toggle_weather_panel),
                            Some("memory") => Some(crate::toggle_memory_panel),
                            Some("ai-usage") => Some(crate::toggle_usage_panel),
                            _ => None,
                        };
                        match toggle {
                            Some(toggle) if !crate::editing() && !bar.edge().is_horizontal() => {
                                jtb_win::tooltip::hide();
                                let own = BARS.with_borrow(|bars| {
                                    bars.iter().find(|b| b.hwnd == hwnd).map(|b| b.index)
                                });
                                if let Some(own) = own {
                                    let open = crate::panel_open(at, own);
                                    move_panel(hwnd, at, open, toggle, own);
                                }
                            }
                            _ => crate::tray_mouse(at, Mouse::Up(Side::Middle)),
                        }
                    }
                }
                LRESULT(0)
            }
            WM_MBUTTONDOWN => {
                drop_preview(hwnd);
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
                    let moved = BARS.with_borrow(|bars| {
                        bars.iter().any(|b| b.hwnd == hwnd && b.hover != button)
                    });
                    let before = hover_to(hwnd, button, tray);
                    if note_widget_drag(hwnd, lparam) {
                        // The highlight follows the pointer and marks where the widget lands.
                        crate::arrange_widgets(true);
                        let pressed = BARS.with_borrow(|bars| {
                            bars.iter()
                                .find(|b| b.hwnd == hwnd)
                                .and_then(|b| b.widget_press)
                        });
                        if let Some((from, _, _)) = pressed {
                            let at = screen_point(hwnd, lparam);
                            crate::drag_over(crate::Dragged::Cell(from), at);
                        }
                        jtb_win::shell::set_move_cursor();
                        jtb_win::tooltip::hide();
                        return LRESULT(0);
                    }
                    if is_dragging {
                        drop_preview(hwnd);
                    } else if moved {
                        follow_preview(hwnd, bar, button);
                    }
                    follow_pointer(hwnd, button, tray, lparam);
                    close_catch_up(hwnd);
                    set_close_hot(hwnd, close_hit(hwnd, bar, lparam).is_some());
                    crate::tray_hover_events(before, tray);
                    if before != tray {
                        animate_under(hwnd, tray);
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
                let (_, widget_dragging) = set_widget_press(hwnd, None);
                if widget_dragging {
                    crate::drag_cancel();
                    crate::arrange_widgets(false);
                }
                if dragging || widget_dragging {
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
                let _ = KillTimer(Some(hwnd), TIMER_PREVIEW);
                let before = hover_to(hwnd, None, None);
                crate::tray_hover_events(before, None);
                animate_under(hwnd, None);
                jtb_win::tooltip::hide();
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_ANIMATE => {
                let cell =
                    BARS.with_borrow(|bars| bars.iter().find(|b| b.hwnd == hwnd)?.tray_hover);
                animate_under(hwnd, cell);
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_EFFECT => {
                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_GROUP => {
                group_tick(hwnd);
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_PANEL => {
                panel_tick(hwnd);
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_INTRO => {
                intro_tick(hwnd);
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
            WM_TIMER if wparam.0 == TIMER_PREVIEW => {
                let _ = KillTimer(Some(hwnd), TIMER_PREVIEW);
                if let Some(bar) = bar.filter(|_| !fullscreen_active()) {
                    show_preview(hwnd, bar);
                }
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
