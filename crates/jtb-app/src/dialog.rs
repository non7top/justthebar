//! What the widget windows share: the system's message font, DPI scaling and the dialog colors.
//! Positions are given at 100% scale.
use std::cell::Cell;

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateFontIndirectW, COLOR_BTNFACE, HBRUSH, HFONT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, LoadCursorW, RegisterClassW, SendMessageW,
    SystemParametersInfoW, CW_USEDEFAULT, HMENU, IDC_ARROW, NONCLIENTMETRICSW,
    SPI_GETNONCLIENTMETRICS, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_SETFONT, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_EX_TOPMOST, WS_SYSMENU, WS_VISIBLE,
};

thread_local! {
    static FONT: Cell<HFONT> = const { Cell::new(HFONT(std::ptr::null_mut())) };
}

pub fn scale(value: i32) -> i32 {
    value * unsafe { GetDpiForSystem() } as i32 / 96
}

fn font() -> HFONT {
    let cached = FONT.get();
    if !cached.0.is_null() {
        return cached;
    }
    let mut metrics = NONCLIENTMETRICSW {
        cbSize: size_of::<NONCLIENTMETRICSW>() as u32,
        ..Default::default()
    };
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETNONCLIENTMETRICS,
            metrics.cbSize,
            Some(std::ptr::from_mut(&mut metrics).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    if read.is_err() {
        return cached;
    }
    let font = unsafe { CreateFontIndirectW(&metrics.lfMessageFont) };
    FONT.set(font);
    font
}

/// A topmost fixed-size dialog window with a client area of `width` by `height`.
pub fn window(
    class: PCWSTR,
    title: &str,
    width: i32,
    height: i32,
    proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
) -> windows::core::Result<HWND> {
    let style = WS_CAPTION | WS_SYSMENU | WS_VISIBLE;
    unsafe {
        let instance = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW {
            hInstance: instance.into(),
            lpszClassName: class,
            lpfnWndProc: Some(proc),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as isize as _),
            ..Default::default()
        });
        let mut outer = RECT {
            left: 0,
            top: 0,
            right: scale(width),
            bottom: scale(height),
        };
        AdjustWindowRectEx(&mut outer, style, false, WINDOW_EX_STYLE(0))?;
        CreateWindowExW(
            WS_EX_TOPMOST,
            class,
            &HSTRING::from(title),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            outer.right - outer.left,
            outer.bottom - outer.top,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }
}

pub fn control(
    parent: HWND,
    class: PCWSTR,
    text: &str,
    style: u32,
    at: [i32; 4],
    id: usize,
) -> HWND {
    let [x, y, width, height] = at.map(scale);
    unsafe {
        let instance = GetModuleHandleW(None).ok().map(Into::into);
        let control = CreateWindowExW(
            Default::default(),
            class,
            &HSTRING::from(text),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style),
            x,
            y,
            width,
            height,
            Some(parent),
            Some(HMENU(id as _)),
            instance,
            None,
        )
        .unwrap_or_default();
        SendMessageW(
            control,
            WM_SETFONT,
            Some(WPARAM(font().0 as usize)),
            Some(LPARAM(1)),
        );
        control
    }
}
