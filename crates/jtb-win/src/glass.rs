//! Blur behind a window, as Explorer's own taskbar has it.
use std::ffi::c_void;
use std::mem::size_of;

use windows::core::{s, w, BOOL};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, RegisterClassW,
    SetWindowPos, GWL_EXSTYLE, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_SHOWWINDOW, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

#[repr(C)]
struct AccentPolicy {
    state: u32,
    flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct CompositionAttribute {
    attribute: u32,
    data: *mut c_void,
    size: usize,
}

const WCA_ACCENT_POLICY: u32 = 19;
const ACCENT_ENABLE_BLURBEHIND: u32 = 3;

/// Blurs what is behind `hwnd` wherever the window's own pixels let it show through.
/// `SetWindowCompositionAttribute` is undocumented, so it is looked up and may be missing.
pub fn blur_behind(hwnd: HWND) -> Result<(), String> {
    type Set = unsafe extern "system" fn(HWND, *mut CompositionAttribute) -> BOOL;
    let mut policy = AccentPolicy {
        state: ACCENT_ENABLE_BLURBEHIND,
        flags: 0,
        gradient_color: 0,
        animation_id: 0,
    };
    let mut attribute = CompositionAttribute {
        attribute: WCA_ACCENT_POLICY,
        data: (&raw mut policy).cast(),
        size: size_of::<AccentPolicy>(),
    };
    unsafe {
        let user32 = GetModuleHandleW(w!("user32.dll")).map_err(|e| e.to_string())?;
        let address = GetProcAddress(user32, s!("SetWindowCompositionAttribute"))
            .ok_or("SetWindowCompositionAttribute not found")?;
        let set: Set = std::mem::transmute(address);
        if set(hwnd, &mut attribute).as_bool() {
            Ok(())
        } else {
            Err("SetWindowCompositionAttribute refused the blur".into())
        }
    }
}

unsafe extern "system" fn backdrop_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// A blurred window with nothing in it, for under a window that is larger than what should be
/// blurred: the blur ignores window regions and covers all of a window.
pub fn create_backdrop() -> Result<HWND, String> {
    let hwnd = unsafe {
        let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
        let class = WNDCLASSW {
            hInstance: instance.into(),
            lpszClassName: w!("JustTheBarGlass"),
            lpfnWndProc: Some(backdrop_proc),
            ..Default::default()
        };
        // Fails harmlessly once the class exists.
        RegisterClassW(&class);
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
            class.lpszClassName,
            w!("justthebar glass"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .map_err(|e| e.to_string())?
    };
    if let Err(e) = blur_behind(hwnd) {
        destroy_backdrop(hwnd);
        return Err(e);
    }
    Ok(hwnd)
}

/// Puts the backdrop on `rect` (screen pixels), directly under `above` in the z-order.
pub fn place_backdrop(backdrop: HWND, above: HWND, rect: RECT) {
    unsafe {
        let topmost = GetWindowLongPtrW(above, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
        let band = if topmost {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        let _ = SetWindowPos(backdrop, Some(band), 0, 0, 0, 0, flags);
        let _ = SetWindowPos(
            backdrop,
            Some(above),
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

pub fn destroy_backdrop(backdrop: HWND) {
    unsafe {
        let _ = DestroyWindow(backdrop);
    }
}
