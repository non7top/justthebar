//! Rows of equal cells that hold the bar's widgets. A slot is a cell's number counted through the
//! rows in order; empty cells count.
use serde::{Deserialize, Serialize};

use crate::config::WidgetConfig;

pub const MAX_CELLS: usize = 6;

/// The clock as a widget; unlike the others, a bar shows it at its end while it is not placed.
pub const CLOCK: &str = "clock";
/// The Start button as a widget; unplaced, it is at the start of every bar.
pub const START: &str = "start";

/// The notification area as a widget: a row as tall as its icons need.
pub const TRAY: &str = "tray";
/// The task list as a widget: it takes the room the other rows of its bar leave.
pub const TASKS: &str = "tasks";

/// Whether `name` is a part that every bar has at a fixed place until it is made a widget.
pub fn is_fixed_part(name: &str) -> bool {
    [CLOCK, START, TRAY, TASKS].contains(&name)
}

/// The parts that are gone after the rows go from `before` to `after`, `removed` being those
/// gone until now.
pub fn removed_parts(before: &[Container], after: &[Container], removed: &[String]) -> Vec<String> {
    [CLOCK, START, TRAY, TASKS]
        .into_iter()
        .filter(|&part| {
            !placed(&[], after, part)
                && (placed(&[], before, part) || removed.iter().any(|r| r == part))
        })
        .map(String::from)
        .collect()
}

/// Whether the config puts `name` among the widgets on a bar: in a row, or without rows in the
/// flat list.
pub fn placed(widgets: &[WidgetConfig], rows: &[Container], name: &str) -> bool {
    if rows.is_empty() {
        widgets.iter().any(|w| w.name == name)
    } else {
        rows.iter().any(|r| r.slots().any(|n| n == Some(name)))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Container {
    /// The bar (0-based, as in `bars`) the row is on; none is the bar with the notification area.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar: Option<usize>,
    pub cells: usize,
    /// Widget names by cell; null or missing is an empty cell.
    #[serde(default)]
    pub items: Vec<Option<String>>,
}

impl Container {
    pub fn new(cells: usize) -> Container {
        let cells = cells.clamp(1, MAX_CELLS);
        Container {
            bar: None,
            cells,
            items: vec![None; cells],
        }
    }

    /// The name in every cell, empty ones as none.
    pub fn slots(&self) -> impl Iterator<Item = Option<&str>> {
        (0..self.cells).map(|i| self.items.get(i).and_then(|n| n.as_deref()))
    }
}

/// The rows a flat widget list turns into when it is first edited.
pub fn from_names<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<Container> {
    let names: Vec<&str> = names.into_iter().collect();
    names
        .chunks(MAX_CELLS)
        .map(|chunk| Container {
            bar: None,
            cells: chunk.len(),
            items: chunk.iter().map(|n| Some(n.to_string())).collect(),
        })
        .collect()
}

/// Makes every row's `items` as long as its `cells`.
fn normalize(rows: &mut [Container]) {
    for row in rows {
        row.cells = row.cells.clamp(1, MAX_CELLS);
        row.items.resize(row.cells, None);
    }
}

/// The cell of `slot`.
fn cell(rows: &mut [Container], slot: usize) -> Option<&mut Option<String>> {
    normalize(rows);
    rows.iter_mut().flat_map(|r| r.items.iter_mut()).nth(slot)
}

/// Swaps two cells, so that moving onto an empty one just moves; false when nothing changed.
pub fn move_item(rows: &mut [Container], from: usize, to: usize) -> bool {
    let (Some(a), Some(b)) = (
        cell(rows, from).map(|c| c.clone()),
        cell(rows, to).map(|c| c.clone()),
    ) else {
        return false;
    };
    if from == to || a == b {
        return false;
    }
    if let Some(c) = cell(rows, from) {
        *c = b;
    }
    if let Some(c) = cell(rows, to) {
        *c = a;
    }
    true
}

/// Puts a widget into a cell; one that was there moves to the next free cell, and without one the
/// put is refused.
pub fn put(rows: &mut [Container], slot: usize, name: &str) -> bool {
    normalize(rows);
    let cells: Vec<bool> = rows
        .iter()
        .flat_map(|r| r.items.iter().map(Option::is_some))
        .collect();
    let Some(&taken) = cells.get(slot) else {
        return false;
    };
    if taken {
        // The occupant stays on its bar.
        let bars: Vec<Option<usize>> = rows
            .iter()
            .flat_map(|r| std::iter::repeat_n(r.bar, r.cells))
            .collect();
        let free = (slot + 1..cells.len())
            .chain(0..slot)
            .find(|&i| !cells[i] && bars[i] == bars[slot]);
        let Some(free) = free else {
            return false;
        };
        move_item(rows, slot, free);
    }
    if let Some(c) = cell(rows, slot) {
        *c = Some(name.to_string());
    }
    true
}

pub fn remove(rows: &mut [Container], slot: usize) -> bool {
    cell(rows, slot).is_some_and(|c| c.take().is_some())
}

/// What letting go of a drag would do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placing<'a> {
    Move {
        from: usize,
        to: usize,
    },
    Widget {
        name: &'a str,
        slot: usize,
    },
    Row {
        cells: usize,
        at: usize,
        bar: Option<usize>,
    },
    /// A widget from elsewhere, in a new one-cell row.
    NewRow {
        name: &'a str,
        at: usize,
        bar: Option<usize>,
    },
    /// The widget of slot `from` moving into a new one-cell row on another bar.
    Split {
        from: usize,
        at: usize,
        bar: Option<usize>,
    },
}

/// The rows as they would be after `placing`, and the slots that show what was placed.
pub fn preview(rows: &[Container], placing: Placing) -> Option<(Vec<Container>, Vec<usize>)> {
    let mut rows = rows.to_vec();
    // There is one notification area, and one task list on a bar.
    match placing {
        Placing::Widget { name: TRAY, .. } | Placing::NewRow { name: TRAY, .. } => {
            displace(&mut rows, TRAY, None);
        }
        Placing::Widget { name: TASKS, slot } => {
            let bar = row_of(&rows, slot).map(|row| rows[row].bar);
            displace(&mut rows, TASKS, bar);
        }
        Placing::NewRow {
            name: TASKS, bar, ..
        } => displace(&mut rows, TASKS, Some(bar)),
        _ => {}
    }
    let marked = match placing {
        Placing::Move { from, to } => {
            cell(&mut rows, from)?.as_ref()?;
            cell(&mut rows, to)?;
            move_item(&mut rows, from, to);
            vec![to]
        }
        Placing::Widget { name, slot } => put(&mut rows, slot, name).then(|| vec![slot])?,
        Placing::Row { cells, at, bar } => {
            let at = at.min(rows.len());
            add_row(&mut rows, at, cells, bar);
            let first = rows[..at].iter().map(|r| r.cells).sum::<usize>();
            (first..first + rows[at].cells).collect()
        }
        Placing::NewRow { name, at, bar } => {
            vec![new_row_with(&mut rows, at, bar, name.to_string())]
        }
        Placing::Split { from, at, bar } => {
            let name = cell(&mut rows, from)?.take()?;
            let source = row_of(&rows, from)?;
            let mut at = at.min(rows.len());
            // A one-cell row left empty goes with its widget.
            if rows[source].cells == 1 {
                rows.remove(source);
                at -= usize::from(source < at);
            }
            vec![new_row_with(&mut rows, at, bar, name)]
        }
    };
    Some((rows, marked))
}

/// Empties the cells holding `name`, on `bar` only when one is given.
fn displace(rows: &mut [Container], name: &str, bar: Option<Option<usize>>) {
    for row in rows.iter_mut().filter(|r| bar.is_none_or(|b| r.bar == b)) {
        for item in &mut row.items {
            if item.as_deref() == Some(name) {
                *item = None;
            }
        }
    }
}

/// Adds a one-cell row holding `name`; returns its slot.
fn new_row_with(rows: &mut Vec<Container>, at: usize, bar: Option<usize>, name: String) -> usize {
    let at = at.min(rows.len());
    add_row(rows, at, 1, bar);
    rows[at].items[0] = Some(name);
    rows[..at].iter().map(|r| r.cells).sum()
}

/// Where a new row dropped at `at` goes: after every row whose middle is before it. `spans` is
/// each slot's start and end along the bar's long side.
pub fn row_boundary(rows: &[Container], spans: &[(f32, f32)], at: f32) -> usize {
    let mut spans = spans.iter();
    rows.iter()
        .filter(|row| {
            let (start, end) = spans
                .by_ref()
                .take(row.cells)
                .fold((f32::MAX, f32::MIN), |(a, b), s| (a.min(s.0), b.max(s.1)));
            (start + end) / 2.0 < at
        })
        .count()
}

pub fn add_row(rows: &mut Vec<Container>, at: usize, cells: usize, bar: Option<usize>) {
    let row = Container {
        bar,
        ..Container::new(cells)
    };
    rows.insert(at.min(rows.len()), row);
}

/// Where among all rows a new one goes that is to be the `nth` of those on `bar`.
pub fn insert_index(rows: &[Container], bar: Option<usize>, nth: usize) -> usize {
    let on: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].bar == bar).collect();
    on.get(nth)
        .copied()
        .unwrap_or_else(|| on.last().map_or(rows.len(), |last| last + 1))
}

/// The row of `slot`.
pub fn row_of(rows: &[Container], slot: usize) -> Option<usize> {
    let mut end = 0;
    rows.iter().position(|row| {
        end += row.cells;
        slot < end
    })
}

/// Removes a row with its widgets; the last one stays, as without rows the flat list comes back.
pub fn drop_row(rows: &mut Vec<Container>, at: usize) -> bool {
    let drop = rows.len() > 1 && at < rows.len();
    if drop {
        rows.remove(at);
    }
    drop
}

/// Removes a row and moves its widgets into free cells of the others; refused when they do not fit.
pub fn remove_row(rows: &mut Vec<Container>, at: usize) -> bool {
    normalize(rows);
    if at >= rows.len() {
        return false;
    }
    let bar = rows[at].bar;
    let free = rows
        .iter()
        .enumerate()
        .filter(|(i, row)| *i != at && row.bar == bar)
        .flat_map(|(_, r)| &r.items)
        .filter(|c| c.is_none())
        .count();
    if rows[at].items.iter().flatten().count() > free {
        return false;
    }
    let mut homeless = rows.remove(at).items.into_iter().flatten();
    let same = rows.iter_mut().filter(|r| r.bar == bar);
    for c in same.flat_map(|r| r.items.iter_mut()) {
        if c.is_none() {
            *c = homeless.next();
        }
    }
    true
}

/// Changes a row's cell count; refused when its widgets would not fit.
pub fn set_cells(rows: &mut [Container], at: usize, cells: usize) -> bool {
    normalize(rows);
    let Some(row) = rows.get_mut(at) else {
        return false;
    };
    if !(1..=MAX_CELLS).contains(&cells) || row.items.iter().flatten().count() > cells {
        return false;
    }
    // Widgets keep their cells where they can, else close up to the left.
    if row.items.iter().skip(cells).any(Option::is_some) {
        row.items.retain(Option::is_some);
    }
    row.cells = cells;
    row.items.resize(cells, None);
    true
}

pub fn move_row(rows: &mut [Container], at: usize, to: usize) -> bool {
    if at >= rows.len() || to >= rows.len() || at == to {
        return false;
    }
    if at < to {
        rows[at..=to].rotate_left(1);
    } else {
        rows[to..=at].rotate_right(1);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(layout: &[&[&str]]) -> Vec<Container> {
        layout
            .iter()
            .map(|cells| Container {
                bar: None,
                cells: cells.len(),
                items: cells
                    .iter()
                    .map(|n| (!n.is_empty()).then(|| n.to_string()))
                    .collect(),
            })
            .collect()
    }

    #[test]
    fn a_part_is_placed_by_a_row_or_without_rows_by_the_list() {
        let list = [WidgetConfig {
            name: CLOCK.to_string(),
            place: Default::default(),
        }];
        assert!(!placed(&[], &[], CLOCK));
        assert!(placed(&list, &[], CLOCK));
        // Rows replace the list.
        assert!(!placed(&list, &rows(&[&["a"]]), CLOCK));
        assert!(placed(&[], &rows(&[&["a", "clock"]]), CLOCK));
    }

    #[test]
    fn the_tray_is_single_and_a_bar_has_one_task_list() {
        let mut r = rows(&[&["tray", "tasks"], &[""], &["tasks"]]);
        r[2].bar = Some(1);
        let put = |name, at| Placing::NewRow {
            name,
            at,
            bar: Some(1),
        };
        let (moved, _) = preview(&r, put(TRAY, 3)).unwrap();
        assert_eq!(moved[0].items[0], None);
        let (moved, _) = preview(&r, put(TASKS, 3)).unwrap();
        assert_eq!(moved[0].items[1].as_deref(), Some(TASKS));
        assert_eq!(moved[2].items, [None]);
    }

    #[test]
    fn a_part_taken_off_stays_gone_until_it_is_placed_again() {
        let with = rows(&[&["clock", "start"]]);
        let without = rows(&[&["clock", ""]]);
        let removed = removed_parts(&with, &without, &[]);
        assert_eq!(removed, [START]);
        assert_eq!(removed_parts(&without, &without, &removed), [START]);
        assert!(removed_parts(&without, &with, &removed).is_empty());
    }

    #[test]
    fn a_move_swaps_and_counts_slots_through_the_rows() {
        let mut r = rows(&[&["a"], &["b", ""]]);
        assert!(move_item(&mut r, 0, 2));
        assert_eq!(r, rows(&[&[""], &["b", "a"]]));
        assert!(!move_item(&mut r, 1, 9));
        assert!(!move_item(&mut r, 1, 1));
    }

    #[test]
    fn a_new_row_goes_to_the_nearest_boundary() {
        let r = rows(&[&["a", "b"], &[""]]);
        let spans = [(0.0, 40.0), (0.0, 40.0), (42.0, 82.0)];
        // Either side of the gap between the rows gives the same place.
        for at in [30.0, 40.0, 41.0, 42.0, 50.0] {
            assert_eq!(row_boundary(&r, &spans, at), 1);
        }
        assert_eq!(row_boundary(&r, &spans, 10.0), 0);
        assert_eq!(row_boundary(&r, &spans, 70.0), 2);
    }

    #[test]
    fn a_dragged_off_row_goes_with_its_widgets() {
        let mut r = rows(&[&["a", "b"], &["c"]]);
        assert_eq!(row_of(&r, 2), Some(1));
        assert_eq!(row_of(&r, 3), None);
        assert!(drop_row(&mut r, 0));
        assert_eq!(r, rows(&[&["c"]]));
        assert!(!drop_row(&mut r, 0));
    }

    #[test]
    fn a_preview_shows_the_drop_without_changing_the_rows() {
        let r = rows(&[&["a", ""], &["b"]]);
        let (p, marked) = preview(
            &r,
            Placing::Row {
                cells: 2,
                at: 1,
                bar: None,
            },
        )
        .unwrap();
        assert_eq!(
            (p, marked),
            (rows(&[&["a", ""], &["", ""], &["b"]]), vec![2, 3])
        );
        let (p, marked) = preview(&r, Placing::Widget { name: "c", slot: 0 }).unwrap();
        assert_eq!((p, marked), (rows(&[&["c", "a"], &["b"]]), vec![0]));
        let (p, _) = preview(&r, Placing::Move { from: 2, to: 0 }).unwrap();
        assert_eq!(p, rows(&[&["b", ""], &["a"]]));
        assert_eq!(preview(&r, Placing::Move { from: 1, to: 0 }), None);
        assert_eq!(r, rows(&[&["a", ""], &["b"]]));
    }

    #[test]
    fn a_widget_moves_to_a_new_row_on_another_bar() {
        let base = rows(&[&["a"], &["b", ""]]);
        let split = Placing::Split {
            from: 0,
            at: 2,
            bar: Some(1),
        };
        let (moved, marked) = preview(&base, split).unwrap();
        assert_eq!((moved.len(), marked), (2, vec![2]));
        assert_eq!(moved[1].bar, Some(1));
        assert_eq!(moved[1].items, [Some("a".to_string())]);
        let kept = Placing::Split {
            from: 1,
            at: 0,
            bar: Some(1),
        };
        let (moved, marked) = preview(&base, kept).unwrap();
        assert_eq!((moved.len(), marked), (3, vec![0]));
        assert_eq!(moved[2].items, [None, None]);
    }

    #[test]
    fn rows_of_other_bars_are_left_alone() {
        let mut r = rows(&[&["a"], &[""], &["b"], &[""]]);
        for row in &mut r[1..3] {
            row.bar = Some(1);
        }
        assert_eq!(insert_index(&r, Some(1), 0), 1);
        assert_eq!(insert_index(&r, Some(1), 2), 3);
        assert_eq!(insert_index(&r, Some(2), 0), 4);
        assert!(put(&mut r, 0, "c"));
        assert_eq!(r[3].items, [Some("a".to_string())]);
        assert_eq!(r[1].items, [None]);
    }

    #[test]
    fn a_put_pushes_the_occupant_to_a_free_cell() {
        let mut r = rows(&[&["a", "b", ""]]);
        assert!(put(&mut r, 0, "a"));
        assert_eq!(r, rows(&[&["a", "b", "a"]]));
        assert!(!put(&mut r, 1, "c"));
        assert!(remove(&mut r, 1));
        assert!(!remove(&mut r, 1));
    }

    #[test]
    fn a_row_goes_only_when_its_widgets_fit_elsewhere() {
        let mut r = rows(&[&["a", "b"], &["c"], &[""]]);
        assert!(!remove_row(&mut r, 0));
        assert!(remove_row(&mut r, 1));
        assert_eq!(r, rows(&[&["a", "b"], &["c"]]));
        let mut r = rows(&[&["a"], &["", "b"]]);
        assert!(remove_row(&mut r, 0));
        assert_eq!(r, rows(&[&["a", "b"]]));
    }

    #[test]
    fn cells_change_without_losing_widgets() {
        let mut r = rows(&[&["", "a", "", "b"]]);
        assert!(!set_cells(&mut r, 0, 1));
        assert!(set_cells(&mut r, 0, 2));
        assert_eq!(r, rows(&[&["a", "b"]]));
        assert!(!set_cells(&mut r, 0, MAX_CELLS + 1));
        add_row(&mut r, 0, 1, None);
        assert!(move_row(&mut r, 0, 1));
        assert_eq!(r, rows(&[&["a", "b"], &[""]]));
    }

    #[test]
    fn a_flat_list_becomes_rows_and_a_short_row_is_padded() {
        let names = ["a", "b", "c", "d", "e", "f", "g"];
        let r = from_names(names);
        assert_eq!((r.len(), r[0].cells, r[1].cells), (2, MAX_CELLS, 1));
        let short: Container = serde_json::from_str(r#"{"cells": 3}"#).unwrap();
        assert_eq!(short.slots().collect::<Vec<_>>(), [None, None, None]);
    }
}
