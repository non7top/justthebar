use crate::config::TitleScroll;

/// Scroll speed in pixels per second at 100% DPI scale.
pub const SCROLL_SPEED_PX: f32 = 45.0;
/// Delay at the start of a title in `Always` mode before scrolling and between cycles.
pub const ALWAYS_START_PAUSE_SECS: f32 = 5.0;
/// Brief pause at the start of a title in `Hover` mode before repeating a bounce cycle.
pub const HOVER_REPEAT_PAUSE_SECS: f32 = 1.0;
/// Brief pause at the far end of a title before scrolling back.
pub const END_PAUSE_SECS: f32 = 1.0;
/// Ignore sub-pixel overflows smaller than this so rounding jitter does not trigger scrolling.
pub const MIN_OVERFLOW_PX: f32 = 1.0;

/// Scroll speed of a marquee in pixels per second at 100% DPI scale, the space between its two
/// copies, and how long it rests at the start of each round.
pub const MARQUEE_SPEED_PX: f32 = 25.0;
pub const MARQUEE_GAP_PX: f32 = 30.0;
const MARQUEE_PAUSE_SECS: f32 = 3.0;

/// How far a text that goes round every `period` pixels has moved after `secs`.
pub fn marquee_offset(secs: f32, period: f32, speed: f32) -> f32 {
    let round = MARQUEE_PAUSE_SECS + period / speed;
    ((secs % round - MARQUEE_PAUSE_SECS).max(0.0) * speed).min(period)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    PauseStart,
    Forward,
    PauseEnd,
    Backward,
}

#[derive(Debug, Clone, PartialEq)]
struct Entry {
    title: String,
    overflow: f32,
    offset: f32,
    elapsed: f32,
    hovered: bool,
    phase: Phase,
}

impl Entry {
    fn new(title: String, overflow: f32, hovered: bool, mode: TitleScroll) -> Self {
        Self {
            title,
            overflow,
            offset: 0.0,
            elapsed: 0.0,
            hovered,
            phase: if mode == TitleScroll::Hover && hovered {
                Phase::Forward
            } else {
                Phase::PauseStart
            },
        }
    }

    fn reset(&mut self) {
        self.offset = 0.0;
        self.elapsed = 0.0;
        self.hovered = false;
        self.phase = Phase::PauseStart;
    }
}

/// Tracks horizontal bounce-scroll state per button row on a single bar.
#[derive(Debug, Default)]
pub struct TitleScroller {
    entries: Vec<Option<Entry>>,
}

impl TitleScroller {
    /// Updates button `index` with its latest title and pixel overflow, returning its current
    /// horizontal scroll offset.
    pub fn sync_button(
        &mut self,
        index: usize,
        title: &str,
        overflow: f32,
        hovered: bool,
        mode: TitleScroll,
    ) -> f32 {
        if self.entries.len() <= index {
            self.entries.resize_with(index + 1, || None);
        }
        if mode == TitleScroll::Off || overflow < MIN_OVERFLOW_PX {
            self.entries[index] = None;
            return 0.0;
        }
        let slot = &mut self.entries[index];
        match slot {
            Some(entry) if entry.title == title => {
                entry.overflow = overflow;
                entry.offset = entry.offset.min(overflow);
                if mode == TitleScroll::Hover {
                    if hovered && !entry.hovered {
                        entry.phase = Phase::Forward;
                        entry.elapsed = 0.0;
                    } else if !hovered {
                        entry.reset();
                    }
                }
                entry.hovered = hovered;
                entry.offset
            }
            _ => {
                let entry = Entry::new(title.to_string(), overflow, hovered, mode);
                let offset = entry.offset;
                *slot = Some(entry);
                offset
            }
        }
    }

    /// Drops scroll state for button indices at or past `len`.
    pub fn truncate(&mut self, len: usize) {
        self.entries.truncate(len);
    }

    /// Updates hover state immediately when the pointer moves between buttons or leaves the bar.
    pub fn on_hover(&mut self, hover: Option<usize>, mode: TitleScroll) {
        for (i, slot) in self.entries.iter_mut().enumerate() {
            let Some(entry) = slot.as_mut() else {
                continue;
            };
            let is_hovered = hover == Some(i);
            if mode == TitleScroll::Hover {
                if !is_hovered {
                    entry.reset();
                } else if !entry.hovered {
                    entry.hovered = true;
                    entry.phase = Phase::Forward;
                    entry.elapsed = 0.0;
                }
            } else {
                entry.hovered = is_hovered;
            }
        }
    }

    /// Returns true while at least one tracked button needs periodic ticks.
    pub fn needs_timer(&self, mode: TitleScroll, hover: Option<usize>) -> bool {
        match mode {
            TitleScroll::Off => false,
            TitleScroll::Always => self
                .entries
                .iter()
                .any(|slot| slot.as_ref().is_some_and(|e| e.overflow >= MIN_OVERFLOW_PX)),
            TitleScroll::Hover => hover
                .and_then(|i| self.entries.get(i))
                .and_then(Option::as_ref)
                .is_some_and(|e| e.overflow >= MIN_OVERFLOW_PX),
        }
    }

    /// Advances active scroll animations by `dt_secs` and reports whether any offset changed.
    pub fn tick(
        &mut self,
        dt_secs: f32,
        mode: TitleScroll,
        hover: Option<usize>,
        scale: f32,
    ) -> bool {
        if mode == TitleScroll::Off {
            let mut changed = false;
            for slot in &mut self.entries {
                if slot.as_ref().is_some_and(|e| e.offset > 0.0) {
                    changed = true;
                }
                *slot = None;
            }
            return changed;
        }
        let step = SCROLL_SPEED_PX * scale.max(0.5) * dt_secs;
        let mut changed = false;
        for (i, slot) in self.entries.iter_mut().enumerate() {
            let Some(entry) = slot.as_mut() else {
                continue;
            };
            if entry.overflow < MIN_OVERFLOW_PX {
                if entry.offset > 0.0 {
                    changed = true;
                }
                *slot = None;
                continue;
            }
            let is_hovered = hover == Some(i);
            if mode == TitleScroll::Hover {
                if !is_hovered {
                    if entry.offset > 0.0 {
                        changed = true;
                    }
                    entry.reset();
                    continue;
                }
                if !entry.hovered {
                    entry.hovered = true;
                    entry.phase = Phase::Forward;
                    entry.elapsed = 0.0;
                }
            }
            let before = entry.offset;
            match entry.phase {
                Phase::PauseStart => {
                    let wait = match mode {
                        TitleScroll::Always => ALWAYS_START_PAUSE_SECS,
                        TitleScroll::Hover => HOVER_REPEAT_PAUSE_SECS,
                        TitleScroll::Off => 0.0,
                    };
                    entry.elapsed += dt_secs;
                    if entry.elapsed >= wait {
                        entry.elapsed = 0.0;
                        entry.phase = Phase::Forward;
                    }
                }
                Phase::Forward => {
                    entry.offset = (entry.offset + step).min(entry.overflow);
                    if entry.offset >= entry.overflow {
                        entry.phase = Phase::PauseEnd;
                        entry.elapsed = 0.0;
                    }
                }
                Phase::PauseEnd => {
                    entry.elapsed += dt_secs;
                    if entry.elapsed >= END_PAUSE_SECS {
                        entry.elapsed = 0.0;
                        entry.phase = Phase::Backward;
                    }
                }
                Phase::Backward => {
                    entry.offset = (entry.offset - step).max(0.0);
                    if entry.offset <= 0.0 {
                        entry.phase = Phase::PauseStart;
                        entry.elapsed = 0.0;
                    }
                }
            }
            if (entry.offset - before).abs() > f32::EPSILON {
                changed = true;
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marquee_rests_then_goes_round() {
        assert_eq!(marquee_offset(2.0, 100.0, 25.0), 0.0);
        assert_eq!(marquee_offset(5.0, 100.0, 25.0), 50.0);
        assert_eq!(marquee_offset(7.5, 100.0, 25.0), 0.0);
    }

    #[test]
    fn off_mode_never_scrolls_or_needs_timer() {
        let mut scroller = TitleScroller::default();
        assert_eq!(
            scroller.sync_button(0, "very long window title", 100.0, true, TitleScroll::Off),
            0.0
        );
        assert!(!scroller.needs_timer(TitleScroll::Off, Some(0)));
        assert!(!scroller.tick(1.0, TitleScroll::Off, Some(0), 1.0));
    }

    #[test]
    fn short_titles_do_not_scroll() {
        let mut scroller = TitleScroller::default();
        assert_eq!(
            scroller.sync_button(0, "short", 0.5, true, TitleScroll::Always),
            0.0
        );
        assert!(!scroller.needs_timer(TitleScroll::Always, Some(0)));
        assert!(!scroller.needs_timer(TitleScroll::Hover, Some(0)));
    }

    #[test]
    fn hover_mode_starts_immediately_bounces_and_resets_on_leave() {
        let mut scroller = TitleScroller::default();
        assert_eq!(
            scroller.sync_button(0, "long title", 45.0, false, TitleScroll::Hover),
            0.0
        );
        assert!(!scroller.needs_timer(TitleScroll::Hover, None));

        // Hover starts in Forward with no delay.
        assert_eq!(
            scroller.sync_button(0, "long title", 45.0, true, TitleScroll::Hover),
            0.0
        );
        assert!(scroller.needs_timer(TitleScroll::Hover, Some(0)));
        assert!(scroller.tick(0.5, TitleScroll::Hover, Some(0), 1.0));
        let mid = scroller.sync_button(0, "long title", 45.0, true, TitleScroll::Hover);
        assert!((mid - 22.5).abs() < 0.01);

        // Reaches the end and pauses before reversing.
        assert!(scroller.tick(0.5, TitleScroll::Hover, Some(0), 1.0));
        let end = scroller.sync_button(0, "long title", 45.0, true, TitleScroll::Hover);
        assert!((end - 45.0).abs() < 0.01);
        assert!(!scroller.tick(0.5, TitleScroll::Hover, Some(0), 1.0));
        assert!(!scroller.tick(0.5, TitleScroll::Hover, Some(0), 1.0));

        // Reverses back toward 0.
        assert!(scroller.tick(0.5, TitleScroll::Hover, Some(0), 1.0));
        let back = scroller.sync_button(0, "long title", 45.0, true, TitleScroll::Hover);
        assert!((back - 22.5).abs() < 0.01);

        // Leaving resets immediately to 0.
        scroller.on_hover(None, TitleScroll::Hover);
        assert_eq!(
            scroller.sync_button(0, "long title", 45.0, false, TitleScroll::Hover),
            0.0
        );
        assert!(!scroller.needs_timer(TitleScroll::Hover, None));
    }

    #[test]
    fn always_mode_waits_five_seconds_before_scrolling_and_between_cycles() {
        let mut scroller = TitleScroller::default();
        assert_eq!(
            scroller.sync_button(0, "long title", 45.0, false, TitleScroll::Always),
            0.0
        );
        assert!(scroller.needs_timer(TitleScroll::Always, None));

        // Holds at 0 for 5 seconds.
        for _ in 0..4 {
            assert!(!scroller.tick(1.0, TitleScroll::Always, None, 1.0));
        }
        assert!(!scroller.tick(0.9, TitleScroll::Always, None, 1.0));
        // Crossing 5s transitions to Forward; the next tick moves the offset.
        assert!(!scroller.tick(0.1, TitleScroll::Always, None, 1.0));
        assert!(scroller.tick(0.5, TitleScroll::Always, None, 1.0));
        let moved = scroller.sync_button(0, "long title", 45.0, false, TitleScroll::Always);
        assert!((moved - 22.5).abs() < 0.01);

        // Reach end, pause 1s, return to 0, then wait 5s again.
        assert!(scroller.tick(0.5, TitleScroll::Always, None, 1.0));
        assert!(!scroller.tick(1.0, TitleScroll::Always, None, 1.0));
        assert!(scroller.tick(1.0, TitleScroll::Always, None, 1.0));
        assert_eq!(
            scroller.sync_button(0, "long title", 45.0, false, TitleScroll::Always),
            0.0
        );
        assert!(!scroller.tick(4.0, TitleScroll::Always, None, 1.0));
        assert_eq!(
            scroller.sync_button(0, "long title", 45.0, false, TitleScroll::Always),
            0.0
        );
    }

    #[test]
    fn title_change_and_shrinking_overflow_reset_or_clamp() {
        let mut scroller = TitleScroller::default();
        scroller.sync_button(0, "title A", 100.0, true, TitleScroll::Hover);
        scroller.tick(1.0, TitleScroll::Hover, Some(0), 1.0);
        assert!(scroller.sync_button(0, "title A", 100.0, true, TitleScroll::Hover) > 0.0);

        // Overflow shrinking clamps the offset.
        assert_eq!(
            scroller.sync_button(0, "title A", 20.0, true, TitleScroll::Hover),
            20.0
        );

        // Changing the title resets back to 0.
        assert_eq!(
            scroller.sync_button(0, "title B", 100.0, true, TitleScroll::Hover),
            0.0
        );
    }
}
