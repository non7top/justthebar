//! Paints the preview popup the way the panel is painted.
use std::cell::{Cell, RefCell};

use jtb_core::preview::preview_scene;
use jtb_core::scene::Color;
use jtb_core::Edge;
use jtb_ui::{D2dRenderer, Renderer};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

use crate::log;

thread_local! {
    /// Color and glass of the panel the popup was opened from.
    static STYLE: Cell<Option<(Color, bool)>> = const { Cell::new(None) };
    static RENDERER: RefCell<Option<(bool, D2dRenderer)>> = const { RefCell::new(None) };
}

pub fn show(
    windows: &[isize],
    anchor: RECT,
    edge: Edge,
    scale: f32,
    background: Color,
    aero: bool,
) {
    STYLE.set(Some((background, aero)));
    let events = jtb_win::preview::Events {
        picked: crate::pick_window,
        paint,
    };
    jtb_win::preview::show(windows, anchor, edge, scale, events);
}

fn paint(window: HWND) {
    let (Some((background, aero)), Some(content)) = (STYLE.get(), jtb_win::preview::content())
    else {
        return;
    };
    let mut client = RECT::default();
    unsafe {
        let _ = GetClientRect(window, &mut client);
    }
    let (width, height) = (client.right.max(1) as u32, client.bottom.max(1) as u32);
    let scale = unsafe { GetDpiForWindow(window) } as f32 / 96.0;
    let scene = preview_scene(
        &content.layout,
        &content.titles,
        content.hot,
        background,
        aero,
        scale,
    );
    // Taken out while drawing: a paint may arrive from inside another one.
    let kept = RENDERER.take().filter(|(glass, _)| *glass == aero);
    let renderer = match kept {
        Some((_, renderer)) => Ok(renderer),
        None => {
            if aero {
                if let Err(e) = jtb_win::glass::clear_behind(window) {
                    log(&format!("preview: aero: {e}"));
                }
            }
            D2dRenderer::new(window, width, height, aero)
        }
    };
    let drawn = renderer.and_then(|mut renderer| {
        renderer.resize(width, height)?;
        renderer.draw(&scene)?;
        RENDERER.set(Some((aero, renderer)));
        Ok(())
    });
    if let Err(e) = drawn {
        log(&format!("preview: render failed: {e}"));
    }
}
