//! Blur behind a window, as Explorer's own taskbar has it.
use std::ffi::c_void;
use std::mem::size_of;

use windows::core::{s, w, BOOL};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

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
