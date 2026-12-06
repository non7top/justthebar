//! Native About window showing version, license, credits, and running paths.
use std::cell::{Cell, RefCell};

use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, DeleteObject, DrawTextW, GetDC, GetMonitorInfoW, MonitorFromWindow, ReleaseDC,
    SelectObject, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_BTNFACE, DEFAULT_CHARSET,
    DT_CALCRECT, DT_NOPREFIX, DT_WORDBREAK, FW_NORMAL, FW_SEMIBOLD, HBRUSH, HFONT, HGDIOBJ,
    MONITORINFO, MONITOR_DEFAULTTONEAREST, OUT_DEFAULT_PRECIS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, IsWindow, LoadCursorW, RegisterClassW,
    SendMessageW, SetForegroundWindow, SetWindowPos, ShowWindow, BS_DEFPUSHBUTTON, HMENU,
    IDC_ARROW, SWP_NOACTIVATE, SWP_NOZORDER, SW_RESTORE, SW_SHOW, WINDOW_STYLE, WM_CLOSE,
    WM_COMMAND, WM_CREATE, WM_DESTROY, WM_KEYDOWN, WM_SETFONT, WNDCLASSW, WS_CAPTION, WS_CHILD,
    WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

use crate::log;

const ID_OK: usize = 1;
const VK_RETURN: usize = 0x0D;
const VK_ESCAPE: usize = 0x1B;
const SS_LEFT: u32 = 0;
const SS_ETCHEDHORZ: u32 = 0x10;
const WINDOW_STYLE_ABOUT: WINDOW_STYLE =
    WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0);

struct AboutData {
    version: String,
    paths: String,
    owner: HWND,
}

thread_local! {
    static WINDOW: Cell<Option<HWND>> = const { Cell::new(None) };
    static TITLE_FONT: Cell<isize> = const { Cell::new(0) };
    static BODY_FONT: Cell<isize> = const { Cell::new(0) };
    static DATA: RefCell<Option<AboutData>> = const { RefCell::new(None) };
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

    DATA.set(Some(AboutData {
        version: format!("Version {version}"),
        paths: jtb_core::about::paths(exe_path.as_deref(), config_path.as_deref()),
        owner,
    }));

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

        let created = CreateWindowExW(
            Default::default(),
            w!("JtbAbout"),
            w!("About JustTheBar"),
            WINDOW_STYLE_ABOUT,
            0,
            0,
            400,
            240,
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
                DATA.set(None);
            }
        }
    }
}

unsafe fn make_font(height: i32, weight: u32) -> HFONT {
    CreateFontW(
        height,
        0,
        0,
        0,
        weight as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        CLEARTYPE_QUALITY,
        0,
        w!("Segoe UI"),
    )
}

unsafe fn measure_text_height(hwnd: HWND, font: HFONT, text: &str, width: i32) -> i32 {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    if wide.is_empty() {
        return 0;
    }
    let dc = GetDC(Some(hwnd));
    let old = if !font.is_invalid() {
        Some(SelectObject(dc, HGDIOBJ(font.0)))
    } else {
        None
    };
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: 0,
    };
    let _ = DrawTextW(
        dc,
        &mut wide,
        &mut rect,
        DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX,
    );
    if let Some(prev) = old {
        SelectObject(dc, prev);
    }
    ReleaseDC(Some(hwnd), dc);
    rect.bottom
}

unsafe fn add_label(
    parent: HWND,
    instance: windows::Win32::Foundation::HINSTANCE,
    text: &str,
    bounds: RECT,
    font: HFONT,
) {
    let Ok(ctrl) = CreateWindowExW(
        Default::default(),
        w!("STATIC"),
        &HSTRING::from(text),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(SS_LEFT),
        bounds.left,
        bounds.top,
        bounds.right,
        bounds.bottom,
        Some(parent),
        None,
        Some(instance),
        None,
    ) else {
        return;
    };
    if !font.is_invalid() {
        let _ = SendMessageW(
            ctrl,
            WM_SETFONT,
            Some(WPARAM(font.0 as usize)),
            Some(LPARAM(1)),
        );
    }
}

unsafe fn add_divider(
    parent: HWND,
    instance: windows::Win32::Foundation::HINSTANCE,
    x: i32,
    y: i32,
    w: i32,
) {
    let _ = CreateWindowExW(
        Default::default(),
        w!("STATIC"),
        w!(""),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(SS_ETCHEDHORZ),
        x,
        y,
        w,
        2,
        Some(parent),
        None,
        Some(instance),
        None,
    );
}

unsafe fn create_controls(window: HWND) {
    let Some(data) = DATA.with_borrow_mut(|d| d.take()) else {
        return;
    };
    let Ok(instance) = GetModuleHandleW(None) else {
        return;
    };
    let dpi = GetDpiForWindow(data.owner)
        .max(GetDpiForWindow(window))
        .max(96) as i32;
    let s = |px: i32| px * dpi / 96;

    let title_font = make_font(-s(20), FW_SEMIBOLD.0);
    let body_font = make_font(-s(14), FW_NORMAL.0);
    TITLE_FONT.set(title_font.0 as isize);
    BODY_FONT.set(body_font.0 as isize);

    let pad = s(18);
    let content_w = s(440);
    let summary = jtb_core::about::summary();

    let title_h = measure_text_height(window, title_font, "JustTheBar", content_w);
    let ver_h = measure_text_height(window, body_font, &data.version, content_w);
    let summary_h = measure_text_height(window, body_font, summary, content_w);
    let paths_h = if data.paths.is_empty() {
        0
    } else {
        measure_text_height(window, body_font, &data.paths, content_w)
    };

    let mut y = pad;
    let box_at = |top: i32, height: i32| RECT {
        left: pad,
        top,
        right: content_w,
        bottom: height,
    };
    add_label(
        window,
        instance.into(),
        "JustTheBar",
        box_at(y, title_h),
        title_font,
    );
    y += title_h + s(2);
    add_label(
        window,
        instance.into(),
        &data.version,
        box_at(y, ver_h),
        body_font,
    );
    y += ver_h + s(12);
    add_divider(window, instance.into(), pad, y, content_w);
    y += s(12);
    add_label(
        window,
        instance.into(),
        summary,
        box_at(y, summary_h),
        body_font,
    );
    y += summary_h;
    if paths_h > 0 {
        y += s(12);
        add_divider(window, instance.into(), pad, y, content_w);
        y += s(10);
        add_label(
            window,
            instance.into(),
            &data.paths,
            box_at(y, paths_h),
            body_font,
        );
        y += paths_h;
    }

    y += s(16);
    let btn_w = s(88);
    let btn_h = s(28);
    let ok = CreateWindowExW(
        Default::default(),
        w!("BUTTON"),
        w!("OK"),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
        pad + content_w - btn_w,
        y,
        btn_w,
        btn_h,
        Some(window),
        Some(HMENU(ID_OK as _)),
        Some(instance.into()),
        None,
    );
    if let Ok(ok_btn) = ok {
        if !body_font.is_invalid() {
            let _ = SendMessageW(
                ok_btn,
                WM_SETFONT,
                Some(WPARAM(body_font.0 as usize)),
                Some(LPARAM(1)),
            );
        }
        let _ = SetFocus(Some(ok_btn));
    }

    let client_w = content_w + 2 * pad;
    let client_h = y + btn_h + pad;
    let mut win_rect = RECT {
        left: 0,
        top: 0,
        right: client_w,
        bottom: client_h,
    };
    let _ = AdjustWindowRectExForDpi(
        &mut win_rect,
        WINDOW_STYLE_ABOUT,
        false,
        Default::default(),
        dpi as u32,
    );
    let win_w = win_rect.right - win_rect.left;
    let win_h = win_rect.bottom - win_rect.top;
    let (x, pos_y) = centered_origin(data.owner, win_w, win_h);
    let _ = SetWindowPos(
        window,
        None,
        x,
        pos_y,
        win_w,
        win_h,
        SWP_NOZORDER | SWP_NOACTIVATE,
    );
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
        (0, 0)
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
            for slot in [&TITLE_FONT, &BODY_FONT] {
                let handle = slot.replace(0);
                if handle != 0 {
                    let _ = DeleteObject(HGDIOBJ(handle as *mut _));
                }
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(window, message, wparam, lparam),
    }
}
