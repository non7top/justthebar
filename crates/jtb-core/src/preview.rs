//! Where the parts of the window preview popup go.
use crate::scene::Rect;

const THUMB_W: f32 = 200.0;
const THUMB_H: f32 = 130.0;
const TITLE_H: f32 = 22.0;
const PAD: f32 = 8.0;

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

/// Lays out one cell per window size in `sources`, in a row or in a column, shrunk together
/// when they would be longer than `room`.
pub fn preview_layout(
    sources: &[(i32, i32)],
    column: bool,
    scale: f32,
    room: f32,
) -> PreviewLayout {
    let count = sources.len() as f32;
    let cell = |s: f32| {
        (
            (THUMB_W + 2.0 * PAD) * s,
            (THUMB_H + TITLE_H + 2.0 * PAD) * s,
        )
    };
    let (w, h) = cell(scale);
    let length = count * if column { h } else { w };
    let fit = if length > room { room / length } else { 1.0 };
    let s = scale * fit;
    let (w, h) = cell(s);
    let cells = sources
        .iter()
        .enumerate()
        .map(|(i, &(sw, sh))| {
            let (x, y) = if column {
                (0.0, i as f32 * h)
            } else {
                (i as f32 * w, 0.0)
            };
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
    let (width, height) = if column {
        (w, count * h)
    } else {
        (count * w, h)
    };
    PreviewLayout {
        width,
        height,
        cells,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_follow_the_bar_direction_and_keep_the_window_shape() {
        let row = preview_layout(&[(1600, 900), (500, 1000)], false, 1.0, 5000.0);
        assert_eq!((row.width, row.height), (432.0, 168.0));
        assert_eq!(row.cells[1].frame.left, 216.0);
        let wide = row.cells[0].thumb;
        assert_eq!(wide.right - wide.left, 200.0);
        assert_eq!(wide.bottom - wide.top, 112.5);
        let tall = row.cells[1].thumb;
        assert_eq!(tall.right - tall.left, 65.0);
        let column = preview_layout(&[(1600, 900), (500, 1000)], true, 1.0, 5000.0);
        assert_eq!((column.width, column.height), (216.0, 336.0));
    }

    #[test]
    fn too_many_windows_shrink_to_the_room() {
        let row = preview_layout(&[(800, 600); 10], false, 1.0, 1080.0);
        assert!((row.width - 1080.0).abs() < 0.1);
    }
}
