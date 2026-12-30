//! Draws a popup the way the panel is drawn: through composition on glass, plainly otherwise.
use std::cell::RefCell;
use std::thread::LocalKey;

use jtb_core::config::GlassKind;
use jtb_core::scene::Scene;
use jtb_ui::{D2dRenderer, D3dRenderer, Renderer};
use windows::core::Result;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

use crate::log;

/// The renderer of a popup window, and the glass it was made for.
pub type Kept = RefCell<Option<((isize, Option<GlassKind>), Box<dyn Renderer>)>>;

/// The client size of `window` in pixels, and its scale.
pub fn metrics(window: HWND) -> (u32, u32, f32) {
    let mut client = RECT::default();
    unsafe {
        let _ = GetClientRect(window, &mut client);
    }
    let scale = unsafe { GetDpiForWindow(window) } as f32 / 96.0;
    (
        client.right.max(1) as u32,
        client.bottom.max(1) as u32,
        scale,
    )
}

/// Draws `scene` on `window`, putting the glass behind it first when its renderer is made.
pub fn draw(
    slot: &'static LocalKey<Kept>,
    window: HWND,
    glass: Option<GlassKind>,
    scene: &Scene,
) -> Result<()> {
    let (width, height, _) = metrics(window);
    // Taken out while drawing: a paint may arrive from inside another one.
    let key = (window.0 as isize, glass);
    let kept = slot.take().filter(|(made, _)| *made == key);
    let mut renderer = match kept {
        Some((_, renderer)) => renderer,
        None => match glass {
            Some(kind) => {
                if let Err(e) = crate::glass_behind(window, kind) {
                    log(&format!("popup: aero: {e}"));
                }
                // Glass shows through a composed window only, as on the bars.
                Box::new(D3dRenderer::new(window, width, height)?) as Box<dyn Renderer>
            }
            None => Box::new(D2dRenderer::new(window, width, height, false)?),
        },
    };
    renderer.resize(width, height)?;
    renderer.draw(scene)?;
    slot.set(Some((key, renderer)));
    Ok(())
}
