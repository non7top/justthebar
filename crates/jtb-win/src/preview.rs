//! The popup with live pictures of a button's windows, drawn by DWM thumbnails.
use std::cell::RefCell;

use jtb_core::preview::{preview_layout, PreviewLayout};
use jtb_core::scene::Rect;
use jtb_core::Edge;
use windows::core::{w, BOOL};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail,
    DwmUpdateThumbnailProperties, DWM_THUMBNAIL_PROPERTIES, DWM_TNP_RECTDESTINATION,
    DWM_TNP_VISIBLE,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
    GetMonitorInfoW, InvalidateRect, MonitorFromRect, SelectObject, SetBkMode, SetTextColor,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DT_END_ELLIPSIS, DT_NOPREFIX,
    DT_SINGLELINE, DT_VCENTER, FW_NORMAL, HGDIOBJ, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetCursorPos, GetWindowRect, GetWindowTextW, KillTimer,
    LoadCursorW, RegisterClassW, SetTimer, SetWindowPos, ShowWindow, HWND_TOPMOST, IDC_ARROW,
    MA_NOACTIVATE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WM_ERASEBKGND, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};

const TIMER_WATCH: usize = 1;
const WATCH_MS: u32 = 100;
const GAP: i32 = 4;
const BACK: COLORREF = COLORREF(0x001F_1A17);
const HOT: COLORREF = COLORREF(0x0052_4438);
const TEXT: COLORREF = COLORREF(0x00F0_F0F0);

struct Item {
    source: isize,
    thumbnail: isize,
    title: Vec<u16>,
}

#[derive(Default)]
struct State {
    window: Option<HWND>,
    items: Vec<Item>,
    layout: Option<PreviewLayout>,
    /// The button the popup belongs to, in screen pixels.
    anchor: RECT,
    hot: Option<usize>,
    scale: f32,
    picked: Option<fn(isize)>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

pub fn visible() -> bool {
    STATE.with_borrow(|s| !s.items.is_empty())
}

fn create() -> Option<HWND> {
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
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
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

/// Shows the windows next to the bar button at `anchor`, which is on the bar at `edge`.
/// `picked` is called with the window whose picture is clicked.
pub fn show(windows: &[isize], anchor: RECT, edge: Edge, scale: f32, picked: fn(isize)) {
    hide();
    let Some(window) = STATE.with_borrow(|s| s.window).or_else(create) else {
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
            title: title[..length].to_vec(),
        });
    }
    if items.is_empty() {
        STATE.with_borrow_mut(|s| s.window = Some(window));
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
    let room = if column {
        area.bottom - area.top
    } else {
        area.right - area.left
    };
    let layout = preview_layout(&sizes, column, scale, room as f32);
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
            items,
            layout: Some(layout),
            anchor,
            hot: None,
            scale,
            picked: Some(picked),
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
    if !inside(anchor, cursor, 0) && !inside(popup, cursor, 2 * GAP) {
        hide();
    }
}

fn paint(window: HWND) {
    let mut ps = PAINTSTRUCT::default();
    unsafe {
        let dc = BeginPaint(window, &mut ps);
        STATE.with_borrow(|s| {
            let Some(layout) = &s.layout else { return };
            let back = CreateSolidBrush(BACK);
            let hot = CreateSolidBrush(HOT);
            let font = CreateFontW(
                -(13.0 * s.scale).round() as i32,
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Segoe UI"),
            );
            let old = SelectObject(dc, HGDIOBJ(font.0));
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, TEXT);
            FillRect(dc, &ps.rcPaint, back);
            for (i, (item, cell)) in s.items.iter().zip(&layout.cells).enumerate() {
                if s.hot == Some(i) {
                    FillRect(dc, &pixels(cell.frame), hot);
                }
                let mut title = item.title.clone();
                let mut rect = pixels(cell.title);
                if !title.is_empty() {
                    DrawTextW(
                        dc,
                        &mut title,
                        &mut rect,
                        DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
                    );
                }
            }
            SelectObject(dc, old);
            let _ = DeleteObject(HGDIOBJ(font.0));
            let _ = DeleteObject(HGDIOBJ(back.0));
            let _ = DeleteObject(HGDIOBJ(hot.0));
        });
        let _ = EndPaint(window, &ps);
    }
}

extern "system" fn wnd_proc(window: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            paint(window);
            LRESULT(0)
        }
        WM_TIMER => {
            watch(window);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let at = cell_at(lparam);
            let changed = STATE.with_borrow_mut(|s| std::mem::replace(&mut s.hot, at) != at);
            if changed {
                unsafe {
                    let _ = InvalidateRect(Some(window), None, false);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let chosen = cell_at(lparam)
                .and_then(|i| STATE.with_borrow(|s| Some((s.items.get(i)?.source, s.picked?))));
            if let Some((source, picked)) = chosen {
                hide();
                picked(source);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(window, msg, wparam, lparam) },
    }
}
