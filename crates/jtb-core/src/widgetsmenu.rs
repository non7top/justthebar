//! The widgets window: where its cards, rows and buttons go, what is under the pointer and how it
//! is drawn.
use crate::calendar::{glass_frame, light, shade};
use crate::clock::Align;
use crate::config::ButtonStyle;
use crate::scene::{
    build_scene_with_widgets, Color, Fill, Label, Rect, Round, Scene, Stroke, WidgetView,
};
use crate::Edge;

const FRAME: f32 = 8.0;
const PAD: f32 = 8.0;
const TITLE_H: f32 = 30.0;
const COLUMNS: usize = 3;
const CARD_W: f32 = 200.0;
const CARD_H: f32 = 204.0;
const CARD_GAP: f32 = 8.0;
const PREVIEW_H: f32 = 108.0;
const DESC_LINE: f32 = 15.0;
const DESC_LINES: usize = 4;
const BAR_W: f32 = 10.0;
const HEADING_H: f32 = 22.0;
const ROW_H: f32 = 22.0;
const ROWS_SHOWN: f32 = 5.0;
const BUTTON_H: f32 = 28.0;
const HINT_LINE: f32 = 16.0;
const CARDS_H: f32 = 2.0 * CARD_H + CARD_GAP;
const WIDTH: f32 =
    2.0 * (FRAME + PAD) + COLUMNS as f32 * (CARD_W + CARD_GAP) - CARD_GAP + PAD + BAR_W;
/// Everything but the cards.
const AROUND: f32 = 2.0 * FRAME
    + TITLE_H
    + 2.0 * PAD
    + HEADING_H
    + ROWS_SHOWN * ROW_H
    + PAD
    + BUTTON_H
    + PAD
    + 2.0 * HINT_LINE;
/// Segoe UI's average letter, in ems; wide enough that a wrapped line is not cut short.
const LETTER_EM: f32 = 0.5;

/// The buttons under the row list, in order.
pub const BUTTONS: [&str; 5] = [
    "Fewer cells",
    "More cells",
    "Move up",
    "Move down",
    "Remove row",
];

/// One of the two lists that scroll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Cards,
    Rows,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Close,
    /// The title bar, which moves the window.
    Title,
    Card(usize),
    Row(usize),
    Button(usize),
    Thumb(List),
    /// A scrollbar beside its thumb.
    Track(List),
}

/// A list's viewport and scrollbar, and how tall what it holds is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scroll {
    pub view: Rect,
    pub track: Rect,
    pub content: f32,
}

impl Scroll {
    fn height(&self) -> f32 {
        self.view.bottom - self.view.top
    }

    pub fn clamp(&self, offset: f32) -> f32 {
        offset.min(self.content - self.height()).max(0.0)
    }

    /// None when everything fits.
    pub fn thumb(&self, offset: f32) -> Option<Rect> {
        let (height, track) = (self.height(), self.track.bottom - self.track.top);
        if self.content <= height + 0.5 {
            return None;
        }
        let length = (track * height / self.content).max(track.min(24.0));
        let at = self.clamp(offset) / (self.content - height);
        let top = self.track.top + (track - length) * at;
        Some(Rect {
            top,
            bottom: top + length,
            ..self.track
        })
    }

    /// The offset that puts the thumb's top at `top`.
    pub fn offset_for(&self, top: f32) -> f32 {
        let Some(thumb) = self.thumb(0.0) else {
            return 0.0;
        };
        let room = (self.track.bottom - self.track.top) - (thumb.bottom - thumb.top);
        let at = (top - self.track.top) / room.max(1.0);
        self.clamp(at * (self.content - self.height()))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    /// Smaller than asked for when the window had to shrink.
    pub scale: f32,
    pub title: Rect,
    pub close: Rect,
    /// The dark panel behind the cards.
    pub panel: Rect,
    pub cards: Scroll,
    pub heading: Rect,
    pub rows: Scroll,
    pub buttons: [Rect; 5],
    pub hint: Rect,
    card_count: usize,
    row_count: usize,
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

/// Lays out `cards` cards and `rows` rows; the card list shortens, and then everything shrinks,
/// to stay within `room` (width, height).
pub fn layout(cards: usize, rows: usize, scale: f32, room: (f32, f32)) -> Layout {
    let cards_h = (room.1 / scale - AROUND).clamp(CARD_H, CARDS_H);
    let fit = (room.0 / (WIDTH * scale))
        .min(room.1 / ((AROUND + cards_h) * scale))
        .min(1.0);
    let s = scale * fit;
    let at = |x: f32, y: f32, w: f32, h: f32| rect(x * s, y * s, w * s, h * s);
    let inner = WIDTH - 2.0 * FRAME;
    let list_w = inner - 2.0 * PAD;
    let panel_top = FRAME + TITLE_H;
    let cards_top = panel_top + PAD;
    let heading_top = cards_top + cards_h + PAD;
    let rows_top = heading_top + HEADING_H;
    let buttons_top = rows_top + ROWS_SHOWN * ROW_H + PAD;
    let hint_top = buttons_top + BUTTON_H + PAD;
    let scroll = |top: f32, height: f32, content: f32| Scroll {
        view: at(FRAME + PAD, top, list_w - BAR_W - PAD, height),
        track: at(FRAME + PAD + list_w - BAR_W, top, BAR_W, height),
        content: content * s,
    };
    let lines = cards.div_ceil(COLUMNS) as f32;
    let button_w = (list_w - 4.0 * CARD_GAP) / 5.0;
    Layout {
        width: WIDTH * s,
        height: (AROUND + cards_h) * s,
        scale: s,
        title: at(FRAME, FRAME / 2.0, inner, TITLE_H),
        close: at(WIDTH - FRAME - 44.0, FRAME / 2.0, 44.0, 22.0),
        panel: at(FRAME, panel_top, inner, cards_h + 2.0 * PAD),
        cards: scroll(cards_top, cards_h, lines * (CARD_H + CARD_GAP) - CARD_GAP),
        heading: at(FRAME + PAD, heading_top, list_w, HEADING_H),
        rows: scroll(rows_top, ROWS_SHOWN * ROW_H, rows as f32 * ROW_H),
        buttons: std::array::from_fn(|i| {
            let x = FRAME + PAD + i as f32 * (button_w + CARD_GAP);
            at(x, buttons_top, button_w, BUTTON_H)
        }),
        hint: at(FRAME + PAD, hint_top, list_w, 2.0 * HINT_LINE),
        card_count: cards,
        row_count: rows,
    }
}

impl Layout {
    pub fn list(&self, list: List) -> &Scroll {
        match list {
            List::Cards => &self.cards,
            List::Rows => &self.rows,
        }
    }

    /// Card `index` with the list scrolled by `offset`.
    pub fn card(&self, index: usize, offset: f32) -> Rect {
        let s = self.scale;
        rect(
            self.cards.view.left + (index % COLUMNS) as f32 * (CARD_W + CARD_GAP) * s,
            self.cards.view.top + (index / COLUMNS) as f32 * (CARD_H + CARD_GAP) * s - offset,
            CARD_W * s,
            CARD_H * s,
        )
    }

    pub fn row(&self, index: usize, offset: f32) -> Rect {
        let view = self.rows.view;
        rect(
            view.left,
            view.top + index as f32 * ROW_H * self.scale - offset,
            view.right - view.left,
            ROW_H * self.scale,
        )
    }

    /// The rows' offset that shows row `index`, moving as little as possible from `offset`.
    pub fn reveal_row(&self, index: usize, offset: f32) -> f32 {
        let row = self.row(index, 0.0);
        let view = self.rows.view;
        let lowest = row.bottom - view.bottom;
        self.rows.clamp(offset.max(lowest).min(row.top - view.top))
    }

    /// What is at (`x`, `y`) with the lists scrolled by `offsets` (cards, rows).
    pub fn hit(&self, x: f32, y: f32, offsets: (f32, f32)) -> Option<Hit> {
        if inside(self.close, x, y) {
            return Some(Hit::Close);
        }
        if y >= 0.0 && y < self.panel.top && x >= 0.0 && x < self.width {
            return Some(Hit::Title);
        }
        for (list, offset) in [(List::Cards, offsets.0), (List::Rows, offsets.1)] {
            let scroll = self.list(list);
            if inside(scroll.track, x, y) {
                let thumb = scroll.thumb(offset)?;
                return Some(if inside(thumb, x, y) {
                    Hit::Thumb(list)
                } else {
                    Hit::Track(list)
                });
            }
        }
        if inside(self.cards.view, x, y) {
            return (0..self.card_count)
                .find(|&i| inside(self.card(i, offsets.0), x, y))
                .map(Hit::Card);
        }
        if inside(self.rows.view, x, y) {
            return (0..self.row_count)
                .find(|&i| inside(self.row(i, offsets.1), x, y))
                .map(Hit::Row);
        }
        self.buttons
            .iter()
            .position(|b| inside(*b, x, y))
            .map(Hit::Button)
    }
}

/// `text` broken at spaces into lines of at most `letters`; the last of `lines` takes the rest.
pub fn wrap(text: &str, letters: usize, lines: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        let full = out.len() >= lines;
        match out.last_mut() {
            Some(line) if full || line.chars().count() + 1 + word.chars().count() <= letters => {
                line.push(' ');
                line.push_str(word);
            }
            _ => out.push(word.to_string()),
        }
    }
    out
}

/// A card: what it is called and says, and the widgets of its preview.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub title: String,
    pub description: String,
    pub preview: Vec<WidgetView>,
}

/// What the window shows besides its layout.
#[derive(Debug, Clone, Copy)]
pub struct Content<'a> {
    pub cards: &'a [Card],
    pub rows: &'a [String],
    pub selected: Option<usize>,
    /// Cards and rows.
    pub offsets: (f32, f32),
    pub hot: Option<Hit>,
    pub pointer: Option<(f32, f32)>,
    /// The card being dragged.
    pub dragged: Option<usize>,
    pub hint: &'a str,
}

/// The fallback without glass.
const DARK: Color = Color::rgb(0.11, 0.12, 0.14);
const TEXT: Color = Color::rgb(0.96, 0.96, 0.97);
const TEXT_DIM: Color = Color::rgb(0.76, 0.78, 0.82);
const TEXT_HEAD: Color = Color::rgb(0.70, 0.82, 0.96);

fn blank(background: Color, s: f32) -> Scene {
    Scene {
        background,
        font_px: 14.0 * s,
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
    }
}

fn label(rect: Rect, text: &str, color: Color, align: Align, size: f32) -> Label {
    Label {
        rect,
        text: text.to_string(),
        color,
        align,
        font_scale: size / 14.0,
        scroll_x: 0.0,
        marquee: None,
        opacity: 1.0,
        button: None,
    }
}

/// A rounded face, which gets the hover glow and on glass the outline of a button.
fn face(scene: &mut Scene, rect: Rect, radius: f32, color: Color) {
    scene.fills.push(Fill {
        rect,
        color,
        round: Some(Round {
            bounds: rect,
            radius,
            face: None,
        }),
    });
}

fn moved(r: Rect, x: f32, y: f32) -> Rect {
    Rect {
        left: r.left + x,
        top: r.top + y,
        right: r.right + x,
        bottom: r.bottom + y,
    }
}

/// Draws `widgets` as a side bar does, in the middle of `area`.
fn preview(scene: &mut Scene, area: Rect, widgets: &[WidgetView], s: f32) {
    let width = area.right - area.left - 8.0 * s;
    // Tall enough that nothing is squeezed; only what is drawn is kept.
    let bar = build_scene_with_widgets(
        Edge::Right,
        width,
        600.0 * s,
        s,
        scene.background,
        &[],
        0.0,
        &[],
        &[],
        widgets,
        ButtonStyle::Flat,
    );
    let drawn = (bar.fills.iter().map(|f| f.rect))
        .chain(bar.icons.iter().map(|i| i.rect))
        .chain(bar.labels.iter().map(|l| l.rect))
        .reduce(|a, b| Rect {
            left: a.left.min(b.left),
            top: a.top.min(b.top),
            right: a.right.max(b.right),
            bottom: a.bottom.max(b.bottom),
        });
    let Some(drawn) = drawn else {
        return;
    };
    let x = ((area.left + area.right - drawn.left - drawn.right) / 2.0).round();
    let y = ((area.top + area.bottom - drawn.top - drawn.bottom) / 2.0).round();
    scene.fills.extend(bar.fills.into_iter().map(|f| Fill {
        rect: moved(f.rect, x, y),
        round: f.round.map(|r| Round {
            bounds: moved(r.bounds, x, y),
            ..r
        }),
        ..f
    }));
    for mut icon in bar.icons {
        icon.rect = moved(icon.rect, x, y);
        scene.icons.push(icon);
    }
    for mut shade in bar.shades {
        shade.rect = moved(shade.rect, x, y);
        scene.shades.push(shade);
    }
    for mut text in bar.labels {
        text.rect = moved(text.rect, x, y);
        scene.labels.push(text);
    }
}

fn scrollbar(scene: &mut Scene, scroll: &Scroll, offset: f32, hot: bool) {
    let Some(thumb) = scroll.thumb(offset) else {
        return;
    };
    let radius = (scroll.track.right - scroll.track.left) / 2.0;
    face(scene, scroll.track, radius, shade(1.0, 0.08));
    face(
        scene,
        thumb,
        radius,
        shade(1.0, if hot { 0.55 } else { 0.35 }),
    );
}

fn card_pane(layout: &Layout, content: Content, mut pane: Scene, scale: f32) -> Scene {
    let s = layout.scale;
    let view = layout.cards.view;
    let line = scale.round().max(1.0);
    for (i, card) in content.cards.iter().enumerate() {
        let r = layout.card(i, content.offsets.0);
        if r.bottom <= view.top || r.top >= view.bottom {
            continue;
        }
        let hot = content.hot == Some(Hit::Card(i));
        let held = content.dragged == Some(i);
        let strength = if held || hot { 0.14 } else { 0.08 };
        face(&mut pane, r, 4.0 * s, shade(1.0, strength));
        if hot || held {
            // The glow goes right over the card's face, under its preview.
            pane.hot_track(r, content.pointer, crate::scene::HOT_PLAIN, scale);
        }
        pane.strokes.push(Stroke {
            rect: r,
            radius: 4.0 * s,
            width: line,
            color: if hot || held {
                Color::rgb(0.55, 0.80, 1.0)
            } else {
                shade(1.0, 0.14)
            },
        });
        let area = rect(
            r.left + 8.0 * s,
            r.top + 8.0 * s,
            r.right - r.left - 16.0 * s,
            PREVIEW_H * s,
        );
        face(&mut pane, area, 3.0 * s, shade(0.0, 0.45));
        preview(&mut pane, area, &card.preview, s);
        let text = |top: f32, height: f32| rect(area.left, top, area.right - area.left, height);
        let title_top = area.bottom + 5.0 * s;
        pane.labels.push(label(
            text(title_top, 19.0 * s),
            &card.title,
            TEXT,
            Align::Left,
            15.0,
        ));
        let letters = ((area.right - area.left) / (12.0 * s * LETTER_EM)) as usize;
        let lines = wrap(&card.description, letters, DESC_LINES);
        for (n, words) in lines.iter().enumerate() {
            let top = title_top + (20.0 + n as f32 * DESC_LINE) * s;
            pane.labels.push(label(
                text(top, DESC_LINE * s),
                words,
                TEXT_DIM,
                Align::Left,
                12.0,
            ));
        }
    }
    pane
}

fn row_pane(layout: &Layout, content: Content, mut pane: Scene, scale: f32) -> Scene {
    let s = layout.scale;
    let view = layout.rows.view;
    for (i, words) in content.rows.iter().enumerate() {
        let r = layout.row(i, content.offsets.1);
        if r.bottom <= view.top || r.top >= view.bottom {
            continue;
        }
        if content.selected == Some(i) {
            face(
                &mut pane,
                r,
                3.0 * s,
                Color {
                    r: 0.25,
                    g: 0.55,
                    b: 1.0,
                    a: 0.55,
                },
            );
        }
        if content.hot == Some(Hit::Row(i)) {
            light(&mut pane, r, content.pointer, s, scale);
        }
        let text = Rect {
            left: r.left + 8.0 * s,
            right: r.right - 8.0 * s,
            ..r
        };
        pane.labels
            .push(label(text, words, TEXT, Align::Left, 13.0));
    }
    pane
}

/// The window on `background`, as glass when `aero`; `scale` is dpi / 96.
pub fn scene(
    layout: &Layout,
    content: Content,
    background: Color,
    aero: bool,
    scale: f32,
) -> Scene {
    let s = layout.scale;
    let line = scale.round().max(1.0);
    let background = if aero { background } else { DARK };
    let mut scene = blank(background, s);
    let well = shade(
        0.0,
        if aero {
            crate::calendar::AERO_WELL
        } else {
            0.30
        },
    );
    glass_frame(
        &mut scene,
        (layout.width, layout.height),
        layout.panel.top,
        aero,
        scale,
        |scene| {
            face(scene, layout.panel, 4.0 * s, well);
            face(
                scene,
                rect(
                    layout.rows.view.left,
                    layout.rows.view.top,
                    layout.rows.view.right - layout.rows.view.left,
                    layout.rows.view.bottom - layout.rows.view.top,
                ),
                3.0 * s,
                well,
            );
        },
    );
    scene.labels.push(label(
        layout.title,
        "Widgets - drag one onto a bar",
        TEXT,
        Align::Center,
        15.0,
    ));
    let close_hot = content.hot == Some(Hit::Close);
    face(
        &mut scene,
        layout.close,
        3.0 * s,
        Color {
            r: 0.82,
            g: 0.24,
            b: 0.20,
            a: if close_hot { 1.0 } else { 0.65 },
        },
    );
    scene
        .labels
        .push(label(layout.close, "X", TEXT, Align::Center, 13.0));
    scene.labels.push(label(
        layout.heading,
        "Rows on the bar",
        TEXT_HEAD,
        Align::Left,
        14.0,
    ));
    for (i, (button, name)) in layout.buttons.iter().zip(BUTTONS).enumerate() {
        face(&mut scene, *button, 3.0 * s, shade(1.0, 0.12));
        if content.hot == Some(Hit::Button(i)) {
            scene.hot_track(*button, content.pointer, crate::scene::HOT_PLAIN, scale);
        }
        scene.strokes.push(Stroke {
            rect: *button,
            radius: 3.0 * s,
            width: line,
            color: shade(1.0, 0.28),
        });
        scene
            .labels
            .push(label(*button, name, TEXT, Align::Center, 13.0));
    }
    let width = layout.hint.right - layout.hint.left;
    let letters = (width / (12.0 * s * LETTER_EM)) as usize;
    for (n, words) in wrap(content.hint, letters, 2).iter().enumerate() {
        let top = layout.hint.top + n as f32 * HINT_LINE * s;
        let r = rect(layout.hint.left, top, width, HINT_LINE * s);
        scene
            .labels
            .push(label(r, words, TEXT_DIM, Align::Left, 12.0));
    }
    for (list, offset) in [
        (List::Cards, content.offsets.0),
        (List::Rows, content.offsets.1),
    ] {
        let hot = content.hot == Some(Hit::Thumb(list));
        scrollbar(&mut scene, layout.list(list), offset, hot);
    }
    let edge_line = scene.edge_line;
    let pane = || Scene {
        edge_line,
        ..blank(background, s)
    };
    scene.panes = vec![
        (layout.cards.view, card_pane(layout, content, pane(), scale)),
        (layout.rows.view, row_pane(layout, content, pane(), scale)),
    ];
    scene
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widget::{self, WidgetSizes};

    const BIG: (f32, f32) = (5000.0, 5000.0);
    const TOP: (f32, f32) = (0.0, 0.0);

    fn middle(r: Rect) -> (f32, f32) {
        ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0)
    }

    fn hit(layout: &Layout, r: Rect, offsets: (f32, f32)) -> Option<Hit> {
        let (x, y) = middle(r);
        layout.hit(x, y, offsets)
    }

    #[test]
    fn the_window_shortens_then_shrinks_to_fit() {
        let full = layout(16, 3, 1.0, BIG);
        assert_eq!(full.cards.view.bottom - full.cards.view.top, CARDS_H);
        let short = layout(16, 3, 1.0, (5000.0, 600.0));
        assert_eq!(short.scale, 1.0);
        assert!((short.height - 600.0).abs() < 0.5);
        let small = layout(16, 3, 1.0, (5000.0, 400.0));
        assert!(small.scale < 1.0);
        assert!(small.height <= 400.5);
        let double = layout(16, 3, 2.0, BIG);
        assert_eq!(double.width, 2.0 * full.width);
        assert!(full.hint.bottom < full.height);
    }

    #[test]
    fn hits_follow_the_scrolling() {
        let l = layout(16, 8, 1.0, BIG);
        assert_eq!(hit(&l, l.card(0, 0.0), TOP), Some(Hit::Card(0)));
        assert_eq!(hit(&l, l.card(4, 0.0), TOP), Some(Hit::Card(4)));
        let far = l.cards.clamp(f32::MAX);
        assert_eq!(hit(&l, l.card(15, far), (far, 0.0)), Some(Hit::Card(15)));
        // Scrolled out of the view it is not there.
        assert_ne!(hit(&l, l.card(15, 0.0), TOP), Some(Hit::Card(15)));
        assert_eq!(hit(&l, l.row(2, 0.0), TOP), Some(Hit::Row(2)));
        assert_eq!(hit(&l, l.row(7, 66.0), (0.0, 66.0)), Some(Hit::Row(7)));
        assert_eq!(hit(&l, l.buttons[4], TOP), Some(Hit::Button(4)));
        assert_eq!(hit(&l, l.close, TOP), Some(Hit::Close));
        assert_eq!(l.hit(20.0, 10.0, TOP), Some(Hit::Title));
        assert_eq!(l.hit(-5.0, -5.0, TOP), None);
    }

    #[test]
    fn the_thumb_moves_with_the_offset_and_back() {
        let l = layout(16, 3, 1.0, BIG);
        let scroll = l.cards;
        let end = scroll.clamp(f32::MAX);
        let top = scroll.thumb(0.0).unwrap();
        let bottom = scroll.thumb(end).unwrap();
        assert_eq!(top.top, scroll.track.top);
        assert!((bottom.bottom - scroll.track.bottom).abs() < 0.01);
        assert!((scroll.offset_for(bottom.top) - end).abs() < 0.01);
        assert_eq!(scroll.offset_for(-100.0), 0.0);
        assert_eq!(hit(&l, top, TOP), Some(Hit::Thumb(List::Cards)));
        assert_eq!(hit(&l, bottom, TOP), Some(Hit::Track(List::Cards)));
        // Three rows fit, so their list has no scrollbar.
        assert_eq!(l.rows.thumb(0.0), None);
        assert_eq!(l.rows.clamp(50.0), 0.0);
    }

    #[test]
    fn a_selected_row_is_brought_into_view() {
        let l = layout(16, 12, 1.0, BIG);
        assert_eq!(l.reveal_row(1, 0.0), 0.0);
        let down = l.reveal_row(9, 0.0);
        assert_eq!(down, 5.0 * ROW_H);
        assert_eq!(l.reveal_row(0, down), 0.0);
    }

    #[test]
    fn text_wraps_at_spaces() {
        assert_eq!(
            wrap("one two three four", 9, 4),
            ["one two", "three", "four"]
        );
        assert_eq!(wrap("one two three four", 4, 2), ["one", "two three four"]);
        assert_eq!(wrap("", 9, 2), Vec::<String>::new());
    }

    #[test]
    fn a_card_draws_its_widget_as_a_bar_does_inside_itself() {
        let state = widget::language_state("en");
        let view = WidgetView {
            part: None,
            symbol: None,
            label: state.label.clone(),
            detail: String::new(),
            row: Some((0, 1)),
            outlined: false,
            target: false,
            sizes: WidgetSizes {
                side: 24.0,
                stacked: 24.0,
                compact: 24.0,
            },
            icon_size: widget::ICON,
            icon_aspect: 1.0,
            label_on_icon: false,
            warn: false,
            listed: false,
            hovered: false,
            clock: None,
            start: None,
            panel: None,
            cover: None,
        };
        let cards = [Card {
            title: "Input language".into(),
            description: "The language you type in.".into(),
            preview: vec![view],
        }];
        let l = layout(1, 1, 1.0, BIG);
        let content = Content {
            cards: &cards,
            rows: &["1.   Clock".to_string()],
            selected: Some(0),
            offsets: TOP,
            hot: Some(Hit::Card(0)),
            pointer: None,
            dragged: None,
            hint: "Drag a widget off the bar to remove it.",
        };
        let back = Color::rgb(0.2, 0.3, 0.4);
        let aero = scene(&l, content, back, true, 1.0);
        assert!(aero.background.a < 1.0);
        assert_eq!(scene(&l, content, back, false, 1.0).background, DARK);
        let (clip, pane) = &aero.panes[0];
        assert_eq!(*clip, l.cards.view);
        let card = l.card(0, 0.0);
        assert_eq!(pane.hot.unwrap().bounds, card);
        let en = pane.labels.iter().find(|t| t.text == "EN").unwrap();
        let (x, y) = middle(en.rect);
        assert!(inside(card, x, y) && y < card.top + (8.0 + PREVIEW_H));
        assert!(aero.panes[1]
            .1
            .labels
            .iter()
            .any(|t| t.text == "1.   Clock"));
    }

    #[test]
    fn a_row_card_draws_its_cells_side_by_side() {
        let cell = WidgetView {
            part: None,
            symbol: None,
            label: String::new(),
            detail: String::new(),
            row: Some((0, 3)),
            outlined: true,
            target: false,
            sizes: WidgetSizes {
                side: 0.0,
                stacked: 0.0,
                compact: 0.0,
            },
            icon_size: widget::ICON,
            icon_aspect: 1.0,
            label_on_icon: false,
            warn: false,
            listed: false,
            hovered: false,
            clock: None,
            start: None,
            panel: None,
            cover: None,
        };
        let area = rect(10.0, 20.0, 184.0, PREVIEW_H);
        let mut scene = blank(DARK, 1.0);
        preview(&mut scene, area, &vec![cell; 3], 1.0);
        assert_eq!(scene.fills.len(), 3);
        for pair in scene.fills.windows(2) {
            assert!(pair[0].rect.right <= pair[1].rect.left);
        }
        for fill in &scene.fills {
            let r = fill.rect;
            assert!(r.bottom - r.top >= 20.0);
            assert!(r.left >= area.left && r.right <= area.right);
            assert!(r.top >= area.top && r.bottom <= area.bottom);
        }
    }
}
