use crate::config::ButtonStyle;
use crate::scene::Rect;
use crate::widget::{
    CELL_GAP as GAP, MIN_LINES_WIDTH, PANEL_PAD as PAD, SIDE_THICK, STACKED_THICK,
};
use crate::Edge;

const CLOCK_LONG: f32 = 80.0;
const CLOCK_SHORT: f32 = 30.0;
const BUTTON_MAX_LONG: f32 = 180.0;
const BUTTON_VERTICAL_LONG: f32 = 30.0;
/// How far a window under a group header is indented on side bars.
const CHILD_INDENT: f32 = 10.5;
/// Side of one notification area cell, and of the icon in it.
const TRAY_CELL: f32 = 24.0;
const TRAY_ICON: f32 = 16.0;

/// The clock sits at the far end of the bar. `scale` is dpi / 96.
pub fn clock_rect(edge: Edge, width: f32, height: f32, scale: f32) -> Rect {
    clock_rect_sized(edge, width, height, scale, default_clock_extent(edge))
}

/// The clock's length along the bar (pixels at 100% scale) when it shows one short line.
pub fn default_clock_extent(edge: Edge) -> f32 {
    if edge.is_horizontal() {
        CLOCK_LONG
    } else {
        CLOCK_SHORT
    }
}

/// Like `clock_rect`, with the clock `extent` pixels (at 100% scale) long along the bar.
pub fn clock_rect_sized(edge: Edge, width: f32, height: f32, scale: f32, extent: f32) -> Rect {
    if edge.is_horizontal() {
        Rect {
            left: (width - extent * scale).max(0.0),
            top: 0.0,
            right: width,
            bottom: height,
        }
    } else {
        Rect {
            left: 0.0,
            top: (height - extent * scale).max(0.0),
            right: width,
            bottom: height,
        }
    }
}

/// One rect per task button, laid out from the start of the bar up to the clock. Horizontal bars
/// put buttons side by side (shrinking them to fit), vertical bars stack them.
pub fn layout_buttons(edge: Edge, width: f32, height: f32, scale: f32, count: usize) -> Vec<Rect> {
    layout_from(
        edge,
        width,
        height,
        scale,
        count,
        0.0,
        0.0,
        default_clock_extent(edge),
        ButtonStyle::default().gap(),
    )
}

/// Like `layout_buttons`, but with `start_size` (pixels at 100% scale) the first rect is a square
/// for button art, as large as that but never thicker than the bar, centered across the bar. The
/// other buttons share what is left. `reserved` pixels at the end of the bar, before the clock,
/// are kept free (the notification area).
pub fn layout_rows(
    edge: Edge,
    width: f32,
    height: f32,
    scale: f32,
    count: usize,
    start_size: Option<f32>,
    reserved: f32,
) -> Vec<Rect> {
    let clock = default_clock_extent(edge);
    layout_rows_sized(
        edge,
        width,
        height,
        scale,
        count,
        start_size,
        reserved,
        clock,
        ButtonStyle::default().gap(),
    )
}

/// Like `layout_rows`, with the clock `clock_extent` pixels (at 100% scale) long along the bar.
#[allow(clippy::too_many_arguments)]
pub fn layout_rows_sized(
    edge: Edge,
    width: f32,
    height: f32,
    scale: f32,
    count: usize,
    start_size: Option<f32>,
    reserved: f32,
    clock_extent: f32,
    gap: f32,
) -> Vec<Rect> {
    layout_rows_led(
        edge,
        width,
        height,
        scale,
        count,
        start_size,
        0.0,
        reserved,
        clock_extent,
        gap,
    )
}

/// The room the fixed Start button takes before whatever follows it.
fn start_lead(
    edge: Edge,
    width: f32,
    height: f32,
    scale: f32,
    count: usize,
    start_size: Option<f32>,
    gap: f32,
) -> f32 {
    let thickness = if edge.is_horizontal() { height } else { width };
    start_size.filter(|_| count > 0).map_or(0.0, |start| {
        (thickness - 2.0 * PAD * scale).clamp(0.0, start * scale) + gap * scale
    })
}

/// `layout_rows_sized` with `skip` pixels left free between the Start button and the others.
#[allow(clippy::too_many_arguments)]
fn layout_rows_led(
    edge: Edge,
    width: f32,
    height: f32,
    scale: f32,
    count: usize,
    start_size: Option<f32>,
    skip: f32,
    reserved: f32,
    clock_extent: f32,
    gap: f32,
) -> Vec<Rect> {
    let Some(start_size) = start_size.filter(|_| count > 0) else {
        return layout_from(
            edge,
            width,
            height,
            scale,
            count,
            skip,
            reserved,
            clock_extent,
            gap,
        );
    };
    let pad = PAD * scale;
    let thickness = if edge.is_horizontal() { height } else { width };
    let side = (thickness - 2.0 * pad).clamp(0.0, start_size * scale);
    let across = (thickness - side) / 2.0;
    let (left, top) = if edge.is_horizontal() {
        (pad, across)
    } else {
        (across, pad)
    };
    let first = Rect {
        left,
        top,
        right: left + side,
        bottom: top + side,
    };
    let mut rects = vec![first];
    rects.extend(layout_from(
        edge,
        width,
        height,
        scale,
        count - 1,
        side + gap * scale + skip,
        reserved,
        clock_extent,
        gap,
    ));
    rects
}

/// Buttons laid out after `lead` pixels reserved at the start of the bar.
#[allow(clippy::too_many_arguments)]
fn layout_from(
    edge: Edge,
    width: f32,
    height: f32,
    scale: f32,
    count: usize,
    lead: f32,
    reserved: f32,
    clock_extent: f32,
    button_gap: f32,
) -> Vec<Rect> {
    if count == 0 {
        return Vec::new();
    }
    let clock = clock_rect_sized(edge, width, height, scale, clock_extent);
    let pad = PAD * scale;
    let gap = button_gap * scale;
    let n = count as f32;
    if edge.is_horizontal() {
        let available = (clock.left - 2.0 * pad - lead - reserved).max(0.0);
        let each = (BUTTON_MAX_LONG * scale)
            .min((available - gap * (n - 1.0)) / n)
            .max(0.0);
        (0..count)
            .map(|i| {
                let left = pad + lead + i as f32 * (each + gap);
                Rect {
                    left,
                    top: pad,
                    right: left + each,
                    bottom: (height - pad).max(pad),
                }
            })
            .collect()
    } else {
        let available = (clock.top - 2.0 * pad - lead - reserved).max(0.0);
        let each = (BUTTON_VERTICAL_LONG * scale)
            .min((available - gap * (n - 1.0)) / n)
            .max(0.0);
        (0..count)
            .map(|i| {
                let top = pad + lead + i as f32 * (each + gap);
                Rect {
                    left: pad,
                    top,
                    right: (width - pad).max(pad),
                    bottom: top + each,
                }
            })
            .collect()
    }
}

/// The rects of a bar: one per button and one per notification area icon.
#[derive(Debug, Clone, PartialEq)]
pub struct BarLayout {
    pub rows: Vec<Rect>,
    pub tray: Vec<Rect>,
    /// The flags of the plan, each with the place in `tray` of the cell it flies from.
    pub flags: Vec<(usize, Rect)>,
}

/// How the widgets on a side bar are laid out: icon and label side by side, the label under the
/// icon, or the icon alone. The first that fits all of them in one row is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetTier {
    SideBySide,
    Stacked,
    GlyphOnly,
}

/// The smallest and largest factor the widgets are scaled to, icon and text together: down before
/// the layout falls back to stacking them, up so that a roomy bar is not left with gaps.
pub const MIN_FACTOR: f32 = 0.75;
pub const MAX_FACTOR: f32 = 1.5;

/// The widgets' layout: the tier, each one's length along the bar (pixels at 100% scale) and the
/// thickness of a cell on a side bar, both already multiplied by `factor`, the factor the icons
/// and text are drawn at (1.0 on top and bottom bars and in the stacked and icon layouts).
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetPlan {
    pub tier: WidgetTier,
    pub lengths: Vec<f32>,
    pub thick: f32,
    pub factor: f32,
    /// The height of each widget's own row on a side bar, zero for one that shares; empty when
    /// none has one.
    pub lines: Vec<f32>,
    /// Containers: each row's thickness on a side bar and its cell count. Empty lays out by
    /// `lengths` alone.
    pub rows: Vec<(f32, usize)>,
    /// Each widget's tier in containers; empty when all have `tier`.
    pub tiers: Vec<WidgetTier>,
    /// Widgets that also get a full row next to their own, towards the task list, with its height.
    pub flags: Vec<(usize, f32)>,
    /// Widgets that get a square row of their own, as wide as a side bar's rows.
    pub squares: Vec<usize>,
    /// The widget standing for the notification area, whose icons are then laid out in its place.
    pub tray_at: Option<usize>,
    /// The widget standing for the task list: the buttons go where it is, and the widgets before
    /// it move to the start of the bar. It is also in `squares`, as is `tray_at`.
    pub tasks_at: Option<usize>,
}

/// Picks the tier from each widget's `[side by side, stacked, icon only]` lengths: side by side
/// scaled to fill the bar (between `MIN_FACTOR` and `MAX_FACTOR`), else stacked, else icons only.
/// Top and bottom bars have the room for side by side.
pub fn plan_widgets(edge: Edge, width: f32, scale: f32, sizes: &[[f32; 3]]) -> WidgetPlan {
    let pick = |i: usize| sizes.iter().map(|s| s[i]).collect::<Vec<f32>>();
    if edge.is_horizontal() || sizes.is_empty() {
        return WidgetPlan {
            tier: WidgetTier::SideBySide,
            lengths: pick(0),
            thick: SIDE_THICK,
            factor: 1.0,
            lines: Vec::new(),
            rows: Vec::new(),
            tiers: Vec::new(),
            flags: Vec::new(),
            squares: Vec::new(),
            tray_at: None,
            tasks_at: None,
        };
    }
    let room = (width - 2.0 * PAD * scale).max(0.0);
    let gaps = |lengths: &[f32]| GAP * scale * (lengths.len() as f32 - 1.0);
    let total = |lengths: &[f32]| lengths.iter().map(|len| len * scale).sum::<f32>();
    let side = pick(0);
    let fit = ((room - gaps(&side)) / total(&side) * 100.0).floor() / 100.0;
    if fit >= MIN_FACTOR {
        let factor = fit.min(MAX_FACTOR);
        return WidgetPlan {
            tier: WidgetTier::SideBySide,
            lengths: side.iter().map(|len| len * factor).collect(),
            thick: SIDE_THICK * factor,
            factor,
            lines: Vec::new(),
            rows: Vec::new(),
            tiers: Vec::new(),
            flags: Vec::new(),
            squares: Vec::new(),
            tray_at: None,
            tasks_at: None,
        };
    }
    let stacked = pick(1);
    if total(&stacked) + gaps(&stacked) <= room {
        return WidgetPlan {
            tier: WidgetTier::Stacked,
            lengths: stacked,
            thick: STACKED_THICK,
            factor: 1.0,
            lines: Vec::new(),
            rows: Vec::new(),
            tiers: Vec::new(),
            flags: Vec::new(),
            squares: Vec::new(),
            tray_at: None,
            tasks_at: None,
        };
    }
    WidgetPlan {
        tier: WidgetTier::GlyphOnly,
        lengths: pick(2),
        thick: SIDE_THICK,
        factor: 1.0,
        lines: Vec::new(),
        rows: Vec::new(),
        tiers: Vec::new(),
        flags: Vec::new(),
        squares: Vec::new(),
        tray_at: None,
        tasks_at: None,
    }
}

/// `plan_widgets` where those with a height in `lines` take a full row that high on a side bar and
/// do not count towards how the others fit.
pub fn plan_widgets_with_lines(
    edge: Edge,
    width: f32,
    scale: f32,
    sizes: &[[f32; 3]],
    lines: &[f32],
) -> WidgetPlan {
    if edge.is_horizontal() || lines.iter().all(|line| *line == 0.0) {
        return plan_widgets(edge, width, scale, sizes);
    }
    let rest: Vec<[f32; 3]> = sizes
        .iter()
        .zip(lines)
        .filter(|(_, line)| **line == 0.0)
        .map(|(size, _)| *size)
        .collect();
    let mut plan = plan_widgets(edge, width, scale, &rest);
    for (at, _) in lines.iter().enumerate().filter(|(_, line)| **line > 0.0) {
        // The whole width: the layout clamps it to the room of a row.
        plan.lengths.insert(at, width / scale);
    }
    plan.lines = lines.to_vec();
    plan
}

/// The plan of widgets in containers. `rows` is each widget's row; `views` its row's cell count,
/// its `[side by side, stacked, icon only]` lengths and whether it has two lines of text. Each
/// widget takes the richest form its cell holds; all rows on a side bar are equally thick.
pub fn plan_containers(
    edge: Edge,
    width: f32,
    scale: f32,
    rows: &[usize],
    views: &[(usize, [f32; 3], bool)],
) -> WidgetPlan {
    let room = (width - 2.0 * PAD * scale).max(0.0);
    let mut plan = WidgetPlan {
        tier: WidgetTier::SideBySide,
        lengths: Vec::new(),
        thick: SIDE_THICK,
        factor: 1.0,
        lines: Vec::new(),
        rows: Vec::new(),
        tiers: Vec::new(),
        flags: Vec::new(),
        squares: Vec::new(),
        tray_at: None,
        tasks_at: None,
    };
    let mut current = None;
    for (&row, &(cells, [side, stacked, compact], listed)) in rows.iter().zip(views) {
        let cell = (room - GAP * scale * (cells as f32 - 1.0)) / cells.max(1) as f32;
        // A listed widget keeps its layout in a narrow cell and has its text cut short.
        let need = if listed {
            side.min(MIN_LINES_WIDTH)
        } else {
            side
        };
        let tier = if edge.is_horizontal() || need * scale <= cell {
            WidgetTier::SideBySide
        } else if !listed && stacked * scale <= cell {
            WidgetTier::Stacked
        } else {
            WidgetTier::GlyphOnly
        };
        plan.tiers.push(tier);
        // On a top or bottom bar the cells of a row are as long as its widest content.
        plan.lengths.push(side.max(compact).max(SIDE_THICK));
        if current != Some(row) {
            current = Some(row);
            plan.rows.push((STACKED_THICK, cells));
        }
    }
    plan
}

/// Lays out `buttons` rows and `tray` icon cells. The cells sit at the end of the bar before the
/// clock: one row on top and bottom bars, a grid on side bars. Cells that do not fit are left out.
pub fn bar_layout(
    edge: Edge,
    width: f32,
    height: f32,
    scale: f32,
    buttons: usize,
    start_size: Option<f32>,
    tray: usize,
) -> BarLayout {
    let clock = default_clock_extent(edge);
    bar_layout_with_widgets(
        edge,
        width,
        height,
        scale,
        buttons,
        start_size,
        tray,
        &[],
        clock,
    )
}

/// Like `bar_layout`, with bar widgets of the given lengths (pixels at 100% scale, along the bar),
/// laid out side by side.
#[allow(clippy::too_many_arguments)]
pub fn bar_layout_with_widgets(
    edge: Edge,
    width: f32,
    height: f32,
    scale: f32,
    buttons: usize,
    start_size: Option<f32>,
    tray: usize,
    widgets: &[f32],
    clock_extent: f32,
) -> BarLayout {
    let plan = WidgetPlan {
        tier: WidgetTier::SideBySide,
        lengths: widgets.to_vec(),
        thick: SIDE_THICK,
        factor: 1.0,
        lines: Vec::new(),
        rows: Vec::new(),
        tiers: Vec::new(),
        flags: Vec::new(),
        squares: Vec::new(),
        tray_at: None,
        tasks_at: None,
    };
    bar_layout_with_plan(
        edge,
        width,
        height,
        scale,
        buttons,
        start_size,
        tray,
        &plan,
        clock_extent,
        ButtonStyle::default().gap(),
    )
}

/// Like `bar_layout`, with the bar widgets laid out as `plan` says. On side bars they wrap onto
/// further rows when one row is too narrow, only a widget wider than the bar alone is shrunk, and
/// each row is stretched to the full width. They sit just before the tray cells, in order, and
/// their rects follow the tray cells in `tray`.
#[allow(clippy::too_many_arguments)]
pub fn bar_layout_with_plan(
    edge: Edge,
    width: f32,
    height: f32,
    scale: f32,
    buttons: usize,
    start_size: Option<f32>,
    tray: usize,
    plan: &WidgetPlan,
    clock_extent: f32,
    button_gap: f32,
) -> BarLayout {
    let widgets = plan.lengths.as_slice();
    let none = Rect {
        left: 0.0,
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
    };
    let tray_at = plan.tray_at.filter(|&at| at < widgets.len());
    let tasks_at = plan.tasks_at.filter(|&at| at < widgets.len());
    // With a widget for them, the icons are placed once its cell is known.
    let (mut cells, extent) = match tray_at {
        Some(_) => (vec![none; tray], 0.0),
        None => tray_cells(edge, width, height, scale, tray, clock_extent),
    };
    let icon = TRAY_CELL * scale;
    // Room for the buttons taken by widgets before the task list.
    let mut lead = 0.0;
    let clock = clock_rect_sized(edge, width, height, scale, clock_extent);
    let pad = PAD * scale;
    let gap = GAP * scale;
    let mut reserved = extent;
    let mut flags = Vec::new();
    if !widgets.is_empty() {
        let after_start =
            pad + start_lead(edge, width, height, scale, buttons, start_size, button_gap);
        let mut placed = vec![none; widgets.len()];
        if edge.is_horizontal() {
            let long = |at: usize| match Some(at) == tray_at {
                true => tray as f32 * icon,
                false => widgets[at] * scale,
            };
            let span = |range: std::ops::Range<usize>| {
                let n = range.len() as f32;
                range.map(long).sum::<f32>() + gap * (n - 1.0).max(0.0)
            };
            let split = tasks_at.unwrap_or(0);
            let after = split + usize::from(tasks_at.is_some())..widgets.len();
            let (before_long, after_long) = (span(0..split), span(after.clone()));
            let after_left = (clock.left - extent - pad - after_long).max(0.0);
            let top = pad;
            let bottom = (height - pad).max(pad);
            for (range, mut left) in [(0..split, after_start), (after.clone(), after_left)] {
                for at in range {
                    let right = left + long(at);
                    placed[at] = Rect {
                        left,
                        top,
                        right,
                        bottom,
                    };
                    left = right + gap;
                }
            }
            if !after.is_empty() {
                reserved += after_long + pad;
            }
            if split > 0 {
                lead = before_long + gap;
            }
            if let Some(at) = tasks_at {
                let end = match after.is_empty() {
                    true => clock.left - extent - pad,
                    false => after_left - pad,
                };
                placed[at] = Rect {
                    left: after_start + lead,
                    top,
                    right: end.max(after_start + lead),
                    bottom,
                };
            }
        } else {
            let each = plan.thick * scale;
            let room = (width - 2.0 * pad).max(0.0);
            // Each row's thickness and its cells: the widget's place in `widgets` and its length.
            let mut rows: Vec<(f32, Vec<(usize, f32)>)> = Vec::new();
            let columns = ((room / icon).floor() as usize).max(1);
            let square = |at: usize| {
                let thick = match Some(at) == tray_at {
                    true => tray.div_ceil(columns).max(1) as f32 * icon,
                    false => room,
                };
                (thick, vec![(at, room)])
            };
            let mut first = 0;
            for &(thick, count) in &plan.rows {
                let cell = (room - gap * (count as f32 - 1.0)) / count as f32;
                let (squares, rest): (Vec<usize>, Vec<usize>) =
                    (first..first + count).partition(|at| plan.squares.contains(at));
                first += count;
                rows.extend(squares.into_iter().map(square));
                if !rest.is_empty() {
                    let rest = rest.into_iter().map(|at| (at, cell)).collect();
                    rows.push((thick * scale, rest));
                }
            }
            let flowed = if plan.rows.is_empty() { widgets } else { &[] };
            let mut used = 0.0;
            for (at, len) in flowed.iter().enumerate() {
                if plan.squares.contains(&at) {
                    rows.push(square(at));
                    used = room;
                    continue;
                }
                let line = plan.lines.get(at).copied().filter(|line| *line > 0.0);
                let thick = line.map_or(each, |line| line * scale);
                let length = (len * scale).min(room);
                match rows.last_mut() {
                    Some((t, row)) if *t == thick && used + gap + length <= room => {
                        row.push((at, length));
                        used += gap + length;
                    }
                    _ => {
                        rows.push((thick, vec![(at, length)]));
                        used = length;
                    }
                }
            }
            // A flag is a row of its own, numbered past the widgets.
            for (n, &(at, height)) in plan.flags.iter().enumerate() {
                let find = |rows: &[(f32, Vec<(usize, f32)>)], at| {
                    rows.iter().position(|(_, r)| r.iter().any(|c| c.0 == at))
                };
                if let Some(own) = find(&rows, at) {
                    let tasks = tasks_at.and_then(|at| find(&rows, at));
                    let below = tasks.is_some_and(|tasks| own < tasks);
                    let row = (height * scale, vec![(widgets.len() + n, room)]);
                    rows.insert(own + usize::from(below), row);
                    placed.push(none);
                }
            }
            let tasks_row =
                tasks_at.and_then(|at| rows.iter().position(|(_, r)| r.iter().any(|c| c.0 == at)));
            let (upper, lower) = match tasks_row {
                Some(k) => (&rows[..k], &rows[k + 1..]),
                None => (&rows[..0], &rows[..]),
            };
            let block = |rows: &[(f32, Vec<(usize, f32)>)]| {
                (rows.iter().map(|(t, _)| t + gap).sum::<f32>() - gap).max(0.0)
            };
            let lower_top = (clock.top - extent - pad - block(lower)).max(0.0);
            for (part, mut top) in [(upper, after_start), (lower, lower_top)] {
                for (thick, row) in part {
                    let used: f32 =
                        row.iter().map(|c| c.1).sum::<f32>() + gap * (row.len() as f32 - 1.0);
                    let extra = (room - used).max(0.0) / row.len() as f32;
                    let mut left = pad;
                    for &(at, length) in row {
                        let right = left + length + extra;
                        if let Some(cell) = placed.get_mut(at) {
                            *cell = Rect {
                                left,
                                top,
                                right,
                                bottom: top + thick,
                            };
                        }
                        left = right + gap;
                    }
                    top += thick + gap;
                }
            }
            if !lower.is_empty() {
                reserved += block(lower) + pad;
            }
            if !upper.is_empty() {
                lead = block(upper) + gap;
            }
            if let Some(at) = tasks_at {
                let end = match lower.is_empty() {
                    true => clock.top - extent - pad,
                    false => lower_top - pad,
                };
                placed[at] = Rect {
                    left: pad,
                    top: after_start + lead,
                    right: pad + room,
                    bottom: end.max(after_start + lead),
                };
            }
        }
        if let Some(cell) = tray_at.map(|at| placed[at]) {
            let wide = cell.right - cell.left;
            let columns = ((wide / icon).floor() as usize).max(1);
            let first = cell.left + (wide - columns.min(tray) as f32 * icon).max(0.0) / 2.0;
            let high = tray.div_ceil(columns) as f32 * icon;
            let top = cell.top + (cell.bottom - cell.top - high).max(0.0) / 2.0;
            for (i, slot) in cells.iter_mut().take(tray).enumerate() {
                let left = first + (i % columns) as f32 * icon;
                let top = top + (i / columns) as f32 * icon;
                *slot = Rect {
                    left,
                    top,
                    right: left + icon,
                    bottom: top + icon,
                };
            }
        }
        let flown = placed.split_off(widgets.len());
        flags = plan
            .flags
            .iter()
            .zip(flown)
            .map(|(flag, rect)| (cells.len() + flag.0, rect))
            .collect();
        cells.extend(placed);
    }
    BarLayout {
        rows: layout_rows_led(
            edge,
            width,
            height,
            scale,
            buttons,
            start_size,
            lead,
            reserved,
            clock_extent,
            button_gap,
        ),
        tray: cells,
        flags,
    }
}

fn tray_cells(
    edge: Edge,
    width: f32,
    height: f32,
    scale: f32,
    count: usize,
    clock_extent: f32,
) -> (Vec<Rect>, f32) {
    if count == 0 {
        return (Vec::new(), 0.0);
    }
    let clock = clock_rect_sized(edge, width, height, scale, clock_extent);
    let pad = PAD * scale;
    let cell = TRAY_CELL * scale;
    if edge.is_horizontal() {
        let room = ((clock.left - 2.0 * pad) / cell).floor().max(0.0) as usize;
        let shown = count.min(room);
        let right = clock.left - pad;
        let top = ((height - cell) / 2.0).max(0.0);
        let cells = (0..shown)
            .map(|i| {
                let left = right - (shown - i) as f32 * cell;
                Rect {
                    left,
                    top,
                    right: left + cell,
                    bottom: top + cell,
                }
            })
            .collect();
        (cells, shown as f32 * cell + pad)
    } else {
        let columns = (((width - 2.0 * pad) / cell).floor() as usize).max(1);
        let rows = count.div_ceil(columns);
        let bottom = clock.top - pad;
        let room = ((clock.top - 2.0 * pad) / cell).floor().max(0.0) as usize;
        let rows = rows.min(room);
        let shown = count.min(rows * columns);
        let first = (width - columns.min(shown) as f32 * cell) / 2.0;
        let cells = (0..shown)
            .map(|i| {
                let (row, col) = (i / columns, i % columns);
                let left = first + col as f32 * cell;
                let top = bottom - (rows - row) as f32 * cell;
                Rect {
                    left,
                    top,
                    right: left + cell,
                    bottom: top + cell,
                }
            })
            .collect();
        (cells, rows as f32 * cell + pad)
    }
}

/// The icon square inside a notification area cell.
pub fn tray_icon_rect(cell: Rect, scale: f32) -> Rect {
    let size = TRAY_ICON * scale;
    let left = (cell.left + cell.right - size) / 2.0;
    let top = (cell.top + cell.bottom - size) / 2.0;
    Rect {
        left,
        top,
        right: left + size,
        bottom: top + size,
    }
}

const STRIPE_SIDE: f32 = 15.0;
const STRIPE_THIN: f32 = 6.0;
const ICON_SIZE: f32 = 16.0;
const ICON_INSET: f32 = 6.0;

/// The icon square inside a button, vertically centered at the button's start.
pub fn icon_rect(button: Rect, scale: f32) -> Rect {
    let size = ICON_SIZE * scale;
    let left = button.left + ICON_INSET * scale;
    let top = (button.top + button.bottom - size) / 2.0;
    Rect {
        left,
        top,
        right: left + size,
        bottom: top + size,
    }
}

/// Where a button's title starts, after the icon.
pub fn title_left(button: Rect, scale: f32) -> f32 {
    button.left + (2.0 * ICON_INSET + ICON_SIZE) * scale
}

/// Where a title starts on a button that draws no icon.
pub fn bare_title_left(button: Rect, scale: f32) -> f32 {
    button.left + ICON_INSET * scale
}

/// Splits a button into a marker stripe on the side facing the screen edge the bar sits on, and
/// the rest. Stripes on side bars are wide, on top and bottom bars thin.
pub fn stripe_split(edge: Edge, button: Rect, scale: f32) -> (Rect, Rect) {
    let wide = STRIPE_SIDE * scale;
    let thin = STRIPE_THIN * scale;
    match edge {
        Edge::Left => (
            Rect {
                right: button.left + wide,
                ..button
            },
            Rect {
                left: button.left + wide,
                ..button
            },
        ),
        Edge::Right => (
            Rect {
                left: button.right - wide,
                ..button
            },
            Rect {
                right: button.right - wide,
                ..button
            },
        ),
        Edge::Top => (
            Rect {
                bottom: button.top + thin,
                ..button
            },
            Rect {
                top: button.top + thin,
                ..button
            },
        ),
        Edge::Bottom => (
            Rect {
                top: button.bottom - thin,
                ..button
            },
            Rect {
                bottom: button.bottom - thin,
                ..button
            },
        ),
    }
}

/// Below this height on a side bar, groups are drawn as tiles.
const MIN_ROW: f32 = 22.0;
/// The side of a tile.
const TILE: f32 = 26.0;
/// The space between the tiles of a line.
const TILE_GAP: f32 = 1.0;

/// Whether button `at` is a tile: on a side bar only tiles share a line.
pub fn is_tile(edge: Edge, rows: &[Rect], at: usize) -> bool {
    !edge.is_horizontal()
        && rows
            .get(at)
            .is_some_and(|row| rows.iter().filter(|r| r.top == row.top).count() > 1)
}

/// How one group turns into tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tiling {
    /// Tiles once it has more windows than this; `None` only when the rows get too thin.
    pub after: Option<u16>,
    /// The title keeps a row of its own instead of being the first tile.
    pub own_title: bool,
}

/// `Tiling::after` of a group that never turns into tiles.
pub const NEVER_TILED: u16 = u16::MAX;

/// A header is two tiles wide, unless that would take another line.
fn header_places(windows: usize, columns: usize) -> usize {
    if (windows + 2).div_ceil(columns) == (windows + 1).div_ceil(columns) {
        2
    } else {
        1
    }
}

/// When the rows of a side bar are too thin to read, turns the windows of the largest groups into
/// rows of square tiles, until the other rows are thick enough. `child` says which buttons are
/// windows under a group header, `first` how many at the start are left alone, `tiling` each
/// window's group setting.
pub fn tile_rows(
    edge: Edge,
    rows: &mut [Rect],
    child: &[bool],
    tiling: &[Tiling],
    first: usize,
    scale: f32,
    button_gap: f32,
) {
    if edge.is_horizontal() || rows.len() != child.len() || rows.len() <= first {
        return;
    }
    let Rect {
        left,
        top,
        right,
        bottom,
    } = rows[first];
    let (min, tile, gap) = (MIN_ROW * scale, TILE * scale, button_gap * scale);
    let across = TILE_GAP * scale;
    let room = rows[rows.len() - 1].bottom - top;
    let columns = (((right - left + across) / (tile + across)).floor() as usize).max(1);
    // Each group's windows, as where they start and how many there are.
    let mut groups: Vec<(usize, usize)> = Vec::new();
    for at in (first..rows.len()).filter(|&at| child[at]) {
        match groups.last_mut() {
            Some((start, len)) if *start + *len == at => *len += 1,
            _ => groups.push((at, 1)),
        }
    }
    let set = |start: usize| tiling.get(start).copied().unwrap_or_default();
    let forced = |&(start, len): &(usize, usize)| {
        set(start)
            .after
            .is_some_and(|after| len > usize::from(after))
    };
    if bottom - top >= min && !groups.iter().any(forced) {
        return;
    }
    // The groups told to tile go first, then the largest.
    groups.sort_by_key(|group| (!forced(group), std::cmp::Reverse(group.1)));
    // Fewer than three across could leave a tile alone on its line.
    if columns < 3 {
        return;
    }
    let mut tiled: Vec<(usize, usize)> = Vec::new();
    let mut single = rows.len() - first;
    let mut lines = 0;
    let thick = |single: usize, lines: usize| {
        let gaps = gap * (single + lines).saturating_sub(1) as f32;
        (room - gaps - lines as f32 * tile) / single.max(1) as f32
    };
    for group @ (start, len) in groups {
        if !forced(&group) && (set(start).after.is_some() || thick(single, lines) >= min) {
            continue;
        }
        // The header heads the grid.
        let header = usize::from(start > first && !child[start - 1] && !set(start).own_title);
        let slots = len + header * header_places(len, columns);
        let count = slots.div_ceil(columns);
        // A grid no shorter than the rows saves nothing, and the header must not be alone.
        if len + header > count && (header == 0 || slots.div_ceil(count) > 2) {
            tiled.push((start - header, len + header));
            single -= len + header;
            lines += count;
        }
    }
    let mut each = thick(single, lines).min(BUTTON_VERTICAL_LONG * scale);
    let mut high = tile;
    if each < min {
        // Still too many: rows and tiles give way together.
        let gaps = gap * (single + lines).saturating_sub(1) as f32;
        let weight = single as f32 + lines as f32 * TILE / MIN_ROW;
        each = ((room - gaps) / weight.max(1.0)).max(0.0);
        high = each * TILE / MIN_ROW;
    }
    let mut y = top;
    let mut at = first;
    while at < rows.len() {
        if let Some(&(_, len)) = tiled.iter().find(|g| g.0 == at) {
            // Lines as equal as the count allows, each stretched to the full width.
            let header = usize::from(!child[at]);
            let places = header_places(len - header, columns);
            let slots = len + header * (places - 1);
            let count = slots.div_ceil(columns);
            for line in 0..count {
                let here = slots / count + usize::from(line < slots % count);
                let wider = if line == 0 { header * (places - 1) } else { 0 };
                let items = here - wider;
                let unit = (right - left - across * (items - 1) as f32) / here as f32;
                let mut x = left;
                for (i, rect) in rows[at..at + items].iter_mut().enumerate() {
                    let wide = if i < wider { 2.0 * unit } else { unit };
                    *rect = Rect {
                        left: x,
                        top: y,
                        right: x + wide,
                        bottom: y + high,
                    };
                    x += wide + across;
                }
                y += high + gap;
                at += items;
            }
        } else {
            rows[at] = Rect {
                left,
                top: y,
                right,
                bottom: y + each,
            };
            y += each + gap;
            at += 1;
        }
    }
}

/// A task button as drawn: a window under a group header is indented on side bars.
pub fn row_rect(edge: Edge, rect: Rect, child: bool, scale: f32) -> Rect {
    if child && !edge.is_horizontal() {
        Rect {
            left: rect.left + CHILD_INDENT * scale,
            ..rect
        }
    } else {
        rect
    }
}

/// Width of the close button of a task button: it is a square, as wide as the button is tall.
pub fn close_width(button: Rect) -> f32 {
    (button.bottom - button.top)
        .min(button.right - button.left)
        .max(0.0)
}

/// The close button of a task button when `slide` (0 to 1) of it has come in from the end
/// nearest the screen edge: the left end on a left bar, the right end on the others.
pub fn close_rect(edge: Edge, button: Rect, slide: f32) -> Rect {
    let width = close_width(button) * slide.clamp(0.0, 1.0);
    if edge == Edge::Left {
        Rect {
            right: button.left + width,
            ..button
        }
    } else {
        Rect {
            left: button.right - width,
            ..button
        }
    }
}

/// What is left of a task button once `close` has slid in: the rest moves away from the screen edge.
pub fn without_close(edge: Edge, button: Rect, close: Rect) -> Rect {
    if edge == Edge::Left {
        Rect {
            left: close.right,
            ..button
        }
    } else {
        Rect {
            right: close.left,
            ..button
        }
    }
}

/// Index of the rect containing the point.
pub fn hit_test(rects: &[Rect], x: f32, y: f32) -> Option<usize> {
    rects
        .iter()
        .position(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A header, its `windows`, and two more buttons in `height` pixels of a bar.
    fn grouped(height: f32, windows: usize) -> (Vec<Rect>, Vec<bool>) {
        let count = windows + 3;
        let rows = layout_buttons(Edge::Right, 200.0, height, 1.0, count);
        let child = (0..count).map(|i| (1..=windows).contains(&i)).collect();
        (rows, child)
    }

    #[test]
    fn a_crowded_group_becomes_tiles() {
        let (mut rows, child) = grouped(300.0, 20);
        assert!(rows[0].bottom - rows[0].top < MIN_ROW);
        tile_rows(Edge::Right, &mut rows, &child, &[], 0, 1.0, 1.0);
        assert!((0..21).all(|at| is_tile(Edge::Right, &rows, at)));
        // Seven fit across: the header and 20 windows fill three lines, so it is one tile wide.
        assert_eq!(rows[0].top, rows[6].top);
        assert!(rows[7].top > rows[0].top);
        assert!((rows[0].right - rows[0].left - (rows[1].right - rows[1].left)).abs() < 0.01);
        for last in [6, 13, 20] {
            assert!((rows[last].right - rows[22].right).abs() < 0.01);
        }
        assert!(rows[22].bottom - rows[22].top >= MIN_ROW);
        assert!(rows[21].top >= rows[20].bottom);
    }

    #[test]
    fn a_header_with_room_to_spare_is_two_tiles_wide() {
        let (mut rows, child) = grouped(90.0, 3);
        tile_rows(Edge::Right, &mut rows, &child, &[], 0, 1.0, 1.0);
        assert_eq!(rows[0].top, rows[3].top);
        assert!(rows[0].right - rows[0].left > 1.9 * (rows[1].right - rows[1].left));
    }

    #[test]
    fn a_group_set_to_tile_does_so_with_room_to_spare() {
        let child: Vec<bool> = (0..6).map(|at| at > 0).collect();
        let full: Vec<Rect> = (0..6)
            .map(|at| Rect {
                left: 0.0,
                top: 31.0 * at as f32,
                right: 196.0,
                bottom: 31.0 * at as f32 + 30.0,
            })
            .collect();
        let tiling = |after, own_title| vec![Tiling { after, own_title }; 6];
        let mut rows = full.clone();
        tile_rows(
            Edge::Right,
            &mut rows,
            &child,
            &tiling(Some(3), false),
            0,
            1.0,
            1.0,
        );
        assert!((0..6).all(|at| is_tile(Edge::Right, &rows, at)));
        let mut rows = full.clone();
        tile_rows(
            Edge::Right,
            &mut rows,
            &child,
            &tiling(Some(3), true),
            0,
            1.0,
            1.0,
        );
        assert!(!is_tile(Edge::Right, &rows, 0) && is_tile(Edge::Right, &rows, 1));
        let mut rows = full.clone();
        tile_rows(
            Edge::Right,
            &mut rows,
            &child,
            &tiling(Some(5), false),
            0,
            1.0,
            1.0,
        );
        assert_eq!(rows, full);
    }

    #[test]
    fn roomy_rows_stay_rows() {
        let (mut rows, child) = grouped(900.0, 5);
        let before = rows.clone();
        tile_rows(Edge::Right, &mut rows, &child, &[], 0, 1.0, 1.0);
        assert_eq!(rows, before);
    }

    #[test]
    fn nothing_leaves_the_room_the_rows_had() {
        let (mut rows, child) = grouped(90.0, 30);
        let end = rows[rows.len() - 1].bottom;
        tile_rows(Edge::Right, &mut rows, &child, &[], 0, 1.0, 1.0);
        assert!(rows.iter().all(|r| r.bottom <= end + 0.5));
    }

    #[test]
    fn the_task_list_splits_the_widgets_and_the_tray_fills_its_own_row() {
        let mut plan = plan_widgets(Edge::Right, 200.0, 1.0, &[[50.0; 3]; 3]);
        plan.rows = vec![(40.0, 1), (40.0, 1), (40.0, 1)];
        plan.squares = vec![1, 2];
        (plan.tasks_at, plan.tray_at) = (Some(1), Some(2));
        let layout = bar_layout_with_plan(
            Edge::Right,
            200.0,
            1000.0,
            1.0,
            3,
            Some(54.0),
            9,
            &plan,
            60.0,
            2.0,
        );
        // Nine icons, then the three widgets.
        assert_eq!(layout.tray.len(), 12);
        let (icons, widgets) = layout.tray.split_at(9);
        let [above, tasks, tray] = [widgets[0], widgets[1], widgets[2]];
        let (start, buttons) = (layout.rows[0], &layout.rows[1..]);
        assert!(above.top >= start.bottom && above.bottom <= tasks.top);
        assert!(buttons
            .iter()
            .all(|b| b.top >= tasks.top && b.bottom <= tasks.bottom));
        assert!(tasks.bottom <= tray.top);
        assert!(icons
            .iter()
            .all(|i| i.top >= tray.top && i.bottom <= tray.bottom));
    }

    fn button() -> Rect {
        Rect {
            left: 10.0,
            top: 100.0,
            right: 190.0,
            bottom: 130.0,
        }
    }

    #[test]
    fn a_listed_widget_keeps_its_layout_in_a_narrow_cell() {
        let views = [(1, [200.0, 90.0, 200.0], true)];
        let narrow = plan_containers(Edge::Left, 120.0, 1.0, &[0], &views);
        assert_eq!(narrow.tiers, [WidgetTier::SideBySide]);
        let sliver = plan_containers(Edge::Left, 60.0, 1.0, &[0], &views);
        assert_eq!(sliver.tiers, [WidgetTier::GlyphOnly]);
    }

    #[test]
    fn the_close_button_slides_in_from_the_screen_edge() {
        let full = close_rect(Edge::Right, button(), 1.0);
        assert_eq!((full.left, full.right), (160.0, 190.0));
        let half = close_rect(Edge::Right, button(), 0.5);
        assert_eq!((half.left, half.right), (175.0, 190.0));
        assert_eq!(close_rect(Edge::Right, button(), 0.0).left, 190.0);
        let left = close_rect(Edge::Left, button(), 1.0);
        assert_eq!((left.left, left.right), (10.0, 40.0));
        assert_eq!(close_rect(Edge::Bottom, button(), 1.0).left, 160.0);
    }

    #[test]
    fn the_rest_of_the_button_moves_away_from_the_screen_edge() {
        let close = close_rect(Edge::Right, button(), 0.5);
        assert_eq!(without_close(Edge::Right, button(), close).right, 175.0);
        let close = close_rect(Edge::Left, button(), 0.5);
        assert_eq!(without_close(Edge::Left, button(), close).left, 25.0);
    }

    #[test]
    fn the_close_button_is_as_wide_as_the_button_is_tall() {
        let full = close_rect(Edge::Right, button(), 1.0);
        assert_eq!(full.right - full.left, full.bottom - full.top);
        let tall = Rect {
            bottom: 400.0,
            ..button()
        };
        assert_eq!(close_width(tall), 180.0);
    }

    #[test]
    fn children_are_indented_on_side_bars_only() {
        assert_eq!(row_rect(Edge::Left, button(), true, 2.0).left, 31.0);
        assert_eq!(row_rect(Edge::Right, button(), true, 1.0).left, 20.5);
        assert_eq!(row_rect(Edge::Left, button(), false, 2.0).left, 10.0);
        assert_eq!(row_rect(Edge::Bottom, button(), true, 2.0).left, 10.0);
    }

    #[test]
    fn horizontal_buttons_run_left_to_right_before_the_clock() {
        let rects = layout_buttons(Edge::Bottom, 1920.0, 40.0, 1.0, 3);
        assert_eq!(rects.len(), 3);
        assert!(rects[0].left < rects[1].left);
        assert!(rects[2].right <= clock_rect(Edge::Bottom, 1920.0, 40.0, 1.0).left);
        assert_eq!(rects[0].right - rects[0].left, 180.0);
    }

    #[test]
    fn many_buttons_shrink_to_fit() {
        let rects = layout_buttons(Edge::Top, 800.0, 40.0, 1.0, 20);
        let clock = clock_rect(Edge::Top, 800.0, 40.0, 1.0);
        assert!(rects.last().unwrap().right <= clock.left);
        assert!(rects[0].right - rects[0].left < 180.0);
    }

    #[test]
    fn vertical_buttons_stack_above_the_clock() {
        let rects = layout_buttons(Edge::Left, 40.0, 1080.0, 1.0, 4);
        assert!(rects[0].top < rects[1].top);
        assert!(rects[3].bottom <= clock_rect(Edge::Left, 40.0, 1080.0, 1.0).top);
        assert_eq!(rects[0].left, 4.0);
    }

    #[test]
    fn a_square_first_button_pushes_the_rest_along() {
        let plain = layout_buttons(Edge::Bottom, 1920.0, 40.0, 1.0, 3);
        let rows = layout_rows(Edge::Bottom, 1920.0, 40.0, 1.0, 4, Some(54.0), 0.0);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].right - rows[0].left, rows[0].bottom - rows[0].top);
        assert_eq!(rows[0].bottom - rows[0].top, 32.0);
        assert!(rows[1].left >= rows[0].right);
        assert!(rows[1].left > plain[0].left);
        assert_eq!(
            layout_rows(Edge::Bottom, 1920.0, 40.0, 1.0, 3, None, 0.0),
            plain
        );
        let side = layout_rows(Edge::Left, 40.0, 600.0, 1.0, 2, Some(54.0), 0.0);
        assert_eq!(side[0].right - side[0].left, 32.0);
        assert!(side[1].top >= side[0].bottom);
        assert!(layout_rows(Edge::Left, 40.0, 600.0, 1.0, 0, Some(54.0), 0.0).is_empty());
    }

    #[test]
    fn the_square_first_button_stops_growing_and_is_centered_on_a_thick_bar() {
        let rows = layout_rows(Edge::Right, 200.0, 1080.0, 1.0, 2, Some(54.0), 0.0);
        assert_eq!(rows[0].right - rows[0].left, 54.0);
        assert_eq!(rows[0].bottom - rows[0].top, 54.0);
        assert_eq!(rows[0].left, 73.0);
        assert!(rows[1].top >= rows[0].bottom);
        let scaled = layout_rows(Edge::Bottom, 1920.0, 200.0, 2.0, 2, Some(54.0), 0.0);
        assert_eq!(scaled[0].bottom - scaled[0].top, 108.0);
        assert_eq!(scaled[0].top, 46.0);
    }

    #[test]
    fn tray_cells_sit_before_the_clock_and_push_the_buttons_back() {
        let plain = layout_buttons(Edge::Bottom, 1920.0, 40.0, 1.0, 3);
        let layout = bar_layout(Edge::Bottom, 1920.0, 40.0, 1.0, 3, None, 4);
        let clock = clock_rect(Edge::Bottom, 1920.0, 40.0, 1.0);
        assert_eq!(layout.tray.len(), 4);
        assert!(layout.tray[3].right <= clock.left);
        assert!(layout.tray[0].left < layout.tray[1].left);
        assert_eq!(layout.tray[0].top, 8.0);
        assert!(layout.rows[2].right <= layout.tray[0].left);
        let none = bar_layout(Edge::Bottom, 1920.0, 40.0, 1.0, 3, None, 0);
        assert_eq!(none.rows, plain);
        assert!(none.tray.is_empty());
    }

    #[test]
    fn bar_widgets_sit_before_the_tray_cells_in_order() {
        let layout = bar_layout_with_widgets(
            Edge::Bottom,
            1920.0,
            40.0,
            1.0,
            3,
            None,
            2,
            &[50.0, 30.0],
            default_clock_extent(Edge::Bottom),
        );
        assert_eq!(layout.tray.len(), 4);
        let (first, second) = (layout.tray[2], layout.tray[3]);
        assert_eq!(first.right - first.left, 50.0);
        assert_eq!(second.right - second.left, 30.0);
        assert!(first.right <= second.left);
        assert!(second.right <= layout.tray[0].left);
        assert!(layout.rows[2].right <= first.left);
    }

    #[test]
    fn bar_widgets_form_one_row_above_the_tray_on_a_side_bar_when_they_fit() {
        let layout = bar_layout_with_widgets(
            Edge::Right,
            200.0,
            1080.0,
            1.0,
            2,
            None,
            3,
            &[40.0, 40.0, 40.0, 40.0],
            default_clock_extent(Edge::Right),
        );
        assert_eq!(layout.tray.len(), 7);
        let row = &layout.tray[3..];
        assert!(row.iter().all(|r| r.top == row[0].top));
        assert!(row.windows(2).all(|w| w[0].right <= w[1].left));
        assert!(row[3].right <= 200.0);
        assert_eq!(row[0].bottom - row[0].top, 28.0);
        assert!(row[0].bottom <= layout.tray[0].top);
        assert!(layout.rows[1].bottom <= row[0].top);
    }

    #[test]
    fn bar_widgets_wrap_to_a_second_row_instead_of_shrinking_on_a_narrow_side_bar() {
        let lengths = [36.0, 32.0, 60.0, 68.0];
        let layout = bar_layout_with_widgets(
            Edge::Right,
            168.0,
            1080.0,
            1.0,
            2,
            None,
            3,
            &lengths,
            default_clock_extent(Edge::Right),
        );
        let row = &layout.tray[3..];
        for (cell, length) in row.iter().zip(lengths) {
            assert!(cell.right - cell.left >= length);
            assert!(cell.right <= 168.0 - 4.0 + 0.01);
        }
        assert!((row[2].right - 164.0).abs() < 0.01);
        assert!((row[3].right - 164.0).abs() < 0.01);
        assert_eq!(row[0].top, row[2].top);
        assert!(row[3].top > row[2].top);
        assert_eq!(row[3].left, row[0].left);
        assert!(row[3].bottom <= layout.tray[0].top);
        assert!(layout.rows[1].bottom <= row[0].top);
    }

    #[test]
    fn widgets_scale_down_to_one_slim_row_before_they_stack() {
        // language, network, volume, battery on a 160 px bar: [side, stacked, icon only]
        let sizes = [
            [26.0, 26.0, 26.0],
            [24.0, 24.0, 24.0],
            [63.0, 38.0, 24.0],
            [63.0, 38.0, 24.0],
        ];
        let plan = plan_widgets(Edge::Right, 160.0, 1.0, &sizes);
        assert_eq!(plan.tier, WidgetTier::SideBySide);
        assert!(plan.factor >= MIN_FACTOR && plan.factor < 1.0);
        assert_eq!(plan.thick, SIDE_THICK * plan.factor);
        let layout = bar_layout_with_plan(
            Edge::Right,
            160.0,
            1080.0,
            1.0,
            2,
            None,
            3,
            &plan,
            default_clock_extent(Edge::Right),
            1.0,
        );
        let row = &layout.tray[3..];
        assert!(row.iter().all(|r| r.top == row[0].top));
        assert!(row[3].right <= 156.0 + 0.01 && row[3].right > 150.0);
        assert!((row[0].bottom - row[0].top - plan.thick).abs() < 0.001);
    }

    #[test]
    fn widgets_stack_when_even_the_smallest_scale_does_not_fit() {
        let sizes = [
            [60.0, 40.0, 24.0],
            [60.0, 40.0, 24.0],
            [60.0, 40.0, 24.0],
            [60.0, 40.0, 24.0],
        ];
        let plan = plan_widgets(Edge::Right, 190.0, 1.0, &sizes);
        assert_eq!(plan.tier, WidgetTier::Stacked);
        assert_eq!(plan.lengths, vec![40.0; 4]);
        assert_eq!(plan.thick, STACKED_THICK);
        assert_eq!(plan.factor, 1.0);
        let layout = bar_layout_with_plan(
            Edge::Right,
            190.0,
            1080.0,
            1.0,
            2,
            None,
            3,
            &plan,
            default_clock_extent(Edge::Right),
            1.0,
        );
        let row = &layout.tray[3..];
        assert!(row.iter().all(|r| r.top == row[0].top));
        assert_eq!(row[0].bottom - row[0].top, STACKED_THICK);
    }

    #[test]
    fn the_layout_tier_follows_the_room() {
        let sizes = [[50.0, 30.0, 24.0], [50.0, 30.0, 24.0]];
        let plan = |width| plan_widgets(Edge::Right, width, 1.0, &sizes);
        assert_eq!(plan(200.0).tier, WidgetTier::SideBySide);
        assert_eq!(plan(200.0).factor, MAX_FACTOR);
        assert!((plan(120.0).factor - 1.10).abs() < 0.001);
        assert_eq!(plan(100.0).tier, WidgetTier::SideBySide);
        assert!((plan(100.0).factor - 0.9).abs() < 0.001);
        assert_eq!(plan(70.0).tier, WidgetTier::Stacked);
        assert_eq!(plan(50.0).tier, WidgetTier::GlyphOnly);
        let bottom = plan_widgets(Edge::Bottom, 50.0, 1.0, &sizes);
        assert_eq!(bottom.tier, WidgetTier::SideBySide);
        assert_eq!(bottom.factor, 1.0);
    }

    #[test]
    fn a_widget_wider_than_a_side_bar_is_shrunk_to_it() {
        let layout = bar_layout_with_widgets(
            Edge::Right,
            60.0,
            1080.0,
            1.0,
            0,
            None,
            0,
            &[90.0],
            default_clock_extent(Edge::Right),
        );
        assert_eq!(layout.tray[0].right - layout.tray[0].left, 52.0);
    }

    #[test]
    fn tray_cells_form_a_grid_above_the_clock_on_a_side_bar() {
        let layout = bar_layout(Edge::Right, 200.0, 1080.0, 1.0, 2, None, 10);
        let clock = clock_rect(Edge::Right, 200.0, 1080.0, 1.0);
        // (200 - 8) / 24 = 8 columns, so 10 icons take two rows.
        assert_eq!(layout.tray.len(), 10);
        assert_eq!(layout.tray[0].top, layout.tray[7].top);
        assert!(layout.tray[8].top > layout.tray[0].top);
        assert!(layout.tray[9].bottom <= clock.top);
        assert!(layout.rows[1].bottom <= layout.tray[0].top);
    }

    #[test]
    fn tray_cells_that_do_not_fit_are_left_out() {
        let layout = bar_layout(Edge::Bottom, 200.0, 40.0, 1.0, 0, None, 50);
        let clock = clock_rect(Edge::Bottom, 200.0, 40.0, 1.0);
        assert!(layout.tray.len() < 50);
        assert!(layout
            .tray
            .iter()
            .all(|c| c.left >= 0.0 && c.right <= clock.left));
    }

    #[test]
    fn the_tray_icon_is_centered_in_its_cell() {
        let cell = Rect {
            left: 10.0,
            top: 0.0,
            right: 34.0,
            bottom: 24.0,
        };
        let icon = tray_icon_rect(cell, 1.0);
        assert_eq!(
            (icon.left, icon.top, icon.right, icon.bottom),
            (14.0, 4.0, 30.0, 20.0)
        );
    }

    #[test]
    fn hit_test_finds_the_button() {
        let rects = layout_buttons(Edge::Bottom, 1920.0, 40.0, 1.0, 2);
        assert_eq!(hit_test(&rects, 10.0, 20.0), Some(0));
        assert_eq!(hit_test(&rects, rects[1].left + 1.0, 20.0), Some(1));
        assert_eq!(hit_test(&rects, 1900.0, 20.0), None);
    }

    #[test]
    fn icon_is_centered_and_title_starts_after_it() {
        let button = Rect {
            left: 10.0,
            top: 4.0,
            right: 190.0,
            bottom: 36.0,
        };
        let icon = icon_rect(button, 1.0);
        assert_eq!(icon.right - icon.left, 16.0);
        assert_eq!(icon.top - button.top, button.bottom - icon.bottom);
        assert!(title_left(button, 1.0) > icon.right);
    }

    #[test]
    fn stripe_sits_on_the_outer_side() {
        let button = Rect {
            left: 4.0,
            top: 10.0,
            right: 196.0,
            bottom: 40.0,
        };
        let (right_stripe, right_rest) = stripe_split(Edge::Right, button, 1.0);
        assert_eq!(right_stripe.right, button.right);
        assert_eq!(right_stripe.right - right_stripe.left, 15.0);
        assert_eq!(right_rest.right, right_stripe.left);
        let (left_stripe, left_rest) = stripe_split(Edge::Left, button, 2.0);
        assert_eq!(left_stripe.left, button.left);
        assert_eq!(left_rest.left, left_stripe.right);
        let (bottom_stripe, _) = stripe_split(Edge::Bottom, button, 1.0);
        assert_eq!(bottom_stripe.bottom, button.bottom);
    }

    #[test]
    fn no_tasks_no_buttons() {
        assert!(layout_buttons(Edge::Bottom, 1920.0, 40.0, 1.0, 0).is_empty());
    }
}

#[cfg(test)]
mod container_tests {
    use super::*;

    #[test]
    fn a_cell_gets_the_richest_form_it_holds() {
        let vpn = |cells| (cells, [150.0, 150.0, 150.0], true);
        let wide = plan_containers(Edge::Right, 200.0, 1.0, &[0], &[vpn(1)]);
        assert_eq!(wide.rows, [(STACKED_THICK, 1)]);
        assert_eq!(wide.tiers, [WidgetTier::SideBySide]);
        let narrow = plan_containers(Edge::Right, 200.0, 1.0, &[0], &[vpn(5)]);
        assert_eq!(narrow.tiers, [WidgetTier::GlyphOnly]);
        let stacked = (3, [70.0, 40.0, 24.0], false);
        let plan = plan_containers(
            Edge::Right,
            200.0,
            1.0,
            &[0, 0, 1],
            &[stacked, stacked, vpn(1)],
        );
        assert_eq!(plan.tiers[0], WidgetTier::Stacked);
        assert_eq!(plan.rows, [(STACKED_THICK, 3), (STACKED_THICK, 1)]);
    }

    #[test]
    fn container_cells_are_equal_and_fill_the_width() {
        let plan = plan_containers(
            Edge::Right,
            200.0,
            1.0,
            &[0, 0, 0],
            &[(3, [24.0; 3], false); 3],
        );
        let layout = bar_layout_with_plan(
            Edge::Right,
            200.0,
            1000.0,
            1.0,
            0,
            None,
            0,
            &plan,
            default_clock_extent(Edge::Right),
            0.0,
        );
        let widths: Vec<f32> = layout.tray.iter().map(|c| c.right - c.left).collect();
        assert_eq!(widths.len(), 3);
        assert!(widths.iter().all(|w| (w - widths[0]).abs() < 0.01));
        assert!((layout.tray[2].right - (200.0 - PAD)).abs() < 0.01);
    }
}
