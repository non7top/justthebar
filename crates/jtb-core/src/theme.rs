//! A theme file: a small subset of CSS. [`SCHEMA`] lists all that is understood.

use crate::buttons::{is_tile, row_rect};
use crate::scene::{
    ButtonView, Color, Drag, Rect, Scene, Stroke, BUTTON_RADIUS, DRAGGED_OPACITY, PANEL_HOVERED,
};
use crate::Edge;

const MAX_STOPS: usize = 8;

/// The names of `appearance.theme` that need no file.
pub const BUILTIN: [&str; 3] = ["glossy", "flat", "win7"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Color,
    /// A color or a `linear-gradient` from the top down.
    Background,
    /// `4px`, or `0`.
    Length,
    /// `1px solid <color>`, or `none`.
    Border,
    /// `icon-color`, a color, or `none`.
    Glow,
    /// The name of an effect, or `none`.
    Effect,
}

impl Kind {
    pub fn syntax(self) -> &'static str {
        match self {
            Kind::Color => "color",
            Kind::Background => "color or linear-gradient",
            Kind::Length => "length in px",
            Kind::Border => "Npx solid color, or none",
            Kind::Glow => "icon-color, color, or none",
            Kind::Effect => "an effect's name, or none",
        }
    }
}

const BUTTONS: &[&str] = &[
    "button",
    "button.active",
    "button:hover",
    "button.active:hover",
    "button.flashing",
];

pub struct Property {
    pub selectors: &'static [&'static str],
    pub name: &'static str,
    pub kind: Kind,
    pub help: &'static str,
}

pub const SCHEMA: &[Property] = &[
    Property {
        selectors: &["button.group"],
        name: "inner-border",
        kind: Kind::Border,
        help: "Line inside a group title, over its face.",
    },
    Property {
        selectors: &["button.group", "button.flashing"],
        name: "animation",
        kind: Kind::Effect,
        help: "Effect that runs on items requiring attention.",
    },
    Property {
        selectors: &["bar"],
        name: "background",
        kind: Kind::Color,
        help: "Color of the bar, instead of appearance.bar_color.",
    },
    Property {
        selectors: BUTTONS,
        name: "background",
        kind: Kind::Background,
        help: "Face of a task button.",
    },
    Property {
        selectors: BUTTONS,
        name: "color",
        kind: Kind::Color,
        help: "Title text.",
    },
    Property {
        selectors: BUTTONS,
        name: "border-radius",
        kind: Kind::Length,
        help: "Corner radius.",
    },
    Property {
        selectors: BUTTONS,
        name: "border",
        kind: Kind::Border,
        help: "Line around the button.",
    },
    Property {
        selectors: BUTTONS,
        name: "inner-border",
        kind: Kind::Border,
        help: "Line just inside the border.",
    },
    Property {
        selectors: BUTTONS,
        name: "glow",
        kind: Kind::Glow,
        help: "Light under the pointer.",
    },
];

/// The line around a group title when the theme has no `button.group` rule.
const GROUP_LINE: Border = Border {
    width: 1.0,
    color: Color {
        r: 1.0,
        g: 0.82,
        b: 0.29,
        a: 0.9,
    },
};

/// What `appearance.theme` can be, given the names of the files in `themes/`.
pub fn choices(files: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut own: Vec<String> = files
        .into_iter()
        .filter_map(|file| file.strip_suffix(".css").map(str::to_string))
        .filter(|name| !BUILTIN.contains(&name.as_str()))
        .collect();
    own.sort();
    BUILTIN.iter().map(|b| b.to_string()).chain(own).collect()
}

/// Colors at rising positions from the top (0) to the bottom (1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gradient {
    stops: [(f32, Color); MAX_STOPS],
    len: usize,
}

impl Gradient {
    pub fn stops(&self) -> &[(f32, Color)] {
        &self.stops[..self.len]
    }

    fn fade(mut self, opacity: f32) -> Gradient {
        for (_, color) in &mut self.stops {
            color.a = (color.a * opacity).min(1.0);
        }
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Border {
    /// Zero draws nothing.
    pub width: f32,
    pub color: Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Glow {
    #[default]
    Icon,
    Color(Color),
    None,
}

/// What a theme says about the face of one button.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Face {
    pub background: Option<Gradient>,
    pub border: Option<Border>,
    pub inner: Option<Border>,
    pub glow: Glow,
}

impl Face {
    /// Whether it is drawn instead of the built-in face and edges.
    pub fn replaces(&self) -> bool {
        self.background.is_some() || self.border.is_some() || self.inner.is_some()
    }

    /// Makes all it draws fainter, or brighter up to opaque.
    pub fn fade(&mut self, opacity: f32) {
        self.background = self.background.map(|g| g.fade(opacity));
        for border in [&mut self.border, &mut self.inner].into_iter().flatten() {
            border.color.a = (border.color.a * opacity).min(1.0);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Style {
    radius: Option<f32>,
    color: Option<Color>,
    background: Option<Gradient>,
    border: Option<Border>,
    inner: Option<Border>,
    glow: Option<Glow>,
}

impl Style {
    fn under(self, over: Style) -> Style {
        Style {
            radius: over.radius.or(self.radius),
            color: over.color.or(self.color),
            background: over.background.or(self.background),
            border: over.border.or(self.border),
            inner: over.inner.or(self.inner),
            glow: over.glow.or(self.glow),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Theme {
    bar: Option<Color>,
    /// In the order of [`BUTTONS`].
    buttons: [Style; 5],
    group: Option<Border>,
    animation: Option<String>,
    flashing_animation: Option<String>,
}

impl Theme {
    /// A theme that comes with the program. Glossy and flat are the built-in button styles, so
    /// theirs is empty, and so is that of no theme at all.
    pub fn builtin(name: &str) -> Option<Theme> {
        match name {
            "" | "glossy" | "flat" => Some(Theme::default()),
            "win7" => Theme::parse(include_str!("../../../themes/win7.css")).ok(),
            _ => None,
        }
    }

    /// The line of a group title.
    pub fn group_line(&self) -> Border {
        self.group.unwrap_or(GROUP_LINE)
    }

    /// The effect that runs on group titles, unless a group has its own.
    pub fn animation(&self) -> Option<&str> {
        self.animation.as_deref()
    }

    /// The effect for items requiring attention: `button.flashing { animation }` or `button.group`.
    pub fn attention_animation(&self) -> Option<&str> {
        self.flashing_animation
            .as_deref()
            .or_else(|| self.animation.as_deref())
    }

    /// Outer glow color for items requiring attention.
    pub fn attention_color(&self) -> Color {
        self.buttons[4]
            .border
            .map(|b| b.color)
            .unwrap_or(Color::rgb(0.95, 0.55, 0.10))
    }

    pub fn parse(text: &str) -> Result<Theme, String> {
        let text = without_comments(text)?;
        let mut theme = Theme::default();
        let mut rest = text.as_str();
        let line = |rest: &str| {
            let at = text.len() - rest.trim_start().len();
            text[..at].matches('\n').count() + 1
        };
        while !rest.trim().is_empty() {
            let at = line(rest);
            let (selectors, after) = rest
                .split_once('{')
                .ok_or_else(|| format!("line {at}: expected \"{{\""))?;
            let (body, after) = after
                .split_once('}')
                .ok_or_else(|| format!("line {at}: missing \"}}\""))?;
            let mut declarations = body;
            while !declarations.is_empty() {
                let at = line(&rest[declarations.as_ptr() as usize - rest.as_ptr() as usize..]);
                let (one, next) = declarations.split_once(';').unwrap_or((declarations, ""));
                declarations = next;
                if one.trim().is_empty() {
                    continue;
                }
                let (name, value) = one
                    .split_once(':')
                    .ok_or_else(|| format!("line {at}: expected \"property: value\""))?;
                for selector in selectors.split(',') {
                    theme
                        .set(selector.trim(), name.trim(), value.trim())
                        .map_err(|e| format!("line {at}: {e}"))?;
                }
            }
            rest = after;
        }
        Ok(theme)
    }

    fn set(&mut self, selector: &str, name: &str, value: &str) -> Result<(), String> {
        let known = SCHEMA.iter().any(|p| p.selectors.contains(&selector));
        if !known {
            return Err(format!("unknown selector \"{selector}\""));
        }
        let property = SCHEMA
            .iter()
            .find(|p| p.name == name && p.selectors.contains(&selector))
            .ok_or_else(|| format!("\"{selector}\" has no property \"{name}\""))?;
        let bad = || {
            format!(
                "\"{name}\" takes {}, got \"{value}\"",
                property.kind.syntax()
            )
        };
        if (selector == "button.group" || selector == "button.flashing") && name == "animation" {
            let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
            if value.is_empty() || !value.chars().all(plain) {
                return Err(bad());
            }
            if selector == "button.flashing" {
                self.flashing_animation = Some(value.to_string());
            } else {
                self.animation = Some(value.to_string());
            }
            return Ok(());
        }
        if selector == "button.group" {
            self.group = Some(border(value).ok_or_else(bad)?);
            return Ok(());
        }
        let Some(state) = BUTTONS.iter().position(|b| *b == selector) else {
            self.bar = Some(color(value).ok_or_else(bad)?);
            return Ok(());
        };
        let style = &mut self.buttons[state];
        match name {
            "background" => style.background = Some(background(value).ok_or_else(bad)?),
            "color" => style.color = Some(color(value).ok_or_else(bad)?),
            "border-radius" => style.radius = Some(length(value).ok_or_else(bad)?),
            "border" => style.border = Some(border(value).ok_or_else(bad)?),
            "inner-border" => style.inner = Some(border(value).ok_or_else(bad)?),
            "glow" => style.glow = Some(glow(value).ok_or_else(bad)?),
            _ => return Err(format!("\"{name}\" is in the schema but not handled")),
        }
        Ok(())
    }

    /// The rules that hold for a button, the more specific ones over the others.
    fn resolve(&self, active: bool, flashing: bool, hovered: bool) -> Style {
        let holds = [
            true,
            active,
            hovered,
            active && hovered,
            flashing && !active,
        ];
        self.buttons
            .iter()
            .zip(holds)
            .filter(|(_, holds)| *holds)
            .fold(Style::default(), |under, (over, _)| under.under(*over))
    }
}

fn without_comments(text: &str) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("/*") {
        out.push_str(before);
        let (comment, after) = after
            .split_once("*/")
            .ok_or_else(|| "a comment is not closed".to_string())?;
        // Kept so that errors name the right line.
        out.extend(comment.chars().filter(|c| *c == '\n'));
        out.push(' ');
        rest = after;
    }
    out.push_str(rest);
    Ok(out)
}

/// Splits at the commas that are not inside parentheses.
fn arguments(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut from) = (0i32, 0);
    for (at, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(text[from..at].trim());
                from = at + 1;
            }
            _ => {}
        }
    }
    parts.push(text[from..].trim());
    parts
}

fn call<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.strip_prefix(name)?
        .trim_start()
        .strip_prefix('(')?
        .strip_suffix(')')
}

fn color(text: &str) -> Option<Color> {
    let text = text.trim();
    if text == "transparent" {
        return Some(Color {
            a: 0.0,
            ..Color::rgb(0.0, 0.0, 0.0)
        });
    }
    if let Some(hex) = text.strip_prefix('#') {
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let digits: Vec<u8> = match hex.len() {
            3 | 4 => hex.bytes().flat_map(|b| [b, b]).collect(),
            6 | 8 => hex.bytes().collect(),
            _ => return None,
        };
        let mut channels = [1.0f32; 4];
        for (channel, pair) in channels.iter_mut().zip(digits.chunks(2)) {
            let pair = std::str::from_utf8(pair).ok()?;
            *channel = f32::from(u8::from_str_radix(pair, 16).ok()?) / 255.0;
        }
        let [r, g, b, a] = channels;
        return Some(Color { r, g, b, a });
    }
    let args = call(text, "rgba").or_else(|| call(text, "rgb"))?;
    let args = arguments(args);
    if !(3..=4).contains(&args.len()) {
        return None;
    }
    let number = |text: &str, top: f32| {
        let value: f32 = text.parse().ok()?;
        (0.0..=top).contains(&value).then_some(value / top)
    };
    Some(Color {
        r: number(args[0], 255.0)?,
        g: number(args[1], 255.0)?,
        b: number(args[2], 255.0)?,
        a: match args.get(3) {
            Some(a) => number(a, 1.0)?,
            None => 1.0,
        },
    })
}

fn background(text: &str) -> Option<Gradient> {
    let mut stops = [(0.0, Color::rgb(0.0, 0.0, 0.0)); MAX_STOPS];
    let Some(args) = call(text, "linear-gradient") else {
        let solid = color(text)?;
        stops[0] = (0.0, solid);
        stops[1] = (1.0, solid);
        return Some(Gradient { stops, len: 2 });
    };
    let mut args = arguments(args);
    if args.first() == Some(&"to bottom") {
        args.remove(0);
    }
    let len = args.len();
    if !(2..=MAX_STOPS).contains(&len) {
        return None;
    }
    let mut places = [None; MAX_STOPS];
    for (i, arg) in args.iter().enumerate() {
        let (value, place) = match arg.rsplit_once(char::is_whitespace) {
            Some((value, place)) if place.ends_with('%') => {
                let place: f32 = place.trim_end_matches('%').parse().ok()?;
                (value, Some((place / 100.0).clamp(0.0, 1.0)))
            }
            _ => (*arg, None),
        };
        stops[i].1 = color(value)?;
        places[i] = place;
    }
    // As CSS does: the ends are the edges, the rest is spread between its neighbours.
    places[0] = places[0].or(Some(0.0));
    places[len - 1] = places[len - 1].or(Some(1.0));
    let mut last = 0;
    for i in 1..len {
        let Some(place) = places[i] else { continue };
        let from = stops[last].0;
        let place = f32::max(place, from);
        for (step, stop) in stops[last + 1..i].iter_mut().enumerate() {
            stop.0 = from + (place - from) * (step + 1) as f32 / (i - last) as f32;
        }
        stops[i].0 = place;
        last = i;
    }
    Some(Gradient { stops, len })
}

fn length(text: &str) -> Option<f32> {
    if text == "0" {
        return Some(0.0);
    }
    let value: f32 = text.strip_suffix("px")?.parse().ok()?;
    (0.0..=100.0).contains(&value).then_some(value)
}

fn border(text: &str) -> Option<Border> {
    if text == "none" {
        return Some(Border {
            width: 0.0,
            color: Color::rgb(0.0, 0.0, 0.0),
        });
    }
    let (width, rest) = text.split_once(char::is_whitespace)?;
    let value = rest.trim_start().strip_prefix("solid")?;
    Some(Border {
        width: length(width)?,
        color: color(value)?,
    })
}

fn glow(text: &str) -> Option<Glow> {
    match text {
        "icon-color" => Some(Glow::Icon),
        "none" => Some(Glow::None),
        _ => color(text).map(Glow::Color),
    }
}

impl Style {
    /// The face it gives, faded to `opacity`, its lines scaled to whole pixels.
    fn face(self, scale: f32, opacity: f32) -> Face {
        let line = |mut b: Border| {
            if b.width > 0.0 {
                b.width = (b.width * scale).round().max(1.0);
            }
            b.color.a *= opacity;
            b
        };
        Face {
            background: self.background.map(|g| g.fade(opacity)),
            border: self.border.map(line),
            inner: self.inner.map(line),
            glow: self.glow.unwrap_or_default(),
        }
    }
}

impl Scene {
    /// Widget faces take the rules of a button and of a hovered one.
    fn theme_widgets(&mut self, theme: &Theme, scale: f32) {
        for fill in &mut self.fills {
            let hovered = fill.color.a >= PANEL_HOVERED;
            let Some(round) = fill.round.as_mut().filter(|r| r.face.is_some()) else {
                continue;
            };
            let style = theme.resolve(false, false, hovered);
            if style == Style::default() {
                continue;
            }
            if let Some(radius) = style.radius {
                let radius = radius * scale;
                // A pole's bounds run past it to hide the corners where it meets its flag.
                if round.bounds.top < fill.rect.top {
                    round.bounds.top = fill.rect.top - radius;
                }
                if round.bounds.bottom > fill.rect.bottom {
                    round.bounds.bottom = fill.rect.bottom + radius;
                }
                round.radius = radius;
            }
            round.face = Some(style.face(scale, 1.0));
        }
    }

    /// Restyles the bar, its widgets and its task buttons; `rows` are the ones the scene was built from.
    pub fn apply_theme(
        &mut self,
        theme: &Theme,
        edge: Edge,
        rows: &[Rect],
        buttons: &[ButtonView],
        scale: f32,
    ) {
        if let Some(bar) = theme.bar {
            self.background = bar;
        }
        self.theme_widgets(theme, scale);
        for (i, (view, row)) in buttons.iter().zip(rows).enumerate() {
            // A pin with nothing open has no button until the pointer is on it.
            if view.start.is_some() || (view.idle && !view.hovered) {
                continue;
            }
            let base = row_rect(edge, *row, view.child && !is_tile(edge, rows, i), scale);
            let rect = Rect {
                left: base.left + view.offset_x,
                top: base.top + view.offset_y,
                right: base.right + view.offset_x,
                bottom: base.bottom + view.offset_y,
            };
            let dragged = view.drag == Drag::Source && !view.lifted;
            let opacity = if dragged { DRAGGED_OPACITY } else { 1.0 };
            let style = theme.resolve(view.active, view.flashing, view.hovered);
            let line = theme.group_line();
            if view.header && line.width > 0.0 {
                // Just inside the button's own outline.
                let inset = scale.round().max(1.0);
                let radius = style.radius.unwrap_or(BUTTON_RADIUS) * scale;
                self.strokes.push(Stroke {
                    rect: Rect {
                        left: rect.left + inset,
                        top: rect.top + inset,
                        right: rect.right - inset,
                        bottom: rect.bottom - inset,
                    },
                    radius: (radius - inset).max(0.0),
                    width: (line.width * scale).round().max(1.0),
                    color: Color {
                        a: line.color.a * opacity,
                        ..line.color
                    },
                });
            }
            if style == Style::default() {
                continue;
            }
            let face = style.face(scale, opacity);
            for fill in &mut self.fills {
                let own = fill.rect == rect;
                let Some(round) = fill.round.as_mut().filter(|r| r.bounds == rect) else {
                    continue;
                };
                if let Some(radius) = style.radius {
                    round.radius = radius * scale;
                }
                if own {
                    round.face = Some(face);
                }
            }
            if let Some(color) = style.color {
                for label in self.labels.iter_mut().filter(|l| l.button == Some(i)) {
                    label.color = Color {
                        a: color.a * label.color.a,
                        ..color
                    };
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn white(a: f32) -> Color {
        Color {
            a,
            ..Color::rgb(1.0, 1.0, 1.0)
        }
    }

    #[test]
    fn colors_in_every_form() {
        assert_eq!(color("#fff"), Some(white(1.0)));
        assert_eq!(color("#ffffff00"), Some(white(0.0)));
        assert_eq!(color("rgb(255, 255, 255)"), Some(white(1.0)));
        assert_eq!(color("rgba(255,255,255,0.5)"), Some(white(0.5)));
        assert_eq!(color("transparent").map(|c| c.a), Some(0.0));
        assert_eq!(color("white"), None);
        assert_eq!(color("#ggg"), None);
        assert_eq!(color("rgb(300, 0, 0)"), None);
    }

    #[test]
    fn a_gradient_spreads_the_stops_without_a_place() {
        let g = background("linear-gradient(to bottom, #000, #111, #222 80%, #333)").unwrap();
        let places: Vec<f32> = g.stops().iter().map(|s| s.0).collect();
        assert_eq!(places, [0.0, 0.4, 0.8, 1.0]);
        assert_eq!(background("linear-gradient(#000)"), None);
        assert_eq!(background("linear-gradient(to right, #000, #fff)"), None);
        assert_eq!(background("#123456").unwrap().stops().len(), 2);
    }

    #[test]
    fn specific_rules_override_the_plain_ones() {
        let theme = Theme::parse(
            "button { color: #000; border-radius: 2px }\n\
             button.active { color: #fff }\n\
             button:hover { glow: none }\n\
             button.flashing { border-radius: 0 }",
        )
        .unwrap();
        let active = theme.resolve(true, true, true);
        assert_eq!(active.color, Some(white(1.0)));
        assert_eq!(active.radius, Some(2.0));
        assert_eq!(active.glow, Some(Glow::None));
        assert_eq!(theme.resolve(false, true, false).radius, Some(0.0));
    }

    #[test]
    fn errors_name_the_line() {
        let error = |text| Theme::parse(text).unwrap_err();
        assert_eq!(
            error("/* one\ntwo */\nbutton {\n  color: red;\n}"),
            "line 4: \"color\" takes color, got \"red\""
        );
        assert_eq!(
            error("tray { color: #fff }"),
            "line 1: unknown selector \"tray\""
        );
        assert_eq!(
            error("bar {\n color: #fff }"),
            "line 2: \"bar\" has no property \"color\""
        );
        assert!(error("button { color: #fff").contains("missing"));
        assert!(error("/* open").contains("not closed"));
    }

    #[test]
    fn every_property_of_the_schema_is_handled() {
        for property in SCHEMA {
            let value = match property.kind {
                Kind::Color | Kind::Background => "#fff",
                Kind::Length => "1px",
                Kind::Border => "1px solid #fff",
                Kind::Glow => "icon-color",
                Kind::Effect => "breathing",
            };
            for selector in property.selectors {
                let rule = format!("{selector} {{ {}: {value} }}", property.name);
                assert_eq!(Theme::parse(&rule).map(|_| ()), Ok(()), "{rule}");
            }
        }
    }

    #[test]
    fn the_docs_list_the_schema() {
        let docs = include_str!("../../../docs/themes.md");
        for property in SCHEMA {
            let row = format!("| `{}` | {} |", property.name, property.kind.syntax());
            assert!(docs.contains(&row), "{row}");
        }
    }

    #[test]
    fn the_choices_are_the_builtins_and_then_the_files() {
        let files = ["b.css", "notes.txt", "win7.css", "a.css"].map(String::from);
        assert_eq!(choices(files), ["glossy", "flat", "win7", "a", "b"]);
    }

    #[test]
    fn a_widget_face_takes_the_button_rules() {
        use crate::scene::{Fill, Round};
        let bounds = Rect {
            left: 0.0,
            top: 0.0,
            right: 50.0,
            bottom: 20.0,
        };
        let fill = |alpha| Fill {
            rect: bounds,
            color: white(alpha),
            round: Some(Round {
                bounds,
                radius: 4.0,
                face: Some(Face::default()),
            }),
        };
        let mut scene =
            crate::scene::build_scene(Edge::Left, 100.0, 100.0, 1.0, white(1.0), (0, 0), &[], &[]);
        scene.fills = vec![fill(0.10), fill(PANEL_HOVERED)];
        let theme = Theme::parse(
            "button { border-radius: 2px; background: #000 }\n\
             button:hover { background: #fff }",
        )
        .unwrap();
        scene.apply_theme(&theme, Edge::Left, &[], &[], 1.0);
        let face = |i: usize| scene.fills[i].round.and_then(|r| r.face).unwrap();
        assert_eq!(scene.fills[0].round.map(|r| r.radius), Some(2.0));
        assert_eq!(face(0).background, background("#000"));
        assert_eq!(face(1).background, background("#fff"));
    }

    #[test]
    fn every_builtin_theme_is_there() {
        for name in BUILTIN {
            assert!(Theme::builtin(name).is_some(), "{name}");
        }
        assert_ne!(Theme::builtin("win7"), Some(Theme::default()));
        assert_eq!(Theme::builtin("mine"), None);
    }

    #[test]
    fn flashing_animation_overrides_group_animation() {
        let theme = Theme::parse(
            "button.group { animation: breathing; }\n\
             button.flashing { animation: ripple; border: 1px solid #f00; }",
        )
        .unwrap();
        assert_eq!(theme.animation(), Some("breathing"));
        assert_eq!(theme.attention_animation(), Some("ripple"));
        assert_eq!(theme.attention_color(), Color::rgb(1.0, 0.0, 0.0));
    }
}
