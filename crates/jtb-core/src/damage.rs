//! Which part of a frame differs from the one drawn before, so only that is drawn again.

use crate::scene::{IconDraw, Label, Rect, Scene};

/// Room around what changed for antialiasing and the shadow of text.
const MARGIN: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Damage {
    None,
    /// Whole pixels.
    Area(Rect),
    All,
}

impl Damage {
    pub fn join(self, other: Damage) -> Damage {
        match (self, other) {
            (Damage::All, _) | (_, Damage::All) => Damage::All,
            (Damage::None, d) | (d, Damage::None) => d,
            (Damage::Area(a), Damage::Area(b)) => Damage::Area(Rect {
                left: a.left.min(b.left),
                top: a.top.min(b.top),
                right: a.right.max(b.right),
                bottom: a.bottom.max(b.bottom),
            }),
        }
    }

    fn around(rect: Rect) -> Damage {
        Damage::Area(Rect {
            left: (rect.left - MARGIN).floor(),
            top: (rect.top - MARGIN).floor(),
            right: (rect.right + MARGIN).ceil(),
            bottom: (rect.bottom + MARGIN).ceil(),
        })
    }

    /// Whether drawing `rect` can change a pixel that is being redrawn.
    pub fn reaches(self, rect: Rect) -> bool {
        match self {
            Damage::None => false,
            Damage::All => true,
            Damage::Area(a) => {
                rect.left - MARGIN < a.right
                    && rect.right + MARGIN > a.left
                    && rect.top - MARGIN < a.bottom
                    && rect.bottom + MARGIN > a.top
            }
        }
    }
}

/// The places of the items that are in only one of the two lists.
fn changed<T>(
    old: &[T],
    new: &[T],
    same: impl Fn(&T, &T) -> bool,
    rect: impl Fn(&T) -> Rect,
) -> Damage {
    let mut used = vec![false; old.len()];
    let mut damage = Damage::None;
    for (at, item) in new.iter().enumerate() {
        // Mostly nothing moved in the list, so its own place is tried first.
        let found = std::iter::once(at)
            .chain(0..old.len())
            .find(|&i| i < old.len() && !used[i] && same(&old[i], item));
        match found {
            Some(i) => used[i] = true,
            None => damage = damage.join(Damage::around(rect(item))),
        }
    }
    for (item, used) in old.iter().zip(used) {
        if !used {
            damage = damage.join(Damage::around(rect(item)));
        }
    }
    damage
}

fn same_icon(a: &IconDraw, b: &IconDraw) -> bool {
    a.rect == b.rect && a.opacity == b.opacity && a.icon.id == b.icon.id
}

fn same_label(a: &Label, b: &Label) -> bool {
    // Which button it names does not show.
    a.rect == b.rect
        && a.text == b.text
        && a.color == b.color
        && a.align == b.align
        && a.font_scale == b.font_scale
        && a.scroll_x == b.scroll_x
        && a.marquee == b.marquee
        && a.opacity == b.opacity
}

/// What differs between the frames `old` and `new`.
pub fn between(old: &Scene, new: &Scene) -> Damage {
    let everything = old.background != new.background
        || old.font_px != new.font_px
        || old.edge_line != new.edge_line
        || old.bevel != new.bevel
        || old.panels != new.panels
        || old.panes != new.panes;
    if everything {
        return Damage::All;
    }
    // `after` moves when a fill is added elsewhere, which does not show.
    let light = |s: &Scene| s.hot.map(|h| (h.bounds, h.radius, h.at, h.tint, h.line));
    let mut damage = Damage::None;
    if light(old) != light(new) {
        for hot in [old.hot, new.hot].into_iter().flatten() {
            damage = damage.join(Damage::around(hot.bounds));
        }
    }
    damage
        .join(changed(&old.fills, &new.fills, |a, b| a == b, |f| f.rect))
        .join(changed(
            &old.strokes,
            &new.strokes,
            |a, b| a == b,
            |s| s.rect,
        ))
        .join(changed(&old.shades, &new.shades, |a, b| a == b, |f| f.rect))
        .join(changed(&old.icons, &new.icons, same_icon, |i| i.rect))
        .join(changed(&old.labels, &new.labels, same_label, |l| l.rect))
}

/// Remembers what the buffers of a window hold.
#[derive(Default)]
pub struct Tracker {
    buffers: usize,
    last: Option<Scene>,
    /// What each of the frames before the last one changed, newest first.
    earlier: Vec<Damage>,
}

impl Tracker {
    /// For a window that draws to `buffers` buffers in turn, each keeping what was drawn on it.
    pub fn new(buffers: usize) -> Tracker {
        Tracker {
            buffers,
            ..Tracker::default()
        }
    }

    /// Forgets the buffers: they were replaced, or drawing on one failed.
    pub fn reset(&mut self) {
        self.last = None;
        self.earlier.clear();
    }

    /// What has to be drawn for the next buffer to show `scene`. [`Damage::None`] means that
    /// nothing is to be drawn or presented.
    pub fn next(&mut self, scene: &Scene) -> Damage {
        let now = self
            .last
            .as_ref()
            .map_or(Damage::All, |last| between(last, scene));
        if now == Damage::None {
            return now;
        }
        if self.last.is_none() {
            // The other buffers have never been drawn on.
            self.earlier = vec![Damage::All; self.buffers.saturating_sub(1)];
        }
        // The next buffer is as many frames behind as there are buffers.
        let redraw = self.earlier.iter().fold(now, |sum, d| sum.join(*d));
        if !self.earlier.is_empty() {
            self.earlier.pop();
            self.earlier.insert(0, now);
        }
        self.last = Some(scene.clone());
        redraw
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Color, Fill};

    fn rect(top: f32) -> Rect {
        Rect {
            left: 10.0,
            top,
            right: 100.0,
            bottom: top + 20.0,
        }
    }

    fn scene(alphas: &[f32]) -> Scene {
        let black = Color::rgb(0.0, 0.0, 0.0);
        let fills = alphas.iter().enumerate().map(|(i, &a)| Fill {
            rect: rect(100.0 * i as f32),
            color: Color { a, ..black },
            round: None,
        });
        Scene {
            background: black,
            font_px: 14.0,
            fills: fills.collect(),
            strokes: Vec::new(),
            icons: Vec::new(),
            shades: Vec::new(),
            labels: Vec::new(),
            hot: None,
            edge_line: None,
            bevel: None,
            panels: Vec::new(),
            panes: Vec::new(),
        }
    }

    fn area(top: f32, bottom: f32) -> Damage {
        Damage::Area(Rect {
            left: 6.0,
            top,
            right: 104.0,
            bottom,
        })
    }

    #[test]
    fn only_what_differs_is_damaged() {
        let old = scene(&[0.1, 0.1, 0.1]);
        assert_eq!(between(&old, &old), Damage::None);
        assert_eq!(between(&old, &scene(&[0.1, 0.5, 0.1])), area(96.0, 124.0));
        assert_eq!(between(&old, &scene(&[0.1, 0.1])), area(196.0, 224.0));
        let mut grown = old.clone();
        grown.background.a = 0.5;
        assert_eq!(between(&old, &grown), Damage::All);
    }

    #[test]
    fn an_unchanged_frame_is_not_drawn() {
        let mut tracker = Tracker::new(1);
        assert_eq!(tracker.next(&scene(&[0.1])), Damage::All);
        assert_eq!(tracker.next(&scene(&[0.1])), Damage::None);
        tracker.reset();
        assert_eq!(tracker.next(&scene(&[0.1])), Damage::All);
    }

    #[test]
    fn a_second_buffer_also_gets_the_change_before() {
        let mut tracker = Tracker::new(2);
        assert_eq!(tracker.next(&scene(&[0.1, 0.1, 0.1])), Damage::All);
        // The other buffer is still empty.
        assert_eq!(tracker.next(&scene(&[0.5, 0.1, 0.1])), Damage::All);
        assert_eq!(
            tracker.next(&scene(&[0.5, 0.5, 0.1])),
            area(0.0 - 4.0, 124.0)
        );
        assert_eq!(tracker.next(&scene(&[0.5, 0.5, 0.5])), area(96.0, 224.0));
    }

    #[test]
    fn what_is_away_from_the_area_is_not_reached() {
        assert!(area(96.0, 124.0).reaches(rect(100.0)));
        assert!(!area(96.0, 124.0).reaches(rect(200.0)));
        assert!(Damage::All.reaches(rect(200.0)));
        assert!(!Damage::None.reaches(rect(200.0)));
    }
}
