//! Native About window showing version, license, credits, and running paths.
use std::cell::{Cell, RefCell};

use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, DeleteObject, GetMonitorInfoW, MonitorFromWindow, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, COLOR_BTNFACE, DEFAULT_CHARSET, FW_NORMAL, HBRUSH, HGDIOBJ, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, OUT_DEFAULT_PRECIS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, IsWindow, LoadCursorW,
    RegisterClassW, SendMessageW, SetForegroundWindow, ShowWindow, BS_DEFPUSHBUTTON, CW_USEDEFAULT,
    HMENU, IDC_ARROW, SW_RESTORE, SW_SHOW, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_CREATE,
    WM_DESTROY, WM_KEYDOWN, WM_SETFONT, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_OVERLAPPED, WS_SYSMENU,
    WS_TABSTOP, WS_VISIBLE,
};

use crate::log;

const ID_OK: usize = 1;
const VK_RETURN: usize = 0x0D;
const VK_ESCAPE: usize = 0x1B;
const SS_LEFT: u32 = 0;

thread_local! {
    static WINDOW: Cell<Option<HWND>> = const { Cell::new(None) };
    static FONT: Cell<isize> = const { Cell::new(0) };
    static TEXT: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Opens the About window, or brings an already-open one to the front.
pub fn open(owner: HWND, version: &str, exe_path: Option<String>, config_path: Option<String>) {
    if let Some(existing) = WINDOW
        .get()
        .filter(|w| unsafe { IsWindow(Some(*w)).as_bool() })
    {
        unsafe {
            let _ = ShowWindow(existing, SW_RESTORE);
            let _ = SetForegroundWindow(existing);
        }
        return;
    }

    let body = jtb_core::about::body(version, exe_path.as_deref(), config_path.as_deref());
    TEXT.set(body);

    unsafe {
        let Ok(instance) = GetModuleHandleW(None) else {
            return;
        };
        let class = WNDCLASSW {
            hInstance: instance.into(),
            lpszClassName: w!("JtbAbout"),
            lpfnWndProc: Some(wnd_proc),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as isize as _),
            ..Default::default()
        };
        RegisterClassW(&class);

        let dpi = GetDpiForWindow(owner).max(96) as i32;
        let width = 500 * dpi / 96;
        let height = 320 * dpi / 96;
        let (x, y) = centered_origin(owner, width, height);

        let created = CreateWindowExW(
            Default::default(),
            w!("JtbAbout"),
            w!("About JustTheBar"),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
            x,
            y,
            width,
            height,
            None,
            None,
            Some(instance.into()),
            None,
        );
        match created {
            Ok(window) => {
                WINDOW.set(Some(window));
                let _ = ShowWindow(window, SW_SHOW);
                let _ = SetForegroundWindow(window);
            }
            Err(e) => {
                log(&format!("about: cannot create window: {e}"));
                WINDOW.set(None);
            }
        }
    }
}

unsafe fn centered_origin(owner: HWND, width: i32, height: i32) -> (i32, i32) {
    let monitor = MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(monitor, &mut info).as_bool() {
        let work = info.rcWork;
        let x = work.left + ((work.right - work.left) - width) / 2;
        let y = work.top + ((work.bottom - work.top) - height) / 2;
        (x.max(work.left), y.max(work.top))
    } else {
        (CW_USEDEFAULT, CW_USEDEFAULT)
    }
}

unsafe fn create_controls(window: HWND) {
    let Ok(instance) = GetModuleHandleW(None) else {
        return;
    };
    let dpi = GetDpiForWindow(window).max(96) as i32;
    let pad = 16 * dpi / 96;
    let btn_w = 84 * dpi / 96;
    let btn_h = 28 * dpi / 96;

    let mut client = RECT::default();
    let _ = GetClientRect(window, &mut client);
    let cw = client.right;
    let ch = client.bottom;

    let font = CreateFontW(
        -(14 * dpi / 96),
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
    FONT.set(font.0 as isize);

    let text = TEXT.with_borrow(|t| HSTRING::from(t.as_str()));
    let label = CreateWindowExW(
        Default::default(),
        w!("STATIC"),
        &text,
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(SS_LEFT),
        pad,
        pad,
        (cw - 2 * pad).max(40),
        (ch - 3 * pad - btn_h).max(40),
        Some(window),
        None,
        Some(instance.into()),
        None,
    );
    let ok = CreateWindowExW(
        Default::default(),
        w!("BUTTON"),
        w!("OK"),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
        (cw - pad - btn_w).max(pad),
        (ch - pad - btn_h).max(pad),
        btn_w,
        btn_h,
        Some(window),
        Some(HMENU(ID_OK as _)),
        Some(instance.into()),
        None,
    );

    let ok_hwnd = ok.ok();
    if !font.is_invalid() {
        for child in [label.ok(), ok_hwnd].into_iter().flatten() {
            let _ = SendMessageW(
                child,
                WM_SETFONT,
                Some(WPARAM(font.0 as usize)),
                Some(LPARAM(1)),
            );
        }
    }
    if let Some(ok_btn) = ok_hwnd {
        let _ = SetFocus(Some(ok_btn));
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
            create_controls(window);
            LRESULT(0)
        }
        WM_COMMAND if (wparam.0 & 0xFFFF) == ID_OK => {
            let _ = DestroyWindow(window);
            LRESULT(0)
        }
        WM_KEYDOWN if wparam.0 == VK_ESCAPE || wparam.0 == VK_RETURN => {
            let _ = DestroyWindow(window);
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(window);
            LRESULT(0)
        }
        WM_DESTROY => {
            WINDOW.set(None);
            let font = FONT.replace(0);
            if font != 0 {
                let _ = DeleteObject(HGDIOBJ(font as *mut _));
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(window, message, wparam, lparam),
    }
}
