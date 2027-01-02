//! The calendar flyout: the days of a month, where its parts go and how it is drawn.
use crate::clock::{self, Align, Time};
use crate::scene::{Color, Fill, Label, Rect, Round, Scene, Stroke, HOT_PLAIN};
use crate::Edge;

const CELL_W: f32 = 32.0;
const CELL_H: f32 = 24.0;
/// How dark the panel inside a glass frame is.
pub(crate) const AERO_WELL: f32 = 0.6;
/// The glass border around the inner panel.
const FRAME: f32 = 8.0;
const PAD: f32 = 6.0;
const TITLE_H: f32 = 34.0;
const HEADER_H: f32 = 28.0;
const WEEKDAYS_H: f32 = 20.0;
const COLUMN_GAP: f32 = 10.0;
/// Six weeks hold any month, so the flyout keeps its size from month to month.
pub const DAYS: usize = 42;
/// The corner radius of the flyout at 100% scale, that of rounded windows.
pub const RADIUS: f32 = 8.0;

/// Steps of the gloss that fades down the title.
const GLOSS_STRIPS: u32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date {
    pub year: u16,
    /// 1 to 12.
    pub month: u16,
    pub day: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Month {
    pub year: u16,
    /// 1 to 12.
    pub month: u16,
}

impl Month {
    pub fn of(date: Date) -> Month {
        Month {
            year: date.year,
            month: date.month,
        }
    }

    /// The month `by` months later, or earlier when negative.
    pub fn shift(self, by: i32) -> Month {
        let index = i32::from(self.year) * 12 + i32::from(self.month) - 1 + by;
        let index = index.clamp(12, 9999 * 12 + 11);
        Month {
            year: (index / 12) as u16,
            month: (index % 12) as u16 + 1,
        }
    }

    pub fn days(self) -> u16 {
        let y = self.year;
        let leap = y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
        match self.month {
            2 => 28 + u16::from(leap),
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }
}

/// The day of the week, 0 for Sunday.
pub fn weekday(date: Date) -> u16 {
    const SHIFT: [u32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let month = usize::from(date.month.clamp(1, 12));
    let y = u32::from(date.year) - u32::from(month < 3);
    ((y + y / 4 - y / 100 + y / 400 + SHIFT[month - 1] + u32::from(date.day)) % 7) as u16
}

/// The days shown for `month`, six weeks starting on `first_weekday` (0 for Sunday).
pub fn grid(month: Month, first_weekday: u16) -> [Date; DAYS] {
    let first = Date {
        year: month.year,
        month: month.month,
        day: 1,
    };
    let before = usize::from((weekday(first) + 7 - first_weekday % 7) % 7);
    let (previous, next) = (month.shift(-1), month.shift(1));
    let days = usize::from(month.days());
    std::array::from_fn(|i| {
        let (of, day) = if i < before {
            (previous, usize::from(previous.days()) + i + 1 - before)
        } else if i < before + days {
            (month, i + 1 - before)
        } else {
            (next, i + 1 - before - days)
        };
        Date {
            year: of.year,
            month: of.month,
            day: day as u16,
        }
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonthLayout {
    /// The month's name; a click on it goes back to today's month.
    pub title: Rect,
    pub weekdays: [Rect; 7],
    pub days: [Rect; DAYS],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    /// The scale the parts were laid out at, smaller than asked for when they had to shrink.
    pub scale: f32,
    /// The full date of today.
    pub title: Rect,
    /// The panel inside the glass frame, holding the months.
    pub panel: Rect,
    pub previous: Rect,
    pub next: Rect,
    pub months: Vec<MonthLayout>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Previous,
    Next,
    /// The title of the month at this position.
    Title(usize),
    /// A month and a day of its grid.
    Day(usize, usize),
}

fn rect(left: f32, top: f32, width: f32, height: f32) -> Rect {
    Rect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

fn inside(r: Rect, x: f32, y: f32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// Lays out `count` months (1 to 12) stacked, wrapping into further columns when `room`
/// (width, height) is not tall enough, and shrinking when that is not enough either.
pub fn layout(count: u32, scale: f32, room: (f32, f32)) -> Layout {
    let count = count.clamp(1, 12) as usize;
    let block_w = 7.0 * CELL_W;
    let block_h = HEADER_H + WEEKDAYS_H + 6.0 * CELL_H;
    let around = 2.0 * FRAME + TITLE_H + 2.0 * PAD;
    let size = |rows: usize| {
        let columns = count.div_ceil(rows);
        let width = 2.0 * (FRAME + PAD) + columns as f32 * (block_w + COLUMN_GAP) - COLUMN_GAP;
        (width, around + rows as f32 * block_h)
    };
    let tall = ((room.1 / scale - around) / block_h).floor() as usize;
    let rows = tall.clamp(1, count);
    let (width, height) = size(rows);
    let fit = (room.0 / (width * scale))
        .min(room.1 / (height * scale))
        .min(1.0);
    let s = scale * fit;
    let panel = rect(
        FRAME * s,
        (FRAME + TITLE_H) * s,
        (width - 2.0 * FRAME) * s,
        (height - 2.0 * FRAME - TITLE_H) * s,
    );
    let months = (0..count)
        .map(|i| {
            let left = panel.left + (PAD + (i / rows) as f32 * (block_w + COLUMN_GAP)) * s;
            let top = panel.top + (PAD + (i % rows) as f32 * block_h) * s;
            let cells = top + (HEADER_H + WEEKDAYS_H) * s;
            MonthLayout {
                title: rect(
                    left + CELL_W * s,
                    top,
                    (block_w - 2.0 * CELL_W) * s,
                    HEADER_H * s,
                ),
                weekdays: std::array::from_fn(|d| {
                    let x = left + d as f32 * CELL_W * s;
                    rect(x, top + HEADER_H * s, CELL_W * s, WEEKDAYS_H * s)
                }),
                days: std::array::from_fn(|d| {
                    let x = left + (d % 7) as f32 * CELL_W * s;
                    let y = cells + (d / 7) as f32 * CELL_H * s;
                    rect(x, y, CELL_W * s, CELL_H * s)
                }),
            }
        })
        .collect::<Vec<_>>();
    // The arrows flank the first month's name.
    let first = months[0].title;
    let previous = rect(first.left - CELL_W * s, first.top, CELL_W * s, HEADER_H * s);
    let next = rect(first.right, first.top, CELL_W * s, HEADER_H * s);
    Layout {
        width: width * s,
        height: height * s,
        scale: s,
        title: rect(
            FRAME * s,
            FRAME * s / 2.0,
            (width - 2.0 * FRAME) * s,
            TITLE_H * s,
        ),
        panel,
        previous,
        next,
        months,
    }
}

impl Layout {
    pub fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        if inside(self.previous, x, y) {
            return Some(Hit::Previous);
        }
        if inside(self.next, x, y) {
            return Some(Hit::Next);
        }
        self.months.iter().enumerate().find_map(|(i, month)| {
            if inside(month.title, x, y) {
                return Some(Hit::Title(i));
            }
            let day = month.days.iter().position(|r| inside(*r, x, y))?;
            Some(Hit::Day(i, day))
        })
    }
}

/// What the flyout shows besides its layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The month at the top.
    pub first: Month,
    pub today: Date,
    /// 0 for Sunday.
    pub first_weekday: u16,
    pub hot: Option<Hit>,
    pub pointer: Option<(f32, f32)>,
}

pub(crate) fn shade(value: f32, alpha: f32) -> Color {
    Color {
        r: value,
        g: value,
        b: value,
        a: alpha,
    }
}

const BLUE: Color = Color {
    r: 0.25,
    g: 0.55,
    b: 1.0,
    a: 0.55,
};
const BLUE_LINE: Color = Color {
    r: 0.55,
    g: 0.80,
    b: 1.0,
    a: 1.0,
};
// Dimmed by shade, not alpha: glass outlines and shadows follow the alpha.
const TEXT: Color = Color::rgb(0.96, 0.96, 0.97);
const TEXT_HEAD: Color = Color::rgb(0.70, 0.82, 0.96);
const TEXT_OTHER: Color = Color::rgb(0.52, 0.54, 0.58);

fn label(rect: Rect, text: String, color: Color, font_scale: f32) -> Label {
    Label {
        rect,
        text,
        color,
        align: Align::Center,
        font_scale,
        scroll_x: 0.0,
        marquee: None,
        opacity: 1.0,
        button: None,
    }
}

fn formatted(format: &str, date: Date) -> String {
    let time = Time {
        year: date.year,
        month: date.month,
        day: date.day,
        weekday: weekday(date),
        ..Time::default()
    };
    clock::render(format, &time)
        .into_iter()
        .next()
        .map(|line| line.text)
        .unwrap_or_default()
}

/// The full date, as in the title.
fn full_date(date: Date) -> String {
    format!("{} {}, {}", formatted("%A, %B", date), date.day, date.year)
}

/// The flyout's glass and rim: the sheen and a gloss down to near `panel_top`, then what `inner`
/// adds, then the border.
pub(crate) fn glass_frame(
    scene: &mut Scene,
    (width, height): (f32, f32),
    panel_top: f32,
    aero: bool,
    scale: f32,
    inner: impl FnOnce(&mut Scene),
) {
    let line = scale.round().max(1.0);
    let whole = rect(0.0, 0.0, width, height);
    if aero {
        // The sheen of a side bar, as on the previews.
        scene.apply_aero(Edge::Right, width, height, scale);
        let gloss = (panel_top * 0.55).round();
        let border = |i: u32| (gloss * i as f32 / GLOSS_STRIPS as f32).round();
        scene.fills.extend((0..GLOSS_STRIPS).map(|i| Fill {
            rect: Rect {
                top: border(i),
                bottom: border(i + 1),
                ..whole
            },
            color: shade(1.0, 0.22 - 0.16 * i as f32 / GLOSS_STRIPS as f32),
            round: None,
        }));
    }
    inner(scene);
    let radius = RADIUS * scale;
    for (inset, color) in [(0.0, shade(0.0, 0.65)), (line, shade(1.0, 0.45))] {
        scene.strokes.push(Stroke {
            rect: Rect {
                left: inset,
                top: inset,
                right: width - inset,
                bottom: height - inset,
            },
            radius: radius - inset,
            width: line,
            color,
        });
    }
}

/// The flyout on `background`, as glass when `aero`; `scale` is dpi / 96.
pub fn scene(layout: &Layout, view: View, background: Color, aero: bool, scale: f32) -> Scene {
    let s = layout.scale;
    let line = scale.round().max(1.0);
    let mut scene = Scene {
        background,
        font_px: 13.0 * s,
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
    let panel = Round {
        bounds: layout.panel,
        radius: 4.0 * s,
        face: None,
    };
    glass_frame(
        &mut scene,
        (layout.width, layout.height),
        layout.panel.top,
        aero,
        scale,
        |scene| {
            scene.fills.push(Fill {
                rect: layout.panel,
                // Darker than the frame, so that the days read on glass.
                color: shade(0.0, if aero { AERO_WELL } else { 0.25 }),
                round: Some(panel),
            });
            if !aero {
                scene.strokes.push(Stroke {
                    rect: layout.panel,
                    radius: panel.radius,
                    width: line,
                    color: shade(1.0, 0.12),
                });
            }
        },
    );
    scene.labels.push(label(
        layout.title,
        full_date(view.today),
        TEXT,
        15.0 / 13.0,
    ));
    for (rect, arrow, hit) in [
        (layout.previous, "\u{25c4}", Hit::Previous),
        (layout.next, "\u{25ba}", Hit::Next),
    ] {
        if view.hot == Some(hit) {
            light(&mut scene, rect, view.pointer, s, scale);
        }
        scene.labels.push(label(rect, arrow.into(), TEXT, 0.85));
    }
    for (i, month) in layout.months.iter().enumerate() {
        let shown = view.first.shift(i as i32);
        if view.hot == Some(Hit::Title(i)) {
            light(&mut scene, month.title, view.pointer, s, scale);
        }
        let first_day = Date {
            year: shown.year,
            month: shown.month,
            day: 1,
        };
        scene
            .labels
            .push(label(month.title, formatted("%B %Y", first_day), TEXT, 1.0));
        for (d, rect) in month.weekdays.iter().enumerate() {
            let time = Time {
                weekday: (view.first_weekday + d as u16) % 7,
                ..Time::default()
            };
            let name = clock::render("%a", &time)
                .first()
                .map(|line| line.text.chars().take(2).collect())
                .unwrap_or_default();
            scene.labels.push(label(*rect, name, TEXT_HEAD, 0.9));
        }
        let days = grid(shown, view.first_weekday);
        for (d, (date, rect)) in days.iter().zip(&month.days).enumerate() {
            let own = Month::of(*date) == shown;
            // Not on the dimmed copy of the day in the neighbouring month.
            if own && *date == view.today {
                scene.fills.push(Fill {
                    rect: *rect,
                    color: BLUE,
                    round: Some(Round {
                        bounds: *rect,
                        radius: 3.0 * s,
                        face: None,
                    }),
                });
                scene.strokes.push(Stroke {
                    rect: *rect,
                    radius: 3.0 * s,
                    width: line,
                    color: BLUE_LINE,
                });
            }
            if view.hot == Some(Hit::Day(i, d)) {
                light(&mut scene, *rect, view.pointer, s, scale);
            }
            let color = if own { TEXT } else { TEXT_OTHER };
            scene
                .labels
                .push(label(*rect, date.day.to_string(), color, 1.0));
        }
    }
    scene
}

/// The hover glow of the bar's buttons.
pub(crate) fn light(
    scene: &mut Scene,
    rect: Rect,
    pointer: Option<(f32, f32)>,
    s: f32,
    scale: f32,
) {
    scene.fills.push(Fill {
        rect,
        color: shade(1.0, 0.10),
        round: Some(Round {
            bounds: rect,
            radius: 4.0 * s,
            face: None,
        }),
    });
    scene.hot_track(rect, pointer, HOT_PLAIN, scale);
}

#[cfg(test)]
mod tests {
    use super::*;

    const BIG: (f32, f32) = (5000.0, 5000.0);

    fn date(year: u16, month: u16, day: u16) -> Date {
        Date { year, month, day }
    }

    fn month(year: u16, month: u16) -> Month {
        Month { year, month }
    }

    fn view() -> View {
        View {
            first: month(2026, 12),
            today: date(2026, 12, 30),
            first_weekday: 1,
            hot: None,
            pointer: None,
        }
    }

    #[test]
    fn months_step_over_years() {
        assert_eq!(month(2026, 12).shift(1), month(2027, 1));
        assert_eq!(month(2026, 1).shift(-1), month(2025, 12));
        assert_eq!(month(2026, 3).shift(-27), month(2023, 12));
        assert_eq!(month(1, 1).shift(-1), month(1, 1));
        assert_eq!(month(9999, 12).shift(1), month(9999, 12));
    }

    #[test]
    fn leap_years_and_weekdays() {
        assert_eq!(month(2024, 2).days(), 29);
        assert_eq!(month(2026, 2).days(), 28);
        assert_eq!(month(1900, 2).days(), 28);
        assert_eq!(month(2000, 2).days(), 29);
        assert_eq!(weekday(date(2026, 12, 30)), 3);
        assert_eq!(weekday(date(2000, 1, 1)), 6);
        assert_eq!(weekday(date(2024, 2, 29)), 4);
    }

    #[test]
    fn the_grid_fills_the_weeks_around_the_month() {
        // December 2026 starts on a Tuesday.
        let monday = grid(month(2026, 12), 1);
        assert_eq!(monday[0], date(2026, 11, 30));
        assert_eq!(monday[1], date(2026, 12, 1));
        assert_eq!(monday[31], date(2026, 12, 31));
        assert_eq!(monday[32], date(2027, 1, 1));
        assert_eq!(monday[41], date(2027, 1, 10));
        let sunday = grid(month(2026, 12), 0);
        assert_eq!(sunday[0], date(2026, 11, 29));
        assert_eq!(sunday[2], date(2026, 12, 1));
        // A month that starts on the first day of the week has no days before it.
        assert_eq!(grid(month(2026, 6), 1)[0], date(2026, 6, 1));
    }

    #[test]
    fn months_stack_then_wrap_then_shrink() {
        let three = layout(3, 1.0, BIG);
        assert_eq!((three.width, three.height), (252.0, 638.0));
        assert_eq!(three.months[1].title.left, three.months[0].title.left);
        assert!(three.months[1].title.top > three.months[0].days[41].top);
        let wrapped = layout(3, 1.0, (5000.0, 500.0));
        assert_eq!((wrapped.width, wrapped.height), (486.0, 446.0));
        assert_eq!(wrapped.months[2].title.top, wrapped.months[0].title.top);
        assert_eq!(wrapped.scale, 1.0);
        let tiny = layout(12, 2.0, (800.0, 600.0));
        assert!(tiny.width <= 800.01 && tiny.height <= 600.01);
        assert!(tiny.scale < 2.0);
        assert_eq!(layout(0, 1.0, BIG).months.len(), 1);
        assert_eq!(layout(99, 1.0, BIG).months.len(), 12);
    }

    #[test]
    fn the_pointer_hits_arrows_titles_and_days() {
        let l = layout(2, 1.5, BIG);
        let middle = |r: Rect| ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
        let at = |r: Rect| {
            let (x, y) = middle(r);
            l.hit(x, y)
        };
        assert_eq!(at(l.previous), Some(Hit::Previous));
        assert_eq!(at(l.next), Some(Hit::Next));
        assert_eq!(at(l.months[1].title), Some(Hit::Title(1)));
        assert_eq!(at(l.months[0].days[0]), Some(Hit::Day(0, 0)));
        assert_eq!(at(l.months[1].days[41]), Some(Hit::Day(1, 41)));
        assert_eq!(at(l.title), None);
        assert_eq!(at(l.months[0].weekdays[3]), None);
        assert_eq!(l.hit(1.0, 1.0), None);
    }

    #[test]
    fn today_is_boxed_once_and_other_months_are_dimmed() {
        let l = layout(2, 1.0, BIG);
        let back = Color::rgb(0.1, 0.1, 0.1);
        let drawn = scene(&l, view(), back, false, 1.0);
        assert_eq!(drawn.background, back);
        let boxes: Vec<&Fill> = drawn.fills.iter().filter(|f| f.color == BLUE).collect();
        assert_eq!(boxes.len(), 1);
        assert_eq!(boxes[0].rect, l.months[0].days[30]);
        assert_eq!(drawn.labels[0].text, "Wednesday, December 30, 2026");
        let text = |r: Rect| drawn.labels.iter().find(|l| l.rect == r).unwrap();
        assert_eq!(text(l.months[0].title).text, "December 2026");
        assert_eq!(text(l.months[1].title).text, "January 2027");
        assert_eq!(text(l.months[0].weekdays[0]).text, "Mo");
        assert_eq!(text(l.months[0].days[0]).color, TEXT_OTHER);
        assert_eq!(text(l.months[0].days[1]).color, TEXT);
        assert_eq!(drawn.edge_line, None);
    }

    #[test]
    fn hover_glows_and_aero_is_see_through() {
        let l = layout(1, 1.0, BIG);
        let back = Color::rgb(0.1, 0.1, 0.1);
        for hot in [Hit::Previous, Hit::Title(0), Hit::Day(0, 30)] {
            let drawn = scene(
                &l,
                View {
                    hot: Some(hot),
                    ..view()
                },
                back,
                true,
                1.0,
            );
            let glow = drawn.hot.unwrap();
            assert_eq!(drawn.fills[glow.after].rect, glow.bounds);
            assert!(drawn.background.a < 1.0);
        }
    }
}
