//! The widgets window. While it is open the bar is in edit mode: its cells are outlined, widgets
//! are dragged from here onto them, and one dragged off the bar is removed.
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jtb_core::calendar::RADIUS;
use jtb_core::config::GlassKind;
use jtb_core::containers::{self, Container};
use jtb_core::scene::Color;
use jtb_core::widgetsmenu::{self, Card, Content, Hit, Layout, List};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, InvalidateRect, MonitorFromPoint, MonitorFromWindow, ScreenToClient,
    ValidateRect, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, GetWindowRect, LoadCursorW,
    RegisterClassW, SetCursor, SetForegroundWindow, SetWindowPos, ShowWindow, HTCAPTION, HTCLIENT,
    IDC_ARROW, IDC_HAND, IDC_NO, SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOW, WM_CAPTURECHANGED,
    WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_PAINT, WM_RBUTTONDOWN, WNDCLASSW,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOPMOST, WS_POPUP, WS_SYSMENU,
};

use crate::popup;

/// The built-in widgets that can be dragged onto the bar.
const WIDGETS: [&str; 15] = [
    "ai-usage",
    "battery",
    "clock",
    "exit-flag",
    "hardware",
    "media",
    "memory",
    "language",
    "network",
    "start",
    "tasks",
    "tray",
    "volume",
    "vpn",
    "weather",
];
const ROWS: [(&str, &str, usize); 3] = [
    (
        "New row: 1 cell",
        "A row with one wide cell, for a widget that needs the room.",
        1,
    ),
    (
        "New row: 3 cells",
        "A row of three equal cells side by side.",
        3,
    ),
    (
        "New row: 5 cells",
        "A row of five small cells, for icons.",
        5,
    ),
];
const HINT: &str = "Drag a widget off the bar to remove it, and a row by an empty cell or out of \
                    the list above. Right click a widget for its settings once this window is \
                    closed.";
const CLASS_NAME: PCWSTR = w!("JtbWidgets");
/// Kept free around the window, at 100% scale.
const MARGIN: f32 = 16.0;
/// What a notch of the wheel scrolls, at 100% scale.
const WHEEL_STEP: f32 = 66.0;

/// What the left mouse button is held on.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Press {
    Card(usize),
    Row,
    Button(usize),
    Close,
    /// Holding a scrollbar's thumb this far below its top.
    Thumb(List, f32),
}

struct State {
    layout: Layout,
    cards: Rc<Vec<Card>>,
    offsets: (f32, f32),
    pointer: Option<(f32, f32)>,
    selected: Option<usize>,
    press: Option<Press>,
    background: Color,
    glass: Option<GlassKind>,
}

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static RENDERER: popup::Kept = const { RefCell::new(None) };
    /// The widgets of the cards, built-in and plugin, as found when the window was opened.
    static NAMES: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

/// What a widget is called in the lists.
fn title(name: &str) -> &'static str {
    crate::widgets::create(name).map_or("?", |widget| widget.title())
}

fn cards() -> Vec<Card> {
    let names = NAMES.with_borrow(Vec::clone);
    let widgets = names.into_iter().filter_map(|name| {
        let widget = crate::widgets::create(name)?;
        Some(Card {
            title: widget.title().into(),
            description: widget.description().into(),
            preview: crate::widgets::sample(name).into_iter().collect(),
        })
    });
    let rows = ROWS.iter().map(|&(title, description, cells)| Card {
        title: title.into(),
        description: description.into(),
        preview: (0..cells)
            .map(|_| crate::widgets::empty_view(Some((0, cells)), true, false, false))
            .collect(),
    });
    widgets.chain(rows).collect()
}

fn row_texts() -> Vec<String> {
    let rows = crate::widget_rows();
    let several = rows.iter().any(|row| row.bar.is_some());
    rows.iter()
        .enumerate()
        .map(|(i, row)| {
            let names: Vec<&str> = row
                .slots()
                .map(|name| name.map_or("(empty)", title))
                .collect();
            let bar = match row.bar {
                _ if !several => String::new(),
                Some(bar) => format!("Bar {}:  ", bar + 1),
                None => "Main bar:  ".to_string(),
            };
            format!("{}.   {bar}{}", i + 1, names.join("  |  "))
        })
        .collect()
}

/// Where the monitor `monitor` leaves room for windows.
fn work_area(monitor: HMONITOR) -> RECT {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let _ = unsafe { GetMonitorInfoW(monitor, &mut info) };
    info.rcWork
}

fn fit(window: HWND, work: RECT, rows: usize) -> Layout {
    let scale = unsafe { GetDpiForWindow(window) }.max(96) as f32 / 96.0;
    let margin = 2.0 * MARGIN * scale;
    let room = (
        (work.right - work.left) as f32 - margin,
        (work.bottom - work.top) as f32 - margin,
    );
    let cards = NAMES.with_borrow(Vec::len) + ROWS.len();
    widgetsmenu::layout(cards, rows, scale, room)
}

fn place(window: HWND, x: i32, y: i32, layout: &Layout) {
    let (width, height) = (layout.width.ceil() as i32, layout.height.ceil() as i32);
    let scale = unsafe { GetDpiForWindow(window) }.max(96) as f32 / 96.0;
    jtb_win::calendar::round_corners(window, width, height, (RADIUS * scale).round() as i32);
    let flags = SWP_NOZORDER | SWP_NOACTIVATE;
    let _ = unsafe { SetWindowPos(window, None, x, y, width, height, flags) };
}

fn create(composed: bool) -> windows::core::Result<HWND> {
    let style = if composed {
        WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP
    } else {
        WS_EX_TOPMOST
    };
    let mut cursor = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut cursor);
        let work = work_area(MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST));
        let instance = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW {
            hInstance: instance.into(),
            lpszClassName: CLASS_NAME,
            lpfnWndProc: Some(wnd_proc),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        });
        // On the monitor already, so that it has that monitor's scale. The system menu gives
        // Alt+F4.
        CreateWindowExW(
            style,
            CLASS_NAME,
            w!("PryBar - widgets"),
            WS_POPUP | WS_SYSMENU,
            work.left,
            work.top,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }
}

/// Opens the window, or brings the open one forward.
pub fn open() {
    let open = WINDOW.get();
    if !open.0.is_null() {
        let _ = unsafe { SetForegroundWindow(open) };
        return;
    }
    let mut names = WIDGETS.to_vec();
    names.extend(crate::plugins::installed());
    NAMES.set(names);
    crate::start_editing();
    let (background, glass) = crate::bar::window_style();
    let window = match create(glass.is_some()) {
        Ok(window) => window,
        Err(e) => {
            crate::log(&format!("widgets: cannot create the window: {e}"));
            crate::stop_editing();
            return;
        }
    };
    let work = work_area(unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) });
    let layout = fit(window, work, crate::widget_rows().len());
    let x = (work.left + work.right - layout.width.ceil() as i32) / 2;
    let y = (work.top + work.bottom - layout.height.ceil() as i32) / 2;
    WINDOW.set(window);
    STATE.set(Some(State {
        layout: layout.clone(),
        cards: Rc::new(cards()),
        offsets: (0.0, 0.0),
        pointer: None,
        selected: None,
        press: None,
        background,
        glass,
    }));
    place(window, x, y, &layout);
    unsafe {
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
    }
}

fn repaint() {
    let window = WINDOW.get();
    if !window.0.is_null() {
        let _ = unsafe { InvalidateRect(Some(window), None, false) };
    }
}

/// Shows the rows as they are now.
pub fn fill() {
    let rows = crate::widget_rows().len();
    let window = WINDOW.get();
    if window.0.is_null() {
        return;
    }
    let work = work_area(unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) });
    let layout = fit(window, work, rows);
    STATE.with_borrow_mut(|s| {
        if let Some(s) = s {
            s.offsets.1 = layout.rows.clamp(s.offsets.1);
            s.selected = s.selected.filter(|&at| at < rows);
            s.layout = layout;
        }
    });
    repaint();
}

fn paint(window: HWND) {
    let rows = row_texts();
    let snapshot = STATE.with_borrow(|s| {
        let s = s.as_ref()?;
        let hot = s
            .pointer
            .and_then(|(x, y)| s.layout.hit(x, y, s.offsets))
            // Nothing else lights up while something is held.
            .filter(|_| s.press.is_none());
        let dragged = match s.press {
            Some(Press::Card(at)) => Some(at),
            _ => None,
        };
        let hot = match s.press {
            Some(Press::Thumb(list, _)) => Some(Hit::Thumb(list)),
            _ => hot,
        };
        Some((
            s.layout.clone(),
            Rc::clone(&s.cards),
            (s.offsets, s.selected, s.pointer),
            (hot, dragged),
            (s.background, s.glass),
        ))
    });
    let Some((layout, cards, (offsets, selected, pointer), (hot, dragged), (background, glass))) =
        snapshot
    else {
        return;
    };
    let (_, _, scale) = popup::metrics(window);
    let content = Content {
        cards: &cards,
        rows: &rows,
        selected,
        offsets,
        hot,
        pointer,
        dragged,
        hint: HINT,
    };
    let scene = widgetsmenu::scene(&layout, content, background, glass.is_some(), scale);
    if let Err(e) = popup::draw(&RENDERER, window, glass, &scene) {
        crate::log(&format!("widgets: render failed: {e}"));
    }
}

/// Applies a button to the selected row.
fn press(button: usize) {
    let Some(at) = STATE.with_borrow(|s| s.as_ref().and_then(|s| s.selected)) else {
        return;
    };
    let mut rows: Vec<Container> = crate::widget_rows();
    let Some(cells) = rows.get(at).map(|r| r.cells) else {
        return;
    };
    let (changed, now) = match button {
        0 => (containers::set_cells(&mut rows, at, cells - 1), at),
        1 => (containers::set_cells(&mut rows, at, cells + 1), at),
        // A row moves among those of its own bar.
        2 | 3 => {
            let bar = rows[at].bar;
            let same = |i: &usize| rows[*i].bar == bar;
            let to = if button == 2 {
                (0..at).rev().find(same)
            } else {
                (at + 1..rows.len()).find(same)
            };
            match to {
                Some(to) => (containers::move_row(&mut rows, at, to), to),
                None => (false, at),
            }
        }
        // Without any row the flat widget list would come back.
        4 => (rows.len() > 1 && containers::remove_row(&mut rows, at), at),
        _ => return,
    };
    if changed {
        crate::save_containers(&rows);
        STATE.with_borrow_mut(|s| {
            if let Some(s) = s {
                s.selected = Some(now);
            }
        });
        fill();
        STATE.with_borrow_mut(|s| {
            if let Some(s) = s {
                s.offsets.1 = s.layout.reveal_row(now, s.offsets.1);
            }
        });
    }
}

fn cursor() -> POINT {
    let mut at = POINT::default();
    let _ = unsafe { GetCursorPos(&mut at) };
    at
}

fn set_cursor(name: PCWSTR) {
    if let Ok(cursor) = unsafe { LoadCursorW(None, name) } {
        unsafe { SetCursor(Some(cursor)) };
    }
}

/// What card `item` drags.
fn dragged(item: usize) -> Option<crate::Dragged> {
    NAMES.with_borrow(|names| match names.get(item) {
        Some(name) => Some(crate::Dragged::Widget(name)),
        None => ROWS
            .get(item - names.len())
            .map(|&(_, _, cells)| crate::Dragged::Row(cells)),
    })
}

/// Whether the pointer at (`x`, `y`) has left the row list, which removes a dragged row.
fn off_rows(x: f32, y: f32) -> bool {
    STATE.with_borrow(|s| {
        s.as_ref().is_some_and(|s| {
            let view = s.layout.rows.view;
            x < view.left || x >= view.right || y < view.top || y >= view.bottom
        })
    })
}

fn point(lparam: LPARAM) -> (f32, f32) {
    let x = f32::from(lparam.0 as u16 as i16);
    let y = f32::from((lparam.0 >> 16) as u16 as i16);
    (x, y)
}

fn offset_of(offsets: &mut (f32, f32), list: List) -> &mut f32 {
    match list {
        List::Cards => &mut offsets.0,
        List::Rows => &mut offsets.1,
    }
}

fn button_down(window: HWND, x: f32, y: f32) {
    let held = STATE.with_borrow_mut(|s| {
        let s = s.as_mut()?;
        s.pointer = Some((x, y));
        let press = match s.layout.hit(x, y, s.offsets)? {
            Hit::Card(at) => Press::Card(at),
            Hit::Row(at) => {
                s.selected = Some(at);
                Press::Row
            }
            Hit::Button(at) => Press::Button(at),
            Hit::Close => Press::Close,
            Hit::Thumb(list) => {
                let offset = *offset_of(&mut s.offsets, list);
                let top = s.layout.list(list).thumb(offset)?.top;
                Press::Thumb(list, y - top)
            }
            Hit::Track(list) => {
                let scroll = *s.layout.list(list);
                let offset = offset_of(&mut s.offsets, list);
                let page = scroll.view.bottom - scroll.view.top;
                let below = scroll.thumb(*offset).is_some_and(|thumb| y > thumb.top);
                *offset = scroll.clamp(*offset + if below { page } else { -page });
                return None;
            }
            Hit::Title => return None,
        };
        s.press = Some(press);
        Some(press)
    });
    if held.is_some() {
        unsafe { SetCapture(window) };
    }
    repaint();
}

fn mouse_move(window: HWND, x: f32, y: f32) {
    let held = STATE.with_borrow_mut(|s| {
        let s = s.as_mut()?;
        s.pointer = Some((x, y));
        if let Some(Press::Thumb(list, grab)) = s.press {
            let offset = s.layout.list(list).offset_for(y - grab);
            *offset_of(&mut s.offsets, list) = offset;
        }
        s.press
    });
    match held {
        Some(Press::Card(at)) => {
            let fits = dragged(at).is_some_and(|d| crate::drag_over(d, cursor()));
            let mut area = RECT::default();
            let _ = unsafe { GetWindowRect(window, &mut area) };
            let at = cursor();
            let home =
                at.x >= area.left && at.x < area.right && at.y >= area.top && at.y < area.bottom;
            set_cursor(match (fits, home) {
                (true, _) => IDC_HAND,
                (false, true) => IDC_ARROW,
                (false, false) => IDC_NO,
            });
        }
        Some(Press::Row) => set_cursor(if off_rows(x, y) { IDC_HAND } else { IDC_ARROW }),
        _ => {}
    }
    let mut track = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: window,
        dwHoverTime: 0,
    };
    let _ = unsafe { TrackMouseEvent(&mut track) };
    repaint();
}

/// Lets go of what is held, without acting on it.
fn take_press() -> Option<Press> {
    STATE.with_borrow_mut(|s| s.as_mut().and_then(|s| s.press.take()))
}

fn button_up(window: HWND, x: f32, y: f32) {
    // Taken first: releasing the capture would cancel the drag.
    let Some(held) = take_press() else {
        return;
    };
    let _ = unsafe { ReleaseCapture() };
    let hit = STATE.with_borrow(|s| s.as_ref().and_then(|s| s.layout.hit(x, y, s.offsets)));
    match held {
        Press::Card(_) => {
            crate::drag_end();
        }
        // A row dragged out of the list is removed.
        Press::Row if off_rows(x, y) => {
            let selected = STATE.with_borrow(|s| s.as_ref().and_then(|s| s.selected));
            let mut rows = crate::widget_rows();
            if selected.is_some_and(|at| containers::drop_row(&mut rows, at)) {
                crate::save_containers(&rows);
                fill();
            }
        }
        Press::Button(at) if hit == Some(Hit::Button(at)) => press(at),
        Press::Close if hit == Some(Hit::Close) => {
            let _ = unsafe { DestroyWindow(window) };
            return;
        }
        _ => {}
    }
    repaint();
}

/// Ends a press without acting, as Esc or a right click does during a drag.
fn cancel() {
    if let Some(held) = take_press() {
        let _ = unsafe { ReleaseCapture() };
        if matches!(held, Press::Card(_)) {
            crate::drag_cancel();
        }
        repaint();
    }
}

fn wheel(window: HWND, notches: f32, screen: (f32, f32)) {
    let mut at = POINT {
        x: screen.0 as i32,
        y: screen.1 as i32,
    };
    let _ = unsafe { ScreenToClient(window, &mut at) };
    STATE.with_borrow_mut(|s| {
        if let Some(s) = s {
            let view = s.layout.rows.view;
            let (x, y) = (at.x as f32, at.y as f32);
            let list = if x >= view.left && y >= view.top && y < view.bottom {
                List::Rows
            } else {
                List::Cards
            };
            let step = WHEEL_STEP * s.layout.scale * notches;
            let scroll = *s.layout.list(list);
            let offset = offset_of(&mut s.offsets, list);
            *offset = scroll.clamp(*offset - step);
        }
    });
    repaint();
}

unsafe extern "system" fn wnd_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            paint(window);
            let _ = unsafe { ValidateRect(Some(window), None) };
        }
        // The title bar moves the window.
        WM_NCHITTEST => {
            let (x, y) = point(lparam);
            let mut at = POINT {
                x: x as i32,
                y: y as i32,
            };
            let _ = unsafe { ScreenToClient(window, &mut at) };
            let title = STATE.with_borrow(|s| {
                s.as_ref().is_some_and(|s| {
                    s.layout.hit(at.x as f32, at.y as f32, s.offsets) == Some(Hit::Title)
                })
            });
            return LRESULT(if title { HTCAPTION } else { HTCLIENT } as isize);
        }
        WM_MOUSEMOVE => {
            let (x, y) = point(lparam);
            mouse_move(window, x, y);
        }
        WM_MOUSELEAVE => {
            STATE.with_borrow_mut(|s| {
                if let Some(s) = s {
                    s.pointer = None;
                }
            });
            repaint();
        }
        WM_LBUTTONDOWN => {
            let (x, y) = point(lparam);
            button_down(window, x, y);
        }
        WM_LBUTTONUP => {
            let (x, y) = point(lparam);
            button_up(window, x, y);
        }
        WM_RBUTTONDOWN | WM_CAPTURECHANGED => cancel(),
        WM_KEYDOWN if wparam.0 == usize::from(VK_ESCAPE.0) => cancel(),
        WM_MOUSEWHEEL => {
            let delta = (wparam.0 >> 16) as u16 as i16;
            wheel(window, f32::from(delta) / 120.0, point(lparam));
        }
        WM_DPICHANGED => {
            let suggested = unsafe { *(lparam.0 as *const RECT) };
            fill();
            let layout = STATE.with_borrow(|s| s.as_ref().map(|s| s.layout.clone()));
            if let Some(layout) = layout {
                place(window, suggested.left, suggested.top, &layout);
            }
            repaint();
        }
        WM_DESTROY => {
            WINDOW.set(HWND::default());
            let state = STATE.take();
            if state.is_some_and(|s| matches!(s.press, Some(Press::Card(_)))) {
                crate::drag_cancel();
            }
            RENDERER.take();
            crate::stop_editing();
        }
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    LRESULT(0)
}
