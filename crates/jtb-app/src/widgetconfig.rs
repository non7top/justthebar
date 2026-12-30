//! The window a right click on a widget opens, built from the options the widget declares.
use std::cell::{Cell, RefCell};

use jtb_core::settings::{self, Kind, OptionSpec, Row};
use serde_json::Value;
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DestroyWindow, DispatchMessageW, GetDlgItem, GetMessageW, GetWindowTextW,
    IsDialogMessageW, IsWindow, PostQuitMessage, SendMessageW, SetForegroundWindow, SetWindowTextW,
    TranslateMessage, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CBS_DROPDOWNLIST,
    ES_AUTOHSCROLL, ES_NUMBER, MSG, WM_CLOSE, WM_COMMAND, WS_BORDER, WS_TABSTOP,
};

use crate::dialog::{control, window};
use crate::widgets::Widget;

const ID_OK: usize = 1;
const ID_CANCEL: usize = 2;
const ID_ARRANGE: usize = 3;
const ID_NOTE: usize = 90;
const ID_FIELD: usize = 100;
/// The buttons beside file fields; `ID_BROWSE + i` picks for field `i`.
const ID_BROWSE: usize = 200;
const ES_PASSWORD: u32 = 0x0020;
const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const CB_ADDSTRING: u32 = 0x0143;
const CB_GETCURSEL: u32 = 0x0147;
const CB_SETCURSEL: u32 = 0x014E;

const WIDTH: i32 = 440;
const FIELD: i32 = 64;

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static SHOWN: RefCell<Option<Box<dyn Widget>>> = const { RefCell::new(None) };
    static ARRANGE: Cell<bool> = const { Cell::new(false) };
}

fn row(spec: &'static OptionSpec) -> Row {
    Row {
        path: spec.path.to_string(),
        spec,
    }
}

fn message(window: HWND, id: usize, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe {
        let Ok(control) = GetDlgItem(Some(window), id as i32) else {
            return 0;
        };
        SendMessageW(control, message, Some(WPARAM(wparam)), Some(LPARAM(lparam))).0
    }
}

/// Shows the window until it is closed, or brings the open one forward. True when the user asked
/// to arrange the widgets.
pub fn open(widget: Box<dyn Widget>, root: &Value) -> bool {
    let open = WINDOW.get();
    if !open.0.is_null() {
        let _ = unsafe { SetForegroundWindow(open) };
        return false;
    }
    let options = widget.options();
    let height = 32 + FIELD * options.len().max(1) as i32 + 92;
    let title = format!("PryBar - {}", widget.title());
    let window = match window(w!("JtbWidgetConfig"), &title, WIDTH, height, wnd_proc) {
        Ok(window) => window,
        Err(e) => {
            crate::log(&format!("widgets: cannot create the window: {e}"));
            return false;
        }
    };
    WINDOW.set(window);
    ARRANGE.set(false);
    let inner = WIDTH - 32;
    if options.is_empty() {
        let text = "This widget has no settings.";
        control(window, w!("STATIC"), text, 0, [16, 24, inner, 20], 0);
    }
    for (i, spec) in options.iter().enumerate() {
        let (y, id) = (16 + FIELD * i as i32, ID_FIELD + i);
        let value = settings::get(root, &row(spec));
        let edit = WS_BORDER.0 | WS_TABSTOP.0 | ES_AUTOHSCROLL as u32;
        if spec.kind != Kind::Bool {
            control(
                window,
                w!("STATIC"),
                spec.description,
                0,
                [16, y, inner, 20],
                0,
            );
        }
        match spec.kind {
            Kind::Bool => {
                let style = WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32;
                let at = [16, y + 20, inner, 24];
                control(window, w!("BUTTON"), spec.description, style, at, id);
                message(window, id, BM_SETCHECK, usize::from(value == "true"), 0);
            }
            Kind::Choice(words) => {
                let style = WS_TABSTOP.0 | CBS_DROPDOWNLIST as u32;
                control(
                    window,
                    w!("COMBOBOX"),
                    "",
                    style,
                    [16, y + 22, inner, 160],
                    id,
                );
                for (at, word) in words.iter().enumerate() {
                    let text = HSTRING::from(*word);
                    message(window, id, CB_ADDSTRING, 0, text.as_ptr() as isize);
                    if *word == value {
                        message(window, id, CB_SETCURSEL, at, 0);
                    }
                }
            }
            Kind::Int { min, .. } if min >= 0 => {
                let style = edit | ES_NUMBER as u32;
                control(window, w!("EDIT"), &value, style, [16, y + 22, 120, 24], id);
            }
            Kind::File => {
                let at = [16, y + 22, inner - 96, 24];
                control(window, w!("EDIT"), &value, edit, at, id);
                let push = WS_TABSTOP.0 | BS_PUSHBUTTON as u32;
                let at = [16 + inner - 88, y + 21, 88, 26];
                control(window, w!("BUTTON"), "Browse...", push, at, ID_BROWSE + i);
            }
            Kind::Secret => {
                let style = edit | ES_PASSWORD;
                control(
                    window,
                    w!("EDIT"),
                    &value,
                    style,
                    [16, y + 22, inner, 24],
                    id,
                );
            }
            _ => {
                control(
                    window,
                    w!("EDIT"),
                    &value,
                    edit,
                    [16, y + 22, inner, 24],
                    id,
                );
            }
        }
    }
    let note = widget.status().unwrap_or_default();
    control(
        window,
        w!("STATIC"),
        &note,
        0,
        [16, height - 88, inner, 36],
        ID_NOTE,
    );
    let buttons = height - 44;
    let push = WS_TABSTOP.0 | BS_PUSHBUTTON as u32;
    let default = WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32;
    control(
        window,
        w!("BUTTON"),
        "Edit widgets...",
        push,
        [16, buttons, 120, 28],
        ID_ARRANGE,
    );
    if !options.is_empty() {
        control(
            window,
            w!("BUTTON"),
            "Save",
            default,
            [WIDTH - 204, buttons, 90, 28],
            ID_OK,
        );
    }
    control(
        window,
        w!("BUTTON"),
        "Cancel",
        push,
        [WIDTH - 106, buttons, 90, 28],
        ID_CANCEL,
    );
    SHOWN.set(Some(widget));
    unsafe {
        let _ = SetForegroundWindow(window);
        let mut message = MSG::default();
        while IsWindow(Some(window)).as_bool() {
            if !GetMessageW(&mut message, None, 0, 0).as_bool() {
                // Quit and restart must still reach the outer loop.
                PostQuitMessage(message.wParam.0 as i32);
                break;
            }
            if !IsDialogMessageW(window, &message).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
    WINDOW.set(HWND::default());
    SHOWN.set(None);
    ARRANGE.get()
}

/// The field's value as `settings::parse` takes it.
fn typed(window: HWND, at: usize, spec: &OptionSpec) -> String {
    let id = ID_FIELD + at;
    match spec.kind {
        Kind::Bool => (message(window, id, BM_GETCHECK, 0, 0) == 1).to_string(),
        Kind::Choice(words) => usize::try_from(message(window, id, CB_GETCURSEL, 0, 0))
            .ok()
            .and_then(|i| words.get(i))
            .map_or_else(String::new, |word| word.to_string()),
        _ => {
            let mut buffer = [0u16; 512];
            let copied = unsafe { GetDlgItem(Some(window), id as i32) }
                .map(|field| unsafe { GetWindowTextW(field, &mut buffer) } as usize)
                .unwrap_or(0);
            String::from_utf16_lossy(&buffer[..copied])
                .trim()
                .to_string()
        }
    }
}

fn save(window: HWND) {
    let values = SHOWN.with_borrow(|shown| {
        let Some(widget) = shown else {
            return Ok(Vec::new());
        };
        widget
            .options()
            .iter()
            .enumerate()
            .map(|(at, spec)| {
                let text = typed(window, at, spec);
                widget
                    .check(spec.path, &text)
                    .and_then(|()| settings::parse(spec.kind, &text).map(|_| ()))
                    .map(|()| (spec, text))
                    .map_err(|e| format!("{}: {e}", spec.description))
            })
            .collect::<Result<Vec<_>, String>>()
    });
    match values {
        Ok(values) => {
            crate::edit_config(|root| {
                for (spec, text) in &values {
                    // Each value parsed above.
                    let _ = settings::set(root, &row(spec), text);
                }
            });
            let _ = unsafe { DestroyWindow(window) };
        }
        Err(problem) => {
            if let Ok(note) = unsafe { GetDlgItem(Some(window), ID_NOTE as i32) } {
                let _ = unsafe { SetWindowTextW(note, &HSTRING::from(problem)) };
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
        WM_COMMAND => {
            match wparam.0 & 0xFFFF {
                ID_OK => save(window),
                ID_ARRANGE => {
                    ARRANGE.set(true);
                    let _ = unsafe { DestroyWindow(window) };
                }
                ID_CANCEL => {
                    let _ = unsafe { DestroyWindow(window) };
                }
                id if id >= ID_BROWSE => {
                    if let Some(path) = jtb_win::shell::pick_file(window) {
                        let field = (ID_FIELD + id - ID_BROWSE) as i32;
                        if let Ok(field) = unsafe { GetDlgItem(Some(window), field) } {
                            let _ = unsafe { SetWindowTextW(field, &HSTRING::from(path)) };
                        }
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = unsafe { DestroyWindow(window) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}
