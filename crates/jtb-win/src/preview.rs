//! The popup with live pictures of a button's windows, drawn by DWM thumbnails.
use std::cell::RefCell;

use jtb_core::preview::{preview_layout, PreviewLayout};
use jtb_core::scene::Rect;
use jtb_core::Edge;
use windows::core::{w, BOOL};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail,
    DwmUpdateThumbnailProperties, DWM_THUMBNAIL_PROPERTIES, DWM_TNP_RECTDESTINATION,
    DWM_TNP_VISIBLE,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, InvalidateRect, MonitorFromRect, ValidateRect, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, GetWindowRect, GetWindowTextW,
    KillTimer, LoadCursorW, RegisterClassW, SetTimer, SetWindowPos, ShowWindow, HWND_TOPMOST,
    IDC_ARROW, MA_NOACTIVATE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WM_ERASEBKGND, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const TIMER_WATCH: usize = 1;
const WATCH_MS: u32 = 100;
const GAP: i32 = 4;
/// Watch ticks the pointer may stay away before the popup closes.
const PATIENCE: u32 = 5;
struct Item {
    source: isize,
    thumbnail: isize,
    title: String,
}

#[derive(Default)]
struct State {
    window: Option<HWND>,
    /// Whether `window` was made to be drawn by composition alone.
    composed: bool,
    items: Vec<Item>,
    layout: Option<PreviewLayout>,
    /// The button the popup belongs to, in screen pixels.
    anchor: RECT,
    hot: Option<usize>,
    pointer: Option<(f32, f32)>,
    away: u32,
    events: Option<Events>,
}

/// What the program does for the popup.
#[derive(Clone, Copy)]
pub struct Events {
    /// Called with the window whose picture is clicked.
    pub picked: fn(isize),
    /// Draws everything but the pictures.
    pub paint: fn(HWND),
}

/// What there is to draw.
pub struct Content {
    pub layout: PreviewLayout,
    pub titles: Vec<String>,
    pub hot: Option<usize>,
    /// Where the pointer is on the popup, for the light that follows it.
    pub pointer: Option<(f32, f32)>,
}

pub fn content() -> Option<Content> {
    STATE.with_borrow(|s| {
        Some(Content {
            layout: s.layout.clone()?,
            titles: s.items.iter().map(|i| i.title.clone()).collect(),
            hot: s.hot,
            pointer: s.pointer,
        })
    })
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

pub fn visible() -> bool {
    STATE.with_borrow(|s| !s.items.is_empty())
}

fn create(composed: bool) -> Option<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        let class = WNDCLASSW {
            hInstance: instance.into(),
            lpszClassName: w!("JustTheBarPreview"),
            lpfnWndProc: Some(wnd_proc),
            hCursor: LoadCursorW(None, IDC_ARROW).ok()?,
            ..Default::default()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            if composed {
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP
            } else {
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW
            },
            w!("JustTheBarPreview"),
            None,
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .ok()
    }
}

fn unregister(items: Vec<Item>) {
    for item in items {
        unsafe {
            let _ = DwmUnregisterThumbnail(item.thumbnail);
        }
    }
}

/// Shows the windows next to the bar button at `anchor`, which is on the bar at `edge`. With no
/// windows to show, an open popup is left to close by itself. A `composed` popup has no surface
/// of its own, so `events.paint` has to draw it through DirectComposition.
pub fn show(
    windows: &[isize],
    anchor: RECT,
    edge: Edge,
    scale: f32,
    composed: bool,
    events: Events,
) {
    if windows.is_empty() {
        return;
    }
    hide();
    let (mut kept, was_composed) = STATE.with_borrow(|s| (s.window, s.composed));
    // The style that says how a window is drawn can only be set when it is made.
    if was_composed != composed {
        if let Some(window) = kept.take() {
            unsafe {
                let _ = DestroyWindow(window);
            }
        }
    }
    let Some(window) = kept.or_else(|| create(composed)) else {
        return;
    };
    let mut items = Vec::new();
    let mut sizes = Vec::new();
    for &source in windows {
        let handle = HWND(source as *mut _);
        let Ok(thumbnail) = (unsafe { DwmRegisterThumbnail(window, handle) }) else {
            continue;
        };
        let size = unsafe { DwmQueryThumbnailSourceSize(thumbnail) }.unwrap_or_default();
        let mut title = [0u16; 256];
        let length = unsafe { GetWindowTextW(handle, &mut title) }.max(0) as usize;
        sizes.push((size.cx, size.cy));
        items.push(Item {
            source,
            thumbnail,
            title: String::from_utf16_lossy(&title[..length]),
        });
    }
    if items.is_empty() {
        STATE.with_borrow_mut(|s| (s.window, s.composed) = (Some(window), composed));
        return;
    }
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let monitor = MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST);
        let _ = GetMonitorInfoW(monitor, &mut info);
    }
    let area = info.rcMonitor;
    let column = !edge.is_horizontal();
    let room = (
        (area.right - area.left) as f32,
        (area.bottom - area.top) as f32,
    );
    let layout = preview_layout(&sizes, column, scale, room);
    let (width, height) = (layout.width.ceil() as i32, layout.height.ceil() as i32);
    let along_x = ((anchor.left + anchor.right - width) / 2)
        .min(area.right - width)
        .max(area.left);
    let along_y = ((anchor.top + anchor.bottom - height) / 2)
        .min(area.bottom - height)
        .max(area.top);
    let (x, y) = match edge {
        Edge::Bottom => (along_x, anchor.top - height - GAP),
        Edge::Top => (along_x, anchor.bottom + GAP),
        Edge::Left => (anchor.right + GAP, along_y),
        Edge::Right => (anchor.left - width - GAP, along_y),
    };
    for (item, cell) in items.iter().zip(&layout.cells) {
        let properties = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE,
            rcDestination: pixels(cell.thumb),
            fVisible: BOOL::from(true),
            ..Default::default()
        };
        unsafe {
            let _ = DwmUpdateThumbnailProperties(item.thumbnail, &properties);
        }
    }
    STATE.with_borrow_mut(|s| {
        *s = State {
            window: Some(window),
            composed,
            items,
            layout: Some(layout),
            anchor,
            hot: None,
            pointer: None,
            away: 0,
            events: Some(events),
        };
    });
    unsafe {
        let _ = SetWindowPos(
            window,
            Some(HWND_TOPMOST),
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = InvalidateRect(Some(window), None, false);
        SetTimer(Some(window), TIMER_WATCH, WATCH_MS, None);
    }
}

pub fn hide() {
    let (window, items) = STATE.with_borrow_mut(|s| (s.window, std::mem::take(&mut s.items)));
    if items.is_empty() {
        return;
    }
    unregister(items);
    if let Some(window) = window {
        unsafe {
            let _ = KillTimer(Some(window), TIMER_WATCH);
            let _ = ShowWindow(window, SW_HIDE);
        }
    }
}

fn pixels(r: Rect) -> RECT {
    RECT {
        left: r.left.round() as i32,
        top: r.top.round() as i32,
        right: r.right.round() as i32,
        bottom: r.bottom.round() as i32,
    }
}

fn inside(r: RECT, p: POINT, slack: i32) -> bool {
    p.x >= r.left - slack && p.x < r.right + slack && p.y >= r.top - slack && p.y < r.bottom + slack
}

fn cell_at(lparam: LPARAM) -> Option<usize> {
    let x = (lparam.0 & 0xFFFF) as i16 as f32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    STATE.with_borrow(|s| {
        s.layout.as_ref()?.cells.iter().position(|c| {
            x >= c.frame.left && x < c.frame.right && y >= c.frame.top && y < c.frame.bottom
        })
    })
}

/// Closes the popup once the pointer is on neither it nor its button.
fn watch(window: HWND) {
    let anchor = STATE.with_borrow(|s| s.anchor);
    let mut cursor = POINT::default();
    let mut popup = RECT::default();
    unsafe {
        if GetCursorPos(&mut cursor).is_err() || GetWindowRect(window, &mut popup).is_err() {
            return;
        }
    }
    // The slack covers the gap between the button and the popup.
    let near = inside(anchor, cursor, 0) || inside(popup, cursor, 2 * GAP);
    let away = STATE.with_borrow_mut(|s| {
        s.away = if near { 0 } else { s.away + 1 };
        s.away
    });
    if away >= PATIENCE {
        hide();
    }
}

extern "system" fn wnd_proc(window: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            if let Some(events) = STATE.with_borrow(|s| s.events) {
                (events.paint)(window);
            }
            unsafe {
                let _ = ValidateRect(Some(window), None);
            }
            LRESULT(0)
        }
        WM_TIMER => {
            watch(window);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let at = cell_at(lparam);
            let x = f32::from(lparam.0 as u16 as i16);
            let y = f32::from((lparam.0 >> 16) as u16 as i16);
            let pointer = Some((x, y));
            let changed = STATE.with_borrow_mut(|s| {
                let left = std::mem::replace(&mut s.hot, at) != at;
                let moved = std::mem::replace(&mut s.pointer, pointer) != pointer;
                left || moved && at.is_some()
            });
            if changed {
                unsafe {
                    let _ = InvalidateRect(Some(window), None, false);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let chosen = cell_at(lparam).and_then(|i| {
                STATE.with_borrow(|s| Some((s.items.get(i)?.source, s.events?.picked)))
            });
            if let Some((source, picked)) = chosen {
                hide();
                picked(source);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(window, msg, wparam, lparam) },
    }
}
