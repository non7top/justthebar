//! Paints the preview popup the way the panel is painted.
use std::cell::{Cell, RefCell};

use jtb_core::config::GlassKind;
use jtb_core::preview::{preview_scene, Hover};
use jtb_core::scene::{Color, HOT_PLAIN};
use jtb_core::Edge;
use jtb_ui::{D2dRenderer, D3dRenderer, Renderer};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

use crate::log;

/// The renderer of a popup window, and the glass it was made for.
type Kept = ((isize, Option<GlassKind>), Box<dyn Renderer>);

thread_local! {
    /// Color and glass of the panel the popup was opened from.
    static STYLE: Cell<Option<(Color, Option<GlassKind>)>> = const { Cell::new(None) };
    /// The color of the glow, that of the button's icon.
    static TINT: Cell<Color> = const { Cell::new(HOT_PLAIN) };
    static RENDERER: RefCell<Option<Kept>> = const { RefCell::new(None) };
}

pub fn show(
    windows: &[isize],
    anchor: RECT,
    edge: Edge,
    scale: f32,
    background: Color,
    glass: Option<GlassKind>,
    tint: Color,
) {
    STYLE.set(Some((background, glass)));
    TINT.set(tint);
    let events = jtb_win::preview::Events {
        picked: crate::pick_window,
        paint,
    };
    jtb_win::preview::show(windows, anchor, edge, scale, glass.is_some(), events);
}

fn paint(window: HWND) {
    let (Some((background, glass)), Some(content)) = (STYLE.get(), jtb_win::preview::content())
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
        Hover {
            cell: content.hot,
            pointer: content.pointer,
            tint: TINT.get(),
        },
        background,
        glass.is_some(),
        scale,
    );
    // Taken out while drawing: a paint may arrive from inside another one.
    let key = (window.0 as isize, glass);
    let kept = RENDERER.take().filter(|(made, _)| *made == key);
    let renderer = match kept {
        Some((_, renderer)) => Ok(renderer),
        None => {
            if let Some(kind) = glass {
                if let Err(e) = crate::glass_behind(window, kind) {
                    log(&format!("preview: aero: {e}"));
                }
            }
            // Glass shows through a composed window only, as on the bars.
            if glass.is_some() {
                D3dRenderer::new(window, width, height).map(|r| Box::new(r) as Box<dyn Renderer>)
            } else {
                D2dRenderer::new(window, width, height, false)
                    .map(|r| Box::new(r) as Box<dyn Renderer>)
            }
        }
    };
    let drawn = renderer.and_then(|mut renderer| {
        renderer.resize(width, height)?;
        renderer.draw(&scene)?;
        RENDERER.set(Some((key, renderer)));
        Ok(())
    });
    if let Err(e) = drawn {
        log(&format!("preview: render failed: {e}"));
    }
}
