use crate::scene::{ButtonView, Rect};
use crate::Edge;

/// Extra transparent margin (in DIPs at 100% scale) on the bar's inner edge for 3D bulges.
pub const INNER_OVERHANG_DP: f32 = 54.0;
/// Fraction of `overhang` used for the maximum inner-edge bulge; the rest leaves room for shadow.
pub const BULGE_OVERHANG_FRACTION: f32 = 0.85;
/// Maximum simultaneous lenses (hovered, wobbling, or protruding buttons).
pub const MAX_LENSES: usize = 8;

const HOVER_ZOOM_OMEGA: f32 = 22.0;
const HOVER_ZOOM_ZETA: f32 = 0.36;
const WOBBLE_ZOOM_OMEGA: f32 = 22.0;
const WOBBLE_ZOOM_ZETA: f32 = 0.19;
const PROTRUDE_OMEGA: f32 = 20.0;
const PROTRUDE_ZETA: f32 = 0.30;
const POS_OMEGA: f32 = 20.0;
const POS_ZETA: f32 = 0.48;
const SWAY_OMEGA: f32 = 24.0;
const SWAY_ZETA: f32 = 0.20;
const DRAG_OMEGA: f32 = 24.0;
const DRAG_ZETA: f32 = 0.32;
const MAX_SUB_DT: f32 = 1.0 / 240.0;
/// Interval between gentle still-water ripples while an orange alert stays active.
pub const RIPPLE_INTERVAL_SECS: f32 = 15.0;
/// Duration of one expanding stone-in-water ripple wave.
pub const RIPPLE_DURATION_SECS: f32 = 2.2;

pub fn overhang_px(scale: f32) -> i32 {
    (INNER_OVERHANG_DP * scale.max(0.5)).round() as i32
}

/// Snapshot of one active spherical/rubber lens sent to the renderer, in bar-local physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LensParams {
    pub zoom: f32,
    pub center_x: f32,
    pub center_y: f32,
    pub radius_x: f32,
    pub radius_y: f32,
    pub sway_x: f32,
    pub sway_y: f32,
    pub protrude: f32,
    pub ripple: f32,
}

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

/// Target button footprint and pointer position in bar-local pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LensTarget {
    pub center_x: f32,
    pub center_y: f32,
    pub radius_x: f32,
    pub radius_y: f32,
}

impl LensTarget {
    pub fn from_button(rect: Rect, pointer_x: f32, pointer_y: f32, scale: f32) -> Self {
        let btn_cx = (rect.left + rect.right) * 0.5;
        let btn_cy = (rect.top + rect.bottom) * 0.5;
        let w = (rect.right - rect.left).max(1.0);
        let h = (rect.bottom - rect.top).max(1.0);
        Self {
            center_x: btn_cx + (pointer_x - btn_cx) * 0.35,
            center_y: btn_cy + (pointer_y - btn_cy) * 0.35,
            radius_x: (w * 0.72).max(56.0 * scale),
            radius_y: (h * 1.50).max(56.0 * scale),
        }
    }

    pub fn centered(rect: Rect, scale: f32) -> Self {
        let cx = (rect.left + rect.right) * 0.5;
        let cy = (rect.top + rect.bottom) * 0.5;
        Self::from_button(rect, cx, cy, scale)
    }
}

#[derive(Debug, Clone)]
struct ButtonLens {
    button: usize,
    hovered: bool,
    target: LensTarget,
    zoom: Spring,
    x: Spring,
    y: Spring,
    rx: Spring,
    ry: Spring,
    sway_x: Spring,
    sway_y: Spring,
    protrude: Spring,
    flashing: bool,
    ripple_cooldown: f32,
    ripple_phase: f32,
}

impl ButtonLens {
    fn new(button: usize, target: LensTarget, hovered: bool) -> Self {
        Self {
            button,
            hovered,
            target,
            zoom: Spring {
                value: 0.0,
                velocity: if hovered { 8.0 } else { 0.0 },
            },
            x: Spring::new(target.center_x),
            y: Spring::new(target.center_y),
            rx: Spring::new(target.radius_x),
            ry: Spring::new(target.radius_y),
            sway_x: Spring::new(0.0),
            sway_y: Spring::new(0.0),
            protrude: Spring::new(0.0),
            flashing: false,
            ripple_cooldown: 0.0,
            ripple_phase: 0.0,
        }
    }

    fn needs_tick(&self) -> bool {
        let base = if self.hovered {
            !self.zoom.settled(1.0, 0.001, 0.01)
                || !self.x.settled(self.target.center_x, 0.2, 0.5)
                || !self.y.settled(self.target.center_y, 0.2, 0.5)
                || !self.rx.settled(self.target.radius_x, 0.2, 0.5)
                || !self.ry.settled(self.target.radius_y, 0.2, 0.5)
                || !self.sway_x.settled(0.0, 0.1, 0.5)
                || !self.sway_y.settled(0.0, 0.1, 0.5)
        } else {
            !self.zoom.settled(0.0, 0.002, 0.02)
                || !self.sway_x.settled(0.0, 0.15, 0.5)
                || !self.sway_y.settled(0.0, 0.15, 0.5)
        };
        base || !self.protrude.settled(0.0, 0.002, 0.02) || self.ripple_phase > 0.0
    }

    fn energy(&self) -> f32 {
        self.zoom.value.abs()
            + self.zoom.velocity.abs() * 0.05
            + self.protrude.value.abs() * 1.5
            + self.protrude.velocity.abs() * 0.06
            + (self.sway_x.value.abs() + self.sway_y.value.abs()) * 0.05
    }

    fn advance_ripple(&mut self, dt: f32) {
        if self.ripple_phase > 0.0 {
            self.ripple_phase += dt / RIPPLE_DURATION_SECS;
            if self.ripple_phase >= 1.0 {
                self.ripple_phase = 0.0;
            }
        } else if self.flashing {
            self.ripple_cooldown -= dt;
            if self.ripple_cooldown <= 0.0 {
                self.ripple_cooldown = RIPPLE_INTERVAL_SECS;
                self.ripple_phase = 0.001;
            }
        }
    }

    fn step_sub(&mut self, dt: f32, max_sway: f32) {
        if self.hovered {
            self.zoom.step(1.0, HOVER_ZOOM_OMEGA, HOVER_ZOOM_ZETA, dt);
        } else {
            self.zoom.step(0.0, WOBBLE_ZOOM_OMEGA, WOBBLE_ZOOM_ZETA, dt);
        }
        self.zoom.value = self.zoom.value.clamp(-0.40, 1.45);
        self.protrude.step(0.0, PROTRUDE_OMEGA, PROTRUDE_ZETA, dt);
        self.protrude.value = self.protrude.value.clamp(-0.55, 1.60);
        self.x.step(self.target.center_x, POS_OMEGA, POS_ZETA, dt);
        self.y.step(self.target.center_y, POS_OMEGA, POS_ZETA, dt);
        self.rx.step(self.target.radius_x, POS_OMEGA, POS_ZETA, dt);
        self.ry.step(self.target.radius_y, POS_OMEGA, POS_ZETA, dt);
        self.sway_x.step(0.0, SWAY_OMEGA, SWAY_ZETA, dt);
        self.sway_y.step(0.0, SWAY_OMEGA, SWAY_ZETA, dt);
        self.sway_x.value = self.sway_x.value.clamp(-max_sway, max_sway);
        self.sway_y.value = self.sway_y.value.clamp(-max_sway, max_sway);
        self.advance_ripple(dt);
    }

    fn snapshot(&self) -> LensParams {
        LensParams {
            zoom: self.zoom.value,
            center_x: self.x.value,
            center_y: self.y.value,
            radius_x: self.rx.value.max(1.0),
            radius_y: self.ry.value.max(1.0),
            sway_x: self.sway_x.value,
            sway_y: self.sway_y.value,
            protrude: self.protrude.value,
            ripple: self.ripple_phase,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SeenState {
    active: bool,
    flashing: bool,
    title_changed: bool,
    status_changed: bool,
}

impl SeenState {
    fn from_view(view: &ButtonView) -> Self {
        Self {
            active: view.active,
            flashing: view.flashing,
            title_changed: view.title_changed,
            status_changed: view.status_changed,
        }
    }
}

/// Tracks hovered spherical zoom, passed-by wobbles, and cartoon rubber protrusions on state changes.
#[derive(Debug, Default)]
pub struct SphericalLens {
    items: Vec<ButtonLens>,
    hovered: Option<usize>,
    last_pointer: Option<(f32, f32)>,
    scale: f32,
    seen: Vec<SeenState>,
    initialized: bool,
}

impl SphericalLens {
    fn ensure_item(&mut self, idx: usize, target: LensTarget, hovered: bool) -> &mut ButtonLens {
        if let Some(pos) = self.items.iter().position(|item| item.button == idx) {
            return &mut self.items[pos];
        }
        if self.items.len() >= MAX_LENSES {
            let victim = self
                .items
                .iter()
                .enumerate()
                .filter(|(_, it)| !it.hovered && !it.flashing)
                .min_by(|(_, a), (_, b)| a.energy().total_cmp(&b.energy()))
                .or_else(|| {
                    self.items
                        .iter()
                        .enumerate()
                        .filter(|(_, it)| !it.hovered)
                        .min_by(|(_, a), (_, b)| a.energy().total_cmp(&b.energy()))
                })
                .map(|(i, _)| i);
            if let Some(evict_idx) = victim {
                self.items.swap_remove(evict_idx);
            } else {
                self.items.remove(0);
            }
        }
        self.items.push(ButtonLens::new(idx, target, hovered));
        self.items.last_mut().expect("pushed above")
    }

    /// Detects button state transitions (active blue highlight, orange flash/title stripe, green
    /// status stripe), fires a cartoon rubber protrusion once, and arms the 15s ripple cycle while flashing.
    pub fn sync_states(&mut self, views: &[ButtonView], rects: &[Rect], scale: f32) {
        self.scale = scale.max(0.5);
        for item in &mut self.items {
            if item.button >= views.len() {
                item.flashing = false;
                item.ripple_cooldown = 0.0;
            }
        }
        let next: Vec<SeenState> = views.iter().map(SeenState::from_view).collect();
        if !self.initialized {
            for (i, ((view, rect), cur)) in views.iter().zip(rects).zip(&next).enumerate() {
                if view.start.is_none() && !view.header && cur.flashing {
                    let target = LensTarget::centered(*rect, self.scale);
                    let item = self.ensure_item(i, target, self.hovered == Some(i));
                    item.flashing = true;
                    item.ripple_cooldown = RIPPLE_INTERVAL_SECS;
                    item.ripple_phase = 0.0;
                }
            }
            self.seen = next;
            self.initialized = true;
            return;
        }
        for (i, ((view, rect), cur)) in views.iter().zip(rects).zip(&next).enumerate() {
            if view.start.is_some() || view.header {
                if let Some(item) = self.items.iter_mut().find(|it| it.button == i) {
                    item.flashing = false;
                    item.ripple_cooldown = 0.0;
                }
                continue;
            }
            let prev = self.seen.get(i).copied();
            let strength = match prev {
                Some(p) => {
                    let mut s = 0.0_f32;
                    if !p.flashing && cur.flashing {
                        s = s.max(1.30);
                    }
                    if !p.title_changed && cur.title_changed {
                        s = s.max(1.20);
                    }
                    if !p.status_changed && cur.status_changed {
                        s = s.max(1.20);
                    }
                    if !p.active && cur.active {
                        s = s.max(1.05);
                    }
                    s
                }
                None => {
                    if cur.flashing {
                        1.30
                    } else if cur.active || cur.title_changed || cur.status_changed {
                        1.05
                    } else {
                        0.0
                    }
                }
            };
            let target = LensTarget::centered(*rect, self.scale);
            if cur.flashing {
                let item = self.ensure_item(i, target, self.hovered == Some(i));
                if !item.hovered {
                    item.target = target;
                }
                if !item.flashing {
                    item.flashing = true;
                    item.ripple_cooldown = RIPPLE_INTERVAL_SECS;
                    item.ripple_phase = 0.0;
                } else if item.ripple_cooldown <= 0.0 && item.ripple_phase <= 0.0 {
                    item.ripple_cooldown = RIPPLE_INTERVAL_SECS;
                }
                if strength > 0.0 {
                    item.protrude.velocity = item.protrude.velocity.max(0.0) + 54.0 * strength;
                }
            } else {
                if let Some(item) = self.items.iter_mut().find(|it| it.button == i) {
                    item.flashing = false;
                    item.ripple_cooldown = 0.0;
                }
                if strength > 0.0 {
                    let item = self.ensure_item(i, target, self.hovered == Some(i));
                    if !item.hovered {
                        item.target = target;
                    }
                    item.protrude.velocity = item.protrude.velocity.max(0.0) + 54.0 * strength;
                }
            }
        }
        self.seen = next;
    }

    /// Kicks a wobble/sway impulse onto a button that was pushed aside or dropped during a drag.
    pub fn nudge_button(
        &mut self,
        idx: usize,
        rect: Rect,
        dir_x: f32,
        dir_y: f32,
        strength: f32,
        scale: f32,
    ) {
        let scale = scale.max(0.5);
        self.scale = scale;
        let target = LensTarget::centered(rect, scale);
        let item = self.ensure_item(idx, target, self.hovered == Some(idx));
        item.protrude.velocity += 22.0 * strength;
        item.sway_x.velocity += dir_x * 160.0 * strength * scale;
        item.sway_y.velocity += dir_y * 160.0 * strength * scale;
    }

    /// Updates the hover target; moving past a button leaves it wobbling independently.
    pub fn set_hover(
        &mut self,
        button: Option<usize>,
        rect: Option<Rect>,
        pointer_x: f32,
        pointer_y: f32,
        scale: f32,
    ) {
        self.scale = scale.max(0.5);
        let (dx, dy) = match (button, self.last_pointer) {
            (Some(_), Some((px, py))) => (pointer_x - px, pointer_y - py),
            _ => (0.0, 0.0),
        };
        if button.is_some() {
            self.last_pointer = Some((pointer_x, pointer_y));
        } else {
            self.last_pointer = None;
        }
        let dist = (dx * dx + dy * dy).sqrt();
        let (dir_x, dir_y) = if dist > 1.0 {
            (dx / dist, dy / dist)
        } else {
            (0.0, 0.0)
        };
        let swipe_kick = (dist * 7.5).clamp(0.0, 220.0) * self.scale;

        let target_btn = button.zip(rect);
        let next_idx = target_btn.map(|(i, _)| i);
        let switched = self.hovered != next_idx;

        for item in &mut self.items {
            if Some(item.button) == next_idx {
                continue;
            }
            if item.hovered {
                item.hovered = false;
                if item.zoom.value < 0.45 {
                    item.zoom.velocity = item.zoom.velocity.max(7.5);
                }
                item.sway_x.velocity += dir_x * swipe_kick * 1.4;
                item.sway_y.velocity += dir_y * swipe_kick * 1.4;
            }
        }

        if let Some((idx, rect)) = target_btn {
            let next_target = LensTarget::from_button(rect, pointer_x, pointer_y, self.scale);
            let item = self.ensure_item(idx, next_target, true);
            if !item.hovered {
                item.hovered = true;
                item.zoom.velocity = item.zoom.velocity.max(8.0);
            }
            if switched {
                item.sway_x.velocity += dir_x * swipe_kick;
                item.sway_y.velocity += dir_y * swipe_kick;
            }
            item.target = next_target;
        }
        self.hovered = next_idx;
    }

    pub fn needs_tick(&self) -> bool {
        self.items.iter().any(ButtonLens::needs_tick)
    }

    /// Advances all active button springs by `dt_secs`; returns true if a repaint is still needed.
    pub fn step(&mut self, dt_secs: f32) -> bool {
        let max_sway = 18.0 * self.scale.max(0.5);
        let mut remaining = dt_secs.clamp(0.0, 0.25);
        while remaining > 0.0 {
            let dt = remaining.min(MAX_SUB_DT);
            remaining -= dt;
            for item in &mut self.items {
                item.step_sub(dt, max_sway);
            }
        }
        self.items
            .retain(|item| item.hovered || item.flashing || item.needs_tick());
        self.needs_tick()
    }

    /// Advances idle cooldowns by `dt_secs` and starts any due water ripple; returns true if ticking should start.
    pub fn advance_ripples(&mut self, dt_secs: f32) -> bool {
        let dt = dt_secs.max(0.0);
        for item in &mut self.items {
            if item.flashing && item.ripple_phase <= 0.0 {
                item.ripple_cooldown -= dt;
                if item.ripple_cooldown <= 0.0 {
                    item.ripple_cooldown = RIPPLE_INTERVAL_SECS;
                    item.ripple_phase = 0.001;
                }
            }
        }
        self.needs_tick()
    }

    pub fn snapshots(&self) -> Vec<LensParams> {
        self.items.iter().map(ButtonLens::snapshot).collect()
    }

    fn bulge_at(&self, along: f32, edge: Edge, overhang: f32) -> f32 {
        let mut bulge = 0.0_f32;
        for item in &self.items {
            let (center_along, rad_along) = if edge.is_horizontal() {
                (item.x.value, item.rx.value)
            } else {
                (item.y.value, item.ry.value)
            };
            let u = (along - center_along) / rad_along.max(1.0);
            if u.abs() < 1.0 {
                let t = 1.0 - u * u;
                bulge += overhang
                    * BULGE_OVERHANG_FRACTION
                    * (item.zoom.value * 0.75 * t * t + item.protrude.value * t * t * t);
            }
        }
        bulge.clamp(0.0, overhang)
    }

    /// True when bar-local point `(x, y)` lies inside the bar strip or any active inner-edge bulge.
    pub fn contains_point(
        &self,
        x: f32,
        y: f32,
        edge: Edge,
        bar_w: f32,
        bar_h: f32,
        overhang: f32,
    ) -> bool {
        let (along, span) = if edge.is_horizontal() {
            (x, bar_w)
        } else {
            (y, bar_h)
        };
        if along < 0.0 || along >= span {
            return false;
        }
        let bulge = self.bulge_at(along, edge, overhang);
        match edge {
            Edge::Bottom => y >= -bulge && y < bar_h,
            Edge::Top => y >= 0.0 && y < bar_h + bulge,
            Edge::Right => x >= -bulge && x < bar_w,
            Edge::Left => x >= 0.0 && x < bar_w + bulge,
        }
    }

    /// Client-space rectangles covering the solid bar strip plus any active 3D overhang domes.
    pub fn window_region_rects(
        &self,
        edge: Edge,
        bar_w: f32,
        bar_h: f32,
        overhang: f32,
        ox: i32,
        oy: i32,
    ) -> Vec<(i32, i32, i32, i32)> {
        let bw = bar_w.round().max(1.0) as i32;
        let bh = bar_h.round().max(1.0) as i32;
        let mut out = vec![(ox, oy, ox + bw, oy + bh)];
        if overhang <= 0.0 || self.items.is_empty() {
            return out;
        }
        let horiz = edge.is_horizontal();
        let span = if horiz { bar_w } else { bar_h };
        let step = 12.0_f32;
        let sample = |pos: f32| -> f32 {
            let mut bulge = self.bulge_at(pos, edge, overhang);
            for it in &self.items {
                if it.ripple_phase > 0.001 && it.ripple_phase < 0.999 {
                    let ca = if horiz { it.x.value } else { it.y.value };
                    let max_r = (it.rx.value.max(it.ry.value) * 2.2).max(165.0);
                    if (pos - ca).abs() <= max_r {
                        bulge = bulge.max(overhang * BULGE_OVERHANG_FRACTION * 0.14);
                    }
                }
            }
            if bulge > 0.5 {
                (bulge + 10.0 * self.scale.max(0.5)).min(overhang)
            } else {
                0.0
            }
        };
        for item in &self.items {
            let active_bulge = item.zoom.value > 0.01 || item.protrude.value > 0.01;
            let active_ripple = item.ripple_phase > 0.001 && item.ripple_phase < 0.999;
            if !active_bulge && !active_ripple {
                continue;
            }
            let c_along = if horiz { item.x.value } else { item.y.value };
            let r_along = if horiz { item.rx.value } else { item.ry.value }.max(1.0);
            let half = if active_ripple {
                (item.rx.value.max(item.ry.value) * 2.2).max(165.0)
            } else {
                r_along
            };
            let start = (c_along - half).max(0.0);
            let end = (c_along + half).min(span);
            if end <= start {
                continue;
            }
            let mut a = start;
            while a < end {
                let b = (a + step).min(end);
                let reach = sample(a).max(sample((a + b) * 0.5)).max(sample(b));
                let reach_px = reach.ceil() as i32;
                if reach_px > 0 {
                    let a_px = (a.floor() as i32).clamp(0, if horiz { bw } else { bh });
                    let b_px = (b.ceil() as i32).clamp(0, if horiz { bw } else { bh });
                    if b_px > a_px {
                        let rect = match edge {
                            Edge::Bottom => (ox + a_px, oy - reach_px, ox + b_px, oy),
                            Edge::Top => (ox + a_px, oy + bh, ox + b_px, oy + bh + reach_px),
                            Edge::Right => (ox - reach_px, oy + a_px, ox, oy + b_px),
                            Edge::Left => (ox + bw, oy + a_px, ox + bw + reach_px, oy + b_px),
                        };
                        out.push(rect);
                    }
                }
                a = b;
            }
        }
        out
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
    /// Returns `(index, delta_shift)` for each non-dragged button whose target slot just changed.
    pub fn sync(
        &mut self,
        views: &[ButtonView],
        rows: &[Rect],
        edge: Edge,
        from: Option<usize>,
        target: Option<usize>,
        link_drag: bool,
    ) -> Vec<(usize, f32)> {
        if self.slots.len() != rows.len() {
            self.slots.resize(
                rows.len(),
                DragSlot {
                    target: 0.0,
                    shift: Spring::new(0.0),
                },
            );
        }
        let mut nudged = Vec::new();
        let (block, span, child_drag) = match from {
            Some(from) => (
                drag_block_range(views, from),
                drag_block_span(rows, &drag_block_range(views, from), edge),
                views.get(from).is_some_and(|v| v.child),
            ),
            None => (0..0, 0.0, false),
        };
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
                nudged.push((i, next_target - slot.target));
                slot.target = next_target;
            }
        }
        nudged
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
    fn hover_overshoots_and_unhover_wobbles_across_zero_before_settling() {
        let mut lens = SphericalLens::default();
        assert!(!lens.needs_tick());
        lens.set_hover(Some(1), Some(button(10.0)), 100.0, 25.0, 1.0);
        assert!(lens.needs_tick());

        let mut peak = 0.0_f32;
        for _ in 0..40 {
            lens.step(1.0 / 60.0);
            peak = peak.max(lens.snapshots()[0].zoom);
        }
        assert!(peak > 1.05, "expected overshoot above 1.0, got {peak}");

        for _ in 0..60 {
            lens.step(1.0 / 60.0);
        }
        assert!((lens.snapshots()[0].zoom - 1.0).abs() < 0.02);

        lens.set_hover(None, None, 0.0, 0.0, 1.0);
        let mut min_zoom = 1.0_f32;
        let mut rebounded_positive = false;
        for _ in 0..120 {
            lens.step(1.0 / 120.0);
            if let Some(s) = lens.snapshots().first() {
                min_zoom = min_zoom.min(s.zoom);
                if min_zoom < -0.05 && s.zoom > 0.02 {
                    rebounded_positive = true;
                }
            }
        }
        assert!(
            min_zoom < -0.05,
            "expected negative wobble dip, got {min_zoom}"
        );
        assert!(rebounded_positive, "expected rebound back above zero");

        for _ in 0..180 {
            lens.step(1.0 / 60.0);
        }
        assert!(!lens.needs_tick());
        assert!(lens.snapshots().is_empty());
    }

    #[test]
    fn passing_by_multiple_buttons_keeps_each_button_wobbling_independently() {
        let mut lens = SphericalLens::default();
        lens.set_hover(Some(1), Some(button(10.0)), 100.0, 25.0, 1.0);
        lens.step(1.0 / 60.0);
        lens.set_hover(Some(2), Some(button(42.0)), 100.0, 57.0, 1.0);
        lens.step(1.0 / 60.0);
        lens.set_hover(Some(3), Some(button(74.0)), 100.0, 89.0, 1.0);
        lens.step(1.0 / 60.0);

        let snapshots = lens.snapshots();
        assert_eq!(snapshots.len(), 3);
        assert!(snapshots.iter().any(|s| s.sway_y.abs() > 0.05));
    }

    #[test]
    fn state_changes_fire_cartoon_rubber_protrusion_and_wobble() {
        let mut lens = SphericalLens::default();
        let rects = [button(10.0), button(42.0)];
        lens.sync_states(
            &[view(false, false, false), view(false, false, false)],
            &rects,
            1.0,
        );
        assert!(!lens.needs_tick());

        lens.sync_states(
            &[view(true, false, false), view(false, true, false)],
            &rects,
            1.0,
        );
        assert!(lens.needs_tick());

        let mut peak = 0.0_f32;
        let mut min_protrude = 0.0_f32;
        for _ in 0..120 {
            lens.step(1.0 / 120.0);
            for s in lens.snapshots() {
                peak = peak.max(s.protrude);
                min_protrude = min_protrude.min(s.protrude);
            }
        }
        assert!(peak > 1.0, "expected strong protrusion peak, got {peak}");
        assert!(
            min_protrude < -0.2,
            "expected cartoon rebound trough, got {min_protrude}"
        );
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
        let nudged = springs.sync(&views, &rows, Edge::Right, Some(3), Some(1), false);
        assert_eq!(nudged, vec![(1, 32.0), (2, 32.0)]);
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
        let nudged = springs.sync(&views, &rows, Edge::Right, Some(0), Some(2), false);
        assert_eq!(nudged, vec![(2, -64.0)]);
    }

    #[test]
    fn inner_edge_bulge_expands_hit_area_into_overhang_only_near_lens() {
        let mut lens = SphericalLens::default();
        lens.set_hover(Some(1), Some(button(100.0)), 100.0, 115.0, 1.0);
        for _ in 0..40 {
            lens.step(1.0 / 60.0);
        }
        assert!(lens.contains_point(-10.0, 115.0, Edge::Right, 200.0, 600.0, 54.0));
        assert!(!lens.contains_point(-10.0, 500.0, Edge::Right, 200.0, 600.0, 54.0));
        assert!(!lens.contains_point(-60.0, 115.0, Edge::Right, 200.0, 600.0, 54.0));
    }

    #[test]
    fn flashing_jumps_out_once_then_ripples_every_fifteen_seconds() {
        let mut lens = SphericalLens::default();
        let rects = [button(10.0)];
        lens.sync_states(&[view(false, false, false)], &rects, 1.0);
        lens.sync_states(&[view(false, true, false)], &rects, 1.0);

        let mut jump_peak = 0.0_f32;
        for _ in 0..240 {
            lens.step(1.0 / 120.0);
            for s in lens.snapshots() {
                jump_peak = jump_peak.max(s.protrude);
            }
        }
        assert!(
            jump_peak > 1.0,
            "expected initial jump-out, got {jump_peak}"
        );
        assert!(!lens.needs_tick());

        // Advancing 12 more seconds stays still (initial 2s + 12s < 15s).
        assert!(!lens.advance_ripples(12.0));
        // Crossing 15s triggers a gentle stone-in-water ripple with no jump-out beat.
        assert!(lens.advance_ripples(1.5));
        let snap = lens.snapshots()[0];
        assert!(snap.ripple > 0.0);
        assert!(snap.protrude.abs() < 0.05);

        let mut steps = 0;
        while lens.step(1.0 / 60.0) {
            steps += 1;
            assert!(steps < 300, "ripple did not finish");
        }
        assert_eq!(lens.snapshots()[0].ripple, 0.0);

        // Another 15s idle triggers the next gentle ripple.
        assert!(!lens.advance_ripples(12.0));
        assert!(lens.advance_ripples(3.5));
    }

    #[test]
    fn group_header_suppresses_state_protrusions_and_ripples() {
        let mut lens = SphericalLens::default();
        let rects = [button(10.0), button(42.0)];
        let mut header_off = view(false, false, false);
        header_off.header = true;
        let mut child_off = view(false, false, false);
        child_off.child = true;
        lens.sync_states(&[header_off, child_off], &rects, 1.0);

        let mut header_on = view(true, true, true);
        header_on.header = true;
        header_on.status_changed = true;
        let mut child_on = view(false, true, false);
        child_on.child = true;
        lens.sync_states(&[header_on, child_on], &rects, 1.0);

        // Only child button (center 57 = 42 + 15) should have a lens, not header (25 = 10 + 15).
        let snaps = lens.snapshots();
        assert_eq!(snaps.len(), 1);
        assert!((snaps[0].center_y - 57.0).abs() < 1.0);
    }

    #[test]
    fn window_region_excludes_overhang_when_idle_and_expands_around_active_bulge() {
        let mut lens = SphericalLens::default();
        assert_eq!(
            lens.window_region_rects(Edge::Right, 200.0, 600.0, 54.0, 54, 0),
            vec![(54, 0, 254, 600)]
        );

        lens.set_hover(Some(1), Some(button(100.0)), 100.0, 115.0, 1.0);
        for _ in 0..40 {
            lens.step(1.0 / 60.0);
        }
        let rects = lens.window_region_rects(Edge::Right, 200.0, 600.0, 54.0, 54, 0);
        let in_rect = |px: i32, py: i32| {
            rects
                .iter()
                .any(|&(x1, y1, x2, y2)| px >= x1 && px < x2 && py >= y1 && py < y2)
        };
        assert!(in_rect(44, 115));
        assert!(!in_rect(44, 500));

        lens.set_hover(None, None, 0.0, 0.0, 1.0);
        for _ in 0..180 {
            lens.step(1.0 / 60.0);
        }
        assert_eq!(
            lens.window_region_rects(Edge::Right, 200.0, 600.0, 54.0, 54, 0),
            vec![(54, 0, 254, 600)]
        );
    }
}
