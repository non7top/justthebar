//! Springs that move buttons out of the way of a dragged one.
use crate::scene::{ButtonView, Rect};
use crate::Edge;

const DRAG_OMEGA: f32 = 24.0;
const DRAG_ZETA: f32 = 0.32;
const MAX_SUB_DT: f32 = 1.0 / 240.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Spring {
    value: f32,
    velocity: f32,
}

impl Spring {
    const fn new(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
        }
    }

    fn step(&mut self, target: f32, omega: f32, zeta: f32, dt: f32) {
        let acc = omega * omega * (target - self.value) - 2.0 * zeta * omega * self.velocity;
        self.velocity += acc * dt;
        self.value += self.velocity * dt;
    }

    fn settled(&self, target: f32, pos_eps: f32, vel_eps: f32) -> bool {
        (self.value - target).abs() <= pos_eps && self.velocity.abs() <= vel_eps
    }
}

#[derive(Debug, Clone, Copy)]
struct DragSlot {
    target: f32,
    shift: Spring,
}

/// Manages the picked-up button/group offset and wobble-rebounce push-aside springs for other items.
#[derive(Debug, Default)]
pub struct DragSprings {
    slots: Vec<DragSlot>,
}

/// Contiguous slice of buttons moving together when `from` is dragged (`[from..from+1]` for a
/// plain window or child, or `[from..end]` for a group header and its children).
pub fn drag_block_range(views: &[ButtonView], from: usize) -> std::ops::Range<usize> {
    let Some(start_view) = views.get(from) else {
        return from..from;
    };
    if !start_view.header {
        return from..from + 1;
    }
    let end = views[from + 1..]
        .iter()
        .position(|v| !v.child)
        .map_or(views.len(), |offset| from + 1 + offset);
    from..end
}

/// Span in pixels along the bar axis occupied by `block`, including trailing gap to the next item.
pub fn drag_block_span(rows: &[Rect], block: &std::ops::Range<usize>, edge: Edge) -> f32 {
    if block.is_empty() || rows.is_empty() {
        return 0.0;
    }
    let pos = |r: Rect| if edge.is_horizontal() { r.left } else { r.top };
    let extent = |r: Rect| {
        if edge.is_horizontal() {
            r.right - r.left
        } else {
            r.bottom - r.top
        }
    };
    let start_pos = pos(rows[block.start]);
    if block.end < rows.len() {
        pos(rows[block.end]) - start_pos
    } else if block.start > 0 {
        let last = block.end - 1;
        let step = pos(rows[last]) - pos(rows[last - 1]);
        (pos(rows[last]) - start_pos) + step
    } else {
        extent(rows[block.start])
    }
}

/// Group-aligned range `[group_start..group_end]` containing `idx` (`idx..idx+1` for non-grouped).
pub fn unit_range(views: &[ButtonView], idx: usize) -> std::ops::Range<usize> {
    let Some(view) = views.get(idx) else {
        return idx..idx;
    };
    if view.header {
        return drag_block_range(views, idx);
    }
    if view.child {
        let start = views[..idx].iter().rposition(|v| v.header).unwrap_or(idx);
        return drag_block_range(views, start);
    }
    idx..idx + 1
}

impl DragSprings {
    /// Updates target shifts while `block` (`from..end`) is dragged toward `target` (unless linking).
    pub fn sync(
        &mut self,
        views: &[ButtonView],
        rows: &[Rect],
        edge: Edge,
        from: Option<usize>,
        target: Option<usize>,
        link_drag: bool,
    ) {
        if self.slots.len() != rows.len() {
            self.slots.resize(
                rows.len(),
                DragSlot {
                    target: 0.0,
                    shift: Spring::new(0.0),
                },
            );
        }
        let (block, span, child_drag) = match from {
            Some(from) => (
                drag_block_range(views, from),
                drag_block_span(rows, &drag_block_range(views, from), edge),
                views.get(from).is_some_and(|v| v.child),
            ),
            None => (0..0, 0.0, false),
        };
        // Sliding along the bar means nothing inside a grid of tiles.
        let from = from.filter(|&at| {
            edge.is_horizontal()
                || rows
                    .iter()
                    .filter(|r| Some(r.top) == rows.get(at).map(|a| a.top))
                    .count()
                    < 2
        });
        let target_unit = target.map(|to| unit_range(views, to));
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let next_target = match (from, &target_unit, link_drag) {
                (Some(from), Some(to_unit), false) if !block.contains(&i) => {
                    if child_drag {
                        let group = unit_range(views, from);
                        let to = target.unwrap_or(from);
                        if group.contains(&i) && group.contains(&to) && !views[i].header {
                            if to < from && i >= to && i < from {
                                span
                            } else if to > from && i > from && i <= to {
                                -span
                            } else {
                                0.0
                            }
                        } else {
                            0.0
                        }
                    } else if to_unit.start < block.start && i >= to_unit.start && i < block.start {
                        span
                    } else if to_unit.end > block.end && i >= block.end && i < to_unit.end {
                        -span
                    } else {
                        0.0
                    }
                }
                _ => 0.0,
            };
            if (next_target - slot.target).abs() > 1.0 {
                slot.target = next_target;
            }
        }
    }

    pub fn reset(&mut self) {
        self.slots.clear();
    }

    pub fn needs_tick(&self) -> bool {
        self.slots
            .iter()
            .any(|s| !s.shift.settled(s.target, 0.25, 0.5))
    }

    pub fn step(&mut self, dt_secs: f32) -> bool {
        let mut remaining = dt_secs.clamp(0.0, 0.25);
        while remaining > 0.0 {
            let dt = remaining.min(MAX_SUB_DT);
            remaining -= dt;
            for slot in &mut self.slots {
                slot.shift.step(slot.target, DRAG_OMEGA, DRAG_ZETA, dt);
            }
        }
        self.needs_tick()
    }

    pub fn shift_for(&self, index: usize) -> f32 {
        self.slots.get(index).map_or(0.0, |s| s.shift.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::ActivityState;
    use crate::scene::Drag;

    fn button(top: f32) -> Rect {
        Rect {
            left: 4.0,
            top,
            right: 196.0,
            bottom: top + 30.0,
        }
    }

    fn view(active: bool, flashing: bool, title_changed: bool) -> ButtonView {
        ButtonView {
            title: "w".into(),
            active,
            hovered: false,
            minimized: false,
            flashing,
            title_changed,
            status_changed: false,
            activity: ActivityState::default(),
            child: false,
            header: false,
            idle: false,
            closable: true,
            close_slide: 0.0,
            close_hot: false,
            drag: Drag::None,
            offset_x: 0.0,
            offset_y: 0.0,
            lifted: false,
            start: None,
            icon: None,
        }
    }

    #[test]
    fn drag_springs_push_intervening_items_aside_with_overshoot_wobble() {
        let mut springs = DragSprings::default();
        let views = vec![
            view(false, false, false),
            view(false, false, false),
            view(false, false, false),
            view(false, false, false),
        ];
        let rows = [button(10.0), button(42.0), button(74.0), button(106.0)];
        springs.sync(&views, &rows, Edge::Right, Some(3), Some(1), false);
        assert!(springs.needs_tick());

        let mut peak = 0.0_f32;
        for _ in 0..60 {
            springs.step(1.0 / 60.0);
            peak = peak.max(springs.shift_for(1));
        }
        assert!(
            peak > 34.0,
            "expected push-aside overshoot beyond 32px, got {peak}"
        );
        for _ in 0..60 {
            springs.step(1.0 / 60.0);
        }
        assert!((springs.shift_for(1) - 32.0).abs() < 0.5);
        assert_eq!(springs.shift_for(0), 0.0);
    }

    #[test]
    fn dragging_group_header_shifts_other_items_by_entire_group_span() {
        let mut header = view(false, false, false);
        header.header = true;
        let mut child = view(false, false, false);
        child.child = true;
        let plain = view(false, false, false);
        // 0: header (32px), 1: child (32px), 2: plain -> dragging header onto plain shifts plain by -64px.
        let views = vec![header, child, plain];
        let rows = [button(10.0), button(42.0), button(74.0)];
        let mut springs = DragSprings::default();
        springs.sync(&views, &rows, Edge::Right, Some(0), Some(2), false);
        for _ in 0..120 {
            springs.step(1.0 / 60.0);
        }
        assert!((springs.shift_for(2) + 64.0).abs() < 0.5);
    }
}
