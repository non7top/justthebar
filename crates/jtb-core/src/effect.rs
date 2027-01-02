//! Effects on buttons. The built-in ones and effect plugins answer the same question: how one
//! button looks at a moment. The C ABI is declared in `include/prybar_plugin.h`.
use std::ffi::c_char;

use crate::intro::{contains, grow, BUTTON_MS, SWELL};
use crate::scene::{Color, Rect, Scene, Stroke, BUTTON_RADIUS, HOT_PLAIN};

/// Duration of one stone-in-water expanding ripple wave in milliseconds.
pub const WATER_RIPPLE_WAVE_MS: f32 = 2200.0;
/// Full repeat cycle of a continuous waterdrop ripple in milliseconds.
pub const WATER_RIPPLE_PERIOD_MS: f32 = 2800.0;

/// Expanding circular waterdrop ripple passed to the 3D shader in bar-local physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterRipple {
    pub center_x: f32,
    pub center_y: f32,
    pub radius_x: f32,
    pub radius_y: f32,
    /// Progress in `(0.0, 1.0)` over the lifetime of one expanding wave.
    pub phase: f32,
}

/// Returns the active wave phase `(0.0, 1.0)` at `elapsed_ms` for the `index`-th rippling item,
/// or `None` during the brief calm beat between drops.
pub fn water_ripple_phase(elapsed_ms: f32, index: usize) -> Option<f32> {
    let at = (elapsed_ms + index as f32 * 450.0).rem_euclid(WATER_RIPPLE_PERIOD_MS);
    (at < WATER_RIPPLE_WAVE_MS).then(|| (at / WATER_RIPPLE_WAVE_MS).clamp(0.001, 0.999))
}

/// Software fallback for `D2dRenderer`: draws concentric expanding translucent rings around `rect`.
pub fn draw_ripple_rings(scene: &mut Scene, rect: Rect, phase: f32, color: Color, scale: f32) {
    let wave = phase.clamp(0.0, 1.0);
    let fade = (1.0 - wave) * (wave / 0.12).min(1.0);
    if fade <= 0.01 {
        return;
    }
    let spread = wave.powf(0.78) * 28.0 * scale;
    for (ring, weight) in [(1.0_f32, 0.70_f32), (0.62, 0.42)] {
        let out = spread * ring;
        scene.strokes.push(Stroke {
            rect: Rect {
                left: rect.left - out,
                top: rect.top - out,
                right: rect.right + out,
                bottom: rect.bottom + out,
            },
            radius: BUTTON_RADIUS * scale + out,
            width: 1.5 * scale.max(1.0),
            color: Color {
                a: 0.65 * weight * fade,
                ..color
            },
        });
    }
}

/// The export of an effect DLL.
pub const ENTRY: &str = "prybar_effect";
/// The effects that need no DLL.
pub const BUILTIN: [&str; 2] = ["ripple", "breathing"];

const RIPPLE_PERIOD_MS: f32 = 3000.0;
const BREATH_MS: f32 = 3200.0;
/// Opacity of the outer glow's rings, from the button outwards.
const GLOW_RINGS: [f32; 3] = [0.7, 0.4, 0.18];

/// `PrybarFrame` of the header: how one button looks.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub size: u32,
    /// Factor on the button's size.
    pub grow: f32,
    /// Factor on the opacity of its face, and of its icon and title.
    pub face: f32,
    pub content: f32,
    /// The light of a pointer resting on it, 0 to 1.
    pub light: f32,
    /// The glow around it, 0 to 1, in `0x01RRGGBB` or the theme's color for 0.
    pub glow: f32,
    pub glow_tint: u32,
}

impl Default for Frame {
    fn default() -> Self {
        Frame {
            size: size_of::<Frame>() as u32,
            grow: 1.0,
            face: 1.0,
            content: 1.0,
            light: 0.0,
            glow: 0.0,
            glow_tint: 0,
        }
    }
}

impl Frame {
    /// A plugin's numbers kept to what can be drawn.
    pub fn bounded(self) -> Frame {
        let within = |value: f32, low: f32, high: f32, or: f32| {
            if value.is_finite() {
                value.clamp(low, high)
            } else {
                or
            }
        };
        Frame {
            grow: within(self.grow, 0.5, 1.5, 1.0),
            face: within(self.face, 0.0, 2.0, 1.0),
            content: within(self.content, 0.0, 1.0, 1.0),
            light: within(self.light, 0.0, 1.0, 0.0),
            glow: within(self.glow, 0.0, 1.0, 0.0),
            ..self
        }
    }
}

/// `PrybarEffect` of the header.
#[repr(C)]
pub struct Api {
    pub abi_version: u32,
    pub size: u32,
    pub name: *const c_char,
    pub description: *const c_char,
    pub frame: Option<unsafe extern "C" fn(f32, u32, u32, *mut Frame) -> i32>,
}

pub type Entry = unsafe extern "C" fn(u32) -> *const Api;

/// A built-in effect `elapsed` milliseconds in, on the `index`th of `count` buttons.
pub fn builtin(name: &str, elapsed: f32, index: usize, count: usize) -> Option<Frame> {
    match name {
        "ripple" => {
            // A swell that runs down the buttons, then rest.
            let round = RIPPLE_PERIOD_MS + BUTTON_MS * count as f32 / 2.0;
            let at = elapsed % round - BUTTON_MS * index as f32 / 2.0;
            let swell = (at / BUTTON_MS).clamp(0.0, 1.0) * std::f32::consts::PI;
            let swell = swell.sin().max(0.0);
            Some(Frame {
                grow: 1.0 + SWELL * swell,
                light: swell,
                ..Frame::default()
            })
        }
        "breathing" => {
            let turn = elapsed % BREATH_MS / BREATH_MS * std::f32::consts::TAU;
            Some(Frame {
                glow: 0.1 + 0.9 * (1.0 - turn.cos()) / 2.0,
                ..Frame::default()
            })
        }
        _ => None,
    }
}

/// Changes what `scene` draws of `button` to `frame`, and gives its new outline. The light is
/// left to the caller, as a scene has only one.
pub fn apply(scene: &mut Scene, button: Rect, frame: &Frame, glow: Color, scale: f32) -> Rect {
    let by = frame.grow;
    // A button's own fills lie within it; the glass under it is larger.
    let within = |r: Rect| {
        r.left >= button.left - 0.5
            && r.top >= button.top - 0.5
            && r.right <= button.right + 0.5
            && r.bottom <= button.bottom + 0.5
    };
    for fill in scene.fills.iter_mut().filter(|f| within(f.rect)) {
        fill.color.a = (fill.color.a * frame.face).min(1.0);
        fill.rect = grow(fill.rect, button, by);
        if let Some(round) = fill.round.as_mut() {
            round.bounds = grow(round.bounds, button, by);
            // A theme draws its face in its own colors, not the fill's.
            if let Some(face) = round.face.as_mut() {
                face.fade(frame.face);
            }
        }
    }
    for stroke in scene.strokes.iter_mut().filter(|s| within(s.rect)) {
        stroke.color.a *= frame.face.min(1.0);
        stroke.rect = grow(stroke.rect, button, by);
    }
    for draw in scene.icons.iter_mut().filter(|d| contains(button, d.rect)) {
        draw.opacity *= frame.content;
        draw.rect = grow(draw.rect, button, by);
    }
    for label in scene.labels.iter_mut().filter(|l| contains(button, l.rect)) {
        label.opacity *= frame.content;
        label.rect = grow(label.rect, button, by);
    }
    let outline = grow(button, button, by);
    if frame.glow > 0.0 {
        let color = match frame.glow_tint {
            0 => glow,
            tint => {
                let [_, r, g, b] = tint.to_be_bytes();
                let part = |c: u8| f32::from(c) / 255.0;
                Color::rgb(part(r), part(g), part(b))
            }
        };
        for (ring, opacity) in GLOW_RINGS.iter().enumerate() {
            let out = (ring + 1) as f32 * scale;
            scene.strokes.push(Stroke {
                rect: Rect {
                    left: outline.left - out,
                    top: outline.top - out,
                    right: outline.right + out,
                    bottom: outline.bottom + out,
                },
                radius: BUTTON_RADIUS * scale + out,
                width: scale.max(1.0),
                color: Color {
                    a: opacity * frame.glow,
                    ..color
                },
            });
        }
    }
    outline
}

/// Puts the light of `Frame::light` on the button outlined by `outline`.
pub fn light(scene: &mut Scene, outline: Rect, scale: f32) {
    scene.hot_track(outline, None, HOT_PLAIN, scale);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_matches_the_header() {
        assert_eq!(size_of::<Frame>(), 28);
        assert_eq!(Frame::default().size, 28);
    }

    #[test]
    fn breathing_glows_and_settles_and_ripple_swells_in_turn() {
        let glow = |at| builtin("breathing", at, 0, 1).unwrap().glow;
        assert!(glow(0.0) < 0.2 && glow(BREATH_MS / 2.0) > 0.9);
        assert!((glow(BREATH_MS) - glow(0.0)).abs() < 0.01);
        let swell = |at, index| builtin("ripple", at, index, 3).unwrap().grow;
        assert!(swell(BUTTON_MS / 2.0, 0) > 1.0);
        assert_eq!(swell(BUTTON_MS / 2.0, 2), 1.0);
        assert_eq!(builtin("nothing", 0.0, 0, 1), None);
    }

    #[test]
    fn a_plugins_numbers_are_bounded() {
        let frame = Frame {
            grow: f32::NAN,
            glow: 7.0,
            ..Frame::default()
        };
        assert_eq!(frame.bounded().grow, 1.0);
        assert_eq!(frame.bounded().glow, 1.0);
    }

    #[test]
    fn water_ripple_phase_cycles_through_active_wave_and_pause() {
        assert!(water_ripple_phase(100.0, 0).is_some());
        assert!(water_ripple_phase(WATER_RIPPLE_WAVE_MS + 100.0, 0).is_none());
        let p = water_ripple_phase(WATER_RIPPLE_WAVE_MS * 0.5, 0).unwrap();
        assert!((p - 0.5).abs() < 1e-3);
    }
}
