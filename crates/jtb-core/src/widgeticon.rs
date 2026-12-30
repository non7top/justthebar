//! Icons the bar draws itself, from shapes on a grid 32 units high, so they line up with each other
//! and with the bar's text; the stock symbol font places every glyph differently. Pure pixels.
use crate::hardware::Mode;
use crate::widget::Power;

/// Pixels per grid unit; the renderer shrinks the bitmaps to the icon size.
pub const SCALE: f32 = 2.0;
/// Height of every icon in grid units.
const GRID: f32 = 32.0;
/// Width of the battery in grid units: a fat battery lying on its side.
const BATTERY_WIDTH: f32 = 56.0;
/// Width of the memory bars in grid units.
const MEMORY_WIDTH: f32 = 96.0;
/// Room left of the usage bars for the marks of the two tools.
const MARKS: f32 = 20.0;
const USAGE_WIDTH: f32 = MARKS + MEMORY_WIDTH;
/// Width of the hardware widget's chips in grid units; they are stacked.
const CHIP_WIDTH: f32 = 16.0;
const SAMPLES: u32 = 3;

type Color = [f32; 3];
const WHITE: Color = [1.0, 1.0, 1.0];
const GREEN: Color = [0.23, 0.88, 0.33];
const YELLOW: Color = [0.99, 0.84, 0.09];
const ORANGE: Color = [1.0, 0.42, 0.17];
const RED: Color = [0.97, 0.13, 0.20];
const BLUE: Color = [0.20, 0.55, 1.0];

/// One limit of the AI usage widget: the percent of it used and of its window gone by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsageBar {
    pub used: u8,
    pub elapsed: u8,
    /// The reading is old.
    pub stale: bool,
}

/// What the weather icon draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sky {
    Clear,
    PartlyCloudy,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Thunder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetIcon {
    /// Four thin bars, one per limit; none is an empty track.
    Usage { bars: [Option<UsageBar>; 4] },
    /// A battery on its side filled to `percent`; the bolt shows the power cable is connected.
    Battery { percent: u8, power: Power },
    /// Three bars lit by level, left to right; all dim with a slash when muted.
    Volume { level: u8, muted: bool },
    /// Two thin bars filled to the percent of memory and of video memory in use; none leaves the
    /// lower one empty.
    Memory { ram: u8, vram: Option<u8> },
    /// A country's flag; `dim` is the dark half of a blink.
    Flag { country: [u8; 2], dim: bool },
    /// The condition; `night` puts a moon for the sun, `stale` fades it.
    Weather { sky: Sky, night: bool, stale: bool },
    /// A dial whose needle and color show the performance mode; none has no needle.
    Gauge { mode: Option<Mode> },
    /// The processor over the graphics card, each beside its line of readings.
    Chips { cpu: bool, gpu: bool },
}

impl WidgetIcon {
    /// Width over height of the icon.
    pub fn aspect(&self) -> f32 {
        match self {
            WidgetIcon::Battery { .. } => BATTERY_WIDTH / GRID,
            WidgetIcon::Volume { .. } | WidgetIcon::Weather { .. } | WidgetIcon::Gauge { .. } => {
                1.0
            }
            WidgetIcon::Chips { .. } => CHIP_WIDTH / GRID,
            WidgetIcon::Memory { .. } => MEMORY_WIDTH / GRID,
            WidgetIcon::Usage { .. } => USAGE_WIDTH / GRID,
            WidgetIcon::Flag { .. } => 4.0 / 3.0,
        }
    }
}

/// Premultiplied BGRA pixels.
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

pub fn render(icon: &WidgetIcon) -> Bitmap {
    if let WidgetIcon::Flag { country, dim } = icon {
        return flag(*country, *dim);
    }
    let width = match icon {
        WidgetIcon::Battery { .. } => BATTERY_WIDTH,
        WidgetIcon::Chips { .. } => CHIP_WIDTH,
        WidgetIcon::Memory { .. } => MEMORY_WIDTH,
        WidgetIcon::Usage { .. } => USAGE_WIDTH,
        WidgetIcon::Volume { .. }
        | WidgetIcon::Flag { .. }
        | WidgetIcon::Weather { .. }
        | WidgetIcon::Gauge { .. } => GRID,
    };
    let mut canvas = Canvas::new(width);
    match icon {
        WidgetIcon::Battery { percent, power } => battery(&mut canvas, *percent, *power),
        WidgetIcon::Volume { level, muted } => volume(&mut canvas, *level, *muted),
        WidgetIcon::Memory { ram, vram } => memory(&mut canvas, *ram, *vram),
        WidgetIcon::Usage { bars } => usage(&mut canvas, bars),
        WidgetIcon::Weather { sky, night, stale } => weather(&mut canvas, *sky, *night, *stale),
        WidgetIcon::Gauge { mode } => gauge(&mut canvas, *mode),
        WidgetIcon::Chips { cpu, gpu } => chips(&mut canvas, *cpu, *gpu),
        WidgetIcon::Flag { .. } => unreachable!("a flag is decoded, not drawn"),
    }
    canvas.into_bitmap()
}

/// The flag's picture, or a grey box for a country without one.
fn flag(country: [u8; 2], dim: bool) -> Bitmap {
    let picture = crate::flags::FLAGS
        .iter()
        .find(|(code, _)| *code == country)
        .and_then(|(_, png)| crate::startart::decode_png(png).ok());
    let (width, height, mut rgba) =
        picture.unwrap_or_else(|| (32, 24, [128, 128, 128, 255].repeat(32 * 24)));
    let strength = if dim { 64 } else { 255 };
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]) * strength / 255;
        let scaled = |c: u8| (u16::from(c) * alpha / 255) as u8;
        let (r, g, b) = (scaled(pixel[0]), scaled(pixel[1]), scaled(pixel[2]));
        pixel.copy_from_slice(&[b, g, r, alpha as u8]);
    }
    Bitmap {
        width,
        height,
        bgra: rgba,
    }
}

/// The fill color: blue while the cable is connected, else by level.
pub fn battery_fill(percent: u8, power: Power) -> [u8; 3] {
    let color = if power != Power::Battery {
        BLUE
    } else if percent >= 50 {
        GREEN
    } else if percent >= 25 {
        YELLOW
    } else if percent > 15 {
        ORANGE
    } else {
        RED
    };
    color.map(|c| (c * 255.0).round() as u8)
}

const FILL_LEFT: f32 = 4.7;
const FILL_RIGHT: f32 = 48.8;
const FILL_TOP: f32 = 5.7;
const FILL_BOTTOM: f32 = 26.3;

fn battery(canvas: &mut Canvas, percent: u8, power: Power) {
    canvas.paint(WHITE, 0.95, &rrect(52.0, 10.0, 55.5, 22.0, 1.5));
    canvas.paint(WHITE, 0.95, &rrect(1.0, 2.0, 52.5, 30.0, 4.5));
    canvas.erase(&rrect(3.2, 4.2, 50.3, 27.8, 2.5));
    let percent = percent.min(100);
    if percent > 0 {
        let width = ((FILL_RIGHT - FILL_LEFT) * f32::from(percent) / 100.0).max(2.0);
        let [r, g, b] = battery_fill(percent, power).map(|c| f32::from(c) / 255.0);
        canvas.paint(
            [r, g, b],
            1.0,
            &rrect(FILL_LEFT, FILL_TOP, FILL_LEFT + width, FILL_BOTTOM, 1.6),
        );
    }
    if power != Power::Battery {
        let bolt = [
            (9.6, 8.0),
            (6.2, 16.0),
            (8.2, 16.0),
            (7.0, 24.0),
            (11.0, 14.5),
            (9.0, 14.5),
        ];
        canvas.paint(WHITE, 1.0, &polygon(&bolt));
    }
}

const DIM: f32 = 0.28;

/// The fill is what is used, the white mark how much of the window is gone; past the mark the
/// fill is red, as the limit would run out before it resets.
fn usage(canvas: &mut Canvas, bars: &[Option<UsageBar>; 4]) {
    // Each beside its own two bars.
    mark(canvas, 0, 1.0, 0.0);
    mark(canvas, 1, 1.0, 17.0);
    // The wider gap parts the two tools.
    for (top, bar) in [1.0, 8.0, 19.0, 26.0].into_iter().zip(bars) {
        let bottom = top + 5.0;
        canvas.paint(WHITE, DIM, &rrect(MARKS, top, USAGE_WIDTH, bottom, 1.5));
        let Some(bar) = bar else {
            continue;
        };
        let strength = if bar.stale { 0.45 } else { 1.0 };
        let at = |percent: u8| MARKS + MEMORY_WIDTH * f32::from(percent.min(100)) / 100.0;
        let (used, gone) = (at(bar.used), at(bar.elapsed));
        if used > MARKS {
            let color = if used > gone { RED } else { GREEN };
            canvas.paint(color, strength, &rrect(MARKS, top, used, bottom, 1.5));
            if used > gone && gone > MARKS {
                canvas.paint(GREEN, strength, &rrect(MARKS, top, gone, bottom, 1.5));
            }
        }
        let mark = gone.clamp(MARKS + 1.25, USAGE_WIDTH - 1.25);
        let tick = rrect(mark - 1.25, top - 1.0, mark + 1.25, bottom + 1.0, 0.5);
        canvas.paint(WHITE, strength, &tick);
    }
}

const CPU_CHIP: &[u8] = include_bytes!("../../../assets/hardware/cpu.png");
const GPU_CHIP: &[u8] = include_bytes!("../../../assets/hardware/gpu.png");

/// A single chip is in the middle, where the single line is.
fn chips(canvas: &mut Canvas, cpu: bool, gpu: bool) {
    let shown: Vec<&[u8]> = [(cpu, CPU_CHIP), (gpu, GPU_CHIP)]
        .into_iter()
        .filter_map(|(on, png)| on.then_some(png))
        .collect();
    let half = GRID / 2.0;
    let mut top = (GRID - half * shown.len() as f32) / 2.0;
    for png in shown {
        canvas.shrunk(png, (CHIP_WIDTH * SCALE) as u32, (top * SCALE) as u32);
        top += half;
    }
}

/// The marks of Claude Code and agy side by side, `MARK` pixels square each.
const MARKS_SPRITE: &[u8] = include_bytes!("../../../assets/agent-marks.png");
const MARK: u32 = 30;

/// Copies the `nth` mark of the sprite to (`x`, `y`) in grid units, one pixel for one.
fn mark(canvas: &mut Canvas, nth: u32, x: f32, y: f32) {
    let at = ((x * SCALE) as u32, (y * SCALE) as u32);
    canvas.blit(MARKS_SPRITE, nth * MARK, MARK, at, 1.0);
}

/// Memory above and video memory below: green, yellow from 70 percent, red from 90.
fn memory(canvas: &mut Canvas, ram: u8, vram: Option<u8>) {
    for (top, used) in [(5.0, Some(ram)), (19.0, vram)] {
        let bottom = top + 8.0;
        canvas.paint(WHITE, DIM, &rrect(0.0, top, MEMORY_WIDTH, bottom, 2.0));
        let Some(used) = used else {
            continue;
        };
        let color = match used {
            0..70 => GREEN,
            70..90 => YELLOW,
            _ => RED,
        };
        let end = MEMORY_WIDTH * f32::from(used.min(100)) / 100.0;
        if end > 0.0 {
            canvas.paint(color, 1.0, &rrect(0.0, top, end, bottom, 2.0));
        }
    }
}

/// The Meteocons picture of the sky, 64 pixels square.
fn weather(canvas: &mut Canvas, sky: Sky, night: bool, stale: bool) {
    macro_rules! picture {
        ($name:literal) => {
            include_bytes!(concat!("../../../assets/weather/", $name, ".png")).as_slice()
        };
    }
    let png = match (sky, night) {
        (Sky::Clear, false) => picture!("clear-day"),
        (Sky::Clear, true) => picture!("clear-night"),
        (Sky::PartlyCloudy, false) => picture!("partly-day"),
        (Sky::PartlyCloudy, true) => picture!("partly-night"),
        (Sky::Cloudy, _) => picture!("cloudy"),
        (Sky::Fog, _) => picture!("fog"),
        (Sky::Rain, _) => picture!("rain"),
        (Sky::Snow, _) => picture!("snow"),
        (Sky::Thunder, _) => picture!("thunder"),
    };
    let alpha = if stale { 0.45 } else { 1.0 };
    canvas.blit(png, 0, 64, (0, 0), alpha);
}

// The three bars of "Volume Level Indicator" from SVG Repo (CC0), a 47 x 47 drawing.
const BAR_LOW: [(f32, f32); 7] = [
    (1.215, 33.459),
    (10.494, 28.156),
    (14.1, 30.247),
    (14.1, 35.551),
    (11.69, 37.961),
    (2.41, 37.961),
    (0.081, 36.169),
];
const BAR_MID: [(f32, f32); 8] = [
    (16.512, 26.115),
    (17.726, 24.023),
    (26.884, 18.79),
    (30.49, 20.883),
    (30.49, 35.551),
    (28.08, 37.961),
    (18.922, 37.961),
    (16.512, 35.551),
];
const BAR_HIGH: [(f32, f32); 8] = [
    (32.9, 16.752),
    (34.115, 14.659),
    (43.394, 9.357),
    (47.0, 11.449),
    (47.0, 35.551),
    (44.589, 37.961),
    (35.31, 37.961),
    (32.9, 35.551),
];

/// A point of the 47 x 47 drawing on the grid, the bars centered.
fn on_grid(points: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let scale = GRID / 47.0;
    points
        .iter()
        .map(|(x, y)| (x * scale, (y - 23.66) * scale + GRID / 2.0))
        .collect()
}

/// Three bars, lit from the left by level: red, green, orange. Muted shows them all dim with a
/// red slash.
fn volume(canvas: &mut Canvas, level: u8, muted: bool) {
    let bars = [
        (&BAR_LOW[..], RED),
        (&BAR_MID[..], GREEN),
        (&BAR_HIGH[..], ORANGE),
    ];
    for (i, (points, color)) in bars.iter().enumerate() {
        let shape = on_grid(points);
        if i < usize::from(level) && !muted {
            canvas.paint(*color, 1.0, &polygon(&shape));
        } else {
            canvas.paint(WHITE, DIM, &polygon(&shape));
        }
    }
    if muted {
        canvas.paint(RED, 0.95, &segment((4.0, 8.0), (28.0, 27.0), 1.3));
    }
}

/// The needle points left for Silent, up for Balanced and right for Turbo.
fn gauge(canvas: &mut Canvas, mode: Option<Mode>) {
    const CENTER: (f32, f32) = (16.0, 19.0);
    let dial = |x: f32, y: f32| {
        let (dx, dy) = (x - CENTER.0, y - CENTER.1);
        // The bottom quarter is left open.
        (11.5..=15.0).contains(&dx.hypot(dy)) && dy <= dx.abs()
    };
    let Some(mode) = mode else {
        canvas.paint(WHITE, DIM, &dial);
        return;
    };
    let (color, tip) = match mode {
        Mode::Silent => (GREEN, (8.9, 14.9)),
        Mode::Balanced => (BLUE, (16.0, 10.8)),
        Mode::Turbo => (RED, (23.1, 14.9)),
    };
    canvas.paint(color, 1.0, &dial);
    canvas.paint(WHITE, 1.0, &segment(CENTER, tip, 1.6));
    canvas.paint(WHITE, 1.0, &rrect(13.0, 16.0, 19.0, 22.0, 3.0));
}

struct Canvas {
    width: u32,
    height: u32,
    /// Premultiplied RGBA.
    px: Vec<[f32; 4]>,
}

impl Canvas {
    fn new(units: f32) -> Canvas {
        let width = (units * SCALE) as u32;
        let height = (GRID * SCALE) as u32;
        Canvas {
            width,
            height,
            px: vec![[0.0; 4]; (width * height) as usize],
        }
    }

    fn coverage(x: u32, y: u32, inside: &dyn Fn(f32, f32) -> bool) -> f32 {
        let mut hits = 0;
        for sy in 0..SAMPLES {
            for sx in 0..SAMPLES {
                let gx = (x as f32 + (sx as f32 + 0.5) / SAMPLES as f32) / SCALE;
                let gy = (y as f32 + (sy as f32 + 0.5) / SAMPLES as f32) / SCALE;
                if inside(gx, gy) {
                    hits += 1;
                }
            }
        }
        hits as f32 / (SAMPLES * SAMPLES) as f32
    }

    fn paint(&mut self, color: Color, alpha: f32, inside: &dyn Fn(f32, f32) -> bool) {
        for y in 0..self.height {
            for x in 0..self.width {
                let a = Self::coverage(x, y, inside) * alpha;
                if a > 0.0 {
                    let dst = &mut self.px[(y * self.width + x) as usize];
                    for (d, c) in dst.iter_mut().zip([color[0], color[1], color[2], 1.0]) {
                        *d = c * a + *d * (1.0 - a);
                    }
                }
            }
        }
    }

    fn erase(&mut self, inside: &dyn Fn(f32, f32) -> bool) {
        for y in 0..self.height {
            for x in 0..self.width {
                let keep = 1.0 - Self::coverage(x, y, inside);
                for d in &mut self.px[(y * self.width + x) as usize] {
                    *d *= keep;
                }
            }
        }
    }

    /// Copies the `size` pixel square that starts `skip` pixels into the picture to `at`,
    /// one pixel for one.
    fn blit(&mut self, png: &[u8], skip: u32, size: u32, at: (u32, u32), strength: f32) {
        let Ok((width, height, rgba)) = crate::startart::decode_png(png) else {
            return;
        };
        for row in 0..size.min(height) {
            for column in 0..size {
                let from = ((row * width + skip + column) * 4) as usize;
                let Some(&[r, g, b, a]) = rgba.get(from..from + 4) else {
                    continue;
                };
                let alpha = f32::from(a) / 255.0 * strength;
                let to = ((at.1 + row) * self.width + at.0 + column) as usize;
                if let Some(pixel) = self.px.get_mut(to) {
                    *pixel = [r, g, b, 255].map(|c| f32::from(c) / 255.0 * alpha);
                }
            }
        }
    }

    /// Draws the picture as a `side` pixel square at the left edge, `top` pixels down, each pixel
    /// the average of those it covers.
    fn shrunk(&mut self, png: &[u8], side: u32, top: u32) {
        let Ok((width, height, rgba)) = crate::startart::decode_png(png) else {
            return;
        };
        for y in 0..side {
            for x in 0..side {
                let mut sum = [0.0; 4];
                let (xs, ys) = (x * width / side, y * height / side);
                let (xe, ye) = ((x + 1) * width / side, (y + 1) * height / side);
                for (row, column) in (ys..ye).flat_map(|r| (xs..xe).map(move |c| (r, c))) {
                    let from = ((row * width + column) * 4) as usize;
                    let Some(&[r, g, b, a]) = rgba.get(from..from + 4) else {
                        continue;
                    };
                    let alpha = f32::from(a) / 255.0;
                    for (to, c) in sum.iter_mut().zip([r, g, b, 255]) {
                        *to += f32::from(c) / 255.0 * alpha;
                    }
                }
                let count = ((xe - xs) * (ye - ys)).max(1) as f32;
                let to = ((top + y) * self.width + x) as usize;
                if let Some(pixel) = self.px.get_mut(to) {
                    *pixel = sum.map(|c| c / count);
                }
            }
        }
    }

    fn into_bitmap(self) -> Bitmap {
        let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
        let bgra = self
            .px
            .iter()
            .flat_map(|p| [byte(p[2]), byte(p[1]), byte(p[0]), byte(p[3])])
            .collect();
        Bitmap {
            width: self.width,
            height: self.height,
            bgra,
        }
    }
}

fn rrect(x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> impl Fn(f32, f32) -> bool {
    let r = r.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0);
    move |x, y| {
        if x < x0 || x > x1 || y < y0 || y > y1 {
            return false;
        }
        let cx = x.clamp(x0 + r, x1 - r);
        let cy = y.clamp(y0 + r, y1 - r);
        (x - cx).hypot(y - cy) <= r
    }
}

fn segment(a: (f32, f32), b: (f32, f32), half_width: f32) -> impl Fn(f32, f32) -> bool {
    move |x, y| {
        let (vx, vy) = (b.0 - a.0, b.1 - a.1);
        let t = (((x - a.0) * vx + (y - a.1) * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
        (x - (a.0 + t * vx)).hypot(y - (a.1 + t * vy)) <= half_width
    }
}

fn polygon(points: &[(f32, f32)]) -> impl Fn(f32, f32) -> bool + '_ {
    move |x, y| {
        let mut inside = false;
        let mut j = points.len() - 1;
        for i in 0..points.len() {
            let (xi, yi) = points[i];
            let (xj, yj) = points[j];
            if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                inside = !inside;
            }
            j = i;
        }
        inside
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha_at(bitmap: &Bitmap, gx: f32, gy: f32) -> u8 {
        let x = (gx * SCALE) as u32;
        let y = (gy * SCALE) as u32;
        bitmap.bgra[((y * bitmap.width + x) * 4 + 3) as usize]
    }

    fn rgb_at(bitmap: &Bitmap, gx: f32, gy: f32) -> [u8; 3] {
        let x = (gx * SCALE) as u32;
        let y = (gy * SCALE) as u32;
        let at = ((y * bitmap.width + x) * 4) as usize;
        [bitmap.bgra[at + 2], bitmap.bgra[at + 1], bitmap.bgra[at]]
    }

    fn battery_bitmap(percent: u8, power: Power) -> Bitmap {
        render(&WidgetIcon::Battery { percent, power })
    }

    #[test]
    fn the_chips_are_stacked_and_a_single_one_is_in_the_middle() {
        let both = render(&WidgetIcon::Chips {
            cpu: true,
            gpu: true,
        });
        assert_eq!((both.width, both.height), (32, 64));
        assert!(alpha_at(&both, 8.0, 8.0) > 0 && alpha_at(&both, 8.0, 24.0) > 0);
        let one = render(&WidgetIcon::Chips {
            cpu: true,
            gpu: false,
        });
        assert!(alpha_at(&one, 8.0, 16.0) > 0);
        assert_eq!(alpha_at(&one, 8.0, 2.0), 0);
    }

    #[test]
    fn memory_bars_fill_to_what_is_in_use() {
        let bitmap = render(&WidgetIcon::Memory {
            ram: 50,
            vram: Some(95),
        });
        assert_eq!((bitmap.width, bitmap.height), (192, 64));
        assert_eq!(rgb_at(&bitmap, 20.0, 9.0), [59, 224, 84]);
        assert_eq!(rgb_at(&bitmap, 80.0, 23.0), [247, 33, 51]);
        assert!(alpha_at(&bitmap, 60.0, 9.0) < 100);
        assert_eq!(alpha_at(&bitmap, 20.0, 16.0), 0);
    }

    #[test]
    fn the_battery_lies_on_its_side_and_the_bars_are_square() {
        let battery = battery_bitmap(50, Power::Battery);
        assert_eq!((battery.width, battery.height), (112, 64));
        assert_eq!(battery.bgra.len(), 112 * 64 * 4);
        assert_eq!(
            WidgetIcon::Battery {
                percent: 1,
                power: Power::Battery
            }
            .aspect(),
            1.75
        );
        let volume = render(&WidgetIcon::Volume {
            level: 1,
            muted: false,
        });
        assert_eq!((volume.width, volume.height), (64, 64));
    }

    #[test]
    fn the_fill_grows_to_the_right_with_the_level() {
        let at = |p, x| alpha_at(&battery_bitmap(p, Power::Battery), x, 16.0);
        assert_eq!(at(100, 45.0), 255);
        assert_eq!(at(50, 45.0), 0);
        assert_eq!(at(50, 15.0), 255);
        assert_eq!(at(10, 8.0), 255);
        assert_eq!(at(10, 20.0), 0);
        assert_eq!(at(0, 8.0), 0);
    }

    #[test]
    fn the_fill_color_follows_the_level_and_the_cable() {
        assert_eq!(battery_fill(80, Power::Battery), [59, 224, 84]);
        assert_eq!(battery_fill(40, Power::Battery), [252, 214, 23]);
        assert_eq!(battery_fill(20, Power::Battery), [255, 107, 43]);
        assert_eq!(battery_fill(15, Power::Battery), [247, 33, 51]);
        assert_eq!(battery_fill(15, Power::Charging), [51, 140, 255]);
        assert_eq!(battery_fill(100, Power::Plugged), [51, 140, 255]);
        assert_eq!(battery_fill(50, Power::Charging), [51, 140, 255]);
        assert_eq!(
            rgb_at(&battery_bitmap(100, Power::Battery), 30.0, 16.0),
            [59, 224, 84]
        );
    }

    #[test]
    fn the_bolt_shows_only_with_the_cable() {
        let at_bolt = |power| rgb_at(&battery_bitmap(100, power), 8.6, 15.2);
        assert_eq!(at_bolt(Power::Battery), [59, 224, 84]);
        assert_eq!(at_bolt(Power::Charging), [255, 255, 255]);
        assert_eq!(at_bolt(Power::Plugged), [255, 255, 255]);
    }

    #[test]
    fn the_outline_and_terminal_are_drawn() {
        let bitmap = battery_bitmap(0, Power::Battery);
        assert!(alpha_at(&bitmap, 2.0, 16.0) > 200);
        assert!(alpha_at(&bitmap, 54.0, 16.0) > 200);
        assert_eq!(alpha_at(&bitmap, 30.0, 16.0), 0);
        assert_eq!(alpha_at(&bitmap, 0.2, 0.2), 0);
    }

    fn volume_bitmap(level: u8, muted: bool) -> Bitmap {
        render(&WidgetIcon::Volume { level, muted })
    }

    // The middle of each bar on the grid.
    const LOW_BAR: (f32, f32) = (4.8, 22.7);
    const MID_BAR: (f32, f32) = (16.0, 21.0);
    const HIGH_BAR: (f32, f32) = (27.2, 16.5);

    #[test]
    fn the_volume_bars_light_up_from_the_left_in_red_green_and_orange() {
        let at = |level, bar: (f32, f32)| rgb_at(&volume_bitmap(level, false), bar.0, bar.1);
        assert_eq!(at(1, LOW_BAR), [247, 33, 51]);
        assert_eq!(at(2, MID_BAR), [59, 224, 84]);
        assert_eq!(at(3, HIGH_BAR), [255, 107, 43]);
    }

    #[test]
    fn the_unlit_volume_bars_are_dim() {
        let alpha = |level, bar: (f32, f32)| alpha_at(&volume_bitmap(level, false), bar.0, bar.1);
        assert_eq!(alpha(1, LOW_BAR), 255);
        assert!(alpha(1, MID_BAR) > 0 && alpha(1, MID_BAR) < 100);
        assert!(alpha(2, HIGH_BAR) > 0 && alpha(2, HIGH_BAR) < 100);
        assert!(alpha(0, LOW_BAR) > 0 && alpha(0, LOW_BAR) < 100);
    }

    #[test]
    fn a_flag_is_decoded_and_dims_for_the_blink() {
        let flag = |country, dim| render(&WidgetIcon::Flag { country, dim });
        let lit = flag(*b"de", false);
        assert_eq!((lit.width, lit.height), (32, 24));
        assert_eq!(lit.bgra[3], 255);
        assert_eq!(flag(*b"de", true).bgra[3], 64);
        assert_eq!(flag(*b"zz", false).bgra[..4], [128, 128, 128, 255]);
    }

    #[test]
    fn the_weather_picture_follows_the_sky_and_fades_when_stale() {
        let icon = |sky, night, stale| render(&WidgetIcon::Weather { sky, night, stale });
        let day = icon(Sky::Clear, false, false);
        assert_eq!((day.width, day.height), (64, 64));
        assert_eq!(alpha_at(&day, 16.0, 16.0), 255);
        assert_ne!(day.bgra, icon(Sky::Clear, true, false).bgra);
        assert!(alpha_at(&icon(Sky::Clear, false, true), 16.0, 16.0) < 128);
    }

    #[test]
    fn the_gauge_needle_and_color_follow_the_mode() {
        let gauge = |mode| render(&WidgetIcon::Gauge { mode });
        let silent = gauge(Some(Mode::Silent));
        assert_eq!((silent.width, silent.height), (64, 64));
        assert_eq!(rgb_at(&silent, 16.0, 5.5), [59, 224, 84]);
        assert_eq!(rgb_at(&silent, 11.0, 16.5), [255, 255, 255]);
        let turbo = gauge(Some(Mode::Turbo));
        assert_eq!(rgb_at(&turbo, 16.0, 5.5), [247, 33, 51]);
        assert_eq!(rgb_at(&turbo, 21.0, 16.5), [255, 255, 255]);
        assert_eq!(alpha_at(&turbo, 11.0, 16.5), 0);
        let unknown = gauge(None);
        assert!(alpha_at(&unknown, 16.0, 5.5) < 100);
        assert_eq!(alpha_at(&unknown, 16.0, 19.0), 0);
    }

    #[test]
    fn a_muted_volume_has_dim_bars_and_a_red_slash() {
        let bitmap = volume_bitmap(3, true);
        assert!(alpha_at(&bitmap, LOW_BAR.0, LOW_BAR.1) < 100);
        assert!(alpha_at(&bitmap, HIGH_BAR.0, HIGH_BAR.1) < 100);
        assert!(alpha_at(&bitmap, 16.0, 17.5) > 200);
    }
}
