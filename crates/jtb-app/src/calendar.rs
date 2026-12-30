//! Opens the calendar flyout and paints it like the panel it was opened from.
use std::cell::{Cell, RefCell};

use jtb_core::config::GlassKind;
use jtb_core::scene::Color;
use windows::Win32::Foundation::HWND;

use crate::popup;

thread_local! {
    /// Color and glass of the bar the flyout was opened from.
    static STYLE: Cell<Option<(Color, Option<GlassKind>)>> = const { Cell::new(None) };
    static RENDERER: popup::Kept = const { RefCell::new(None) };
}

pub fn toggle(anchor: &jtb_win::flyout::Anchor) {
    let style = crate::bar::popup_style(anchor.window);
    STYLE.set(Some(style));
    let events = jtb_win::calendar::Events { paint, closed };
    jtb_win::calendar::toggle(anchor, crate::clock_months(), style.1.is_some(), events);
}

fn closed() {
    RENDERER.take();
}

fn paint(window: HWND) {
    let (Some((background, glass)), Some(content)) = (STYLE.get(), jtb_win::calendar::content())
    else {
        return;
    };
    let (_, _, scale) = popup::metrics(window);
    let scene = jtb_core::calendar::scene(
        &content.layout,
        content.view,
        background,
        glass.is_some(),
        scale,
    );
    if let Err(e) = popup::draw(&RENDERER, window, glass, &scene) {
        crate::log(&format!("calendar: render failed: {e}"));
    }
}
