//! The widgets window. While it is open the bar is in edit mode: its cells are outlined, widgets
//! are dragged from here onto them, and one dragged off the bar is removed.
use std::cell::{Cell, RefCell};

use jtb_core::containers::{self, Container};
use windows::core::{w, HSTRING};

use crate::dialog::control;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::UI::Controls::{MakeDragList, DRAGLISTINFO};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GetCursorPos, GetWindowRect, RegisterWindowMessageW, SendMessageW,
    SetForegroundWindow, ShowWindow, SW_SHOW, WM_COMMAND, WM_CREATE, WM_DESTROY, WS_BORDER,
    WS_TABSTOP, WS_VSCROLL,
};

/// What can be dragged onto the bar: a widget's name, or a new row.
const WIDGETS: [&str; 13] = [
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
    "volume",
    "vpn",
    "weather",
];
const ROWS: [(&str, usize); 3] = [
    ("New row: 1 cell", 1),
    ("New row: 3 cells", 3),
    ("New row: 5 cells", 5),
];

const WIDTH: i32 = 456;
const ITEM_HEIGHT: i32 = 22;
/// Tall enough for every entry of the palette.
const PALETTE_HEIGHT: i32 = (WIDGETS.len() + ROWS.len()) as i32 * ITEM_HEIGHT + 4;
/// How far what is under the palette starts below its top.
const BELOW: i32 = PALETTE_HEIGHT + 34;
const LB_SETITEMHEIGHT: u32 = 0x01A0;
const LBS_NOINTEGRALHEIGHT: u32 = 0x0100;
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
        DRAG_MESSAGE.set(RegisterWindowMessageW(w!("commctrl_DragListMsg")));
        let created = crate::dialog::window(
            w!("JtbWidgets"),
            "PryBar - widgets",
            WIDTH,
            BELOW + 300,
            wnd_proc,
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

fn item_height(list: HWND) {
    let height = crate::dialog::scale(ITEM_HEIGHT) as isize;
    unsafe { SendMessageW(list, LB_SETITEMHEIGHT, None, Some(LPARAM(height))) };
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

/// What a widget is called in the lists.
fn title(name: &str) -> &'static str {
    crate::widgets::create(name).map_or("?", |widget| widget.title())
}

fn create(window: HWND) {
    let list = LBS_NOTIFY | LBS_NOINTEGRALHEIGHT | WS_BORDER.0 | WS_VSCROLL.0 | WS_TABSTOP.0;
    let inner = WIDTH - 32;
    let heading = "Drag onto the bar";
    control(window, w!("STATIC"), heading, 0, [16, 12, inner, 20], 0);
    let palette = control(
        window,
        w!("LISTBOX"),
        "",
        list,
        [16, 34, inner, PALETTE_HEIGHT],
        ID_PALETTE,
    );
    // Before the entries: the scrollbar is not worked out again when the height changes.
    item_height(palette);
    for name in WIDGETS {
        add(palette, title(name));
    }
    for (name, _) in ROWS {
        add(palette, name);
    }
    control(
        window,
        w!("STATIC"),
        "Rows on the bar",
        0,
        [16, BELOW + 14, inner, 20],
        0,
    );
    let rows = control(
        window,
        w!("LISTBOX"),
        "",
        list,
        [16, BELOW + 36, inner, 134],
        ID_ROWS,
    );
    item_height(rows);
    let buttons = [
        (ID_FEWER, "Fewer cells"),
        (ID_MORE, "More cells"),
        (ID_UP, "Move up"),
        (ID_DOWN, "Move down"),
        (ID_REMOVE, "Remove row"),
    ];
    for (i, (id, label)) in buttons.into_iter().enumerate() {
        let x = 16 + i as i32 * 86;
        control(
            window,
            w!("BUTTON"),
            label,
            WS_TABSTOP.0,
            [x, BELOW + 180, 80, 30],
            id,
        );
    }
    let hint =
        "Drag a widget off the bar to remove it, and a row by an empty cell or out of the list \
                above. Right click a widget for its settings once this window is closed.";
    control(
        window,
        w!("STATIC"),
        hint,
        0,
        [16, BELOW + 228, inner, 56],
        0,
    );
    let _ = unsafe { MakeDragList(palette) };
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
    let rows = crate::widget_rows();
    let several = rows.iter().any(|row| row.bar.is_some());
    for (i, row) in rows.iter().enumerate() {
        let names: Vec<&str> = row
            .slots()
            .map(|name| name.map_or("(empty)", title))
            .collect();
        let bar = match row.bar {
            _ if !several => String::new(),
            Some(bar) => format!("Bar {}:  ", bar + 1),
            None => "Main bar:  ".to_string(),
        };
        add(list, &format!("{}.   {bar}{}", i + 1, names.join("  |  ")));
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
        // A row moves among those of its own bar.
        ID_UP | ID_DOWN => {
            let bar = rows[at].bar;
            let same = |i: &usize| rows[*i].bar == bar;
            let to = if id == ID_UP {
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
            let fits = DRAGGED
                .get()
                .and_then(dragged)
                .is_some_and(|d| crate::drag_over(d, cursor()));
            if fits {
                DL_COPYCURSOR
            } else {
                DL_STOPCURSOR
            }
        }
        DL_DROPPED => {
            DRAGGED.set(None);
            crate::drag_end();
            0
        }
        DL_CANCELDRAG => {
            crate::drag_cancel();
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

/// What the palette entry `item` drags.
fn dragged(item: usize) -> Option<crate::Dragged> {
    match WIDGETS.get(item) {
        Some(name) => Some(crate::Dragged::Widget(name)),
        None => ROWS
            .get(item - WIDGETS.len())
            .map(|(_, cells)| crate::Dragged::Row(*cells)),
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
