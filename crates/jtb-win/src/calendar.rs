//! The calendar flyout's window, opened next to the clock. The program draws it.
use std::cell::{Cell, RefCell};
use std::mem::size_of;
use std::time::{Duration, Instant};

use jtb_core::calendar::{layout, Date, Hit, Layout, Month, View, RADIUS};
use jtb_core::Edge;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_IFIRSTDAYOFWEEK};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    CreateRoundRectRgn, InvalidateRect, SetWindowRgn, ValidateRect,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, LoadCursorW, RegisterClassW,
    SetForegroundWindow, SetWindowPos, ShowWindow, IDC_ARROW, SWP_NOACTIVATE, SWP_NOZORDER,
    SW_SHOW, WA_INACTIVE, WM_ACTIVATE, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WNDCLASSW, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

use crate::flyout::Anchor;

const CLASS_NAME: PCWSTR = w!("JtbCalendarPopup");
/// Between the flyout and the bar or the screen edge, at 100% scale.
const GAP: f32 = 8.0;

/// What the program does for the flyout.
#[derive(Clone, Copy)]
pub struct Events {
    pub paint: fn(HWND),
    /// The window is gone; what was kept for drawing it can go too.
    pub closed: fn(),
}

/// What there is to draw.
pub struct Content {
    pub layout: Layout,
    pub view: View,
}

struct State {
    window: HWND,
    layout: Layout,
    first: Month,
    first_weekday: u16,
    pointer: Option<(f32, f32)>,
    events: Events,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static LAST_CLOSED: Cell<Option<Instant>> = const { Cell::new(None) };
}

fn today() -> Date {
    let now = unsafe { GetLocalTime() };
    Date {
        year: now.wYear,
        month: now.wMonth,
        day: now.wDay,
    }
}

/// The user's first day of the week, 0 for Sunday.
fn first_weekday() -> u16 {
    let mut text = [0u16; 4];
    let length =
        unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_IFIRSTDAYOFWEEK, Some(&mut text)) };
    // Windows counts from Monday.
    if length > 0 && (u16::from(b'0')..=u16::from(b'6')).contains(&text[0]) {
        (text[0] - u16::from(b'0') + 1) % 7
    } else {
        0
    }
}

pub fn content() -> Option<Content> {
    STATE.with_borrow(|s| {
        let s = s.as_ref()?;
        Some(Content {
            layout: s.layout.clone(),
            view: View {
                first: s.first,
                today: today(),
                first_weekday: s.first_weekday,
                hot: s.pointer.and_then(|(x, y)| s.layout.hit(x, y)),
                pointer: s.pointer,
            },
        })
    })
}

fn repaint(window: HWND) {
    unsafe {
        let _ = InvalidateRect(Some(window), None, false);
    }
}

/// Moves the top month `by` months, or back to today's with `None`.
fn turn(window: HWND, by: Option<i32>) {
    STATE.with_borrow_mut(|s| {
        if let Some(s) = s {
            s.first = by.map_or_else(|| Month::of(today()), |by| s.first.shift(by));
        }
    });
    repaint(window);
}

fn point(lparam: LPARAM) -> (f32, f32) {
    let x = f32::from(lparam.0 as u16 as i16);
    let y = f32::from((lparam.0 >> 16) as u16 as i16);
    (x, y)
}

fn close(window: HWND) {
    unsafe {
        let _ = DestroyWindow(window);
    }
}

extern "system" fn popup_proc(window: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ACTIVATE if (wparam.0 & 0xffff) as u32 == WA_INACTIVE => close(window),
        WM_KEYDOWN if wparam.0 == usize::from(VK_ESCAPE.0) => close(window),
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            if let Some(events) = STATE.with_borrow(|s| s.as_ref().map(|s| s.events)) {
                (events.paint)(window);
            }
            unsafe {
                let _ = ValidateRect(Some(window), None);
            }
        }
        WM_MOUSEMOVE => {
            let changed = STATE.with_borrow_mut(|s| {
                let Some(s) = s else {
                    return false;
                };
                let at = point(lparam);
                let was = s.pointer.replace(at);
                let lit = s.layout.hit(at.0, at.1);
                // The glow follows the pointer.
                was != Some(at)
                    && (lit.is_some() || was.and_then(|p| s.layout.hit(p.0, p.1)) != lit)
            });
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: window,
                dwHoverTime: 0,
            };
            unsafe {
                let _ = TrackMouseEvent(&mut track);
            }
            if changed {
                repaint(window);
            }
        }
        WM_MOUSELEAVE => {
            STATE.with_borrow_mut(|s| {
                if let Some(s) = s {
                    s.pointer = None;
                }
            });
            repaint(window);
        }
        WM_LBUTTONUP => {
            let (x, y) = point(lparam);
            match STATE.with_borrow(|s| s.as_ref().and_then(|s| s.layout.hit(x, y))) {
                Some(Hit::Previous) => turn(window, Some(-1)),
                Some(Hit::Next) => turn(window, Some(1)),
                Some(Hit::Title(_)) => turn(window, None),
                Some(Hit::Day(..)) | None => {}
            }
        }
        WM_MOUSEWHEEL => {
            let delta = (wparam.0 >> 16) as u16 as i16;
            if delta != 0 {
                turn(window, Some(if delta > 0 { -1 } else { 1 }));
            }
        }
        WM_DESTROY => {
            LAST_CLOSED.set(Some(Instant::now()));
            if let Some(state) = STATE.take() {
                (state.events.closed)();
            }
        }
        _ => return unsafe { DefWindowProcW(window, msg, wparam, lparam) },
    }
    LRESULT(0)
}

fn register_class() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        let Ok(instance) = GetModuleHandleW(None) else {
            return;
        };
        let class = WNDCLASSW {
            hInstance: instance.into(),
            lpszClassName: CLASS_NAME,
            lpfnWndProc: Some(popup_proc),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&class);
    });
}

/// Rounds the corners, by the window manager where it can (Windows 11), else by a region.
pub fn round_corners(window: HWND, width: i32, height: i32, radius: i32) {
    unsafe {
        let preference = DWMWCP_ROUND;
        let rounded = DwmSetWindowAttribute(
            window,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const preference).cast(),
            size_of_val(&preference) as u32,
        );
        if rounded.is_err() {
            let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, 2 * radius, 2 * radius);
            // The window owns the region from here on.
            SetWindowRgn(window, Some(region), false);
            return;
        }
        // The window draws its own border.
        let none = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_BORDER_COLOR,
            (&raw const none).cast(),
            size_of_val(&none) as u32,
        );
    }
}

/// Toggles the calendar next to the clock defined by `anchor`. A `composed` window has no surface
/// of its own, so `events.paint` has to draw it through DirectComposition.
pub fn toggle(anchor: &Anchor, months: u32, composed: bool, events: Events) {
    if let Some(window) = STATE.with_borrow(|s| s.as_ref().map(|s| s.window)) {
        close(window);
        return;
    }
    if LAST_CLOSED
        .get()
        .is_some_and(|closed| closed.elapsed() < Duration::from_millis(250))
    {
        return;
    }
    register_class();

    let scale = unsafe { GetDpiForWindow(anchor.window) }.max(96) as f32 / 96.0;
    let gap = (GAP * scale).round() as i32;
    let (bar, monitor, click) = (anchor.bar, anchor.monitor, anchor.click);
    let mut room = (
        monitor.right - monitor.left - 2 * gap,
        monitor.bottom - monitor.top - 2 * gap,
    );
    if anchor.edge.is_horizontal() {
        room.1 -= bar.bottom - bar.top;
    } else {
        room.0 -= bar.right - bar.left;
    }
    let layout = layout(months, scale, (room.0 as f32, room.1 as f32));
    let (width, height) = (layout.width.ceil() as i32, layout.height.ceil() as i32);
    let (x, y) = match anchor.edge {
        Edge::Bottom => (click.x - width / 2, bar.top - height - gap),
        Edge::Top => (click.x - width / 2, bar.bottom + gap),
        Edge::Left => (bar.right + gap, click.y - height / 2),
        Edge::Right => (bar.left - width - gap, click.y - height / 2),
    };
    // Kept inside the monitor.
    let x = x.min(monitor.right - width - gap).max(monitor.left + gap);
    let y = y.min(monitor.bottom - height - gap).max(monitor.top + gap);

    let style = if composed {
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP
    } else {
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW
    };
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else {
        return;
    };
    let created = unsafe {
        CreateWindowExW(
            style,
            CLASS_NAME,
            w!("Calendar"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            Some(anchor.window),
            None,
            Some(instance.into()),
            None,
        )
    };
    let Ok(window) = created else {
        return;
    };
    STATE.set(Some(State {
        window,
        layout,
        first: Month::of(today()),
        first_weekday: first_weekday(),
        pointer: None,
        events,
    }));
    round_corners(window, width, height, (RADIUS * scale).round() as i32);
    unsafe {
        let _ = SetWindowPos(
            window,
            None,
            x,
            y,
            width,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let _ = ShowWindow(window, SW_SHOW);
        // Losing focus closes it, so it has to have it.
        let _ = SetForegroundWindow(window);
        let _ = SetFocus(Some(window));
    }
}
