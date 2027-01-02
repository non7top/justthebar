//! Where the parts of the window preview popup go.
use crate::clock::Align;
use crate::scene::{Color, Fill, Label, Rect, Round, Scene};
use crate::Edge;

const THUMB_W: f32 = 200.0;
const THUMB_H: f32 = 130.0;
const TITLE_H: f32 = 22.0;
const PAD: f32 = 8.0;
/// Border of panel glass around the cells.
const FRAME: f32 = 6.0;
/// More windows than this are laid out in two columns.
const ONE_LINE: usize = 3;

/// One window's share of the popup.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    /// The whole cell; a click in it picks the window.
    pub frame: Rect,
    pub title: Rect,
    /// The picture, in the shape of the window.
    pub thumb: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewLayout {
    pub width: f32,
    pub height: f32,
    pub cells: Vec<Cell>,
}

/// Lays out one cell per window size in `sources`: a few in a row or a column, as `column` says,
/// more in two columns. All shrink together when they would not fit in `room` (width, height).
pub fn preview_layout(
    sources: &[(i32, i32)],
    column: bool,
    scale: f32,
    room: (f32, f32),
) -> PreviewLayout {
    let count = sources.len();
    let columns = match count {
        n if n > ONE_LINE => 2,
        n if column => n.min(1),
        n => n,
    };
    let rows = count.div_ceil(columns.max(1));
    let size = |s: f32| {
        let w = (THUMB_W + 2.0 * PAD) * s;
        let h = (THUMB_H + TITLE_H + 2.0 * PAD) * s;
        let border = 2.0 * FRAME * s;
        (w, h, columns as f32 * w + border, rows as f32 * h + border)
    };
    let (_, _, width, height) = size(scale);
    let fit = (room.0 / width).min(room.1 / height).min(1.0);
    let s = scale * fit;
    let (w, h, width, height) = size(s);
    let edge = FRAME * s;
    let cells = sources
        .iter()
        .enumerate()
        .map(|(i, &(sw, sh))| {
            let x = edge + (i % columns) as f32 * w;
            let y = edge + (i / columns) as f32 * h;
            let frame = Rect {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            };
            let title = Rect {
                left: x + PAD * s,
                top: y + PAD * s / 2.0,
                right: frame.right - PAD * s,
                bottom: y + PAD * s / 2.0 + TITLE_H * s,
            };
            let (sw, sh) = (sw.max(1) as f32, sh.max(1) as f32);
            let shrink = (THUMB_W * s / sw).min(THUMB_H * s / sh);
            let (tw, th) = (sw * shrink, sh * shrink);
            let left = x + (w - tw) / 2.0;
            let top = title.bottom + PAD * s / 2.0 + (THUMB_H * s - th) / 2.0;
            Cell {
                frame,
                title,
                thumb: Rect {
                    left,
                    top,
                    right: left + tw,
                    bottom: top + th,
                },
            }
        })
        .collect();
    PreviewLayout {
        width,
        height,
        cells,
    }
}

/// The cell under the pointer, where on the popup the pointer is, and the color of the glow.
#[derive(Debug, Clone, Copy)]
pub struct Hover {
    pub cell: Option<usize>,
    pub pointer: Option<(f32, f32)>,
    pub tint: Color,
}

/// The popup drawn as a piece of the panel: its color or glass, a frame, the titles and a light
/// on the cell under the pointer. The pictures themselves are the window manager's.
pub fn preview_scene(
    layout: &PreviewLayout,
    titles: &[String],
    hover: Hover,
    background: Color,
    aero: bool,
    scale: f32,
) -> Scene {
    let mut scene = Scene {
        background,
        font_px: 13.0 * scale,
        fills: Vec::new(),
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
    let (width, height) = (layout.width, layout.height);
    if aero {
        // A side bar's fading sheen: the half-height gloss shows as a hard line on a tall popup.
        scene.apply_aero(Edge::Right, width, height, scale);
    }
    let shade = |v, a| Color {
        r: v,
        g: v,
        b: v,
        a,
    };
    let line = scale.round().max(1.0);
    for (inset, color) in [(0.0, shade(0.0, 0.6)), (line, shade(1.0, 0.35))] {
        let (left, top) = (inset, inset);
        let (right, bottom) = (width - inset, height - inset);
        for rect in [
            Rect {
                left,
                top,
                right,
                bottom: top + line,
            },
            Rect {
                left,
                top: bottom - line,
                right,
                bottom,
            },
            Rect {
                left,
                top: top + line,
                right: left + line,
                bottom: bottom - line,
            },
            Rect {
                left: right - line,
                top: top + line,
                right,
                bottom: bottom - line,
            },
        ] {
            scene.fills.push(Fill {
                rect,
                color,
                round: None,
            });
        }
    }
    if let Some(cell) = hover.cell.and_then(|i| layout.cells.get(i)) {
        scene.fills.push(Fill {
            rect: cell.frame,
            color: shade(1.0, 0.16),
            round: Some(Round {
                bounds: cell.frame,
                radius: 4.0 * scale,
                face: None,
            }),
        });
        // Lit as the hovered button of the bar is.
        scene.hot_track(cell.frame, hover.pointer, hover.tint, scale);
    }
    scene.labels = layout
        .cells
        .iter()
        .zip(titles)
        .map(|(cell, title)| Label {
            rect: cell.title,
            text: title.clone(),
            color: shade(0.94, 1.0),
            align: Align::Left,
            font_scale: 1.0,
            scroll_x: 0.0,
            marquee: None,
            opacity: 1.0,
            button: None,
        })
        .collect();
    scene
}

#[cfg(test)]
mod tests {
    use super::*;

    const BIG: (f32, f32) = (5000.0, 5000.0);

    #[test]
    fn cells_follow_the_bar_direction_and_keep_the_window_shape() {
        let row = preview_layout(&[(1600, 900), (500, 1000)], false, 1.0, BIG);
        assert_eq!((row.width, row.height), (444.0, 180.0));
        assert_eq!(row.cells[1].frame.left, 222.0);
        let wide = row.cells[0].thumb;
        assert_eq!(wide.right - wide.left, 200.0);
        assert_eq!(wide.bottom - wide.top, 112.5);
        let tall = row.cells[1].thumb;
        assert_eq!(tall.right - tall.left, 65.0);
        let column = preview_layout(&[(1600, 900), (500, 1000)], true, 1.0, BIG);
        assert_eq!((column.width, column.height), (228.0, 348.0));
    }

    #[test]
    fn too_many_windows_shrink_to_the_room() {
        let row = preview_layout(&[(800, 600); 10], false, 1.0, (1920.0, 1080.0));
        assert!(row.width <= 1920.0 && row.height <= 1080.01);
    }

    #[test]
    fn many_windows_take_two_columns() {
        for column in [false, true] {
            let grid = preview_layout(&[(800, 600); 5], column, 1.0, BIG);
            assert_eq!((grid.width, grid.height), (444.0, 516.0));
            let second = grid.cells[1].frame;
            assert_eq!((second.left, second.top), (222.0, 6.0));
            assert_eq!(grid.cells[2].frame.top, 174.0);
        }
    }

    #[test]
    fn the_popup_has_a_frame_a_title_per_window_and_a_lit_cell() {
        let layout = preview_layout(&[(800, 600); 2], false, 1.0, BIG);
        let titles = ["one".to_string(), "two".to_string()];
        let back = Color::rgb(0.1, 0.1, 0.1);
        let none = Hover {
            cell: None,
            pointer: None,
            tint: back,
        };
        let plain = preview_scene(&layout, &titles, none, back, false, 1.0);
        assert_eq!((plain.fills.len(), plain.labels.len()), (8, 2));
        assert_eq!(plain.background, back);
        let second = Hover {
            cell: Some(1),
            ..none
        };
        let lit = preview_scene(&layout, &titles, second, back, true, 1.0);
        assert!(lit.background.a < 1.0);
        assert_eq!(lit.fills.last().unwrap().rect, layout.cells[1].frame);
        assert_eq!(lit.hot.unwrap().bounds, layout.cells[1].frame);
    }
}
