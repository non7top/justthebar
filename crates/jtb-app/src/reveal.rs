//! A window brought up while a drag hovers over its button, so the drag can go on into it. It goes
//! back as it was unless the drag ends on it.

use std::cell::RefCell;

use jtb_win::tasks::{self, Revealed};

use crate::log;

/// How often `tick` should be called.
pub const POLL_MS: u32 = 40;
/// Polls in a row a state must hold before it counts, so a flicker does not end the reveal.
const SETTLE_TICKS: u32 = 2;

struct Active {
    shown: Revealed,
    /// The window held the foreground at some point, so losing it later is the user's doing.
    had_foreground: bool,
    away_ticks: u32,
    released_ticks: u32,
}

thread_local! {
    static ACTIVE: RefCell<Option<Active>> = const { RefCell::new(None) };
}

enum Verdict {
    Wait,
    Keep,
    Hide(&'static str),
}

impl Active {
    fn judge(&mut self) -> Verdict {
        if tasks::escape_pressed() {
            return Verdict::Hide("escape");
        }
        match tasks::foreground_is_program_of(self.shown.id) {
            Some(true) => {
                self.had_foreground = true;
                self.away_ticks = 0;
            }
            Some(false) if self.had_foreground => {
                self.away_ticks += 1;
                if self.away_ticks >= SETTLE_TICKS {
                    return Verdict::Hide("another window took the foreground");
                }
            }
            _ => {}
        }
        if tasks::mouse_button_down() {
            self.released_ticks = 0;
            return Verdict::Wait;
        }
        self.released_ticks += 1;
        if self.released_ticks < SETTLE_TICKS {
            Verdict::Wait
        } else if tasks::pointer_over_program_of(self.shown.id) {
            Verdict::Keep
        } else {
            Verdict::Hide("dropped elsewhere")
        }
    }
}

/// Brings window `id` up for a drag that rests on its button. Returns whether the reveal is
/// running, so the caller polls `tick`; false when `id` is shown already.
pub fn begin(id: isize) -> bool {
    if ACTIVE.with_borrow(|a| a.as_ref().is_some_and(|a| a.shown.id == id)) {
        return false;
    }
    let before = ACTIVE.take();
    if let Some(before) = &before {
        tasks::conceal(&before.shown, false);
    }
    // Clears the "went down since" bit, which would otherwise count an earlier press.
    tasks::escape_pressed();
    let shown = tasks::reveal(id, before.as_ref().map(|a| &a.shown));
    log(&format!("drag: window {id} brought up"));
    ACTIVE.set(Some(Active {
        shown,
        had_foreground: false,
        away_ticks: 0,
        released_ticks: 0,
    }));
    true
}

/// Drops the reveal without touching the window, for when the bars are torn down mid-drag.
pub fn forget() {
    ACTIVE.set(None);
}

/// Checks whether the drag is over or the user moved on, and puts the window back if so. Returns
/// whether there is still a reveal to watch.
pub fn tick() -> bool {
    let verdict = ACTIVE.with_borrow_mut(|active| active.as_mut().map(Active::judge));
    match verdict {
        None => false,
        Some(Verdict::Wait) => true,
        Some(Verdict::Keep) => {
            ACTIVE.set(None);
            log("drag: ended on the window, kept");
            false
        }
        Some(Verdict::Hide(why)) => {
            if let Some(active) = ACTIVE.take() {
                tasks::conceal(&active.shown, true);
                log(&format!(
                    "drag: window {} put back ({why})",
                    active.shown.id
                ));
            }
            false
        }
    }
}
