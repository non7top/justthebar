use std::sync::Arc;

use crate::activity::ActivityState;
use crate::buttons::{
    bar_layout_with_plan, bare_title_left, clock_rect_sized, close_rect, default_clock_extent,
    icon_rect, is_tile, plan_containers, plan_widgets_with_lines, row_rect, stripe_split,
    tile_rows, title_left, tray_icon_rect, without_close, Tiling, WidgetPlan, WidgetTier,
};
use crate::clock::{self, Align, Line, Time};
use crate::config::ButtonStyle;
use crate::icon::Icon;
use crate::theme::{Face, Glow};
use crate::weather;
use crate::widget::{self, ClockFace, WidgetSizes};
use crate::Edge;

/// Font size of a label drawn on an icon, as a factor of the bar's.
const OVERLAY_FONT: f32 = 0.8;

/// Corner radius of a task button in pixels at 100% scale.
pub(crate) const BUTTON_RADIUS: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn rgb(r: f32, g: f32, b: f32) -> Color {
        Color { r, g, b, a: 1.0 }
    }

    /// Parses `#rrggbb`.
    pub fn from_hex(text: &str) -> Result<Color, String> {
        let digits = text
            .strip_prefix('#')
            .filter(|d| d.len() == 6 && d.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(|| format!("color must look like #rrggbb, got \"{text}\""))?;
        let channel = |i: usize| {
            let value = u8::from_str_radix(&digits[i..i + 2], 16).unwrap_or(0);
            f32::from(value) / 255.0
        };
        Ok(Color::rgb(channel(0), channel(2), channel(4)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub rect: Rect,
    pub text: String,
    pub color: Color,
    /// Left for task buttons; the clock lines each choose their own.
    pub align: Align,
    /// Factor on the scene's font size; below 1.0 for text on widgets scaled down to fit.
    pub font_scale: f32,
    /// Horizontal scroll offset in physical pixels when the text overflows `rect`.
    pub scroll_x: f32,
    /// Set for text that goes round when it does not fit: the pixels between the starts of its
    /// two copies, zero until it was measured.
    pub marquee: Option<f32>,
    /// Button index for task/header labels eligible for title scrolling.
    pub button: Option<usize>,
    /// Fades the text as a whole: `color.a` does not reach the colored glyphs of emoji.
    pub opacity: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fill {
    pub rect: Rect,
    pub color: Color,
    /// Cuts the fill to a rounded rectangle, which may be larger than `rect`.
    pub round: Option<Round>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Round {
    pub bounds: Rect,
    pub radius: f32,
    /// Set on a themed button's own fill; an empty one marks a widget's face for the theme.
    pub face: Option<Face>,
}

/// The outline of a rounded rectangle, drawn inside `rect` and over the fills.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub rect: Rect,
    pub radius: f32,
    pub width: f32,
    pub color: Color,
}

/// The part a button plays in a drag in progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drag {
    None,
    /// The button being dragged; drawn faint.
    Source,
    /// A drop here lands before this button.
    Before,
    /// A drop here lands after this button.
    After,
    /// A Ctrl+drag link drop attaches to this button's group.
    Target,
}

impl Drag {
    /// What the `index`th button shows while button `from` is dragged over button `over`.
    pub fn of(index: usize, from: usize, over: Option<usize>) -> Drag {
        if index == from {
            Drag::Source
        } else if over == Some(index) {
            if from < index {
                Drag::After
            } else {
                Drag::Before
            }
        } else {
            Drag::None
        }
    }

    /// What the `index`th button shows while button `from` is Ctrl+dragged over valid target `over`.
    pub fn of_link(index: usize, from: usize, over: Option<usize>) -> Drag {
        if index == from {
            Drag::Source
        } else if over == Some(index) {
            Drag::Target
        } else {
            Drag::None
        }
    }
}

/// The Start button. `frames` is its art (normal, hot, pressed); without art the button is drawn
/// from squares and its title.
#[derive(Debug, Clone, PartialEq)]
pub struct StartView {
    pub frames: Option<[Arc<Icon>; 3]>,
    /// How much of the hot frame is mixed over the normal one, 0 to 1.
    pub blend: f32,
    pub pressed: bool,
    /// Longest side of the art button in pixels at 100% scale.
    pub size: f32,
}

/// What one notification area icon shows.
#[derive(Debug, Clone, PartialEq)]
pub struct TrayView {
    pub icon: Arc<Icon>,
    pub hovered: bool,
}

/// What one widget placed on the bar itself shows.
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetView {
    /// The icon.
    pub symbol: Option<Arc<Icon>>,
    /// Text next to or under the icon (or alone).
    pub label: String,
    /// A second line under the label.
    pub detail: String,
    /// The container row the widget's cell is in and its cell count; none without containers.
    pub row: Option<(usize, usize)>,
    /// Draws the cell's outline, while widgets are being arranged.
    pub outlined: bool,
    /// Shows what a drag is about to place here.
    pub target: bool,
    /// How long the widget is along the bar in each layout, in pixels at 100% scale.
    pub sizes: WidgetSizes,
    /// Height of the icon in pixels at 100% scale, and its width over its height.
    pub icon_size: f32,
    pub icon_aspect: f32,
    /// The label goes on the icon, centered, instead of beside or under it.
    pub label_on_icon: bool,
    /// Draws the line naming the place in red: the panel's title, else the second line.
    pub warn: bool,
    /// The icon goes before the first line, and `detail` under that line.
    pub listed: bool,
    pub hovered: bool,
    /// Set on the clock widget, drawn as lines of text.
    pub clock: Option<ClockFace>,
    /// Set on the Start widget, drawn as the Start button.
    pub start: Option<StartView>,
    /// Set on the weather widget once it has a reading.
    pub panel: Option<PanelView>,
    /// Set on a widget expanded to a square of its picture, which only side bars do.
    pub cover: Option<BigCover>,
    /// Set on a widget that only marks where a part of the bar goes.
    pub part: Option<Part>,
}

/// A widget's panel and the bitmaps of the weather's hours, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelView {
    pub face: widget::Panel,
    pub icons: Vec<Arc<Icon>>,
}

/// The picture of an expanded widget; without one its icon stands in the middle of the square.
#[derive(Debug, Clone, PartialEq)]
pub struct BigCover {
    pub art: Option<Arc<Icon>>,
}

/// What one task button shows.
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonView {
    pub title: String,
    pub active: bool,
    pub hovered: bool,
    /// Folded down to the taskbar; drawn dimmed.
    pub minimized: bool,
    /// Asking for attention; drawn in the flash color.
    pub flashing: bool,
    /// Continuously true while the item requires attention, driving glow/ripple effects smoothly.
    pub attention: bool,
    /// The title changed while the window was not active; drawn with a side stripe.
    pub title_changed: bool,
    /// An activity lifecycle state transition occurred (e.g. Working -> Idle); drawn with an emerald stripe.
    pub status_changed: bool,
    /// Current activity state of the window.
    pub activity: ActivityState,
    /// A window under a group header; indented on side bars.
    pub child: bool,
    /// A group or pin header.
    pub header: bool,
    /// A pin with nothing open: no button is drawn until the pointer is on it.
    pub idle: bool,
    /// An open window of its own, which the close button can close.
    pub closable: bool,
    /// How far the close button has slid in from the screen edge, 0 to 1.
    pub close_slide: f32,
    /// The pointer is on the close button.
    pub close_hot: bool,
    pub drag: Drag,
    /// Visual offset applied to this button while dragging or pushing aside.
    pub offset_x: f32,
    pub offset_y: f32,
    /// Picked-up button: drawn last (on top) with a shadow instead of dimmed.
    pub lifted: bool,
    /// Set on the Start button, which is always the first one.
    pub start: Option<StartView>,
    pub icon: Option<Arc<Icon>>,
    /// Read from a group's windows.
    pub tiling: Tiling,
    /// The effect chosen for a group title, over the theme's.
    pub effect: Option<Arc<str>>,
}

/// An icon to draw into `rect`.
#[derive(Debug, Clone, PartialEq)]
pub struct IconDraw {
    pub rect: Rect,
    pub icon: Arc<Icon>,
    pub opacity: f32,
}

/// Everything a renderer needs to draw one frame, in physical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub background: Color,
    pub font_px: f32,
    pub fills: Vec<Fill>,
    pub strokes: Vec<Stroke>,
    pub icons: Vec<IconDraw>,
    /// Fills over the icons and under the labels.
    pub shades: Vec<Fill>,
    pub labels: Vec<Label>,
    pub hot: Option<HotTrack>,
    /// Set on glass, where text is shadowed and buttons are outlined to stand out from what
    /// shows through; the width of those lines.
    pub edge_line: Option<f32>,
    /// Set on a bar, whose buttons stand out from it; the width of the lines of their edges.
    pub bevel: Option<f32>,
    /// The bordered panels behind listed widgets, which glass shines on.
    pub panels: Vec<Rect>,
    /// Scenes drawn last, each cut to its rectangle: the lists that scroll.
    pub panes: Vec<(Rect, Scene)>,
}

/// The Win7 light on the button under the pointer: a glow that follows it, a gloss and a rim.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HotTrack {
    /// Drawn right after this fill, the button's own, so that stripes and text stay on top.
    pub after: usize,
    pub bounds: Rect,
    pub radius: f32,
    /// Center of the glow.
    pub at: (f32, f32),
    pub tint: Color,
    /// Width of the rim.
    pub line: f32,
}

/// The glow of an icon that has no color of its own.
pub const HOT_PLAIN: Color = Color::rgb(0.60, 0.80, 1.0);

/// The color of an icon, weighted toward its saturated pixels and brightened to full.
pub fn hot_tint(icon: &Icon) -> Color {
    let mut sum = [0u64; 3];
    let mut weights = 0u64;
    for px in icon.bgra.as_chunks::<4>().0 {
        let (b, g, r) = (u64::from(px[0]), u64::from(px[1]), u64::from(px[2]));
        let weight = r.max(g).max(b) - r.min(g).min(b);
        sum[0] += r * weight;
        sum[1] += g * weight;
        sum[2] += b * weight;
        weights += weight;
    }
    let top = sum.into_iter().max().unwrap_or(0);
    // Under this average saturation the icon is grey.
    if top == 0 || weights < 8 * u64::from(icon.width) * u64::from(icon.height) {
        return HOT_PLAIN;
    }
    let channel = |v: u64| v as f32 / top as f32;
    Color::rgb(channel(sum[0]), channel(sum[1]), channel(sum[2]))
}

/// How much of the bar color covers what is behind an Aero bar.
const AERO_TINT: f32 = 0.2;

/// White laid over the glass at its brightest; more of it reads as fog.
const AERO_SHEEN: f32 = 0.04;

/// Strips that make up the sheen of a side bar.
const AERO_STRIPS: u32 = 32;

/// The faintest a title is drawn on glass; a minimized one is unreadable below it.
const AERO_TEXT: f32 = 0.75;

/// Where the emoji of `text` are, as (start, length) in UTF-16 units. They are pictures, so on
/// glass they get no shadow, like the icons.
pub fn emoji_ranges(text: &str) -> Vec<(u32, u32)> {
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    let mut at = 0;
    for c in text.chars() {
        let len = c.len_utf16() as u32;
        let picture = matches!(
            c,
            '\u{231a}'..='\u{23ff}'
                | '\u{2600}'..='\u{27bf}'
                | '\u{2b00}'..='\u{2bff}'
                | '\u{1f000}'..='\u{1faff}'
        );
        // What only changes or joins the emoji before it.
        let tail = matches!(c, '\u{fe0f}' | '\u{200d}' | '\u{20e3}');
        match ranges.last_mut() {
            Some((start, n)) if *start + *n == at && (picture || tail) => *n += len,
            _ if picture => ranges.push((at, len)),
            _ => {}
        }
        at += len;
    }
    ranges
}

impl Scene {
    /// Lights the button filling `bounds`, around the pointer at `at` or else its middle.
    pub fn hot_track(&mut self, bounds: Rect, at: Option<(f32, f32)>, tint: Color, scale: f32) {
        let own = |f: &Fill| f.rect == bounds && f.round.is_some_and(|r| r.bounds == bounds);
        let Some(after) = self.fills.iter().position(own) else {
            return;
        };
        let Some(round) = self.fills[after].round else {
            return;
        };
        let tint = match round.face.map_or(Glow::Icon, |f| f.glow) {
            Glow::Icon => tint,
            Glow::Color(color) => color,
            Glow::None => return,
        };
        let middle = (
            (bounds.left + bounds.right) / 2.0,
            (bounds.top + bounds.bottom) / 2.0,
        );
        self.hot = Some(HotTrack {
            after,
            bounds,
            radius: round.radius,
            at: at.unwrap_or(middle),
            tint,
            line: scale.round().max(1.0),
        });
    }

    /// Turns the flat background into glass: tinted, a gloss on the upper half (a sheen fading
    /// from the left on a side bar) and a bright line on the edge that faces the desktop. The see-through itself is the window's.
    pub fn apply_aero(&mut self, edge: Edge, width: f32, height: f32, scale: f32) {
        self.background.a = AERO_TINT;
        self.edge_line = Some(scale.round().max(1.0));
        for label in &mut self.labels {
            label.color.a = label.color.a.max(AERO_TEXT);
        }
        let bar = Rect {
            left: 0.0,
            top: 0.0,
            right: width,
            bottom: height,
        };
        let line = scale.round().max(1.0);
        let shine = match edge {
            Edge::Bottom => Rect {
                bottom: line,
                ..bar
            },
            Edge::Top => Rect {
                top: height - line,
                ..bar
            },
            Edge::Right => Rect { right: line, ..bar },
            Edge::Left => Rect {
                left: width - line,
                ..bar
            },
        };
        let white = |a| Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a,
        };
        let mut glass: Vec<Fill> = if edge.is_horizontal() {
            vec![Fill {
                rect: Rect {
                    bottom: (height / 2.0).round(),
                    ..bar
                },
                color: white(AERO_SHEEN),
                round: None,
            }]
        } else {
            // Whole-pixel borders, so that neighbouring strips leave no seam.
            let border = |i: u32| (width * 0.7 * i as f32 / AERO_STRIPS as f32).round();
            (0..AERO_STRIPS)
                .map(|i| Fill {
                    rect: Rect {
                        left: border(i),
                        right: border(i + 1),
                        ..bar
                    },
                    color: white(AERO_SHEEN * (1.0 - i as f32 / AERO_STRIPS as f32)),
                    round: None,
                })
                .collect()
        };
        glass.push(Fill {
            rect: shine,
            color: white(0.35),
            round: None,
        });
        // First, so that buttons and icons are drawn over the glass.
        self.fills.splice(0..0, glass);
    }
}

/// A widget panel's face.
const PANEL_FILL: f32 = 0.10;
pub(crate) const PANEL_HOVERED: f32 = 0.17;

/// The top, bottom, left and right lines inside `rect`.
fn edges(rect: Rect, line: f32) -> [Rect; 4] {
    [
        Rect {
            bottom: rect.top + line,
            ..rect
        },
        Rect {
            top: rect.bottom - line,
            ..rect
        },
        Rect {
            right: rect.left + line,
            ..rect
        },
        Rect {
            left: rect.right - line,
            ..rect
        },
    ]
}

/// How faint a minimized window's icon and title are drawn.
const MINIMIZED_OPACITY: f32 = 0.5;

/// How faint the button under the mouse button is drawn while it is dragged.
pub(crate) const DRAGGED_OPACITY: f32 = 0.4;

/// The line that shows where a dragged button will land.
const DROP_LINE: Color = Color {
    r: 0.35,
    g: 0.75,
    b: 1.0,
    a: 1.0,
};

/// The close button of a task button, and while the pointer is on it.
const CLOSE_NORMAL: Color = Color {
    r: 0.75,
    g: 0.20,
    b: 0.20,
    a: 0.85,
};
const CLOSE_HOT: Color = Color {
    r: 0.92,
    g: 0.25,
    b: 0.25,
    a: 1.0,
};

/// The squares of the drawn Start button.
const START_MARK: Color = DROP_LINE;

/// The largest rect of the aspect ratio `width` x `height` that fits in `rect`, centered.
fn fit(rect: Rect, width: u32, height: u32) -> Rect {
    let (rw, rh) = (rect.right - rect.left, rect.bottom - rect.top);
    if width == 0 || height == 0 || rw <= 0.0 || rh <= 0.0 {
        return rect;
    }
    let ratio = (rw / width as f32).min(rh / height as f32);
    let (w, h) = (width as f32 * ratio, height as f32 * ratio);
    let left = rect.left + (rw - w) / 2.0;
    let top = rect.top + (rh - h) / 2.0;
    Rect {
        left,
        top,
        right: left + w,
        bottom: top + h,
    }
}

/// The size of the Start button when it is drawn from art (always the first button).
pub fn start_art_size(buttons: &[ButtonView]) -> Option<f32> {
    let start = buttons.first()?.start.as_ref()?;
    start.frames.as_ref().map(|_| start.size)
}

/// Lays out a bar of `width` x `height` pixels; `scale` is dpi / 96.
#[allow(clippy::too_many_arguments)]
pub fn build_scene(
    edge: Edge,
    width: f32,
    height: f32,
    scale: f32,
    background: Color,
    (hour, minute): (u16, u16),
    buttons: &[ButtonView],
    tray: &[TrayView],
) -> Scene {
    let lines = clock::render(clock::DEFAULT_FORMAT, &Time::hm(hour, minute));
    build_scene_with_widgets(
        edge,
        width,
        height,
        scale,
        background,
        &lines,
        default_clock_extent(edge),
        buttons,
        tray,
        &[],
        ButtonStyle::default(),
    )
}

/// Behind the titles over an expanded cover, to keep them readable on any picture.
const COVER_SHADE: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.6,
};
const DROP_MARK: Color = Color {
    r: 0.25,
    g: 0.65,
    b: 1.0,
    a: 1.0,
};
const MAX_CELL_FACTOR: f32 = 1.6;

/// How much a widget's content can be enlarged to fill its cell.
fn cell_factor(cell: Rect, scale: f32, tier: WidgetTier, view: &WidgetView) -> f32 {
    // A listed widget and the parts of the bar are not enlarged.
    if view.listed || view.clock.is_some() || view.start.is_some() {
        return 1.0;
    }
    let (length, height) = match tier {
        WidgetTier::SideBySide => (view.sizes.side, view.icon_size + 2.0 * widget::PAD),
        WidgetTier::Stacked => (view.sizes.stacked, widget::STACKED_THICK),
        WidgetTier::GlyphOnly => (view.sizes.compact, view.icon_size + 2.0 * widget::PAD),
    };
    let wide = (cell.right - cell.left) / (length * scale).max(1.0);
    let tall = (cell.bottom - cell.top) / (height * scale).max(1.0);
    wide.min(tall).clamp(1.0, MAX_CELL_FACTOR)
}

/// The part of the bar a widget stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Tray,
    Tasks,
}

/// How the widgets are laid out: by their rows when they are in containers, else flowing.
pub fn widget_plan(edge: Edge, width: f32, scale: f32, widgets: &[WidgetView]) -> WidgetPlan {
    let sizes: Vec<[f32; 3]> = widgets.iter().map(|w| w.sizes.array()).collect();
    let part = |part| widgets.iter().position(|w| w.part == Some(part));
    let (tray_at, tasks_at) = (part(Part::Tray), part(Part::Tasks));
    // A square cover and a part of the bar each have a row of their own.
    let squares: Vec<usize> = (0..widgets.len())
        .filter(|&at| widgets[at].cover.is_some() || widgets[at].part.is_some())
        .filter(|_| !edge.is_horizontal())
        .collect();
    if widgets.iter().all(|w| w.row.is_none()) {
        // Parts of the bar do not fit the thickness of the others.
        let room = width - 2.0 * widget::PAD * scale;
        let lines: Vec<f32> = widgets
            .iter()
            .map(|w| {
                let panel = w.panel.as_ref();
                let panel = panel.filter(|_| room >= widget::MIN_PANEL_WIDTH * scale);
                if let Some(panel) = panel {
                    panel.face.thick()
                } else if w.listed || w.clock.is_some() || w.start.is_some() {
                    widget::LINE_THICK
                } else {
                    0.0
                }
            })
            .collect();
        let mut plan = plan_widgets_with_lines(edge, width, scale, &sizes, &lines);
        plan.squares = squares;
        (plan.tray_at, plan.tasks_at) = (tray_at, tasks_at);
        return plan;
    }
    let views: Vec<(usize, [f32; 3], bool)> = widgets
        .iter()
        .zip(&sizes)
        .map(|(w, size)| {
            let cells = w.row.map_or(1, |(_, cells)| cells);
            (cells, *size, w.listed)
        })
        .collect();
    let rows: Vec<usize> = widgets
        .iter()
        .map(|w| w.row.map_or(0, |(row, _)| row))
        .collect();
    let mut plan = plan_containers(edge, width, scale, &rows, &views);
    plan.squares = squares;
    (plan.tray_at, plan.tasks_at) = (tray_at, tasks_at);
    let mut at = 0;
    for (i, view) in widgets.iter().enumerate() {
        at += usize::from(i > 0 && rows[i] != rows[i - 1]);
        if let Some(clock) = &view.clock {
            plan.rows[at].0 = plan.rows[at].0.max(clock.tall as f32);
        }
        if let Some(panel) = &view.panel {
            let thick = panel.face.thick();
            let cells = plan.rows[at].1.max(1) as f32;
            let gaps = widget::GAP * scale * (cells - 1.0);
            let cell = (width - 2.0 * widget::PAD * scale - gaps) / cells;
            let wide = |room: f32| room >= widget::MIN_PANEL_WIDTH * scale;
            if cells == 1.0 {
                if wide(cell) {
                    plan.rows[at].0 = plan.rows[at].0.max(thick);
                }
            // Beside others the panel flies over them, but not while cells are being dragged.
            } else if !edge.is_horizontal()
                && !view.outlined
                && wide(width - 2.0 * widget::PAD * scale)
            {
                plan.flags.push((i, thick));
            }
        }
        if let Some(start) = &view.start {
            // As on its own: the art's size, but never wider than its cell.
            let cells = plan.rows[at].1.max(1) as f32;
            let room = (width / scale - 2.0 * widget::PANEL_PAD - widget::CELL_GAP * (cells - 1.0))
                / cells;
            plan.rows[at].0 = plan.rows[at].0.max(room.min(start.size));
        }
    }
    plan
}

/// A window as a tile: its icon, or the start of its title when the group hides icons. The tile of
/// a group header has the group's icon and how many `windows` it holds.
#[allow(clippy::too_many_arguments)]
fn draw_tile(
    fills: &mut Vec<Fill>,
    icons: &mut Vec<IconDraw>,
    labels: &mut Vec<Label>,
    rect: Rect,
    scale: f32,
    button: &ButtonView,
    at: usize,
    windows: Option<usize>,
) {
    let marker = match (button.status_changed, button.title_changed) {
        (true, _) => Some(Color::rgb(0.20, 0.82, 0.38)),
        (_, true) => Some(Color::rgb(1.0, 0.35, 0.0)),
        _ => None,
    };
    if let Some(color) = marker {
        fills.push(Fill {
            rect: Rect {
                top: rect.bottom - 4.0 * scale,
                ..rect
            },
            color,
            round: None,
        });
    }
    let opacity = if button.minimized {
        MINIMIZED_OPACITY
    } else {
        1.0
    };
    let text = |rect: Rect, text: String| Label {
        rect,
        text,
        color: Color {
            a: opacity,
            ..Color::rgb(1.0, 1.0, 1.0)
        },
        align: Align::Center,
        font_scale: 1.0,
        scroll_x: 0.0,
        marquee: None,
        opacity: 1.0,
        button: Some(at),
    };
    if let Some(icon) = &button.icon {
        let side = (16.0 * scale).min(rect.bottom - rect.top);
        let middle = match windows {
            Some(_) => rect.left + (rect.right - rect.left) * 0.3,
            None => (rect.left + rect.right) / 2.0,
        };
        let left = middle - side / 2.0;
        let top = (rect.top + rect.bottom - side) / 2.0;
        icons.push(IconDraw {
            rect: Rect {
                left,
                top,
                right: left + side,
                bottom: top + side,
            },
            icon: Arc::clone(icon),
            opacity,
        });
        if let Some(windows) = windows {
            let rest = Rect {
                left: left + side,
                ..rect
            };
            labels.push(text(rest, windows.to_string()));
        }
        return;
    }
    let shown = match windows {
        Some(windows) => windows.to_string(),
        None => button.title.trim_start().chars().take(2).collect(),
    };
    labels.push(text(rect, shown));
}

/// The Start art in `rect`: pressed, or the hot frame mixed over the normal one.
fn draw_start(icons: &mut Vec<IconDraw>, rect: Rect, start: &StartView, frames: &[Arc<Icon>; 3]) {
    let mut draw = |frame: &Arc<Icon>, opacity: f32| {
        icons.push(IconDraw {
            rect: fit(rect, frame.width, frame.height),
            icon: Arc::clone(frame),
            opacity,
        });
    };
    if start.pressed {
        draw(&frames[2], 1.0);
    } else {
        draw(&frames[0], 1.0);
        if start.blend > 0.0 {
            draw(&frames[1], start.blend.min(1.0));
        }
    }
}

/// The four squares of a Start button without art.
fn start_mark(mark: Rect, scale: f32) -> [Fill; 4] {
    let half = (mark.right - mark.left) / 2.0;
    let gap = scale.max(1.0);
    [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|(col, row)| {
        let left = mark.left + col * half + if col > 0.0 { gap / 2.0 } else { 0.0 };
        let top = mark.top + row * half + if row > 0.0 { gap / 2.0 } else { 0.0 };
        Fill {
            rect: Rect {
                left,
                top,
                right: left + half - gap / 2.0,
                bottom: top + half - gap / 2.0,
            },
            color: START_MARK,
            round: None,
        }
    })
}

/// Segoe UI's digits are about this wide, in ems; small text is shrunk by it to fit its column.
const WARN_TEXT: Color = Color::rgb(1.0, 0.42, 0.42);
const METER_FILL: Color = Color::rgb(0.3, 0.75, 1.0);
const METER_OVER: Color = Color::rgb(1.0, 0.72, 0.2);
const METER_FULL: Color = Color::rgb(1.0, 0.42, 0.42);
const DIGIT_EM: f32 = 0.55;
const HOUR_FONT: f32 = 0.85;
const FONT_PX: f32 = 14.0;

/// Whether `cell` on a side bar holds a panel `thick` pixels high at 100% scale.
fn holds_panel(edge: Edge, cell: Rect, scale: f32, thick: f32) -> bool {
    !edge.is_horizontal()
        && cell.right - cell.left >= widget::MIN_PANEL_WIDTH * scale
        // Rounding in the layout must not cost the panel its place.
        && cell.bottom - cell.top >= thick * scale - 0.5
}

fn draw_panel(
    fills: &mut Vec<Fill>,
    icons: &mut Vec<IconDraw>,
    labels: &mut Vec<Label>,
    cell: Rect,
    scale: f32,
    symbol: &Arc<Icon>,
    panel: &PanelView,
) {
    match &panel.face {
        widget::Panel::Weather(face) => {
            let hours = (face, panel.icons.as_slice());
            draw_weather(icons, labels, cell, scale, symbol, hours);
        }
        widget::Panel::Meters(meters) => draw_meters(fills, labels, cell, scale, meters),
    }
}

/// Each meter's name and figure over its bar, with its note under it.
fn draw_meters(
    fills: &mut Vec<Fill>,
    labels: &mut Vec<Label>,
    cell: Rect,
    scale: f32,
    meters: &[widget::Meter],
) {
    let height: f32 = meters
        .iter()
        .map(|m| {
            widget::METER_ROW
                + if m.note.is_empty() {
                    0.0
                } else {
                    widget::HOUR_LINE
                }
        })
        .sum();
    let mut top = (cell.top + cell.bottom - height * scale) / 2.0;
    let pad = 2.0 * widget::PAD * scale;
    let (left, right) = (cell.left + pad, cell.right - pad);
    let line = widget::HOUR_LINE * scale;
    for meter in meters {
        let opacity = if meter.stale { 0.5 } else { 1.0 };
        let text = |top: f32, words: &str, align| Label {
            rect: Rect {
                left,
                right,
                top,
                bottom: top + line,
            },
            text: words.to_string(),
            color: Color::rgb(1.0, 1.0, 1.0),
            align,
            font_scale: HOUR_FONT,
            scroll_x: 0.0,
            marquee: None,
            opacity,
            button: None,
        };
        labels.push(text(top, &meter.name, Align::Left));
        labels.push(text(top, &meter.value, Align::Right));
        let bar = Rect {
            left,
            right,
            top: top + line + scale,
            bottom: top + line + 5.0 * scale,
        };
        let part = |percent: u8| left + (right - left) * f32::from(percent.min(100)) / 100.0;
        let color = match meter.mark {
            _ if meter.fill >= 90 => METER_FULL,
            Some(mark) if meter.fill > mark => METER_OVER,
            _ => METER_FILL,
        };
        let mut fill = |rect: Rect, color: Color| {
            fills.push(Fill {
                rect,
                color: Color {
                    a: color.a * opacity,
                    ..color
                },
                round: None,
            });
        };
        fill(
            bar,
            Color {
                a: 0.2,
                ..Color::rgb(1.0, 1.0, 1.0)
            },
        );
        fill(
            Rect {
                right: part(meter.fill),
                ..bar
            },
            color,
        );
        if let Some(mark) = meter.mark {
            let at = part(mark);
            fill(
                Rect {
                    left: at - scale,
                    right: at + scale,
                    top: bar.top - scale,
                    bottom: bar.bottom + scale,
                },
                Color::rgb(1.0, 1.0, 1.0),
            );
        }
        top += widget::METER_ROW * scale;
        if !meter.note.is_empty() {
            labels.push(text(top - 2.0 * scale, &meter.note, Align::Left));
            top += line;
        }
    }
}

/// The icon with the temperature and town beside it, and the hours in columns below.
fn draw_weather(
    icons: &mut Vec<IconDraw>,
    labels: &mut Vec<Label>,
    cell: Rect,
    scale: f32,
    symbol: &Arc<Icon>,
    (face, frames): (&weather::Panel, &[Arc<Icon>]),
) {
    let pad = widget::PAD * scale;
    let line = widget::LABEL_LINE * scale;
    let small = widget::HOUR_LINE * scale;
    let height = widget::PANEL_THICK * scale;
    let top = (cell.top + cell.bottom - height) / 2.0 + pad;
    let (left, right) = (cell.left + pad, cell.right - pad);
    let text = |rect: Rect, text: &str, align, font_scale| Label {
        rect,
        text: text.to_string(),
        color: Color::rgb(1.0, 1.0, 1.0),
        align,
        font_scale,
        scroll_x: 0.0,
        marquee: None,
        opacity: 1.0,
        button: None,
    };
    let size = 2.0 * line;
    icons.push(IconDraw {
        rect: Rect {
            left,
            top,
            right: left + size,
            bottom: top + size,
        },
        icon: Arc::clone(symbol),
        opacity: 1.0,
    });
    let words = &face.title;
    let rect = Rect {
        left: left + size + widget::GAP * scale,
        right,
        top: top + (size - line) / 2.0,
        bottom: top + (size + line) / 2.0,
    };
    let wide = words.chars().count() as f32 * DIGIT_EM * FONT_PX * scale;
    let shrunk = ((rect.right - rect.left) / wide.max(1.0)).clamp(HOUR_FONT, 1.0);
    labels.push(text(rect, words, Align::Left, shrunk));
    let hours_top = top + size + widget::GAP * scale;
    let fits = ((right - left) / (widget::MIN_HOUR_WIDTH * scale)) as usize;
    let shown = fits.clamp(1, 5);
    let column = (right - left) / shown as f32;
    let shrunk = |words: &str| {
        let wide = words.chars().count() as f32 * DIGIT_EM * FONT_PX * scale;
        (column / wide.max(1.0)).min(HOUR_FONT)
    };
    let hours = face.hours.iter().zip(frames);
    for (i, (hour, icon)) in hours.take(shown).enumerate() {
        let left = left + i as f32 * column;
        let right = left + column;
        let row = |top: f32| Rect {
            left,
            right,
            top,
            bottom: top + small,
        };
        let icon_top = hours_top + small;
        let side = (widget::HOUR_ICON * scale).min(column);
        labels.push(text(
            row(hours_top),
            &hour.time,
            Align::Center,
            shrunk(&hour.time),
        ));
        icons.push(IconDraw {
            rect: Rect {
                left: (left + right - side) / 2.0,
                right: (left + right + side) / 2.0,
                top: icon_top,
                bottom: icon_top + side,
            },
            icon: Arc::clone(icon),
            opacity: 1.0,
        });
        labels.push(text(
            row(icon_top + widget::HOUR_ICON * scale),
            &hour.temperature,
            Align::Center,
            shrunk(&hour.temperature),
        ));
    }
}

/// The clock's lines, sharing the height of `rect`.
fn clock_labels(rect: Rect, lines: &[Line], font_scale: f32) -> impl Iterator<Item = Label> + '_ {
    let row = (rect.bottom - rect.top) / lines.len().max(1) as f32;
    lines.iter().enumerate().map(move |(i, line)| Label {
        rect: Rect {
            top: rect.top + i as f32 * row,
            bottom: rect.top + (i + 1) as f32 * row,
            ..rect
        },
        text: line.text.clone(),
        color: Color::rgb(1.0, 1.0, 1.0),
        align: line.align,
        font_scale,
        scroll_x: 0.0,
        marquee: None,
        opacity: 1.0,
        button: None,
    })
}

/// Like `build_scene`, with widgets on the bar itself, just before the tray cells, and the clock
/// as `clock` lines taking `clock_extent` pixels (at 100% scale) along the bar.
#[allow(clippy::too_many_arguments)]
pub fn build_scene_with_widgets(
    edge: Edge,
    width: f32,
    height: f32,
    scale: f32,
    background: Color,
    clock: &[Line],
    clock_extent: f32,
    buttons: &[ButtonView],
    tray: &[TrayView],
    widgets: &[WidgetView],
    style: ButtonStyle,
) -> Scene {
    let white = Color::rgb(1.0, 1.0, 1.0);
    let mut fills = Vec::new();
    let mut icons = Vec::new();
    let mut shades = Vec::new();
    let clock_box = clock_rect_sized(edge, width, height, scale, clock_extent);
    let mut labels: Vec<Label> = clock_labels(clock_box, clock, 1.0).collect();
    let plan = widget_plan(edge, width, scale, widgets);
    let mut panels = Vec::new();
    let mut layout = bar_layout_with_plan(
        edge,
        width,
        height,
        scale,
        buttons.len(),
        start_art_size(buttons),
        tray.len(),
        &plan,
        clock_extent,
        style.gap(),
    );
    let children: Vec<bool> = buttons.iter().map(|b| b.child).collect();
    let fixed = usize::from(start_art_size(buttons).is_some());
    let tiling: Vec<Tiling> = buttons.iter().map(|b| b.tiling).collect();
    tile_rows(
        edge,
        &mut layout.rows,
        &children,
        &tiling,
        fixed,
        scale,
        style.gap(),
    );
    let layout_width: Vec<f32> = layout.rows.iter().map(|r| r.right - r.left).collect();
    let tiled: Vec<bool> = (0..layout.rows.len())
        .map(|at| is_tile(edge, &layout.rows, at))
        .collect();
    for (cell, view) in layout.tray.iter().zip(tray) {
        if view.hovered {
            fills.push(Fill {
                rect: *cell,
                color: Color { a: 0.22, ..white },
                round: None,
            });
        }
        icons.push(IconDraw {
            rect: tray_icon_rect(*cell, scale),
            icon: Arc::clone(&view.icon),
            opacity: 1.0,
        });
    }
    let first_widget = layout.tray.len().saturating_sub(widgets.len());
    for (at, (cell, view)) in layout.tray[first_widget..].iter().zip(widgets).enumerate() {
        let tier = plan.tiers.get(at).copied().unwrap_or(plan.tier);
        let panel = view
            .panel
            .as_ref()
            .filter(|panel| holds_panel(edge, *cell, scale, panel.face.thick()));
        let faced = (view.listed || panel.is_some()) && view.row.is_some();
        // A rounded face like a task button's, so that it gets the same edges and hover glow.
        let radius = BUTTON_RADIUS * scale;
        let face = Color {
            a: if view.hovered {
                PANEL_HOVERED
            } else {
                PANEL_FILL
            },
            ..white
        };
        let flag = layout.flags.iter().find(|f| f.0 == first_widget + at);
        if let Some(&(_, flag)) = flag {
            // The pole runs into the flag, square where they meet.
            let (mut pole, mut bounds) = (*cell, *cell);
            let near = 2.0 * widget::CELL_GAP * scale;
            if flag.bottom <= cell.top && cell.top - flag.bottom <= near {
                pole.top = flag.bottom;
                bounds.top = flag.bottom - radius;
            } else if flag.top >= cell.bottom && flag.top - cell.bottom <= near {
                pole.bottom = flag.top;
                bounds.bottom = flag.top + radius;
            }
            panels.extend([*cell, flag]);
            for (rect, bounds) in [(pole, bounds), (flag, flag)] {
                fills.push(Fill {
                    rect,
                    color: face,
                    round: Some(Round {
                        bounds,
                        radius,
                        face: Some(Face::default()),
                    }),
                });
            }
            if let (Some(symbol), Some(panel)) = (&view.symbol, &view.panel) {
                let title = labels.len();
                draw_panel(
                    &mut fills,
                    &mut icons,
                    &mut labels,
                    flag,
                    scale,
                    symbol,
                    panel,
                );
                if view.warn {
                    labels[title].color = WARN_TEXT;
                }
            }
        } else if faced {
            panels.push(*cell);
            fills.push(Fill {
                rect: *cell,
                color: face,
                round: Some(Round {
                    bounds: *cell,
                    radius,
                    face: Some(Face::default()),
                }),
            });
        }
        if view.outlined {
            fills.push(Fill {
                rect: *cell,
                color: Color { a: 0.10, ..white },
                round: None,
            });
        }
        if view.target {
            // The drop target has to stand out from the outlines around it.
            fills.push(Fill {
                rect: *cell,
                color: Color {
                    a: 0.55,
                    ..DROP_MARK
                },
                round: None,
            });
            for rect in edges(*cell, 2.0 * scale) {
                fills.push(Fill {
                    rect,
                    color: DROP_MARK,
                    round: None,
                });
            }
        } else if view.hovered
            && !faced
            && flag.is_none()
            && view.part.is_none()
            && view.start.as_ref().is_none_or(|s| s.frames.is_none())
        {
            fills.push(Fill {
                rect: *cell,
                color: Color { a: 0.22, ..white },
                round: None,
            });
        }
        if let Some(start) = &view.start {
            let (width, height) = (cell.right - cell.left, cell.bottom - cell.top);
            match &start.frames {
                Some(frames) => {
                    let side = (start.size * scale).min(width).min(height);
                    let (left, top) = (cell.left + (width - side) / 2.0, cell.top);
                    let top = top + (height - side) / 2.0;
                    let square = Rect {
                        left,
                        top,
                        right: left + side,
                        bottom: top + side,
                    };
                    draw_start(&mut icons, square, start, frames);
                }
                None => fills.extend(start_mark(tray_icon_rect(*cell, scale), scale)),
            }
            continue;
        }
        if let Some(clock) = &view.clock {
            let mut rect = *cell;
            if !edge.is_horizontal() {
                // Kept together in the middle of a row made taller by its neighbours.
                let spare = (cell.bottom - cell.top - clock.tall as f32 * scale).max(0.0);
                rect.top += spare / 2.0;
                rect.bottom -= spare / 2.0;
            }
            let text = (view.sizes.compact * scale).max(1.0);
            let shrink = ((cell.right - cell.left) / text).min(1.0);
            labels.extend(clock_labels(rect, &clock.lines, shrink));
            continue;
        }
        if let Some(big) = view.cover.as_ref().filter(|_| !edge.is_horizontal()) {
            // The margin is where the hover glow of the panel shows.
            let inset = widget::GAP * scale;
            let square = Rect {
                left: cell.left + inset,
                top: cell.top + inset,
                right: cell.right - inset,
                bottom: cell.bottom - inset,
            };
            let art = big.art.as_ref().map(|art| IconDraw {
                rect: fit(square, art.width, art.height),
                icon: Arc::clone(art),
                opacity: 1.0,
            });
            let note = view.symbol.as_ref().map(|symbol| {
                let half = widget::COVER * scale / 2.0;
                let x = (square.left + square.right) / 2.0;
                let y = (square.top + square.bottom) / 2.0;
                IconDraw {
                    rect: Rect {
                        left: x - half,
                        top: y - half,
                        right: x + half,
                        bottom: y + half,
                    },
                    icon: Arc::clone(symbol),
                    opacity: 1.0,
                }
            });
            icons.extend(art.or(note));
            let texts: Vec<&String> = [&view.label, &view.detail]
                .into_iter()
                .filter(|t| !t.is_empty())
                .collect();
            if texts.is_empty() {
                continue;
            }
            let line = widget::LABEL_LINE * scale;
            let pad = widget::PAD * scale;
            let strip = Rect {
                top: square.bottom - texts.len() as f32 * line - 2.0 * pad,
                ..square
            };
            shades.push(Fill {
                rect: strip,
                color: COVER_SHADE,
                round: None,
            });
            for (i, text) in texts.into_iter().enumerate() {
                let top = strip.top + pad + i as f32 * line;
                labels.push(Label {
                    rect: Rect {
                        left: strip.left + 2.0 * pad,
                        right: strip.right - 2.0 * pad,
                        top,
                        bottom: top + line,
                    },
                    text: text.clone(),
                    color: white,
                    align: Align::Left,
                    font_scale: 1.0,
                    scroll_x: 0.0,
                    marquee: Some(0.0),
                    opacity: 1.0,
                    button: None,
                });
            }
            continue;
        }
        let has_label = !view.label.is_empty();
        // A widget in a container grows with its cell.
        let factor = match view.row {
            Some(_) => cell_factor(*cell, scale, tier, view),
            None => plan.factor,
        };
        let pad = widget::PAD * scale * factor;
        let Some(symbol) = &view.symbol else {
            if has_label {
                let mut rect = *cell;
                if tier == WidgetTier::Stacked {
                    // Text alone sits on the row of the icons of the other widgets.
                    rect.top = cell.top + widget::PAD * scale;
                    rect.bottom = rect.top + widget::ICON * scale;
                }
                labels.push(Label {
                    rect,
                    text: view.label.clone(),
                    color: white,
                    align: Align::Center,
                    font_scale: factor,
                    scroll_x: 0.0,
                    marquee: None,
                    opacity: 1.0,
                    button: None,
                });
            }
            continue;
        };
        if let Some(panel) = panel.filter(|_| flag.is_none()) {
            let title = labels.len();
            draw_panel(
                &mut fills,
                &mut icons,
                &mut labels,
                *cell,
                scale,
                symbol,
                panel,
            );
            if view.warn {
                labels[title].color = WARN_TEXT;
            }
            continue;
        }
        if view.listed && tier != WidgetTier::GlyphOnly {
            let size = (view.icon_size * scale).min(cell.bottom - cell.top);
            let line = widget::LABEL_LINE * scale;
            let lines = if view.detail.is_empty() { 1.0 } else { 2.0 };
            let left = cell.left + widget::PAD * scale;
            let top = (cell.top + cell.bottom - lines * line) / 2.0;
            let beside = view
                .detail
                .strip_prefix(widget::BESIDE_ARROW)
                .map(str::trim_start);
            // A picture larger than a line stands beside both, unless an arrow goes under it.
            let icon_top = if size > line && beside.is_none() {
                (cell.top + cell.bottom - size) / 2.0
            } else {
                top + (line - size) / 2.0
            };
            icons.push(IconDraw {
                rect: Rect {
                    left,
                    top: icon_top,
                    right: left + size * view.icon_aspect,
                    bottom: icon_top + size,
                },
                icon: Arc::clone(symbol),
                opacity: 1.0,
            });
            let text_left = left + size * view.icon_aspect + widget::GAP * scale;
            if beside.is_some() {
                labels.push(Label {
                    rect: Rect {
                        left,
                        right: left + size * view.icon_aspect,
                        top: top + line,
                        bottom: top + 2.0 * line,
                    },
                    text: widget::BESIDE_ARROW.to_string(),
                    color: white,
                    align: Align::Center,
                    font_scale: 1.0,
                    scroll_x: 0.0,
                    marquee: None,
                    opacity: 1.0,
                    button: None,
                });
            }
            let texts = [view.label.as_str(), beside.unwrap_or(&view.detail)];
            for (i, text) in texts.into_iter().filter(|t| !t.is_empty()).enumerate() {
                let top = top + i as f32 * line;
                labels.push(Label {
                    rect: Rect {
                        left: text_left,
                        // Kept off the panel's edge.
                        right: cell.right - widget::PAD * scale,
                        top,
                        bottom: top + line,
                    },
                    text: text.to_string(),
                    color: if view.warn && i == 1 {
                        WARN_TEXT
                    } else {
                        white
                    },
                    align: Align::Left,
                    font_scale: 1.0,
                    scroll_x: 0.0,
                    marquee: Some(0.0),
                    opacity: 1.0,
                    button: None,
                });
            }
            continue;
        }
        // A wide icon shrinks to a narrow cell instead of running over its neighbours.
        let wide = view.icon_size * scale * factor * view.icon_aspect;
        let room = cell.right - cell.left - 2.0 * widget::PAD * scale;
        let factor = factor * (room / wide.max(1.0)).min(1.0);
        let size = view.icon_size * scale * factor;
        let icon_width = size * view.icon_aspect;
        let middle = (cell.top + cell.bottom - size) / 2.0;
        let centered = (cell.left + cell.right - icon_width) / 2.0;
        let (left, top) = match tier {
            WidgetTier::SideBySide if has_label && !view.label_on_icon => {
                // A cell stretched past the widget's own length centers its content.
                let spare = (cell.right - cell.left - view.sizes.side * scale * factor).max(0.0);
                (cell.left + pad + spare / 2.0, middle)
            }
            WidgetTier::Stacked => (centered, cell.top + pad),
            _ => (centered, middle),
        };
        icons.push(IconDraw {
            rect: Rect {
                left,
                top,
                right: left + icon_width,
                bottom: top + size,
            },
            icon: Arc::clone(symbol),
            opacity: 1.0,
        });
        if !has_label {
            continue;
        }
        if view.label_on_icon {
            // Over the body of the icon; a dark outline keeps the digits readable on the fill.
            let body = Rect {
                left: left + icon_width * 0.02,
                right: left + icon_width * 0.93,
                top,
                bottom: top + size,
            };
            let outline = Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.9,
            };
            let step = scale.max(1.0);
            for (dx, dy) in [(-step, 0.0), (step, 0.0), (0.0, -step), (0.0, step)] {
                labels.push(Label {
                    rect: Rect {
                        left: body.left + dx,
                        right: body.right + dx,
                        top: body.top + dy,
                        bottom: body.bottom + dy,
                    },
                    text: view.label.clone(),
                    color: outline,
                    align: Align::Center,
                    font_scale: OVERLAY_FONT * factor,
                    scroll_x: 0.0,
                    marquee: None,
                    opacity: 1.0,
                    button: None,
                });
            }
            labels.push(Label {
                rect: body,
                text: view.label.clone(),
                color: white,
                align: Align::Center,
                font_scale: OVERLAY_FONT * factor,
                scroll_x: 0.0,
                marquee: None,
                opacity: 1.0,
                button: None,
            });
            continue;
        }
        match tier {
            WidgetTier::SideBySide => labels.push(Label {
                rect: Rect {
                    left: left + size + widget::GAP * scale * factor,
                    ..*cell
                },
                text: view.label.clone(),
                color: white,
                align: Align::Left,
                font_scale: factor,
                scroll_x: 0.0,
                marquee: None,
                opacity: 1.0,
                button: None,
            }),
            WidgetTier::Stacked => labels.push(Label {
                rect: Rect {
                    top: top + size + scale,
                    ..*cell
                },
                text: view.label.clone(),
                color: white,
                align: Align::Center,
                font_scale: 1.0,
                scroll_x: 0.0,
                marquee: None,
                opacity: 1.0,
                button: None,
            }),
            WidgetTier::GlyphOnly => {}
        }
    }
    let mut order: Vec<(usize, Rect, &ButtonView)> = layout
        .rows
        .into_iter()
        .zip(buttons)
        .enumerate()
        .map(|(i, (rect, button))| (i, rect, button))
        .collect();
    // Draw lifted (picked-up) buttons last so they float above the ones pushed aside; emit all
    // lifted shadows before any lifted button fill so a dragged group shares a clean shadow.
    order.sort_by_key(|(_, _, button)| button.lifted);
    let pad = 3.0 * scale;
    for (i, rect, button) in order
        .iter()
        .filter(|(_, _, b)| b.lifted && b.start.is_none())
    {
        let base_rect = row_rect(edge, *rect, button.child && !tiled[*i], scale);
        let mut shadow = Fill {
            rect: Rect {
                left: base_rect.left + button.offset_x - pad,
                top: base_rect.top + button.offset_y - pad,
                right: base_rect.right + button.offset_x + pad,
                bottom: base_rect.bottom + button.offset_y + pad,
            },
            color: Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.48,
            },
            round: None,
        };
        shadow.round = Some(Round {
            bounds: shadow.rect,
            radius: BUTTON_RADIUS * scale + pad,
            face: None,
        });
        fills.push(shadow);
    }
    for (i, rect, button) in order {
        if let Some(frames) = button.start.as_ref().and_then(|s| s.frames.as_ref()) {
            let start = button.start.as_ref().expect("checked above");
            draw_start(&mut icons, rect, start, frames);
            continue;
        }
        let base_rect = row_rect(edge, rect, button.child && !tiled[i], scale);
        let rect = Rect {
            left: base_rect.left + button.offset_x,
            top: base_rect.top + button.offset_y,
            right: base_rect.right + button.offset_x,
            bottom: base_rect.bottom + button.offset_y,
        };
        let first_fill = fills.len();
        fills.push(Fill {
            rect,
            color: match (button.active, button.flashing, button.hovered) {
                (true, _, hovered) => Color {
                    r: 0.25,
                    g: 0.55,
                    b: 1.0,
                    a: if hovered { 0.90 } else { 0.75 },
                },
                (false, true, hovered) => Color {
                    r: 0.95,
                    g: 0.55,
                    b: 0.10,
                    a: if hovered { 0.95 } else { 0.80 },
                },
                (false, false, true) => Color { a: 0.22, ..white },
                (false, false, false) => Color {
                    a: match (button.idle, button.header) {
                        (true, _) => 0.0,
                        (false, true) => 0.17,
                        (false, false) => 0.10,
                    },
                    ..white
                },
            },
            round: None,
        });
        if button.lifted {
            let thick = 1.5 * scale;
            for edge_rect in [
                Rect {
                    bottom: rect.top + thick,
                    ..rect
                },
                Rect {
                    top: rect.bottom - thick,
                    ..rect
                },
                Rect {
                    top: rect.top + thick,
                    bottom: rect.bottom - thick,
                    right: rect.left + thick,
                    ..rect
                },
                Rect {
                    top: rect.top + thick,
                    bottom: rect.bottom - thick,
                    left: rect.right - thick,
                    ..rect
                },
            ] {
                fills.push(Fill {
                    rect: edge_rect,
                    color: DROP_LINE,
                    round: None,
                });
            }
        }
        if button.start.is_some() {
            fills.extend(start_mark(icon_rect(rect, scale), scale));
        }
        let dragged = button.drag == Drag::Source && !button.lifted;
        if dragged {
            if let Some(fill) = fills.last_mut() {
                fill.color.a *= DRAGGED_OPACITY;
            }
        }
        if button.drag == Drag::Target {
            let thick = 2.0 * scale;
            for edge_rect in [
                Rect {
                    bottom: rect.top + thick,
                    ..rect
                },
                Rect {
                    top: rect.bottom - thick,
                    ..rect
                },
                Rect {
                    top: rect.top + thick,
                    bottom: rect.bottom - thick,
                    right: rect.left + thick,
                    ..rect
                },
                Rect {
                    top: rect.top + thick,
                    bottom: rect.bottom - thick,
                    left: rect.right - thick,
                    ..rect
                },
            ] {
                fills.push(Fill {
                    rect: edge_rect,
                    color: DROP_LINE,
                    round: None,
                });
            }
        } else if let Some(after) = match button.drag {
            Drag::Before => Some(false),
            Drag::After => Some(true),
            _ => None,
        } {
            let thick = 3.0 * scale;
            fills.push(Fill {
                rect: match (edge.is_horizontal(), after) {
                    (true, false) => Rect {
                        right: rect.left + thick,
                        ..rect
                    },
                    (true, true) => Rect {
                        left: rect.right - thick,
                        ..rect
                    },
                    (false, false) => Rect {
                        bottom: rect.top + thick,
                        ..rect
                    },
                    (false, true) => Rect {
                        top: rect.bottom - thick,
                        ..rect
                    },
                },
                color: DROP_LINE,
                round: None,
            });
        }
        if tiled[i] {
            // Only a header two tiles wide has room for the count.
            let width = |at: usize| layout_width.get(at).copied().unwrap_or_default();
            let windows = (button.header && width(i) > 1.5 * width(i + 1))
                .then(|| buttons[i + 1..].iter().take_while(|b| b.child).count());
            draw_tile(
                &mut fills,
                &mut icons,
                &mut labels,
                rect,
                scale,
                button,
                i,
                windows,
            );
            for fill in &mut fills[first_fill..] {
                fill.round = Some(Round {
                    bounds: rect,
                    radius: BUTTON_RADIUS * scale,
                    face: None,
                });
            }
            continue;
        }
        let close = (button.closable && button.close_slide > 0.0)
            .then(|| close_rect(edge, rect, button.close_slide));
        let body = close.map_or(rect, |close| without_close(edge, rect, close));
        let content = if button.status_changed {
            let (stripe, rest) = stripe_split(edge, body, scale);
            fills.push(Fill {
                rect: stripe,
                color: Color::rgb(0.20, 0.82, 0.38),
                round: None,
            });
            rest
        } else if button.title_changed {
            let (stripe, rest) = stripe_split(edge, body, scale);
            fills.push(Fill {
                rect: stripe,
                color: Color::rgb(1.0, 0.35, 0.0),
                round: None,
            });
            rest
        } else {
            body
        };
        let opacity = if dragged {
            DRAGGED_OPACITY
        } else if button.minimized {
            MINIMIZED_OPACITY
        } else {
            1.0
        };
        if let Some(icon) = &button.icon {
            icons.push(IconDraw {
                rect: icon_rect(content, scale),
                icon: Arc::clone(icon),
                opacity,
            });
        }
        let left = if button.child && button.icon.is_none() {
            bare_title_left(content, scale)
        } else {
            title_left(content, scale)
        }
        .min(content.right);
        labels.push(Label {
            rect: Rect {
                left,
                right: (content.right - 6.0 * scale).max(left),
                ..content
            },
            text: button.title.clone(),
            color: match button.idle && !button.hovered {
                // Greyed rather than see-through: aero makes text opaque.
                true => Color {
                    a: opacity,
                    ..Color::rgb(0.70, 0.70, 0.70)
                },
                false => Color {
                    a: opacity,
                    ..white
                },
            },
            align: Align::Left,
            font_scale: 1.0,
            scroll_x: 0.0,
            marquee: None,
            opacity: 1.0,
            button: button.start.is_none().then_some(i),
        });
        if let Some(close) = close {
            fills.push(Fill {
                rect: close,
                color: if button.close_hot {
                    CLOSE_HOT
                } else {
                    CLOSE_NORMAL
                },
                round: None,
            });
            // Narrower than this the letter would spill over the edge of the sliding button.
            if button.close_slide >= 0.6 {
                labels.push(Label {
                    rect: close,
                    text: "X".into(),
                    color: white,
                    align: Align::Center,
                    font_scale: 1.0,
                    scroll_x: 0.0,
                    marquee: None,
                    opacity: 1.0,
                    button: None,
                });
            }
        }
        // Highlights, stripes and the close button all stay inside the button's corners.
        for fill in &mut fills[first_fill..] {
            fill.round = Some(Round {
                bounds: rect,
                radius: BUTTON_RADIUS * scale,
                face: None,
            });
        }
    }
    Scene {
        background,
        font_px: 14.0 * scale,
        fills,
        strokes: Vec::new(),
        icons,
        shades,
        labels,
        hot: None,
        edge_line: None,
        bevel: (style == ButtonStyle::Raised).then(|| scale.round().max(1.0)),
        panels,
        panes: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buttons::BarLayout;

    fn clock_view(row: Option<(usize, usize)>, format: &str) -> WidgetView {
        let state = widget::clock_state(format, &Time::hm(9, 5));
        WidgetView {
            part: None,
            symbol: None,
            label: String::new(),
            detail: String::new(),
            row,
            outlined: false,
            target: false,
            sizes: widget::sizes(&state, 35.0),
            icon_size: widget::ICON,
            icon_aspect: 1.0,
            label_on_icon: false,
            warn: false,
            listed: false,
            hovered: false,
            clock: state.clock,
            start: None,
            panel: None,
            cover: None,
        }
    }

    fn start_view(row: (usize, usize), frames: Option<[Arc<Icon>; 3]>) -> WidgetView {
        WidgetView {
            part: None,
            row: Some(row),
            sizes: WidgetSizes {
                side: 54.0,
                stacked: 54.0,
                compact: 54.0,
            },
            start: Some(StartView {
                frames,
                blend: 0.0,
                pressed: false,
                size: 54.0,
            }),
            clock: None,
            ..clock_view(None, "")
        }
    }

    fn media_view(row: Option<(usize, usize)>, art: Option<Arc<Icon>>) -> WidgetView {
        let state = widget::media_state("Song", "Band", false);
        WidgetView {
            part: None,
            symbol: Some(icon(2, 32, 32)),
            label: state.label.clone(),
            detail: state.detail.clone(),
            sizes: widget::sizes(&state, 40.0),
            listed: true,
            clock: None,
            cover: Some(BigCover { art }),
            ..clock_view(row, "")
        }
    }

    fn icon(id: u64, width: u32, height: u32) -> Arc<Icon> {
        Arc::new(Icon {
            id,
            width,
            height,
            bgra: Vec::new(),
        })
    }

    fn side_bar(edge: Edge, widgets: &[WidgetView]) -> Scene {
        let (width, height) = if edge.is_horizontal() {
            (1600.0, 40.0)
        } else {
            (200.0, 900.0)
        };
        build_scene_with_widgets(
            edge,
            width,
            height,
            1.0,
            Color::rgb(0.0, 0.0, 0.0),
            &[],
            0.0,
            &[],
            &[],
            widgets,
            ButtonStyle::default(),
        )
    }

    #[test]
    fn an_expanded_cover_is_a_square_with_the_titles_over_its_bottom() {
        for row in [None, Some((0, 1))] {
            let view = media_view(row, Some(icon(1, 300, 300)));
            let scene = side_bar(Edge::Left, &[view]);
            let art = &scene.icons[0];
            assert_eq!(art.icon.id, 1);
            let (width, height) = (
                art.rect.right - art.rect.left,
                art.rect.bottom - art.rect.top,
            );
            assert_eq!((width, height), (186.0, 186.0));
            let strip = scene.shades[0].rect;
            assert_eq!(strip.bottom, art.rect.bottom);
            assert_eq!(strip.right - strip.left, width);
            let texts: Vec<&str> = scene.labels.iter().map(|l| l.text.as_str()).collect();
            assert_eq!(texts, ["Song", "Band"]);
            for label in &scene.labels {
                assert_eq!(label.marquee, Some(0.0));
                assert!(label.rect.top >= strip.top && label.rect.bottom <= strip.bottom);
                assert!(label.rect.left > strip.left && label.rect.right < strip.right);
            }
            assert_eq!(scene.panels.len(), usize::from(row.is_some()));
        }
    }

    #[test]
    fn without_a_cover_the_note_stands_in_the_middle_of_the_square() {
        let scene = side_bar(Edge::Right, &[media_view(None, None)]);
        let note = &scene.icons[0];
        assert_eq!(note.icon.id, 2);
        assert_eq!(note.rect.right - note.rect.left, widget::COVER);
        assert_eq!(note.rect.left, 100.0 - widget::COVER / 2.0);
    }

    #[test]
    fn an_expanded_cover_takes_a_row_of_its_own_and_the_rows_make_room() {
        let other = |row| media_view(Some((row, 2)), None);
        let plain = WidgetView {
            part: None,
            cover: None,
            ..other(1)
        };
        let views = [media_view(Some((0, 1)), None), plain, other(1)];
        let plan = widget_plan(Edge::Left, 200.0, 1.0, &views);
        assert_eq!(plan.squares, [0, 2]);
        let layout = |plan: &WidgetPlan| {
            bar_layout_with_plan(Edge::Left, 200.0, 900.0, 1.0, 1, None, 0, plan, 0.0, 1.0)
        };
        let cells = layout(&plan).tray;
        let size = |r: Rect| (r.right - r.left, r.bottom - r.top);
        let room = 200.0 - 2.0 * widget::PANEL_PAD;
        assert_eq!(size(cells[0]), (room, room));
        assert_eq!(size(cells[2]), (room, room));
        // The other cell of the second row stretches over it, below the square.
        assert_eq!(cells[1].right - cells[1].left, room);
        assert!(cells[0].bottom <= cells[2].top && cells[2].bottom <= cells[1].top);
    }

    #[test]
    fn a_top_or_bottom_bar_does_not_expand_the_cover() {
        let view = media_view(None, Some(icon(1, 300, 300)));
        let normal = WidgetView {
            part: None,
            cover: None,
            ..view.clone()
        };
        assert_eq!(
            side_bar(Edge::Bottom, &[view]),
            side_bar(Edge::Bottom, &[normal])
        );
    }

    #[test]
    fn a_start_widget_is_a_square_as_large_as_its_row_allows() {
        let art = Some([frame(1), frame(2), frame(3)]);
        for (width, cells, side) in [(100.0, 1, 54.0), (40.0, 1, 32.0)] {
            let views = vec![start_view((0, cells), art.clone()); cells];
            let scene = build_scene_with_widgets(
                Edge::Left,
                width,
                600.0,
                1.0,
                Color::rgb(0.0, 0.0, 0.0),
                &[],
                0.0,
                &[],
                &[],
                &views,
                ButtonStyle::default(),
            );
            let drawn = scene.icons[0].rect;
            assert_eq!(drawn.right - drawn.left, side);
            assert_eq!(drawn.bottom - drawn.top, side);
        }
    }

    #[test]
    fn a_clock_widget_makes_its_side_bar_row_tall_enough() {
        let views = [clock_view(Some((0, 1)), r"%H\n%M\n%S\n%d")];
        let plan = widget_plan(Edge::Left, 100.0, 1.0, &views);
        assert_eq!(plan.rows, [(81.0, 1)]);
        let short = [clock_view(Some((0, 1)), "%H:%M")];
        let plan = widget_plan(Edge::Left, 100.0, 1.0, &short);
        assert_eq!(plan.rows, [(widget::STACKED_THICK, 1)]);
    }

    #[test]
    fn a_clock_widget_draws_its_lines_and_shrinks_in_a_narrow_cell() {
        let draw = |cells: usize| {
            build_scene_with_widgets(
                Edge::Left,
                100.0,
                600.0,
                1.0,
                Color::rgb(0.0, 0.0, 0.0),
                &[],
                0.0,
                &[],
                &[],
                &vec![clock_view(Some((0, cells)), "%H:%M"); cells],
                ButtonStyle::default(),
            )
        };
        let wide = draw(1);
        assert_eq!(wide.labels.len(), 1);
        assert_eq!(wide.labels[0].text, "09:05");
        assert_eq!(wide.labels[0].font_scale, 1.0);
        assert_eq!(wide.labels[0].rect.bottom - wide.labels[0].rect.top, 30.0);
        assert!(draw(4).labels[0].font_scale < 1.0);
    }

    fn weather_view(cells: usize) -> WidgetView {
        let hour = |i: u32| weather::PanelHour {
            time: format!("{i:02}:00"),
            icon: crate::widgeticon::WidgetIcon::Weather {
                sky: crate::widgeticon::Sky::Clear,
                night: false,
                stale: false,
            },
            temperature: "-12\u{B0}".to_string(),
        };
        WidgetView {
            part: None,
            symbol: Some(frame(1)),
            label: "-12\u{B0}".to_string(),
            sizes: WidgetSizes {
                side: 60.0,
                stacked: 30.0,
                compact: 30.0,
            },
            panel: Some(PanelView {
                face: widget::Panel::Weather(weather::Panel {
                    title: "-12\u{B0} A town with a very long name".to_string(),
                    hours: (1..=5).map(hour).collect(),
                }),
                icons: (2..7).map(frame).collect(),
            }),
            clock: None,
            ..clock_view(Some((0, cells)), "")
        }
    }

    fn weather_scene(edge: Edge, width: f32, scale: f32, views: &[WidgetView]) -> Scene {
        let (across, along) = (width, 800.0 * scale);
        let (width, height) = if edge.is_horizontal() {
            (along, 48.0 * scale)
        } else {
            (across, along)
        };
        build_scene_with_widgets(
            edge,
            width,
            height,
            scale,
            Color::rgb(0.0, 0.0, 0.0),
            &[],
            0.0,
            &[],
            &[],
            views,
            ButtonStyle::default(),
        )
    }

    #[test]
    fn a_wide_side_bar_shows_the_weather_panel_inside_its_face() {
        for scale in [1.0, 1.5] {
            for row in [Some((0, 1)), None] {
                let view = WidgetView {
                    part: None,
                    row,
                    ..weather_view(1)
                };
                let scene = weather_scene(Edge::Right, 190.0 * scale, scale, &[view]);
                assert_eq!(scene.icons.len(), 6);
                assert_eq!(scene.labels.len(), 11);
                assert_eq!(scene.panels.len(), usize::from(row.is_some()));
                let rects = scene.icons.iter().map(|i| i.rect);
                for rect in rects.chain(scene.labels.iter().map(|l| l.rect)) {
                    assert!(rect.left >= 0.0 && rect.right <= 190.0 * scale);
                    assert!(rect.bottom <= 800.0 * scale);
                }
                // The columns do not overlap, and their text is shrunk to fit them.
                assert!(scene.labels[1].rect.right <= scene.labels[3].rect.left + 0.01);
                assert!(scene.labels[1..].iter().all(|l| l.font_scale <= HOUR_FONT));
                assert!(scene.labels.iter().all(|l| l.marquee.is_none()));
            }
        }
    }

    #[test]
    fn a_narrow_side_bar_keeps_the_weather_panel_with_fewer_hours() {
        let wide = weather_scene(Edge::Right, 190.0, 1.0, &[weather_view(1)]);
        let narrow = weather_scene(Edge::Left, 120.0, 1.0, &[weather_view(1)]);
        assert_eq!(narrow.panels.len(), wide.panels.len());
        assert!(narrow.icons.len() > 1 && narrow.icons.len() < wide.icons.len());
        assert!(narrow.labels.iter().all(|l| l.rect.right <= 120.0));
    }

    #[test]
    fn a_collapsed_weather_widget_is_a_small_row_on_a_wide_side_bar() {
        for row in [Some((0, 1)), None] {
            let view = WidgetView {
                part: None,
                row,
                panel: None,
                ..weather_view(1)
            };
            let views = std::slice::from_ref(&view);
            let scene = weather_scene(Edge::Right, 190.0, 1.0, views);
            assert_eq!(scene.icons.len(), 1);
            assert_eq!(scene.labels.len(), 1);
            assert_eq!(scene.labels[0].text, "-12\u{B0}");
            assert!(scene.panels.is_empty());
        }
        let plan = widget_plan(
            Edge::Right,
            190.0,
            1.0,
            &[WidgetView {
                part: None,
                panel: None,
                ..weather_view(1)
            }],
        );
        assert!(plan.rows[0].0 < widget::PANEL_THICK);
    }

    #[test]
    fn a_narrow_cell_or_a_bottom_bar_shows_the_weather_icon_and_temperature() {
        let narrow = weather_scene(Edge::Right, 100.0, 1.0, &vec![weather_view(2); 2]);
        let slim = weather_scene(Edge::Right, 100.0, 1.0, &[weather_view(1)]);
        let bottom = weather_scene(Edge::Bottom, 48.0, 1.0, &[weather_view(1)]);
        for (scene, widgets) in [(narrow, 2), (slim, 1), (bottom, 1)] {
            assert_eq!(scene.icons.len(), widgets);
            assert_eq!(scene.labels.len(), widgets);
            assert_eq!(scene.labels[0].text, "-12\u{B0}");
            assert!(scene.panels.is_empty());
        }
        let plan = widget_plan(Edge::Right, 100.0, 1.0, &[weather_view(1)]);
        assert_eq!(plan.rows, [(widget::STACKED_THICK, 1)]);
    }

    fn neighbour(row: usize, cells: usize) -> WidgetView {
        WidgetView {
            panel: None,
            row: Some((row, cells)),
            ..weather_view(cells)
        }
    }

    fn side_layout(views: &[WidgetView]) -> BarLayout {
        let plan = widget_plan(Edge::Left, 120.0, 1.0, views);
        bar_layout_with_plan(Edge::Left, 120.0, 900.0, 1.0, 1, None, 0, &plan, 0.0, 1.0)
    }

    #[test]
    fn a_weather_panel_beside_others_flies_over_them_towards_the_task_list() {
        let weather = weather_view(2);
        let tasks = WidgetView {
            part: Some(Part::Tasks),
            panel: None,
            ..neighbour(1, 1)
        };
        // Without a task list widget the buttons are before the widgets, so it flies up.
        let up = side_layout(&[weather.clone(), neighbour(0, 2)]);
        let down = side_layout(&[weather.clone(), neighbour(0, 2), tasks]);
        for (layout, upward) in [(up, true), (down, false)] {
            let [(at, flag)] = layout.flags[..] else {
                panic!("{:?}", layout.flags);
            };
            let (pole, other) = (layout.tray[0], layout.tray[1]);
            assert_eq!(at, 0);
            assert_eq!((flag.left, flag.right), (4.0, 116.0));
            assert!((flag.bottom - flag.top - widget::PANEL_THICK).abs() < 0.01);
            // The row itself keeps its height.
            assert_eq!(pole.bottom - pole.top, widget::STACKED_THICK);
            assert_eq!((pole.top, pole.bottom), (other.top, other.bottom));
            assert_eq!(flag.bottom < pole.top, upward);
            if let Some(list) = layout.tray.get(2) {
                assert!(list.top >= flag.bottom);
            }
        }
        let outlined = WidgetView {
            outlined: true,
            ..weather
        };
        let edited = side_layout(&[outlined, neighbour(0, 2)]);
        assert!(edited.flags.is_empty());
    }

    #[test]
    fn a_flag_holds_the_panel_and_its_pole_the_icon() {
        let scene = weather_scene(Edge::Left, 120.0, 1.0, &[weather_view(2), neighbour(0, 2)]);
        // The pole's and the flag's faces.
        assert_eq!(scene.panels.len(), 2);
        let flag = scene.panels[1];
        assert!(scene
            .labels
            .iter()
            .any(|l| l.text.starts_with("-12\u{B0} A town")));
        assert!(scene.icons.len() > 4);
        assert!(scene.icons.iter().any(|i| i.rect.top > flag.bottom));
    }

    #[test]
    fn three_panels_in_one_row_fly_as_stacked_flags() {
        let meters = |cells| WidgetView {
            panel: Some(PanelView {
                face: widget::Panel::Meters(vec![widget::Meter {
                    name: "RAM".to_string(),
                    value: "9.0/16.0 GB".to_string(),
                    note: String::new(),
                    fill: 56,
                    mark: None,
                    stale: false,
                }]),
                icons: Vec::new(),
            }),
            ..neighbour(0, cells)
        };
        let views = [weather_view(3), meters(3), meters(3)];
        let layout = side_layout(&views);
        let mut flags: Vec<Rect> = layout.flags.iter().map(|f| f.1).collect();
        flags.sort_by(|a, b| a.top.total_cmp(&b.top));
        assert_eq!(flags.len(), 3);
        assert!(flags.windows(2).all(|pair| pair[0].bottom < pair[1].top));
        assert!(flags[2].bottom < layout.tray[0].top);
        let scene = weather_scene(Edge::Left, 120.0, 1.0, &views);
        assert_eq!(scene.labels.iter().filter(|l| l.text == "RAM").count(), 2);
        // Alone in its row the panel is the row.
        let alone = side_layout(&[meters(1)]);
        assert!(alone.flags.is_empty());
        let height = alone.tray[0].bottom - alone.tray[0].top;
        assert_eq!(height, widget::STACKED_THICK);
        // A pole wide enough for the panel still leaves it to the flag.
        let wide = weather_scene(Edge::Left, 260.0, 1.0, &[meters(2), neighbour(0, 2)]);
        assert_eq!(wide.labels.iter().filter(|l| l.text == "RAM").count(), 1);
    }

    #[test]
    fn wide_icons_stay_in_their_narrow_cells() {
        let wide = WidgetView {
            icon_aspect: 4.0,
            icon_size: 26.0,
            label: String::new(),
            ..neighbour(0, 3)
        };
        let views = vec![wide; 3];
        let cells = side_layout(&views).tray;
        let scene = weather_scene(Edge::Left, 120.0, 1.0, &views);
        assert_eq!(scene.icons.len(), 3);
        for (icon, cell) in scene.icons.iter().zip(cells) {
            assert!(icon.rect.left >= cell.left && icon.rect.right <= cell.right);
        }
    }

    #[test]
    fn hex_colors() {
        assert_eq!(Color::from_hex("#ff0000"), Ok(Color::rgb(1.0, 0.0, 0.0)));
        assert_eq!(Color::from_hex("#00FF00"), Ok(Color::rgb(0.0, 1.0, 0.0)));
        assert!(Color::from_hex("ff0000").is_err());
        assert!(Color::from_hex("#fff").is_err());
        assert!(Color::from_hex("#gg0000").is_err());
    }

    #[test]
    fn clock_is_zero_padded() {
        let t1 = clock::render(clock::DEFAULT_FORMAT, &Time::hm(7, 5));
        let t2 = clock::render(clock::DEFAULT_FORMAT, &Time::hm(23, 59));
        assert_eq!(t1[0].text, "07:05");
        assert_eq!(t2[0].text, "23:59");
    }

    #[test]
    fn clock_sits_at_the_far_end() {
        let bg = Color::rgb(1.0, 0.0, 0.0);
        let h = build_scene(Edge::Bottom, 1920.0, 40.0, 1.0, bg, (12, 0), &[], &[]);
        assert_eq!(h.labels[0].rect.right, 1920.0);
        assert_eq!(h.labels[0].rect.left, 1840.0);
        let v = build_scene(Edge::Left, 40.0, 1080.0, 1.0, bg, (12, 0), &[], &[]);
        assert_eq!(v.labels[0].rect.bottom, 1080.0);
        assert_eq!(v.labels[0].rect.top, 1050.0);
    }

    fn start_button(start: Option<StartView>) -> ButtonView {
        ButtonView {
            title: "Start".into(),
            active: false,
            hovered: false,
            minimized: false,
            flashing: false,
            attention: false,
            title_changed: false,
            status_changed: false,
            activity: ActivityState::default(),
            child: false,
            header: false,
            idle: false,
            closable: false,
            close_slide: 0.0,
            close_hot: false,
            drag: Drag::None,
            offset_x: 0.0,
            offset_y: 0.0,
            lifted: false,
            start,
            tiling: Default::default(),
            effect: None,
            icon: None,
        }
    }

    fn frame(id: u64) -> Arc<Icon> {
        Arc::new(Icon {
            id,
            width: 10,
            height: 10,
            bgra: vec![0; 400],
        })
    }

    fn art(blend: f32, pressed: bool) -> StartView {
        StartView {
            frames: Some([frame(1), frame(2), frame(3)]),
            blend,
            pressed,
            size: 54.0,
        }
    }

    #[test]
    fn start_art_mixes_the_hot_frame_over_the_normal_one() {
        let bg = Color::rgb(0.0, 0.0, 0.0);
        let at = |blend, pressed| {
            build_scene(
                Edge::Bottom,
                800.0,
                40.0,
                1.0,
                bg,
                (1, 1),
                &[start_button(Some(art(blend, pressed)))],
                &[],
            )
        };
        let calm = at(0.0, false);
        assert_eq!(calm.icons.len(), 1);
        assert_eq!(calm.icons[0].icon.id, 1);
        assert_eq!(calm.fills.len(), 0);
        let half = at(0.5, false);
        assert_eq!(half.icons.len(), 2);
        assert_eq!(
            (
                half.icons[0].opacity,
                half.icons[1].icon.id,
                half.icons[1].opacity
            ),
            (1.0, 2, 0.5)
        );
        let pressed = at(1.0, true);
        assert_eq!(pressed.icons.len(), 1);
        assert_eq!(pressed.icons[0].icon.id, 3);
        let rect = calm.icons[0].rect;
        assert_eq!(rect.right - rect.left, rect.bottom - rect.top);
    }

    #[test]
    fn tray_icons_are_drawn_in_their_cells_and_hover_lights_one() {
        let bg = Color::rgb(0.0, 0.0, 0.0);
        let tray = |hovered| {
            [TrayView {
                icon: Arc::new(Icon {
                    id: 9,
                    width: 16,
                    height: 16,
                    bgra: vec![0; 16 * 16 * 4],
                }),
                hovered,
            }]
        };
        let calm = build_scene(
            Edge::Bottom,
            800.0,
            40.0,
            1.0,
            bg,
            (1, 1),
            &[],
            &tray(false),
        );
        let lit = build_scene(Edge::Bottom, 800.0, 40.0, 1.0, bg, (1, 1), &[], &tray(true));
        assert_eq!(calm.icons.len(), 1);
        assert_eq!(calm.icons[0].icon.id, 9);
        assert_eq!(calm.icons[0].rect.right - calm.icons[0].rect.left, 16.0);
        assert_eq!(lit.fills.len(), calm.fills.len() + 1);
    }

    #[test]
    fn art_start_is_square_and_shifts_the_buttons() {
        let bg = Color::rgb(0.0, 0.0, 0.0);
        let task = ButtonView {
            title: "t".into(),
            start: None,
            ..start_button(None)
        };
        let with_art = build_scene(
            Edge::Bottom,
            800.0,
            40.0,
            1.0,
            bg,
            (1, 1),
            &[start_button(Some(art(0.0, false))), task.clone()],
            &[],
        );
        let without = build_scene(
            Edge::Bottom,
            800.0,
            40.0,
            1.0,
            bg,
            (1, 1),
            std::slice::from_ref(&task),
            &[],
        );
        assert!(with_art.fills[0].rect.left > without.fills[0].rect.left);
    }

    #[test]
    fn the_drawn_start_button_has_four_squares_and_its_title() {
        let bg = Color::rgb(0.0, 0.0, 0.0);
        let drawn = build_scene(
            Edge::Bottom,
            800.0,
            40.0,
            1.0,
            bg,
            (1, 1),
            &[start_button(Some(StartView {
                frames: None,
                blend: 0.0,
                pressed: false,
                size: 54.0,
            }))],
            &[],
        );
        assert_eq!(drawn.fills.len(), 5);
        assert_eq!(drawn.labels[1].text, "Start");
        assert!(drawn.icons.is_empty());
    }

    fn window_button(slide: f32) -> ButtonView {
        ButtonView {
            title: "w".into(),
            start: None,
            closable: true,
            close_slide: slide,
            ..start_button(None)
        }
    }

    fn title_of(scene: &Scene) -> Rect {
        scene.labels.iter().find(|l| l.text == "w").unwrap().rect
    }

    #[test]
    fn the_close_button_is_a_square_that_pushes_the_title_away_from_the_screen_edge() {
        let bg = Color::rgb(0.0, 0.0, 0.0);
        let scene = |edge, slide| {
            build_scene(
                edge,
                200.0,
                600.0,
                1.0,
                bg,
                (1, 1),
                &[window_button(slide)],
                &[],
            )
        };
        let closed = scene(Edge::Right, 0.0);
        assert!(closed.labels.iter().all(|l| l.text != "X"));
        let open = scene(Edge::Right, 1.0);
        let row = open.fills[0].rect;
        let close = open.fills.last().unwrap().rect;
        assert_eq!(close.right - close.left, close.bottom - close.top);
        assert_eq!(close.right, row.right);
        assert!(open.labels.iter().any(|l| l.text == "X"));
        assert_eq!(title_of(&open).right, close.left - 6.0);
        assert!(title_of(&open).right < title_of(&closed).right);
        let left = scene(Edge::Left, 1.0);
        let close = left.fills.last().unwrap().rect;
        assert_eq!(close.left, left.fills[0].rect.left);
        assert!(title_of(&left).left > title_of(&scene(Edge::Left, 0.0)).left);
    }

    #[test]
    fn a_child_is_indented_and_without_an_icon_starts_its_title_near_the_edge() {
        let bg = Color::rgb(0.0, 0.0, 0.0);
        let scene = |button: ButtonView| {
            build_scene(Edge::Left, 200.0, 600.0, 1.0, bg, (1, 1), &[button], &[])
        };
        let plain = |child: bool, icon: Option<Arc<Icon>>| ButtonView {
            child,
            icon,
            ..window_button(0.0)
        };
        let top_level = scene(plain(false, None));
        let full = top_level.fills[0].rect;
        assert_eq!(title_of(&top_level).left, full.left + 28.0);
        let bare_child = scene(plain(true, None));
        let row = bare_child.fills[0].rect;
        assert_eq!(row.left, full.left + 10.5);
        assert_eq!(row.right, full.right);
        assert_eq!(title_of(&bare_child).left, row.left + 6.0);
        assert!(bare_child.icons.is_empty());
        let icon_child = scene(plain(true, Some(frame(1))));
        assert_eq!(icon_child.fills[0].rect, row);
        assert_eq!(title_of(&icon_child).left, row.left + 28.0);
        assert_eq!(icon_child.icons.len(), 1);
    }

    #[test]
    fn only_a_closable_button_gets_a_close_button() {
        let bg = Color::rgb(0.0, 0.0, 0.0);
        let header = ButtonView {
            closable: false,
            ..window_button(1.0)
        };
        let scene = build_scene(Edge::Right, 200.0, 600.0, 1.0, bg, (1, 1), &[header], &[]);
        assert!(scene.labels.iter().all(|l| l.text != "X"));
        assert_eq!(scene.fills.len(), 1);
    }

    #[test]
    fn a_pin_with_nothing_open_has_no_button_until_hovered() {
        let bg = Color::rgb(0.0, 0.0, 0.0);
        let fill_alpha = |hovered| {
            let pin = ButtonView {
                header: true,
                idle: true,
                hovered,
                ..window_button(0.0)
            };
            let scene = build_scene(Edge::Right, 200.0, 600.0, 1.0, bg, (1, 1), &[pin], &[]);
            scene.fills[0].color.a
        };
        assert_eq!(fill_alpha(false), 0.0);
        assert!(fill_alpha(true) > 0.0);
    }

    #[test]
    fn drag_marks_the_source_and_the_landing_side() {
        assert_eq!(Drag::of(1, 1, Some(3)), Drag::Source);
        assert_eq!(Drag::of(3, 1, Some(3)), Drag::After);
        assert_eq!(Drag::of(0, 2, Some(0)), Drag::Before);
        assert_eq!(Drag::of(2, 1, Some(3)), Drag::None);
        assert_eq!(Drag::of(2, 1, None), Drag::None);
        assert_eq!(Drag::of_link(1, 1, Some(3)), Drag::Source);
        assert_eq!(Drag::of_link(3, 1, Some(3)), Drag::Target);
        assert_eq!(Drag::of_link(2, 1, Some(3)), Drag::None);
        assert_eq!(Drag::of_link(2, 1, None), Drag::None);
    }

    #[test]
    fn a_drop_target_gets_a_line_on_its_landing_side() {
        let view = |drag| ButtonView {
            title: "t".into(),
            active: false,
            hovered: false,
            minimized: false,
            flashing: false,
            attention: false,
            title_changed: false,
            status_changed: false,
            activity: ActivityState::default(),
            child: false,
            header: false,
            idle: false,
            closable: false,
            close_slide: 0.0,
            close_hot: false,
            drag,
            offset_x: 0.0,
            offset_y: 0.0,
            lifted: false,
            start: None,
            tiling: Default::default(),
            effect: None,
            icon: None,
        };
        let bg = Color::rgb(0.0, 0.0, 0.0);
        let plain = build_scene(
            Edge::Bottom,
            1920.0,
            40.0,
            1.0,
            bg,
            (1, 1),
            &[view(Drag::None)],
            &[],
        );
        let after = build_scene(
            Edge::Bottom,
            1920.0,
            40.0,
            1.0,
            bg,
            (1, 1),
            &[view(Drag::After)],
            &[],
        );
        assert_eq!(after.fills.len(), plain.fills.len() + 1);
        let button = after.fills[0].rect;
        let line = after.fills[1].rect;
        assert_eq!(line.right, button.right);
        assert_eq!(line.right - line.left, 3.0);
        let before = build_scene(
            Edge::Left,
            240.0,
            600.0,
            1.0,
            bg,
            (1, 1),
            &[view(Drag::Before)],
            &[],
        );
        assert_eq!(before.fills[1].rect.top, before.fills[0].rect.top);
        assert_eq!(before.fills[1].rect.bottom - before.fills[1].rect.top, 3.0);
        let source = build_scene(
            Edge::Bottom,
            1920.0,
            40.0,
            1.0,
            bg,
            (1, 1),
            &[view(Drag::Source)],
            &[],
        );
        assert!(source.fills[0].color.a < plain.fills[0].color.a);
        assert_eq!(source.fills.len(), plain.fills.len());
        let link = build_scene(
            Edge::Bottom,
            1920.0,
            40.0,
            1.0,
            bg,
            (1, 1),
            &[view(Drag::Target)],
            &[],
        );
        assert_eq!(link.fills.len(), plain.fills.len() + 4);
    }

    #[test]
    fn each_button_gets_a_fill_and_a_label() {
        let bg = Color::rgb(0.0, 0.0, 0.0);
        let buttons = [
            ButtonView {
                title: "one".into(),
                active: false,
                hovered: false,
                minimized: false,
                flashing: false,
                attention: false,
                title_changed: false,
                status_changed: false,
                activity: ActivityState::default(),
                child: false,
                header: false,
                idle: false,
                closable: false,
                close_slide: 0.0,
                close_hot: false,
                drag: Drag::None,
                offset_x: 0.0,
                offset_y: 0.0,
                lifted: false,
                start: None,
                tiling: Default::default(),
                effect: None,
                icon: None,
            },
            ButtonView {
                title: "two".into(),
                active: true,
                hovered: true,
                minimized: false,
                flashing: false,
                attention: false,
                title_changed: false,
                status_changed: false,
                activity: ActivityState::default(),
                child: false,
                header: false,
                idle: false,
                closable: false,
                close_slide: 0.0,
                close_hot: false,
                drag: Drag::None,
                offset_x: 0.0,
                offset_y: 0.0,
                lifted: false,
                start: None,
                tiling: Default::default(),
                effect: None,
                icon: Some(Arc::new(Icon {
                    id: 1,
                    width: 1,
                    height: 1,
                    bgra: vec![0, 0, 0, 255],
                })),
            },
        ];
        let scene = build_scene(Edge::Bottom, 1920.0, 40.0, 1.0, bg, (12, 0), &buttons, &[]);
        assert_eq!(scene.fills.len(), 2);
        assert_eq!(scene.labels.len(), 3);
        assert!(scene.fills[1].color.a > scene.fills[0].color.a);
        assert_eq!(scene.icons.len(), 1);
        let plain = ButtonView {
            title: "two".into(),
            active: true,
            hovered: false,
            minimized: true,
            flashing: false,
            attention: false,
            title_changed: false,
            status_changed: false,
            activity: ActivityState::default(),
            child: false,
            header: false,
            idle: false,
            closable: false,
            close_slide: 0.0,
            close_hot: false,
            drag: Drag::None,
            offset_x: 0.0,
            offset_y: 0.0,
            lifted: false,
            start: None,
            tiling: Default::default(),
            effect: None,
            icon: None,
        };
        let calm = build_scene(Edge::Bottom, 1920.0, 40.0, 1.0, bg, (12, 0), &[plain], &[]);
        assert!(scene.fills[1].color.a > calm.fills[0].color.a);
        assert!(calm.labels[1].color.a < scene.labels[2].color.a);
        let flash = ButtonView {
            title: "three".into(),
            active: false,
            hovered: false,
            minimized: false,
            flashing: true,
            attention: true,
            title_changed: true,
            status_changed: false,
            activity: ActivityState::default(),
            child: false,
            header: false,
            idle: false,
            closable: false,
            close_slide: 0.0,
            close_hot: false,
            drag: Drag::None,
            offset_x: 0.0,
            offset_y: 0.0,
            lifted: false,
            start: None,
            tiling: Default::default(),
            effect: None,
            icon: None,
        };
        let flashing = build_scene(Edge::Bottom, 1920.0, 40.0, 1.0, bg, (12, 0), &[flash], &[]);
        assert!(flashing.fills[0].color.r > flashing.fills[0].color.b);
        assert_eq!(flashing.fills.len(), 2);
        assert_eq!(scene.labels[1].align, Align::Left);
        assert_eq!(scene.labels[0].align, Align::Center);
    }

    #[test]
    fn status_changed_draws_green_stripe() {
        let bg = Color::rgb(0.0, 0.0, 0.0);
        let view = ButtonView {
            title: "agent".into(),
            active: false,
            hovered: false,
            minimized: false,
            flashing: false,
            attention: false,
            title_changed: false,
            status_changed: true,
            activity: ActivityState::Idle,
            child: false,
            header: false,
            idle: false,
            closable: false,
            close_slide: 0.0,
            close_hot: false,
            drag: Drag::None,
            offset_x: 0.0,
            offset_y: 0.0,
            lifted: false,
            start: None,
            tiling: Default::default(),
            effect: None,
            icon: None,
        };
        let scene = build_scene(Edge::Bottom, 1920.0, 40.0, 1.0, bg, (12, 0), &[view], &[]);
        assert!(scene
            .fills
            .iter()
            .any(|f| f.color.g > 0.8 && f.color.r < 0.3));
    }

    #[test]
    fn emoji_are_found_in_utf16_units() {
        assert_eq!(emoji_ranges("plain (1) text"), []);
        assert_eq!(emoji_ranges("\u{1f4a4} wr"), [(0, 2)]);
        assert_eq!(
            emoji_ranges("a\u{2733}\u{fe0f}b\u{1f4a4}"),
            [(1, 2), (4, 2)]
        );
    }

    #[test]
    fn glass_outlines_and_brightens_faint_titles() {
        let bg = Color::rgb(0.0, 0.0, 0.0);
        let mut scene = build_scene(Edge::Left, 200.0, 400.0, 2.0, bg, (1, 2), &[], &[]);
        scene.labels[0].color.a = MINIMIZED_OPACITY;
        assert_eq!(scene.edge_line, None);
        scene.apply_aero(Edge::Left, 200.0, 400.0, 2.0);
        assert_eq!(scene.edge_line, Some(2.0));
        assert_eq!(scene.labels[0].color.a, AERO_TEXT);
    }

    #[test]
    fn aero_glass_goes_under_the_content_and_shines_toward_the_desktop() {
        for (edge, shine) in [
            (Edge::Bottom, (0.0, 0.0, 200.0, 2.0)),
            (Edge::Top, (0.0, 38.0, 200.0, 40.0)),
            (Edge::Right, (0.0, 0.0, 2.0, 40.0)),
            (Edge::Left, (198.0, 0.0, 200.0, 40.0)),
        ] {
            let bg = Color::rgb(0.1, 0.1, 0.1);
            let mut scene = build_scene(edge, 200.0, 40.0, 2.0, bg, (1, 2), &[], &[]);
            let content = scene.fills.clone();
            scene.apply_aero(edge, 200.0, 40.0, 2.0);
            assert!(scene.background.a < 1.0);
            let glass = scene.fills.len() - content.len();
            let r = scene.fills[glass - 1].rect;
            assert_eq!((r.left, r.top, r.right, r.bottom), shine, "{edge:?}");
            assert_eq!(scene.fills[glass..], content[..]);
            if !edge.is_horizontal() {
                for pair in scene.fills[..glass - 1].windows(2) {
                    assert_eq!(pair[0].rect.right, pair[1].rect.left);
                    assert!(pair[0].color.a > pair[1].color.a);
                }
            }
        }
    }

    #[test]
    fn everything_on_a_task_button_is_cut_to_its_rounded_corners() {
        let button = ButtonView {
            title: "a".into(),
            active: false,
            hovered: false,
            minimized: false,
            flashing: false,
            attention: false,
            title_changed: true,
            status_changed: false,
            activity: ActivityState::default(),
            child: false,
            header: false,
            idle: false,
            closable: true,
            close_slide: 1.0,
            close_hot: false,
            drag: Drag::None,
            offset_x: 0.0,
            offset_y: 0.0,
            lifted: false,
            start: None,
            tiling: Default::default(),
            effect: None,
            icon: None,
        };
        let bg = Color::rgb(0.0, 0.0, 0.0);
        let scene = build_scene(Edge::Left, 200.0, 400.0, 2.0, bg, (1, 2), &[button], &[]);
        let bounds = scene.fills[0].rect;
        assert_eq!(scene.fills.len(), 3);
        for fill in &scene.fills {
            assert_eq!(
                fill.round,
                Some(Round {
                    bounds,
                    radius: 8.0,
                    face: None
                })
            );
        }
    }

    #[test]
    fn an_icon_glows_in_its_own_color_and_a_grey_one_in_plain_blue() {
        let icon = |bgra: [u8; 4]| Icon {
            id: 0,
            width: 2,
            height: 2,
            bgra: bgra.repeat(4),
        };
        assert_eq!(hot_tint(&icon([0, 0, 200, 255])), Color::rgb(1.0, 0.0, 0.0));
        assert_eq!(hot_tint(&icon([90, 90, 90, 255])), HOT_PLAIN);
    }
}
