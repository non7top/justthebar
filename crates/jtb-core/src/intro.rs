//! The ripple that plays when the app starts: the buttons appear one by one down the bar, then a
//! swell with the hover light runs back up and down once more.

use std::ops::Range;

use crate::scene::{Rect, Scene, HOT_PLAIN};

/// Milliseconds one button takes to appear, and later to swell and settle.
const BUTTON_MS: f32 = 500.0;

/// Milliseconds between neighbouring buttons; less on a full bar, so that a wave stays short.
const STEP_MS: f32 = 80.0;

/// The longest a wave takes to get from the first button to the last.
const SPREAD_MS: f32 = 800.0;

/// Part of a button's time in which its background is there on its own.
const BACKGROUND: f32 = 0.4;

/// How much brighter a background is as it arrives: an idle button's is too faint to be seen.
const FLASH: f32 = 2.0;

/// Time the last run takes, as a part of each of the two before it: 1 s on a full bar.
const LAST_PACE: f32 = 10.0 / 13.0;

/// How much larger a button is at the top of its swell.
const SWELL: f32 = 0.08;

/// No bar's ripple is longer than this.
pub const LONGEST_MS: f32 = (2.0 + LAST_PACE) * (SPREAD_MS + BUTTON_MS);

fn step_ms(buttons: usize) -> f32 {
    STEP_MS.min(SPREAD_MS / buttons.saturating_sub(1).max(1) as f32)
}

/// How long one of the first two runs takes to pass all the buttons.
pub fn wave_ms(buttons: usize) -> f32 {
    step_ms(buttons) * buttons.saturating_sub(1) as f32 + BUTTON_MS
}

/// How long the whole ripple takes.
pub fn duration_ms(buttons: usize) -> f32 {
    (2.0 + LAST_PACE) * wave_ms(buttons)
}

fn contains(outer: Rect, inner: Rect) -> bool {
    let x = (inner.left + inner.right) / 2.0;
    let y = (inner.top + inner.bottom) / 2.0;
    x >= outer.left && x < outer.right && y >= outer.top && y < outer.bottom
}

fn grow(rect: Rect, about: Rect, by: f32) -> Rect {
    let x = (about.left + about.right) / 2.0;
    let y = (about.top + about.bottom) / 2.0;
    Rect {
        left: x + (rect.left - x) * by,
        top: y + (rect.top - y) * by,
        right: x + (rect.right - x) * by,
        bottom: y + (rect.bottom - y) * by,
    }
}

/// How much of a group's room is open `elapsed` milliseconds into its ripple, from 0 to 1. It runs
/// ahead of the buttons, so that what slides below them never covers one that shows.
pub fn room(buttons: usize, elapsed: f32) -> f32 {
    (elapsed / (step_ms(buttons) * buttons.max(1) as f32)).clamp(0.0, 1.0)
}

/// How long after the last button of a folding group is gone what follows it arrives.
const FOLLOW_LAG_MS: f32 = 150.0;

/// The shortest the run up takes, so that a small group is not closed in a blink.
const FOLLOW_MS: f32 = 200.0;

const BOUNCE_MS: f32 = 220.0;

/// How far it springs back, in buttons.
const BOUNCE: f32 = 0.35;

/// How long a group of `buttons` takes to fold, with what follows it at rest.
pub fn fold_ms(buttons: usize) -> f32 {
    wave_ms(buttons) + FOLLOW_LAG_MS + BOUNCE_MS
}

/// How much of a folding group's room is closed: what follows lags behind the buttons going,
/// speeds up, bumps into place and springs back a little.
pub fn follow(buttons: usize, elapsed: f32) -> f32 {
    let hit = wave_ms(buttons) + FOLLOW_LAG_MS;
    let run = (step_ms(buttons) * buttons as f32).max(FOLLOW_MS);
    if elapsed < hit {
        ((elapsed - (hit - run)) / run).max(0.0).powi(2)
    } else {
        let back = ((elapsed - hit) / BOUNCE_MS).min(1.0);
        1.0 - BOUNCE / buttons.max(1) as f32 * (back * std::f32::consts::PI).sin().max(0.0)
    }
}

/// `from` part of the way to `to`; past 1 or below 0 it goes on in the same line.
pub fn between(from: Rect, to: Rect, part: f32) -> Rect {
    let at = |a: f32, b: f32| a + (b - a) * part;
    Rect {
        left: at(from.left, to.left),
        top: at(from.top, to.top),
        right: at(from.right, to.right),
        bottom: at(from.bottom, to.bottom),
    }
}

/// Moves what is drawn on each row of `from` to the row of `to` with the same index: fills and
/// titles are stretched with it, icons only follow its middle. What is on no row stays.
pub fn relayout(scene: &mut Scene, from: &[Rect], to: &[Rect]) {
    let rows = || from.iter().copied().zip(to.iter().copied());
    let mapped = |r: Rect, old: Rect, new: Rect| {
        let x = (new.right - new.left) / (old.right - old.left).max(1.0);
        let y = (new.bottom - new.top) / (old.bottom - old.top).max(1.0);
        Rect {
            left: new.left + (r.left - old.left) * x,
            top: new.top + (r.top - old.top) * y,
            right: new.left + (r.right - old.left) * x,
            bottom: new.top + (r.bottom - old.top) * y,
        }
    };
    for fill in &mut scene.fills {
        let r = fill.rect;
        // Within a row, unlike the glass, which only has its middle on one.
        let on = rows().find(|(old, _)| {
            r.left >= old.left - 0.5
                && r.top >= old.top - 0.5
                && r.right <= old.right + 0.5
                && r.bottom <= old.bottom + 0.5
        });
        if let Some((old, new)) = on {
            fill.rect = mapped(r, old, new);
            if let Some(round) = fill.round.as_mut() {
                round.bounds = mapped(round.bounds, old, new);
            }
        }
    }
    for draw in &mut scene.icons {
        if let Some((old, new)) = rows().find(|(old, _)| contains(*old, draw.rect)) {
            let dx = ((new.left + new.right) - (old.left + old.right)) / 2.0;
            let dy = ((new.top + new.bottom) - (old.top + old.bottom)) / 2.0;
            draw.rect = Rect {
                left: draw.rect.left + dx,
                top: draw.rect.top + dy,
                right: draw.rect.right + dx,
                bottom: draw.rect.bottom + dy,
            };
        }
    }
    for label in &mut scene.labels {
        if let Some((old, new)) = rows().find(|(old, _)| contains(*old, label.rect)) {
            label.rect = mapped(label.rect, old, new);
        }
    }
    if let Some(hot) = scene.hot.as_mut() {
        if let Some((old, new)) = rows().find(|(old, _)| contains(*old, hot.bounds)) {
            hot.bounds = mapped(hot.bounds, old, new);
        }
    }
}

/// Time in which a fold or unfold turned around mid-way gets onto its new course.
const TURN_MS: f32 = 250.0;

/// One group folding or unfolding.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    pub folding: bool,
    pub elapsed: f32,
    /// How far off its course it was when turned around, and when that was; fades out.
    carry: f32,
    since: f32,
}

impl Motion {
    pub fn new(folding: bool) -> Self {
        Motion {
            folding,
            elapsed: 0.0,
            carry: 0.0,
            since: 0.0,
        }
    }

    fn course(&self, buttons: usize) -> f32 {
        if self.folding {
            follow(buttons, self.elapsed)
        } else {
            1.0 - room(buttons, self.elapsed)
        }
    }

    /// How much of the group's room is closed, from 0 to 1.
    pub fn closed(&self, buttons: usize) -> f32 {
        let left = (1.0 - (self.elapsed - self.since) / TURN_MS).clamp(0.0, 1.0);
        (self.course(buttons) + self.carry * left * left).clamp(0.0, 1.0)
    }

    /// Where the ripple over the buttons is; a fold is the first wave played backwards.
    pub fn at(&self, buttons: usize) -> f32 {
        if self.folding {
            (wave_ms(buttons) - self.elapsed).max(0.0)
        } else {
            self.elapsed
        }
    }

    pub fn length(&self, buttons: usize) -> f32 {
        if self.folding {
            fold_ms(buttons)
        } else {
            duration_ms(buttons)
        }
    }

    /// Turns around from where the buttons and the rows are now.
    pub fn reverse(&mut self, buttons: usize) {
        let closed = self.closed(buttons);
        let at = self.at(buttons).min(wave_ms(buttons));
        self.folding = !self.folding;
        self.elapsed = if self.folding {
            wave_ms(buttons) - at
        } else {
            at
        };
        self.since = self.elapsed;
        self.carry = closed - self.course(buttons);
    }
}

/// How many buttons' worth of rows are left while `groups`, each the rows under a header and how
/// much of them is closed, are moving.
pub fn rows_left(rows: usize, groups: &[(Range<usize>, f32)]) -> f32 {
    let gone: f32 = groups.iter().map(|(g, c)| g.len() as f32 * c).sum();
    rows as f32 - gone
}

/// Where the `rows` of a bar with every group open are while `groups` move. `sample` is the
/// layout for `rows_left` buttons, at least two of them. The buttons of a moving group keep their
/// size and go with their header; only the length along the bar changes.
pub fn squeeze(
    rows: &[Rect],
    sample: &[Rect],
    groups: &[(Range<usize>, f32)],
    gap: f32,
    horizontal: bool,
) -> Vec<Rect> {
    let start = |r: &Rect| if horizontal { r.left } else { r.top };
    let end = |r: &Rect| if horizontal { r.right } else { r.bottom };
    let along = |r: Rect, from: f32, to: f32| {
        if horizontal {
            Rect {
                left: from,
                right: to,
                ..r
            }
        } else {
            Rect {
                top: from,
                bottom: to,
                ..r
            }
        }
    };
    let Some(&second) = sample.get(1) else {
        return rows.to_vec();
    };
    let length = end(&second) - start(&second);
    let pitch = length + gap;
    let mut out: Vec<Rect> = Vec::with_capacity(rows.len());
    for (i, &row) in rows.iter().enumerate() {
        let group = groups.iter().find(|(g, _)| g.contains(&i));
        let header = group.and_then(|(g, _)| g.start.checked_sub(1));
        if let Some(header) = header {
            let by = end(&out[header]) - end(&rows[header]);
            out.push(along(row, start(&row) + by, end(&row) + by));
        } else if i == 0 {
            out.push(along(row, start(&sample[0]), end(&sample[0])));
        } else {
            let gone: f32 = groups
                .iter()
                .filter(|(g, _)| g.end <= i)
                .map(|(g, c)| g.len() as f32 * c)
                .sum();
            let from = start(&second) + (i as f32 - gone - 1.0) * pitch;
            out.push(along(row, from, from + length));
        }
    }
    out
}

/// Draws `scene` as it looks `elapsed` milliseconds into the ripple over `buttons`, in bar order.
/// The clock, tray and widgets come in after the last button; fills off the buttons stay.
pub fn ripple(scene: &mut Scene, buttons: &[Rect], elapsed: f32, scale: f32) {
    // The first wave ends where the second starts; the rest follows the last button in.
    let rest = ((elapsed - wave_ms(buttons.len())) / BUTTON_MS + 1.0).clamp(0.0, 1.0);
    let off_buttons = |r: Rect| !buttons.iter().any(|&b| contains(b, r));
    for draw in scene.icons.iter_mut().filter(|d| off_buttons(d.rect)) {
        draw.opacity *= rest;
    }
    for label in scene.labels.iter_mut().filter(|l| off_buttons(l.rect)) {
        label.opacity *= rest;
    }
    ripple_over(scene, buttons, elapsed, scale);
}

/// The ripple over some of the buttons, such as a group's, leaving everything else alone.
pub fn ripple_over(scene: &mut Scene, buttons: &[Rect], elapsed: f32, scale: f32) {
    let step = step_ms(buttons.len());
    let second = wave_ms(buttons.len());
    let mut lit: Option<(f32, Rect)> = None;
    for (i, &button) in buttons.iter().enumerate() {
        let shown = ((elapsed - step * i as f32) / BUTTON_MS).clamp(0.0, 1.0);
        let from_end = (buttons.len() - 1 - i) as f32;
        let phase = ((elapsed - second - step * from_end) / BUTTON_MS).clamp(0.0, 1.0);
        let again = ((elapsed - 2.0 * second) / LAST_PACE - step * i as f32) / BUTTON_MS;
        let bump = |p: f32| (p.clamp(0.0, 1.0) * std::f32::consts::PI).sin().max(0.0);
        let swell = bump(phase).max(bump(again));
        let by = 1.0 + SWELL * swell;
        // The icon and title follow the background, which is faint and would else seem to lag.
        let background = (shown / BACKGROUND).min(1.0);
        let content = ((shown - BACKGROUND) / (1.0 - BACKGROUND)).max(0.0);

        // A button's own fills lie within it; the glass under it is larger.
        let within = |r: Rect| {
            r.left >= button.left - 0.5
                && r.top >= button.top - 0.5
                && r.right <= button.right + 0.5
                && r.bottom <= button.bottom + 0.5
        };
        let flash = 1.0 + FLASH * (1.0 - shown);
        for fill in scene.fills.iter_mut().filter(|f| within(f.rect)) {
            fill.color.a = (fill.color.a * background * flash).min(1.0);
            fill.rect = grow(fill.rect, button, by);
            if let Some(round) = fill.round.as_mut() {
                round.bounds = grow(round.bounds, button, by);
            }
        }
        for draw in scene.icons.iter_mut().filter(|d| contains(button, d.rect)) {
            draw.opacity *= content;
            draw.rect = grow(draw.rect, button, by);
        }
        for label in scene.labels.iter_mut().filter(|l| contains(button, l.rect)) {
            label.opacity *= content;
            label.rect = grow(label.rect, button, by);
        }
        // Only one button can carry the hover light: the one nearest the top of its swell.
        if swell > 0.01 && lit.is_none_or(|(most, _)| swell > most) {
            lit = Some((swell, grow(button, button, by)));
        }
    }
    if let Some((_, bounds)) = lit {
        scene.hot_track(bounds, None, HOT_PLAIN, scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Color, Fill, Round};

    fn rect(top: f32, bottom: f32) -> Rect {
        Rect {
            left: 0.0,
            top,
            right: 100.0,
            bottom,
        }
    }

    fn fill(r: Rect) -> Fill {
        Fill {
            rect: r,
            color: Color::rgb(1.0, 1.0, 1.0),
            round: Some(Round {
                bounds: r,
                radius: 4.0,
                face: None,
            }),
        }
    }

    fn scene() -> (Scene, [Rect; 2]) {
        let buttons = [rect(0.0, 20.0), rect(20.0, 40.0)];
        let scene = Scene {
            background: Color::rgb(0.0, 0.0, 0.0),
            font_px: 12.0,
            // The glass, then the two buttons.
            fills: vec![fill(rect(0.0, 200.0)), fill(buttons[0]), fill(buttons[1])],
            strokes: Vec::new(),
            icons: Vec::new(),
            shades: Vec::new(),
            labels: Vec::new(),
            hot: None,
            edge_line: None,
            bevel: None,
            panels: Vec::new(),
            panes: Vec::new(),
        };
        (scene, buttons)
    }

    #[test]
    fn buttons_appear_from_the_top_and_the_glass_stays() {
        let (mut s, buttons) = scene();
        ripple(&mut s, &buttons, 30.0, 1.0);
        assert_eq!(s.fills[0].color.a, 1.0);
        assert!(s.fills[1].color.a > 0.0);
        assert_eq!(s.fills[2].color.a, 0.0);
        assert!(s.hot.is_none());
    }

    #[test]
    fn a_button_shows_its_background_before_its_title() {
        let (mut s, buttons) = scene();
        s.labels.push(crate::scene::Label {
            rect: buttons[0],
            text: "title".into(),
            color: Color::rgb(1.0, 1.0, 1.0),
            align: crate::clock::Align::Left,
            font_scale: 1.0,
            scroll_x: 0.0,
            marquee: None,
            opacity: 1.0,
            button: Some(0),
        });
        ripple(&mut s, &buttons, BUTTON_MS * BACKGROUND, 1.0);
        assert_eq!(s.fills[1].color.a, 1.0);
        assert_eq!(s.labels[0].opacity, 0.0);
    }

    #[test]
    fn what_is_off_the_buttons_comes_after_them() {
        let (mut s, buttons) = scene();
        s.labels.push(crate::scene::Label {
            rect: rect(180.0, 200.0),
            text: "12:00".into(),
            color: Color::rgb(1.0, 1.0, 1.0),
            align: crate::clock::Align::Center,
            font_scale: 1.0,
            scroll_x: 0.0,
            marquee: None,
            opacity: 1.0,
            button: None,
        });
        let mut early = s.clone();
        ripple(&mut early, &buttons, STEP_MS, 1.0);
        assert_eq!(early.labels[0].opacity, 0.0);
        ripple(&mut s, &buttons, wave_ms(2), 1.0);
        assert_eq!(s.labels[0].opacity, 1.0);
    }

    #[test]
    fn a_ripple_over_some_buttons_leaves_the_rest_alone() {
        let (mut s, buttons) = scene();
        ripple_over(&mut s, &buttons[1..], 0.0, 1.0);
        assert_eq!(s.fills[1].color.a, 1.0);
        assert_eq!(s.fills[2].color.a, 0.0);
    }

    #[test]
    fn the_room_of_a_group_opens_ahead_of_its_buttons() {
        assert_eq!(room(10, 0.0), 0.0);
        assert_eq!(room(10, STEP_MS * 5.0), 0.5);
        assert_eq!(room(10, wave_ms(10)), 1.0);
    }

    #[test]
    fn what_follows_a_fold_never_covers_a_button_still_showing() {
        for buttons in [1, 2, 8, 30] {
            let step = step_ms(buttons);
            let mut t = 0.0;
            while t < wave_ms(buttons) {
                // Buttons whose turn has not yet passed, counted from the top.
                let showing = ((wave_ms(buttons) - t - BUTTON_MS * BACKGROUND) / step)
                    .clamp(0.0, buttons as f32);
                assert!(buttons as f32 * (1.0 - follow(buttons, t)) >= showing);
                t += 5.0;
            }
        }
    }

    #[test]
    fn what_follows_a_fold_bumps_and_springs_back() {
        let hit = wave_ms(4) + FOLLOW_LAG_MS;
        assert_eq!(follow(4, 0.0), 0.0);
        assert!((follow(4, hit) - 1.0).abs() < 1e-4);
        assert!(follow(4, hit + BOUNCE_MS / 2.0) < 0.95);
        assert!((follow(4, fold_ms(4)) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn moving_groups_close_their_room_together() {
        // Two groups of two under their headers, then one plain row, 11 long and 1 apart.
        let row = |i: usize| rect(i as f32 * 12.0, i as f32 * 12.0 + 11.0);
        let rows: Vec<_> = (0..7).map(row).collect();
        let tops = |closed: [f32; 2]| -> Vec<f32> {
            let groups = [(1..3, closed[0]), (4..6, closed[1])];
            squeeze(&rows, &rows[..2], &groups, 1.0, false)
                .iter()
                .map(|r| r.top)
                .collect()
        };
        assert_eq!(tops([0.0, 0.0]), [0.0, 12.0, 24.0, 36.0, 48.0, 60.0, 72.0]);
        // The closing buttons stay under their header; what follows slides over them.
        assert_eq!(tops([1.0, 0.0]), [0.0, 12.0, 24.0, 12.0, 24.0, 36.0, 48.0]);
        assert_eq!(tops([0.5, 1.0])[3], 24.0);
        assert_eq!(tops([0.5, 1.0])[6], 36.0);
        assert_eq!(rows_left(7, &[(1..3, 0.5), (4..6, 1.0)]), 4.0);
    }

    #[test]
    fn turning_around_starts_from_where_it_is() {
        for start in [true, false] {
            for elapsed in [0.0, 100.0, 300.0, 600.0, 900.0] {
                let mut motion = Motion::new(start);
                motion.elapsed = elapsed;
                let (closed, at) = (motion.closed(6), motion.at(6).min(wave_ms(6)));
                motion.reverse(6);
                assert!(
                    (motion.closed(6) - closed).abs() < 1e-4,
                    "{start} {elapsed}"
                );
                assert!((motion.at(6) - at).abs() < 1e-3);
                motion.elapsed = motion.length(6);
                assert_eq!(motion.closed(6), if start { 0.0 } else { 1.0 });
            }
        }
    }

    #[test]
    fn rows_move_and_stretch_and_the_glass_stays() {
        let (mut s, buttons) = scene();
        let to = between(buttons[1], rect(10.0, 40.0), 0.5);
        assert_eq!(to, rect(15.0, 40.0));
        relayout(&mut s, &buttons, &[buttons[0], to]);
        assert_eq!(s.fills[0].rect, rect(0.0, 200.0));
        assert_eq!(s.fills[1].rect, buttons[0]);
        assert_eq!(s.fills[2].rect, to);
        assert_eq!(s.fills[2].round.map(|r| r.bounds), Some(to));
    }

    #[test]
    fn the_second_wave_lights_and_swells_the_last_button_first() {
        let (mut s, buttons) = scene();
        let at = wave_ms(2) + 30.0;
        ripple(&mut s, &buttons, at, 1.0);
        assert_eq!(s.fills[1].rect, buttons[0]);
        assert!(s.fills[2].rect.right > buttons[1].right);
        assert_eq!(s.hot.map(|h| h.after), Some(2));
    }

    #[test]
    fn the_last_run_goes_down_from_the_first_button() {
        let (mut s, buttons) = scene();
        ripple(&mut s, &buttons, 2.0 * wave_ms(2) + 30.0, 1.0);
        assert!(s.fills[1].rect.right > buttons[0].right);
        assert_eq!(s.fills[2].rect, buttons[1]);
        assert_eq!(s.hot.map(|h| h.after), Some(1));
    }

    #[test]
    fn the_scene_is_untouched_once_the_ripple_ends() {
        let (mut s, buttons) = scene();
        let before = s.clone();
        ripple(&mut s, &buttons, duration_ms(2), 1.0);
        assert_eq!(s, before);
    }

    #[test]
    fn a_full_bar_takes_no_longer_than_a_half_full_one() {
        assert_eq!(duration_ms(11), duration_ms(60));
    }
}
