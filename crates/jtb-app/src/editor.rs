//! The widgets window. While it is open the bar is in edit mode: its cells are outlined, widgets
//! are dragged from here onto them, and one dragged off the bar is removed.
use std::cell::{Cell, RefCell};

use jtb_core::containers::{self, Container};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{COLOR_WINDOW, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{MakeDragList, DRAGLISTINFO};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetCursorPos, GetWindowRect, LoadCursorW, RegisterClassW,
    RegisterWindowMessageW, SendMessageW, SetForegroundWindow, ShowWindow, CW_USEDEFAULT, HMENU,
    IDC_ARROW, SW_SHOW, WINDOW_STYLE, WM_COMMAND, WM_CREATE, WM_DESTROY, WNDCLASSW, WS_BORDER,
    WS_CAPTION, WS_CHILD, WS_EX_TOPMOST, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

/// What can be dragged onto the bar: a widget's name, or a new row.
const WIDGETS: [&str; 6] = [
    "battery",
    "exit-flag",
    "language",
    "network",
    "volume",
    "vpn",
];
const ROWS: [(&str, usize); 3] = [
    ("new row, 1 cell", 1),
    ("new row, 3 cells", 3),
    ("new row, 5 cells", 5),
];

const ID_PALETTE: usize = 100;
const ID_ROWS: usize = 101;
const ID_FEWER: usize = 111;
const ID_MORE: usize = 112;
const ID_UP: usize = 113;
const ID_DOWN: usize = 114;
const ID_REMOVE: usize = 115;

const LB_ADDSTRING: u32 = 0x0180;
const LB_RESETCONTENT: u32 = 0x0184;
const LB_GETCURSEL: u32 = 0x0188;
const LB_SETCURSEL: u32 = 0x0186;
const LBS_NOTIFY: u32 = 0x0001;
// The drag list notifications and cursors of commctrl.h.
const DL_BEGINDRAG: u32 = 0x0400 + 133;
const DL_DRAGGING: u32 = 0x0400 + 134;
const DL_DROPPED: u32 = 0x0400 + 135;
const DL_CANCELDRAG: u32 = 0x0400 + 136;
const DL_STOPCURSOR: isize = 1;
const DL_COPYCURSOR: isize = 2;

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static LISTS: RefCell<(HWND, HWND)> = RefCell::new((HWND::default(), HWND::default()));
    static DRAGGED: Cell<Option<usize>> = const { Cell::new(None) };
    static DRAG_MESSAGE: Cell<u32> = const { Cell::new(0) };
}

/// Opens the window, or brings the open one forward.
pub fn open() {
    let open = WINDOW.get();
    if !open.0.is_null() {
        let _ = unsafe { SetForegroundWindow(open) };
        return;
    }
    crate::start_editing();
    unsafe {
        let Ok(instance) = GetModuleHandleW(None) else {
            return;
        };
        DRAG_MESSAGE.set(RegisterWindowMessageW(w!("commctrl_DragListMsg")));
        let class = WNDCLASSW {
            hInstance: instance.into(),
            lpszClassName: w!("JtbWidgets"),
            lpfnWndProc: Some(wnd_proc),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as isize as _),
            ..Default::default()
        };
        RegisterClassW(&class);
        let created = CreateWindowExW(
            WS_EX_TOPMOST,
            w!("JtbWidgets"),
            w!("PryBar - widgets"),
            WS_CAPTION | WS_SYSMENU,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            440,
            520,
            None,
            None,
            Some(instance.into()),
            None,
        );
        match created {
            Ok(window) => {
                WINDOW.set(window);
                let _ = ShowWindow(window, SW_SHOW);
                let _ = SetForegroundWindow(window);
            }
            Err(e) => {
                crate::log(&format!("widgets: cannot create the window: {e}"));
                crate::stop_editing();
            }
        }
    }
}

fn control(parent: HWND, class: PCWSTR, text: &str, style: u32, at: [i32; 4], id: usize) -> HWND {
    unsafe {
        let instance = GetModuleHandleW(None).ok().map(Into::into);
        CreateWindowExW(
            Default::default(),
            class,
            &HSTRING::from(text),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style),
            at[0],
            at[1],
            at[2],
            at[3],
            Some(parent),
            Some(HMENU(id as _)),
            instance,
            None,
        )
        .unwrap_or_default()
    }
}

fn add(list: HWND, text: &str) {
    let text = HSTRING::from(text);
    unsafe {
        SendMessageW(
            list,
            LB_ADDSTRING,
            None,
            Some(LPARAM(text.as_ptr() as isize)),
        );
    }
}

fn selected(list: HWND) -> Option<usize> {
    let at = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
    usize::try_from(at).ok()
}

fn create(window: HWND) {
    let list = WINDOW_STYLE(LBS_NOTIFY).0 | WS_BORDER.0 | WS_VSCROLL.0 | WS_TABSTOP.0;
    control(
        window,
        w!("STATIC"),
        "Drag onto the bar:",
        0,
        [10, 8, 400, 20],
        0,
    );
    let palette = control(
        window,
        w!("LISTBOX"),
        "",
        list,
        [10, 30, 404, 180],
        ID_PALETTE,
    );
    for name in WIDGETS {
        add(palette, name);
    }
    for (name, _) in ROWS {
        add(palette, name);
    }
    let _ = unsafe { MakeDragList(palette) };
    control(window, w!("STATIC"), "Rows:", 0, [10, 220, 400, 20], 0);
    let rows = control(
        window,
        w!("LISTBOX"),
        "",
        list,
        [10, 242, 404, 160],
        ID_ROWS,
    );
    let buttons = [
        (ID_FEWER, "- cell"),
        (ID_MORE, "+ cell"),
        (ID_UP, "Up"),
        (ID_DOWN, "Down"),
        (ID_REMOVE, "Remove"),
    ];
    for (i, (id, label)) in buttons.into_iter().enumerate() {
        let x = 10 + i as i32 * 82;
        control(
            window,
            w!("BUTTON"),
            label,
            WS_TABSTOP.0,
            [x, 408, 76, 28],
            id,
        );
    }
    control(
        window,
        w!("STATIC"),
        "Drag a widget, or a row by an empty cell or from the list, off to remove it.",
        0,
        [10, 444, 404, 36],
        0,
    );
    let _ = unsafe { MakeDragList(rows) };
    LISTS.set((palette, rows));
    fill();
}

/// Shows the rows as they are now.
pub fn fill() {
    let (_, list) = LISTS.with_borrow(|l| *l);
    if WINDOW.get().0.is_null() && list.0.is_null() {
        return;
    }
    let keep = selected(list);
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for (i, row) in crate::widget_rows().iter().enumerate() {
        let names: Vec<&str> = row.slots().map(|name| name.unwrap_or("-")).collect();
        add(list, &format!("Row {}: {}", i + 1, names.join(", ")));
    }
    if let Some(at) = keep {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(at)), None) };
    }
}

/// Applies a button to the selected row.
fn press(id: usize) {
    let (_, list) = LISTS.with_borrow(|l| *l);
    let Some(at) = selected(list) else {
        return;
    };
    let mut rows: Vec<Container> = crate::widget_rows();
    let Some(cells) = rows.get(at).map(|r| r.cells) else {
        return;
    };
    let (changed, now) = match id {
        ID_FEWER => (containers::set_cells(&mut rows, at, cells - 1), at),
        ID_MORE => (containers::set_cells(&mut rows, at, cells + 1), at),
        ID_UP => (
            at > 0 && containers::move_row(&mut rows, at, at - 1),
            at.saturating_sub(1),
        ),
        ID_DOWN => (containers::move_row(&mut rows, at, at + 1), at + 1),
        // Without any row the flat widget list would come back.
        ID_REMOVE => (rows.len() > 1 && containers::remove_row(&mut rows, at), at),
        _ => return,
    };
    if changed {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(now)), None) };
        crate::save_containers(&rows);
        fill();
    }
}

fn cursor() -> POINT {
    let mut at = POINT::default();
    let _ = unsafe { GetCursorPos(&mut at) };
    at
}

fn drag(info: &DRAGLISTINFO) -> isize {
    let (palette, rows) = LISTS.with_borrow(|l| *l);
    if info.hWnd == rows {
        return drag_row(info, rows);
    }
    if info.hWnd != palette {
        return 0;
    }
    match info.uNotification.0 {
        DL_BEGINDRAG => {
            DRAGGED.set(selected(palette));
            isize::from(DRAGGED.get().is_some())
        }
        DL_DRAGGING => {
            let at = cursor();
            let fits = if DRAGGED.get().is_some_and(|item| item >= WIDGETS.len()) {
                crate::mark_row(Some(at))
            } else {
                crate::bar::preview(Some(at))
            };
            if fits {
                DL_COPYCURSOR
            } else {
                DL_STOPCURSOR
            }
        }
        DL_DROPPED => {
            crate::bar::preview(None);
            crate::mark_row(None);
            if let Some(item) = DRAGGED.take() {
                dropped(item);
                fill();
            }
            0
        }
        DL_CANCELDRAG => {
            crate::bar::preview(None);
            crate::mark_row(None);
            DRAGGED.set(None);
            0
        }
        _ => 0,
    }
}

/// A row dragged out of the list is removed.
fn drag_row(info: &DRAGLISTINFO, list: HWND) -> isize {
    let mut area = RECT::default();
    let _ = unsafe { GetWindowRect(list, &mut area) };
    let at = cursor();
    let outside = at.x < area.left || at.x >= area.right || at.y < area.top || at.y >= area.bottom;
    match info.uNotification.0 {
        DL_BEGINDRAG => isize::from(selected(list).is_some()),
        DL_DRAGGING if outside => DL_COPYCURSOR,
        DL_DRAGGING => DL_STOPCURSOR,
        DL_DROPPED if outside => {
            let mut rows = crate::widget_rows();
            if selected(list).is_some_and(|at| containers::drop_row(&mut rows, at)) {
                crate::save_containers(&rows);
                fill();
            }
            0
        }
        _ => 0,
    }
}

fn dropped(item: usize) {
    let at = cursor();
    match WIDGETS.get(item) {
        Some(name) => crate::place_widget(name, at),
        None => {
            if let Some((_, cells)) = ROWS.get(item - WIDGETS.len()) {
                crate::place_row(*cells, at);
            }
        }
    }
}

unsafe extern "system" fn wnd_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_CREATE => {
            create(window);
            LRESULT(0)
        }
        WM_COMMAND => {
            press(wparam.0 & 0xFFFF);
            LRESULT(0)
        }
        WM_DESTROY => {
            WINDOW.set(HWND::default());
            LISTS.set((HWND::default(), HWND::default()));
            crate::stop_editing();
            LRESULT(0)
        }
        _ if message == DRAG_MESSAGE.get() && message != 0 => {
            let info = unsafe { &*(lparam.0 as *const DRAGLISTINFO) };
            LRESULT(drag(info))
        }
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}
