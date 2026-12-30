//! Paints the preview popup the way the panel is painted.
use std::cell::{Cell, RefCell};

use jtb_core::config::GlassKind;
use jtb_core::preview::{preview_scene, Hover};
use jtb_core::scene::{Color, HOT_PLAIN};
use jtb_core::Edge;
use windows::Win32::Foundation::{HWND, RECT};

use crate::{log, popup};

thread_local! {
    /// Color and glass of the panel the popup was opened from.
    static STYLE: Cell<Option<(Color, Option<GlassKind>)>> = const { Cell::new(None) };
    /// The color of the glow, that of the button's icon.
    static TINT: Cell<Color> = const { Cell::new(HOT_PLAIN) };
    static RENDERER: popup::Kept = const { RefCell::new(None) };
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
    let (_, _, scale) = popup::metrics(window);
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
    if let Err(e) = popup::draw(&RENDERER, window, glass, &scene) {
        log(&format!("preview: render failed: {e}"));
    }
}
