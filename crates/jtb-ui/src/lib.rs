mod d2d;
mod d3d;

pub use d2d::D2dRenderer;
pub use d3d::D3dRenderer;

use jtb_core::effect::WaterRipple;
use jtb_core::scene::Scene;
use jtb_core::Edge;
use windows::core::Result;

/// Draws a laid-out `Scene`; the only place that knows which graphics API is in use.
pub trait Renderer {
    fn resize(&mut self, width: u32, height: u32) -> Result<()>;
    fn draw(&mut self, scene: &Scene) -> Result<()>;
    fn measure_text_width(&mut self, font_px: f32, text: &str) -> Result<f32>;
    fn set_ripples(&mut self, _edge: Edge, _ripples: &[WaterRipple]) {}
}
