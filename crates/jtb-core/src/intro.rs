//! The ripple that plays when the app starts: the buttons appear one by one down the bar, then a
//! swell with the hover light runs back up and down once more.

use std::ops::Range;

use crate::effect::{self, Frame};
use crate::scene::{Color, Rect, Scene};

/// Milliseconds one button takes to appear, and later to swell and settle.
pub(crate) const BUTTON_MS: f32 = 500.0;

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
pub(crate) const SWELL: f32 = 0.08;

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

pub(crate) fn contains(outer: Rect, inner: Rect) -> bool {
    let x = (inner.left + inner.right) / 2.0;
    let y = (inner.top + inner.bottom) / 2.0;
    x >= outer.left && x < outer.right && y >= outer.top && y < outer.bottom
}

pub(crate) fn grow(rect: Rect, about: Rect, by: f32) -> Rect {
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

/// `rect` cut across into strips about `high` tall, for the ripple to run down.
pub fn slices(rect: Rect, high: f32) -> Vec<Rect> {
    let height = rect.bottom - rect.top;
    let count = ((height / high.max(1.0)).round() as usize).max(1);
    let each = height / count as f32;
    (0..count)
        .map(|i| Rect {
            top: rect.top + i as f32 * each,
            bottom: rect.top + (i + 1) as f32 * each,
            ..rect
        })
        .collect()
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
            let width_changed = ((old.right - old.left) - (new.right - new.left)).abs() > 1.0;
            let dx = if width_changed {
                new.left - old.left
            } else {
                ((new.left + new.right) - (old.left + old.right)) / 2.0
            };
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
            let old_w = (old.right - old.left).max(1.0);
            let new_w = (new.right - new.left).max(0.0);
            if new_w < old_w * 0.75 {
                label.opacity *= ((new_w / old_w - 0.30) / 0.45).clamp(0.0, 1.0);
            }
            label.rect = mapped(label.rect, old, new);
        }
    }
    for stroke in &mut scene.strokes {
        let r = stroke.rect;
        if let Some((old, new)) = rows().find(|(old, _)| contains(*old, r)) {
            stroke.rect = mapped(r, old, new);
        }
    }
    if let Some(hot) = scene.hot.as_mut() {
        if let Some((old, new)) = rows().find(|(old, _)| contains(*old, hot.bounds)) {
            hot.bounds = mapped(hot.bounds, old, new);
        }
    }
}

fn smoothstep(p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    p * p * (3.0 - 2.0 * p)
}

/// Unfolds a contiguous span of buttons from `tiles` (`tiles -> rows`) one by one down the bar
/// without diagonal crossing or overlapping rows.
fn chain_unfold_span(tiles: &[Rect], rows: &[Rect], base_top: f32, t: f32) -> Vec<Rect> {
    let count = tiles.len();
    if count == 0 {
        return Vec::new();
    }
    let t = t.clamp(0.0, 1.0);
    let window = (1.0 / (count as f32 * 0.25 + 0.75)).clamp(0.18, 1.0);
    let step = if count <= 1 {
        0.0
    } else {
        (1.0 - window) / (count - 1) as f32
    };
    let ease = |k: usize| smoothstep((t - k as f32 * step) / window);
    let waiting_top = (0..count).find(|&k| ease(k) == 0.0).map(|k| tiles[k].top);
    let mut out = Vec::with_capacity(count);
    let mut cursor_y = base_top;
    for k in 0..count {
        let e = ease(k);
        let b = tiles[k];
        let n = rows[k];
        if e > 0.0 {
            let line_gap = if k + 1 < count {
                (rows[k + 1].top - n.bottom).max(0.0)
            } else {
                0.0
            };
            let same_next = k + 1 < count && (tiles[k + 1].top - b.top).abs() < 0.5;
            let (drop_frac, wide_frac) = if same_next {
                ((e / 0.35).min(1.0), ((e - 0.35) / 0.65).clamp(0.0, 1.0))
            } else {
                (1.0, e)
            };
            let left = b.left + (n.left - b.left) * wide_frac;
            let right = b.right + (n.right - b.right) * wide_frac;
            let height = (b.bottom - b.top) + ((n.bottom - n.top) - (b.bottom - b.top)) * e;
            let top = cursor_y;
            out.push(Rect {
                left,
                top,
                right,
                bottom: top + height,
            });
            cursor_y += (height + line_gap) * drop_frac;
        } else {
            let dy = cursor_y - waiting_top.unwrap_or(b.top);
            out.push(Rect {
                top: b.top + dy,
                bottom: b.bottom + dy,
                ..b
            });
        }
    }
    out
}

/// Pause before chained rows start dropping down after a panel closes.
const CHAIN_DELAY_MS: f32 = 45.0;
const CHAIN_BASE_MS: f32 = 175.0;
const CHAIN_STEP_MS: f32 = 26.0;
const CHAIN_MAX_STEP_MS: f32 = 400.0;
const CHAIN_FOLD_STEP_MS: f32 = 20.0;
const CHAIN_FOLD_MAX_STEP_MS: f32 = 300.0;
const CHAIN_BOUNCE_MS: f32 = 280.0;
const CHAIN_BOUNCE_BASE: f32 = 16.0;
const CHAIN_BOUNCE_PER_ROW: f32 = 0.6;

/// How long chained row motion (plus bottom rebounce when closing) takes for `flipped` rows.
pub fn chain_ms(flipped: usize, closing: bool) -> f32 {
    if closing {
        let move_ms =
            CHAIN_BASE_MS + (flipped.max(1) as f32 * CHAIN_STEP_MS).min(CHAIN_MAX_STEP_MS);
        CHAIN_DELAY_MS + move_ms + CHAIN_BOUNCE_MS
    } else {
        CHAIN_BASE_MS + (flipped.max(1) as f32 * CHAIN_FOLD_STEP_MS).min(CHAIN_FOLD_MAX_STEP_MS)
    }
}

/// Returns `(part, bounce_logical_px)` at `elapsed` ms for `flipped` toggling rows.
pub fn chain_step(flipped: usize, elapsed: f32, closing: bool) -> (f32, f32) {
    if closing {
        let move_ms =
            CHAIN_BASE_MS + (flipped.max(1) as f32 * CHAIN_STEP_MS).min(CHAIN_MAX_STEP_MS);
        let moved = elapsed - CHAIN_DELAY_MS;
        if moved <= 0.0 {
            return (0.0, 0.0);
        }
        if moved < move_ms {
            let u = moved / move_ms;
            return (0.60 * u + 0.40 * u * u, 0.0);
        }
        let b = ((moved - move_ms) / CHAIN_BOUNCE_MS).clamp(0.0, 1.0);
        let amp = CHAIN_BOUNCE_BASE + (flipped.min(14) as f32) * CHAIN_BOUNCE_PER_ROW;
        let wave = (1.0 - b).powi(2) * (b * 2.0 * std::f32::consts::PI).sin();
        return (1.0, amp * wave);
    }
    let move_ms =
        CHAIN_BASE_MS + (flipped.max(1) as f32 * CHAIN_FOLD_STEP_MS).min(CHAIN_FOLD_MAX_STEP_MS);
    let u = (elapsed / move_ms).clamp(0.0, 1.0);
    (0.30 * u + 0.70 * smoothstep(u), 0.0)
}

/// Computes animated row rectangles from `before` to `now` (`part` in `0..=1`), chaining any
/// group that flips between tiles and full rows one by one down (or up) instead of zigzagging.
pub fn chain_rows(
    before: &[Rect],
    now: &[Rect],
    before_tiled: &[bool],
    now_tiled: &[bool],
    part: f32,
) -> Vec<Rect> {
    chain_rows_bounced(before, now, before_tiled, now_tiled, part, 0.0)
}

/// Like [`chain_rows`], adding a vertical bottom-rebounce offset (`bounce`, in pixels) distributed
/// down any unfolding span and carried by trailing rows below it without overlap.
pub fn chain_rows_bounced(
    before: &[Rect],
    now: &[Rect],
    before_tiled: &[bool],
    now_tiled: &[bool],
    part: f32,
    bounce: f32,
) -> Vec<Rect> {
    let n = before.len().min(now.len());
    let mut out: Vec<Rect> = Vec::with_capacity(n);
    let mut cur_line_floor: Option<f32> = None;
    let mut prev_was_flipped = false;
    let mut trail_bounce = 0.0;
    let mut i = 0;
    while i < n {
        let flipped = before_tiled.get(i).copied().unwrap_or(false)
            != now_tiled.get(i).copied().unwrap_or(false);
        if !flipped {
            let mut r = between(before[i], now[i], part);
            if trail_bounce != 0.0 {
                r.top += trail_bounce;
                r.bottom += trail_bounce;
            }
            let same_line = i > 0
                && !prev_was_flipped
                && (before[i].top - before[i - 1].top).abs() < 0.5
                && (now[i].top - now[i - 1].top).abs() < 0.5;
            if same_line {
                // Keep sibling tiles on the same horizontal line aligned instead of stacking them.
                let shift = out[i - 1].top - r.top;
                r.top += shift;
                r.bottom += shift;
            } else {
                let prev_line_floor = cur_line_floor;
                cur_line_floor = None;
                if let Some(min_top) = prev_line_floor {
                    let prev_gap = if i > 0 {
                        let b_gap = (before[i].top - before[i - 1].bottom).max(0.0);
                        let n_gap = (now[i].top - now[i - 1].bottom).max(0.0);
                        b_gap + (n_gap - b_gap) * part
                    } else {
                        0.0
                    };
                    let needed = min_top + prev_gap;
                    if r.top < needed {
                        let shift = needed - r.top;
                        r.top += shift;
                        r.bottom += shift;
                    }
                }
            }
            cur_line_floor = Some(cur_line_floor.map_or(r.bottom, |m| m.max(r.bottom)));
            prev_was_flipped = false;
            out.push(r);
            i += 1;
            continue;
        }
        let unfolding = before_tiled[i] && !now_tiled[i];
        let mut end = i + 1;
        while end < n
            && (before_tiled.get(end).copied().unwrap_or(false)
                != now_tiled.get(end).copied().unwrap_or(false))
            && (before_tiled[end] == before_tiled[i])
        {
            end += 1;
        }
        let base_top = if unfolding {
            between(before[i], now[i], part).top
        } else {
            between(now[i], before[i], 1.0 - part).top
        };
        let span = if unfolding {
            chain_unfold_span(&before[i..end], &now[i..end], base_top, part)
        } else {
            chain_unfold_span(&now[i..end], &before[i..end], base_top, 1.0 - part)
        };
        let span_len = span.len();
        for (k, mut r) in span.into_iter().enumerate() {
            if unfolding && bounce != 0.0 {
                let weight = (k + 1) as f32 / span_len.max(1) as f32;
                let dy = bounce * weight;
                r.top += dy;
                r.bottom += dy;
                if let Some(min_top) = cur_line_floor {
                    let prev_gap = if i + k > 0 {
                        (now[i + k].top - now[i + k - 1].bottom).max(0.0)
                    } else {
                        0.0
                    };
                    let needed = if bounce > 0.0 {
                        min_top + prev_gap
                    } else {
                        min_top
                    };
                    if r.top < needed {
                        let shift = needed - r.top;
                        r.top += shift;
                        r.bottom += shift;
                    }
                }
            }
            cur_line_floor = Some(cur_line_floor.map_or(r.bottom, |m| m.max(r.bottom)));
            out.push(r);
        }
        prev_was_flipped = true;
        if unfolding && bounce != 0.0 {
            trail_bounce = bounce;
        }
        i = end;
    }
    out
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

/// The lines of the buttons in `rects`: on a side bar, tiles that share one count as one item.
pub fn lines(rects: &[Rect], horizontal: bool) -> Vec<Rect> {
    let mut out: Vec<Rect> = Vec::with_capacity(rects.len());
    for &rect in rects {
        match out.last_mut() {
            Some(line) if !horizontal && line.top == rect.top => {
                line.left = line.left.min(rect.left);
                line.right = line.right.max(rect.right);
            }
            _ => out.push(rect),
        }
    }
    out
}

/// `rect` moved and resized by as much as `from` differs from `to`.
pub fn carried(rect: Rect, from: Rect, to: Rect) -> Rect {
    Rect {
        left: rect.left + to.left - from.left,
        top: rect.top + to.top - from.top,
        right: rect.right + to.right - from.right,
        bottom: rect.bottom + to.bottom - from.bottom,
    }
}

/// A moving group: its buttons, the rows of the bar laid out without them, and how much of their
/// room is closed.
pub type Moving = (Range<usize>, Vec<Rect>, f32);

/// Where the `rows` of a bar with every group open are while `groups` move. Rows may share a line,
/// so each goes towards its place in a real layout. The buttons of a moving group keep their size
/// and go with their header.
pub fn squeeze(rows: &[Rect], groups: &[Moving]) -> Vec<Rect> {
    let mut out: Vec<Rect> = Vec::with_capacity(rows.len());
    for (i, &row) in rows.iter().enumerate() {
        let header = groups
            .iter()
            .find(|(g, _, _)| g.contains(&i))
            .and_then(|(g, _, _)| g.start.checked_sub(1));
        if let Some(header) = header {
            let (from, to) = (rows[header], out[header]);
            out.push(Rect {
                left: row.left,
                top: row.top + to.bottom - from.bottom,
                right: row.right,
                bottom: row.bottom + to.bottom - from.bottom,
            });
            continue;
        }
        let mut moved = row;
        for (group, without, closed) in groups {
            let at = if i < group.start {
                i
            } else {
                i.saturating_sub(group.len())
            };
            if let Some(&target) = without.get(at) {
                moved = carried(moved, row, between(row, target, *closed));
            }
        }
        out.push(moved);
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
    ripple_spread(scene, buttons, buttons.len(), elapsed, scale);
}

/// `ripple_over` taking as long as it would over `count` buttons: lines of tiles are fewer than
/// their windows and would else all move at once.
pub fn ripple_spread(scene: &mut Scene, buttons: &[Rect], count: usize, elapsed: f32, scale: f32) {
    let second = wave_ms(count);
    let step = (second - BUTTON_MS) / buttons.len().saturating_sub(1).max(1) as f32;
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

        let frame = Frame {
            grow: by,
            face: background * (1.0 + FLASH * (1.0 - shown)),
            content,
            ..Frame::default()
        };
        let outline = effect::apply(scene, button, &frame, Color::rgb(1.0, 1.0, 1.0), scale);
        // Only one button can carry the hover light: the one nearest the top of its swell.
        if swell > 0.01 && lit.is_none_or(|(most, _)| swell > most) {
            lit = Some((swell, outline));
        }
    }
    if let Some((_, bounds)) = lit {
        effect::light(scene, bounds, scale);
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
    fn a_themed_face_goes_with_its_button() {
        let (mut s, buttons) = scene();
        let border = crate::theme::Border {
            width: 1.0,
            color: Color::rgb(0.0, 0.0, 0.0),
        };
        for fill in &mut s.fills {
            if let Some(round) = fill.round.as_mut() {
                round.face = Some(crate::theme::Face {
                    border: Some(border),
                    ..Default::default()
                });
            }
        }
        ripple_over(&mut s, &buttons[1..], 0.0, 1.0);
        let alpha = |at: usize| {
            let face = s.fills[at].round.and_then(|r| r.face);
            face.and_then(|f| f.border).map(|b| b.color.a)
        };
        assert_eq!(alpha(2), Some(0.0));
        assert_eq!(alpha(1), Some(1.0));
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
            let rest = rows[..5].to_vec();
            let groups = [(1..3, rest.clone(), closed[0]), (4..6, rest, closed[1])];
            squeeze(&rows, &groups).iter().map(|r| r.top).collect()
        };
        assert_eq!(tops([0.0, 0.0]), [0.0, 12.0, 24.0, 36.0, 48.0, 60.0, 72.0]);
        // The closing buttons stay under their header; what follows slides over them.
        assert_eq!(tops([1.0, 0.0]), [0.0, 12.0, 24.0, 12.0, 24.0, 36.0, 48.0]);
        assert_eq!(tops([0.5, 1.0])[3], 24.0);
        assert_eq!(tops([0.5, 1.0])[6], 36.0);
    }

    #[test]
    fn rows_that_share_a_line_stay_on_it_while_a_group_moves() {
        let tile = |x: f32| Rect {
            left: x,
            top: 24.0,
            right: x + 30.0,
            bottom: 50.0,
        };
        // A header and its row, then two tiles and a plain row.
        let rows = [
            rect(0.0, 11.0),
            rect(12.0, 23.0),
            tile(0.0),
            tile(31.0),
            rect(51.0, 62.0),
        ];
        let without = vec![rows[0], rect(12.0, 38.0), rows[3], rows[4]];
        assert_eq!(squeeze(&rows, &[(1..2, without.clone(), 0.0)]), rows);
        let closed = squeeze(&rows, &[(1..2, without.clone(), 1.0)]);
        assert_eq!(closed[2..], without[1..]);
    }

    #[test]
    fn a_line_of_tiles_is_one_item_on_a_side_bar() {
        let at = |left: f32, top: f32| Rect {
            left,
            top,
            right: left + 30.0,
            bottom: top + 26.0,
        };
        let rects = [at(0.0, 0.0), at(31.0, 0.0), at(62.0, 0.0), at(0.0, 27.0)];
        let found = lines(&rects, false);
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].left, found[0].right), (0.0, 92.0));
        assert_eq!(lines(&rects, true), rects);
    }

    #[test]
    fn few_lines_of_many_windows_come_one_after_another() {
        let (mut s, buttons) = scene();
        ripple_spread(&mut s, &buttons, 11, 500.0, 1.0);
        assert!(s.fills[1].color.a > 0.0);
        assert_eq!(s.fills[2].color.a, 0.0);
    }

    #[test]
    fn a_panel_is_cut_into_equal_strips() {
        let strips = slices(rect(10.0, 100.0), 22.0);
        assert_eq!(strips.len(), 4);
        assert_eq!((strips[0].top, strips[3].bottom), (10.0, 100.0));
        assert_eq!(strips[0].bottom, strips[1].top);
        assert_eq!(slices(rect(0.0, 5.0), 22.0).len(), 1);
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

    #[test]
    fn chained_unfold_progresses_top_to_bottom_without_overlapping() {
        let tile = |col: usize, row: usize| Rect {
            left: 10.0 + col as f32 * 34.0,
            top: 100.0 + row as f32 * 28.0,
            right: 42.0 + col as f32 * 34.0,
            bottom: 126.0 + row as f32 * 28.0,
        };
        let mut tiles = Vec::new();
        for idx in 0..8 {
            tiles.push(tile(idx % 4, idx / 4));
        }
        let after_tile = Rect {
            left: 10.0,
            top: 156.0,
            right: 190.0,
            bottom: 182.0,
        };
        tiles.push(after_tile);

        let rows: Vec<Rect> = (0..9)
            .map(|idx| Rect {
                left: 10.0,
                top: 100.0 + idx as f32 * 28.0,
                right: 190.0,
                bottom: 126.0 + idx as f32 * 28.0,
            })
            .collect();
        let before_tiled = [true, true, true, true, true, true, true, true, false];
        let now_tiled = [false; 9];

        assert_eq!(
            chain_rows(&tiles, &rows, &before_tiled, &now_tiled, 0.0),
            tiles
        );
        assert_eq!(
            chain_rows(&tiles, &rows, &before_tiled, &now_tiled, 1.0),
            rows
        );
        // Check intermediate steps never overlap any two unfolded rows or the trailing row.
        for step in 1..20 {
            let t = step as f32 / 20.0;
            let mid = chain_rows(&tiles, &rows, &before_tiled, &now_tiled, t);
            assert_eq!(mid.len(), rows.len());
            for k in 0..8 {
                if mid[k].right > tiles[k].right + 1.0 && k + 1 < 8 {
                    assert!(
                        mid[k].bottom <= mid[k + 1].top + 0.1,
                        "step {t} row {k} overlapped next: {:?} vs {:?}",
                        mid[k],
                        mid[k + 1]
                    );
                }
                assert!(
                    mid[k].bottom <= mid[8].top + 0.1,
                    "step {t} row {k} overlapped trailing: {:?} vs {:?}",
                    mid[k],
                    mid[8]
                );
            }
            // Reverse direction matches folding back to tiles.
            let fold = chain_rows(&rows, &tiles, &now_tiled, &before_tiled, 1.0 - t);
            for (a, b) in fold.iter().zip(&mid) {
                assert!((a.left - b.left).abs() < 1e-3);
                assert!((a.top - b.top).abs() < 1e-3);
                assert!((a.right - b.right).abs() < 1e-3);
                assert!((a.bottom - b.bottom).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn chain_step_waits_before_moving_and_rebounces_at_the_bottom() {
        assert_eq!(chain_step(14, 0.0, true), (0.0, 0.0));
        assert_eq!(chain_step(14, 40.0, true), (0.0, 0.0));

        let total = chain_ms(14, true);
        let move_only = total - CHAIN_BOUNCE_MS;
        assert!(move_only > 500.0);

        let (mid_part, mid_bounce) = chain_step(14, move_only * 0.5, true);
        assert!(mid_part > 0.0 && mid_part < 1.0);
        assert_eq!(mid_bounce, 0.0);

        let (dip_part, dip_bounce) = chain_step(14, move_only + CHAIN_BOUNCE_MS * 0.18, true);
        assert_eq!(dip_part, 1.0);
        assert!(dip_bounce > 8.0);

        let (rebound_part, rebound_bounce) =
            chain_step(14, move_only + CHAIN_BOUNCE_MS * 0.68, true);
        assert_eq!(rebound_part, 1.0);
        assert!(rebound_bounce < 0.0 && rebound_bounce > -4.0);

        assert_eq!(chain_step(14, total, true), (1.0, 0.0));

        let tiles: Vec<Rect> = (0..4)
            .map(|idx| Rect {
                left: 10.0 + idx as f32 * 34.0,
                top: 100.0,
                right: 42.0 + idx as f32 * 34.0,
                bottom: 126.0,
            })
            .collect();
        let mut rows: Vec<Rect> = (0..5)
            .map(|idx| Rect {
                left: 10.0,
                top: 100.0 + idx as f32 * 28.0,
                right: 190.0,
                bottom: 126.0 + idx as f32 * 28.0,
            })
            .collect();
        let mut before = tiles.clone();
        before.push(rows[4]);
        let before_tiled = [true, true, true, true, false];
        let now_tiled = [false; 5];

        let dipped = chain_rows_bounced(&before, &rows, &before_tiled, &now_tiled, 1.0, dip_bounce);
        assert!(dipped[3].top > rows[3].top);
        assert!(dipped[4].top > rows[4].top);
        assert!(dipped[3].bottom <= dipped[4].top + 0.1);

        let rebounded = chain_rows_bounced(
            &before,
            &rows,
            &before_tiled,
            &now_tiled,
            1.0,
            rebound_bounce,
        );
        for k in 0..4 {
            assert!(rebounded[k].bottom <= rebounded[k + 1].top + 0.1);
        }
        rows.truncate(5);
        assert_eq!(
            chain_rows_bounced(&before, &rows, &before_tiled, &now_tiled, 1.0, 0.0),
            rows
        );
    }

    #[test]
    fn non_flipped_tiled_rows_stay_on_horizontal_lines() {
        let tile = |col: usize, row: usize| Rect {
            left: 10.0 + col as f32 * 34.0,
            top: 100.0 + row as f32 * 28.0,
            right: 42.0 + col as f32 * 34.0,
            bottom: 126.0 + row as f32 * 28.0,
        };
        let before = vec![
            tile(0, 0),
            tile(1, 0),
            tile(2, 0),
            tile(0, 1),
            tile(1, 1),
            Rect {
                left: 10.0,
                top: 156.0,
                right: 190.0,
                bottom: 182.0,
            },
            Rect {
                left: 10.0,
                top: 184.0,
                right: 190.0,
                bottom: 210.0,
            },
        ];
        let now = vec![
            tile(0, 0),
            tile(1, 0),
            tile(2, 0),
            tile(0, 1),
            tile(1, 1),
            tile(0, 2),
            tile(1, 2),
        ];
        let before_tiled = [true, true, true, true, true, false, false];
        let now_tiled = [true; 7];
        for p in [0.0, 0.25, 0.5, 1.0] {
            let mid = chain_rows(&before, &now, &before_tiled, &now_tiled, p);
            assert_eq!(mid[0].top, mid[1].top);
            assert_eq!(mid[1].top, mid[2].top);
            assert_eq!(mid[3].top, mid[4].top);
        }
    }
}
