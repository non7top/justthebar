//! Glass: what is behind a window shows through it.
use std::ffi::c_void;
use std::mem::size_of;

use windows::core::{s, w, BOOL};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DwmEnableBlurBehindWindow, DWM_BB_ENABLE, DWM_BLURBEHIND};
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
const ACCENT_DISABLED: u32 = 0;
const ACCENT_ENABLE_TRANSPARENTGRADIENT: u32 = 2;

/// Lets what is behind `hwnd` show wherever the window's own pixels allow. Not blurred: the
/// system's blur has one heavy strength, under which text behind cannot be made out.
/// `SetWindowCompositionAttribute` is undocumented, so it is looked up and may be missing.
pub fn clear_behind(hwnd: HWND) -> Result<(), String> {
    blur_behind(hwnd, false)?;
    accent(hwnd, ACCENT_ENABLE_TRANSPARENTGRADIENT)
}

/// Asks for the Windows 7 blur. Windows itself no longer blurs for it, DWMBlurGlass does.
pub fn system_behind(hwnd: HWND) -> Result<(), String> {
    // An accent left on the window would be drawn instead.
    accent(hwnd, ACCENT_DISABLED)?;
    blur_behind(hwnd, true)
}

fn blur_behind(hwnd: HWND, on: bool) -> Result<(), String> {
    let request = DWM_BLURBEHIND {
        dwFlags: DWM_BB_ENABLE,
        fEnable: on.into(),
        ..Default::default()
    };
    unsafe { DwmEnableBlurBehindWindow(hwnd, &request) }.map_err(|e| e.to_string())
}

fn accent(hwnd: HWND, state: u32) -> Result<(), String> {
    type Set = unsafe extern "system" fn(HWND, *mut CompositionAttribute) -> BOOL;
    let mut policy = AccentPolicy {
        state,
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
            Err("SetWindowCompositionAttribute refused the glass".into())
        }
    }
}
