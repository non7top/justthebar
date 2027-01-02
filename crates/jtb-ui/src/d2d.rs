use jtb_core::damage::{Damage, Tracker};
use jtb_core::scene::Round;
use jtb_core::theme::{Face, Gradient};
use std::collections::HashMap;
use std::ffi::c_void;

use jtb_core::clock::Align;
use jtb_core::icon::downscale;
use jtb_core::scene::{emoji_ranges, Color, HotTrack, IconDraw, Scene};
use windows::core::{w, Result};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_RECT_F,
    D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1Factory, ID2D1GradientStopCollection,
    ID2D1HwndRenderTarget, ID2D1LinearGradientBrush, ID2D1RenderTarget, ID2D1SolidColorBrush,
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES,
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2, D2D1_HWND_RENDER_TARGET_PROPERTIES,
    D2D1_LAYER_PARAMETERS, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_PRESENT_OPTIONS_RETAIN_CONTENTS, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_ROUNDED_RECT, D2D1_TEXT_ANTIALIAS_MODE_DEFAULT,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout,
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS,
    DWRITE_TEXT_RANGE, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use crate::Renderer;

const MAX_LAYOUT_WIDTH: f32 = 100_000.0;
const MAX_WIDTH_CACHE: usize = 512;
const MAX_LAYOUT_CACHE: usize = 512;
const MAX_STOPS_CACHE: usize = 64;

type StopKey = Vec<(u32, [u32; 4])>;
type LayoutKey = (u32, u8, bool, u32, u32, bool, String);

struct CachedLayout {
    fg: IDWriteTextLayout,
    /// Separate layout with emoji cleared out; `None` when the text has no emoji.
    shadow: Option<IDWriteTextLayout>,
}

/// Shared Direct2D / DirectWrite scene painter used by both 2D and 3D backends.
pub(crate) struct ScenePainter {
    text: IDWriteFactory,
    /// Uploaded icon images by `Icon::id` and the pixel size they were prepared for.
    bitmaps: HashMap<(u64, u32, u32), ID2D1Bitmap>,
    formats: HashMap<(u32, u8, bool), IDWriteTextFormat>,
    text_widths: HashMap<(u32, String), f32>,
    text_layouts: HashMap<LayoutKey, CachedLayout>,
    stop_collections: HashMap<StopKey, ID2D1GradientStopCollection>,
    solid_brush: Option<ID2D1SolidColorBrush>,
    shadow_dark_brush: Option<ID2D1SolidColorBrush>,
    shadow_clear_brush: Option<ID2D1SolidColorBrush>,
    supersample: f32,
}

/// The whole-pixel size an icon is shrunk to before upload, when it is drawn smaller than it is.
fn shrunk_size(draw: &IconDraw, supersample: f32) -> Option<(u32, u32)> {
    let w = ((draw.rect.right - draw.rect.left) * supersample).round();
    let h = ((draw.rect.bottom - draw.rect.top) * supersample).round();
    (w >= 1.0 && h >= 1.0 && (w as u32) < draw.icon.width && (h as u32) < draw.icon.height)
        .then_some((w as u32, h as u32))
}

fn bitmap_key(draw: &IconDraw, supersample: f32) -> (u64, u32, u32) {
    let (w, h) = shrunk_size(draw, supersample).unwrap_or((draw.icon.width, draw.icon.height));
    (draw.icon.id, w, h)
}

/// Where a shrunk icon lands: its size is kept and its corner snapped, so it is not resampled.
fn snapped(draw: &IconDraw, supersample: f32) -> jtb_core::scene::Rect {
    match shrunk_size(draw, supersample) {
        Some((w, h)) => {
            let left = (draw.rect.left * supersample).round() / supersample;
            let top = (draw.rect.top * supersample).round() / supersample;
            jtb_core::scene::Rect {
                left,
                top,
                right: left + w as f32 / supersample,
                bottom: top + h as f32 / supersample,
            }
        }
        None => draw.rect,
    }
}

/// How dark each of the passes behind a title on glass is.
const SHADOW: f32 = 0.45;

pub(crate) fn color(c: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

fn rect(r: jtb_core::scene::Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

fn align_key(align: Align) -> u8 {
    match align {
        Align::Left => 0,
        Align::Center => 1,
        Align::Right => 2,
    }
}

/// Single-line text format, optionally trimmed with an ellipsis when it does not fit.
fn make_text_format(
    text: &IDWriteFactory,
    font_px: f32,
    align: Align,
    trim: bool,
) -> Result<IDWriteTextFormat> {
    unsafe {
        let format = text.CreateTextFormat(
            w!("Segoe UI"),
            None,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            font_px,
            w!("en-us"),
        )?;
        let text_align = match align {
            Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
            Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
            Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
        };
        format.SetTextAlignment(text_align)?;
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        if trim {
            let sign = text.CreateEllipsisTrimmingSign(&format)?;
            let trimming = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };
            format.SetTrimming(&trimming, &sign)?;
        }
        Ok(format)
    }
}

fn cached_format<'a>(
    text: &IDWriteFactory,
    formats: &'a mut HashMap<(u32, u8, bool), IDWriteTextFormat>,
    font_px: f32,
    align: Align,
    trim: bool,
) -> Result<&'a IDWriteTextFormat> {
    let key = (font_px.to_bits(), align_key(align), trim);
    if let std::collections::hash_map::Entry::Vacant(slot) = formats.entry(key) {
        slot.insert(make_text_format(text, font_px, align, trim)?);
    }
    Ok(&formats[&key])
}

impl ScenePainter {
    pub(crate) fn new(supersample: f32) -> Result<Self> {
        let text: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        Ok(Self {
            text,
            bitmaps: HashMap::new(),
            formats: HashMap::new(),
            text_widths: HashMap::new(),
            text_layouts: HashMap::new(),
            stop_collections: HashMap::new(),
            solid_brush: None,
            shadow_dark_brush: None,
            shadow_clear_brush: None,
            supersample,
        })
    }

    fn brush(
        &mut self,
        target: &ID2D1RenderTarget,
        tint: D2D1_COLOR_F,
    ) -> Result<ID2D1SolidColorBrush> {
        if let Some(brush) = &self.solid_brush {
            unsafe {
                brush.SetColor(&tint);
            }
            return Ok(brush.clone());
        }
        let brush = unsafe { target.CreateSolidColorBrush(&tint, None)? };
        self.solid_brush = Some(brush.clone());
        Ok(brush)
    }

    fn shadow_brushes(
        &mut self,
        target: &ID2D1RenderTarget,
        alpha: f32,
    ) -> Result<(ID2D1SolidColorBrush, ID2D1SolidColorBrush)> {
        let dark_color = D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: alpha,
        };
        let dark = match &self.shadow_dark_brush {
            Some(brush) => {
                unsafe {
                    brush.SetColor(&dark_color);
                }
                brush.clone()
            }
            None => {
                let brush = unsafe { target.CreateSolidColorBrush(&dark_color, None)? };
                self.shadow_dark_brush = Some(brush.clone());
                brush
            }
        };
        let clear = match &self.shadow_clear_brush {
            Some(brush) => brush.clone(),
            None => {
                let transparent = D2D1_COLOR_F::default();
                let brush = unsafe { target.CreateSolidColorBrush(&transparent, None)? };
                self.shadow_clear_brush = Some(brush.clone());
                brush
            }
        };
        Ok((dark, clear))
    }

    fn stop_collection(
        &mut self,
        target: &ID2D1RenderTarget,
        stops: &[D2D1_GRADIENT_STOP],
    ) -> Result<ID2D1GradientStopCollection> {
        let key: StopKey = stops
            .iter()
            .map(|s| {
                (
                    s.position.to_bits(),
                    [
                        s.color.r.to_bits(),
                        s.color.g.to_bits(),
                        s.color.b.to_bits(),
                        s.color.a.to_bits(),
                    ],
                )
            })
            .collect();
        if let Some(existing) = self.stop_collections.get(&key) {
            return Ok(existing.clone());
        }
        let created = unsafe {
            target.CreateGradientStopCollection(stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?
        };
        if self.stop_collections.len() >= MAX_STOPS_CACHE {
            self.stop_collections.clear();
        }
        self.stop_collections.insert(key, created.clone());
        Ok(created)
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_text_cached(
        &mut self,
        target: &ID2D1RenderTarget,
        label: &str,
        font_px: f32,
        align: Align,
        trim: bool,
        at: D2D_RECT_F,
        brush: &ID2D1SolidColorBrush,
        shadow: Option<(&ID2D1SolidColorBrush, &ID2D1SolidColorBrush, f32)>,
    ) -> Result<()> {
        let w = (at.right - at.left).max(0.0).round();
        let h = (at.bottom - at.top).max(0.0).round();
        let shadowed = shadow.is_some();
        let key: LayoutKey = (
            font_px.to_bits(),
            align_key(align),
            trim,
            w as u32,
            h as u32,
            shadowed,
            label.to_string(),
        );
        if !self.text_layouts.contains_key(&key) {
            let format = cached_format(&self.text, &mut self.formats, font_px, align, trim)?;
            let wide: Vec<u16> = label.encode_utf16().collect();
            let fg = self.text.CreateTextLayout(&wide, format, w, h)?;
            let shadow_layout = if let Some((_, clear, _)) = shadow {
                let ranges = emoji_ranges(label);
                if ranges.is_empty() {
                    None
                } else {
                    let sh = self.text.CreateTextLayout(&wide, format, w, h)?;
                    for (start, length) in ranges {
                        let range = DWRITE_TEXT_RANGE {
                            startPosition: start,
                            length,
                        };
                        sh.SetDrawingEffect(clear, range)?;
                    }
                    Some(sh)
                }
            } else {
                None
            };
            if self.text_layouts.len() >= MAX_LAYOUT_CACHE {
                self.text_layouts.clear();
            }
            self.text_layouts.insert(
                key.clone(),
                CachedLayout {
                    fg,
                    shadow: shadow_layout,
                },
            );
        }
        let cached = &self.text_layouts[&key];
        let mut origin = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES::default().center;
        if let Some((dark, _, line)) = shadow {
            let layout = cached.shadow.as_ref().unwrap_or(&cached.fg);
            for (x, y) in [(1.0, 1.0), (-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                origin.x = at.left + x * line;
                origin.y = at.top + y * line;
                target.DrawTextLayout(origin, layout, dark, D2D1_DRAW_TEXT_OPTIONS_NONE);
            }
        }
        origin.x = at.left;
        origin.y = at.top;
        target.DrawTextLayout(
            origin,
            &cached.fg,
            brush,
            D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
        );
        Ok(())
    }

    unsafe fn draw_hot_track(&mut self, target: &ID2D1RenderTarget, hot: &HotTrack) -> Result<()> {
        let white = |a| {
            color(Color {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a,
            })
        };
        let shape = |inset: f32| D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: hot.bounds.left + inset,
                top: hot.bounds.top + inset,
                right: hot.bounds.right - inset,
                bottom: hot.bounds.bottom - inset,
            },
            radiusX: (hot.radius - inset).max(0.0),
            radiusY: (hot.radius - inset).max(0.0),
        };
        let lift = |v: f32| v + (1.0 - v) * 0.3;
        let tint = hot.tint;
        let core = Color {
            r: lift(tint.r),
            g: lift(tint.g),
            b: lift(tint.b),
            a: 0.55,
        };
        let stops = [
            (0.0, core),
            (0.45, Color { a: 0.28, ..tint }),
            (1.0, Color { a: 0.0, ..tint }),
        ]
        .map(|(position, c)| D2D1_GRADIENT_STOP {
            position,
            color: color(c),
        });
        let stops = self.stop_collection(target, &stops)?;
        let height = hot.bounds.bottom - hot.bounds.top;
        let width = hot.bounds.right - hot.bounds.left;
        let mut glow = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES::default();
        glow.center.x = hot.at.0;
        glow.center.y = hot.bounds.bottom;
        glow.radiusX = (width * 0.6).max(height);
        glow.radiusY = height * 1.2;
        let brush = target.CreateRadialGradientBrush(&glow, None, &stops)?;
        target.FillRoundedRectangle(&shape(0.0), &brush);

        let gloss = self.brush(target, white(0.07))?;
        let half = D2D_RECT_F {
            bottom: hot.bounds.top + (height / 2.0).round(),
            ..rect(hot.bounds)
        };
        target.PushAxisAlignedClip(&half, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        target.FillRoundedRectangle(&shape(0.0), &gloss);
        target.PopAxisAlignedClip();

        let black = Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.45,
        };
        let outer = self.brush(target, color(black))?;
        target.DrawRoundedRectangle(&shape(hot.line * 0.5), &outer, hot.line, None);
        let inner = self.brush(target, white(0.28))?;
        target.DrawRoundedRectangle(&shape(hot.line * 1.5), &inner, hot.line, None);
        Ok(())
    }

    unsafe fn draw_outline(
        &mut self,
        target: &ID2D1RenderTarget,
        round: Round,
        line: f32,
        strength: f32,
    ) -> Result<()> {
        for (inset, shade, alpha) in [(0.5, 0.0, 0.55), (1.5, 1.0, 0.35)] {
            let by = inset * line;
            let edge = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: round.bounds.left + by,
                    top: round.bounds.top + by,
                    right: round.bounds.right - by,
                    bottom: round.bounds.bottom - by,
                },
                radiusX: (round.radius - by).max(0.0),
                radiusY: (round.radius - by).max(0.0),
            };
            let tint = D2D1_COLOR_F {
                r: shade,
                g: shade,
                b: shade,
                a: alpha * strength,
            };
            let brush = self.brush(target, tint)?;
            target.DrawRoundedRectangle(&edge, &brush, line, None);
        }
        Ok(())
    }

    unsafe fn fill_gradient(
        &mut self,
        target: &ID2D1RenderTarget,
        round: Round,
        gradient: &Gradient,
    ) -> Result<()> {
        let stops: Vec<D2D1_GRADIENT_STOP> = gradient
            .stops()
            .iter()
            .map(|&(position, c)| D2D1_GRADIENT_STOP {
                position,
                color: color(c),
            })
            .collect();
        let stops = self.stop_collection(target, &stops)?;
        let mut ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES::default();
        ends.startPoint.x = round.bounds.left;
        ends.startPoint.y = round.bounds.top;
        ends.endPoint.x = round.bounds.left;
        ends.endPoint.y = round.bounds.bottom;
        let brush = target.CreateLinearGradientBrush(&ends, None, &stops)?;
        let shape = D2D1_ROUNDED_RECT {
            rect: rect(round.bounds),
            radiusX: round.radius,
            radiusY: round.radius,
        };
        target.FillRoundedRectangle(&shape, &brush);
        Ok(())
    }

    unsafe fn draw_borders(
        &mut self,
        target: &ID2D1RenderTarget,
        round: Round,
        face: &Face,
    ) -> Result<()> {
        let mut inset = 0.0;
        for border in [face.border, face.inner].into_iter().flatten() {
            if border.width <= 0.0 {
                continue;
            }
            let by = inset + border.width / 2.0;
            let shape = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: round.bounds.left + by,
                    top: round.bounds.top + by,
                    right: round.bounds.right - by,
                    bottom: round.bounds.bottom - by,
                },
                radiusX: (round.radius - by).max(0.0),
                radiusY: (round.radius - by).max(0.0),
            };
            let brush = self.brush(target, color(border.color))?;
            target.DrawRoundedRectangle(&shape, &brush, border.width, None);
            inset += border.width;
        }
        Ok(())
    }

    unsafe fn draw_bevel(
        &mut self,
        target: &ID2D1RenderTarget,
        round: Round,
        line: f32,
        strength: f32,
    ) -> Result<()> {
        let shape = |by: f32| D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: round.bounds.left + by,
                top: round.bounds.top + by,
                right: round.bounds.right - by,
                bottom: round.bounds.bottom - by,
            },
            radiusX: (round.radius - by).max(0.0),
            radiusY: (round.radius - by).max(0.0),
        };
        let mut downward = |stops: &[(f32, f32, f32)]| -> Result<ID2D1LinearGradientBrush> {
            let stops: Vec<D2D1_GRADIENT_STOP> = stops
                .iter()
                .map(|&(position, shade, alpha)| D2D1_GRADIENT_STOP {
                    position,
                    color: D2D1_COLOR_F {
                        r: shade,
                        g: shade,
                        b: shade,
                        a: alpha * strength,
                    },
                })
                .collect();
            let stops = self.stop_collection(target, &stops)?;
            let mut ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES::default();
            ends.startPoint.x = round.bounds.left;
            ends.startPoint.y = round.bounds.top;
            ends.endPoint.x = round.bounds.left;
            ends.endPoint.y = round.bounds.bottom;
            target.CreateLinearGradientBrush(&ends, None, &stops)
        };
        let face = downward(&[
            (0.0, 1.0, 0.24),
            (0.5, 1.0, 0.05),
            (0.5, 0.0, 0.04),
            (1.0, 0.0, 0.30),
        ])?;
        target.FillRoundedRectangle(&shape(0.0), &face);
        let dark = downward(&[(0.0, 0.0, 0.45), (1.0, 0.0, 0.75)])?;
        target.DrawRoundedRectangle(&shape(0.5 * line), &dark, line, None);
        let light = downward(&[(0.0, 1.0, 0.70), (0.3, 1.0, 0.22), (1.0, 1.0, 0.08)])?;
        target.DrawRoundedRectangle(&shape(1.5 * line), &light, line, None);
        Ok(())
    }

    pub(crate) fn measure_text_width(&mut self, font_px: f32, text: &str) -> Result<f32> {
        if text.is_empty() {
            return Ok(0.0);
        }
        let key = (font_px.to_bits(), text.to_string());
        if let Some(&width) = self.text_widths.get(&key) {
            return Ok(width);
        }
        let format = cached_format(&self.text, &mut self.formats, font_px, Align::Left, false)?;
        let wide: Vec<u16> = text.encode_utf16().collect();
        let width = unsafe {
            let layout =
                self.text
                    .CreateTextLayout(&wide, format, MAX_LAYOUT_WIDTH, font_px.max(1.0))?;
            let mut metrics = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut metrics)?;
            metrics.width
        };
        if self.text_widths.len() >= MAX_WIDTH_CACHE {
            self.text_widths.clear();
        }
        self.text_widths.insert(key, width);
        Ok(width)
    }

    /// Uploads the scene's icons that are not cached yet and drops cached ones no longer shown.
    fn sync_bitmaps(&mut self, target: &ID2D1RenderTarget, scene: &Scene) -> Result<()> {
        let ss = self.supersample;
        let icons = || {
            let panes = scene.panes.iter().flat_map(|(_, pane)| &pane.icons);
            scene.icons.iter().chain(panes)
        };
        self.bitmaps
            .retain(|key, _| icons().any(|draw| bitmap_key(draw, ss) == *key));
        for draw in icons() {
            let icon = &draw.icon;
            let key = bitmap_key(draw, ss);
            if self.bitmaps.contains_key(&key) {
                continue;
            }
            let shrunk = shrunk_size(draw, ss).and_then(|(w, h)| {
                downscale(&icon.bgra, icon.width, icon.height, w, h).map(|p| (w, h, p))
            });
            let (width, height, pixels) = match &shrunk {
                Some((w, h, pixels)) => (*w, *h, pixels.as_slice()),
                None => (icon.width, icon.height, icon.bgra.as_slice()),
            };
            let props = D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
            };
            let bitmap = unsafe {
                target.CreateBitmap(
                    D2D_SIZE_U { width, height },
                    Some(pixels.as_ptr() as *const c_void),
                    width * 4,
                    &props,
                )?
            };
            self.bitmaps.insert(key, bitmap);
        }
        Ok(())
    }

    /// Draws the part `damage` of `scene`; the rest stays as the target has it.
    pub(crate) fn draw_onto(
        &mut self,
        target: &ID2D1RenderTarget,
        scene: &Scene,
        damage: &Damage,
    ) -> Result<()> {
        self.sync_bitmaps(target, scene)?;
        unsafe {
            target.BeginDraw();
            // ClearType needs an opaque surface under the text.
            target.SetTextAntialiasMode(if scene.background.a < 1.0 {
                D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE
            } else {
                D2D1_TEXT_ANTIALIAS_MODE_DEFAULT
            });
            let mut painted = Ok(());
            match damage {
                Damage::None => {}
                Damage::All => {
                    target.Clear(Some(&color(scene.background)));
                    painted = self.paint_scene(target, scene, damage);
                }
                Damage::Areas(areas) => {
                    for &area in areas {
                        let region = Damage::Areas(vec![area]);
                        target.PushAxisAlignedClip(&rect(area), D2D1_ANTIALIAS_MODE_ALIASED);
                        target.Clear(Some(&color(scene.background)));
                        let step = self.paint_scene(target, scene, &region);
                        target.PopAxisAlignedClip();
                        painted = painted.and(step);
                    }
                }
            }
            painted.and(target.EndDraw(None, None))
        }
    }

    fn paint_scene(
        &mut self,
        target: &ID2D1RenderTarget,
        scene: &Scene,
        damage: &Damage,
    ) -> Result<()> {
        let mut painted = self.paint(target, scene, damage);
        for (clip, pane) in &scene.panes {
            if !damage.reaches(*clip) {
                continue;
            }
            unsafe {
                target.PushAxisAlignedClip(&rect(*clip), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                painted = painted.and(self.paint(target, pane, damage));
                target.PopAxisAlignedClip();
            }
        }
        painted
    }

    /// Everything of `scene` but its background and panes.
    fn paint(&mut self, target: &ID2D1RenderTarget, scene: &Scene, damage: &Damage) -> Result<()> {
        let ss = self.supersample;
        unsafe {
            for (index, fill) in scene.fills.iter().enumerate() {
                if !damage.reaches(fill.rect) {
                    continue;
                }
                let face = fill.round.and_then(|r| r.face.filter(|f| f.replaces()));
                match fill.round {
                    Some(round) => {
                        let shape = D2D1_ROUNDED_RECT {
                            rect: rect(round.bounds),
                            radiusX: round.radius,
                            radiusY: round.radius,
                        };
                        let clipped = fill.rect != round.bounds;
                        if clipped {
                            target.PushAxisAlignedClip(
                                &rect(fill.rect),
                                D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                            );
                        }
                        if let Some(gradient) = face.and_then(|f| f.background) {
                            self.fill_gradient(target, round, &gradient)?;
                        } else {
                            let brush = self.brush(target, color(fill.color))?;
                            target.FillRoundedRectangle(&shape, &brush);
                        }
                        if clipped {
                            target.PopAxisAlignedClip();
                        }
                    }
                    None => {
                        let brush = self.brush(target, color(fill.color))?;
                        target.FillRectangle(&rect(fill.rect), &brush);
                    }
                }
                // A button's own fill, not a stripe or a close button cut to its corners.
                if let Some(round) = fill.round.filter(|round| fill.rect == round.bounds) {
                    // Fades with the fill; an idle button's is at this alpha.
                    let strength = (fill.color.a / 0.10).min(1.0);
                    if let Some(face) = face {
                        self.draw_borders(target, round, &face)?;
                    } else if let Some(line) = scene.bevel {
                        self.draw_bevel(target, round, line, strength)?;
                    } else if let Some(line) = scene.edge_line {
                        self.draw_outline(target, round, line, strength)?;
                    }
                }
                if let Some(hot) = scene.hot.filter(|hot| hot.after == index) {
                    self.draw_hot_track(target, &hot)?;
                }
            }
            for stroke in scene.strokes.iter().filter(|s| damage.reaches(s.rect)) {
                let half = stroke.width / 2.0;
                let shape = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: stroke.rect.left + half,
                        top: stroke.rect.top + half,
                        right: stroke.rect.right - half,
                        bottom: stroke.rect.bottom - half,
                    },
                    radiusX: (stroke.radius - half).max(0.0),
                    radiusY: (stroke.radius - half).max(0.0),
                };
                let brush = self.brush(target, color(stroke.color))?;
                target.DrawRoundedRectangle(&shape, &brush, stroke.width, None);
            }
            for draw in scene.icons.iter().filter(|i| damage.reaches(i.rect)) {
                if let Some(bitmap) = self.bitmaps.get(&bitmap_key(draw, ss)) {
                    target.DrawBitmap(
                        bitmap,
                        Some(&rect(snapped(draw, ss))),
                        draw.opacity,
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        None,
                    );
                }
            }
            for shade in scene.shades.iter().filter(|s| damage.reaches(s.rect)) {
                let brush = self.brush(target, color(shade.color))?;
                target.FillRectangle(&rect(shade.rect), &brush);
            }
            for label in &scene.labels {
                if label.opacity <= 0.0 || !damage.reaches(label.rect) {
                    continue;
                }
                let faded = label.opacity < 1.0 && !emoji_ranges(&label.text).is_empty();
                if faded {
                    let layer = D2D1_LAYER_PARAMETERS {
                        contentBounds: rect(label.rect),
                        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                        opacity: label.opacity,
                        ..Default::default()
                    };
                    target.PushLayer(&layer, None);
                }
                let effective_alpha = if faded { 1.0 } else { label.opacity };
                let shadow = match scene.edge_line {
                    Some(line) => {
                        let (dark, clear) =
                            self.shadow_brushes(target, SHADOW * label.color.a * effective_alpha)?;
                        Some((dark, clear, line))
                    }
                    None => None,
                };
                let mut fg_color = color(label.color);
                fg_color.a *= effective_alpha;
                let brush = self.brush(target, fg_color)?;
                let px = scene.font_px * label.font_scale;
                let round = label.marquee.filter(|period| *period > 0.0);
                if label.scroll_x > 0.0 || round.is_some() {
                    let left = label.rect.left - label.scroll_x;
                    let shifted = D2D_RECT_F {
                        left,
                        top: label.rect.top,
                        right: left + MAX_LAYOUT_WIDTH,
                        bottom: label.rect.bottom,
                    };
                    target.PushAxisAlignedClip(&rect(label.rect), D2D1_ANTIALIAS_MODE_ALIASED);
                    self.draw_text_cached(
                        target,
                        &label.text,
                        px,
                        label.align,
                        false,
                        shifted,
                        &brush,
                        shadow
                            .as_ref()
                            .map(|(dark, clear, line)| (dark, clear, *line)),
                    )?;
                    if let Some(period) = round {
                        let next = D2D_RECT_F {
                            left: shifted.left + period,
                            right: shifted.right + period,
                            ..shifted
                        };
                        self.draw_text_cached(
                            target,
                            &label.text,
                            px,
                            label.align,
                            false,
                            next,
                            &brush,
                            shadow
                                .as_ref()
                                .map(|(dark, clear, line)| (dark, clear, *line)),
                        )?;
                    }
                    target.PopAxisAlignedClip();
                } else {
                    self.draw_text_cached(
                        target,
                        &label.text,
                        px,
                        label.align,
                        true,
                        rect(label.rect),
                        &brush,
                        shadow
                            .as_ref()
                            .map(|(dark, clear, line)| (dark, clear, *line)),
                    )?;
                }
                if faded {
                    target.PopLayer();
                }
            }
        }
        Ok(())
    }
}

pub struct D2dRenderer {
    target: ID2D1HwndRenderTarget,
    painter: ScenePainter,
    size: (u32, u32),
    tracker: Tracker,
}

impl D2dRenderer {
    /// `translucent` keeps the alpha of the scene, for a see-through window.
    pub fn new(hwnd: HWND, width: u32, height: u32, translucent: bool) -> Result<D2dRenderer> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let mut props = D2D1_RENDER_TARGET_PROPERTIES::default();
            if translucent {
                props.pixelFormat = D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                };
            }
            let target = factory.CreateHwndRenderTarget(
                &props,
                &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd,
                    pixelSize: D2D_SIZE_U { width, height },
                    presentOptions: D2D1_PRESENT_OPTIONS_RETAIN_CONTENTS,
                },
            )?;
            // Scene coordinates are physical pixels, so make one DIP equal one pixel.
            target.SetDpi(96.0, 96.0);
            Ok(D2dRenderer {
                target,
                painter: ScenePainter::new(1.0)?,
                size: (width, height),
                tracker: Tracker::new(1),
            })
        }
    }
}

impl Renderer for D2dRenderer {
    fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        if self.size == (width, height) {
            return Ok(());
        }
        self.size = (width, height);
        self.tracker.reset();
        unsafe { self.target.Resize(&D2D_SIZE_U { width, height }) }
    }

    fn measure_text_width(&mut self, font_px: f32, text: &str) -> Result<f32> {
        self.painter.measure_text_width(font_px, text)
    }

    fn draw(&mut self, scene: &Scene) -> Result<()> {
        let damage = self.tracker.next(scene);
        if damage == Damage::None {
            return Ok(());
        }
        let drawn = self.painter.draw_onto(&self.target, scene, &damage);
        if drawn.is_err() {
            self.tracker.reset();
        }
        drawn
    }
}
