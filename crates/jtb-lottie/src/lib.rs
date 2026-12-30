//! Frames of a Lottie animation, drawn by ThorVG.
use std::sync::Once;

use thorvg_sys as tvg;

/// The room around a Meteocons picture that its static rendering cuts off, as part of the side.
const MARGIN: f32 = 0.125;

pub struct Lottie {
    animation: tvg::Tvg_Animation,
    canvas: tvg::Tvg_Canvas,
    /// The canvas draws into it, so it is never resized.
    buffer: Vec<u32>,
    frames: f32,
    seconds: f32,
}

impl Lottie {
    /// Loads `json` to be drawn `side` pixels square; None when ThorVG cannot read it.
    pub fn new(json: &[u8], side: u32) -> Option<Lottie> {
        static ENGINE: Once = Once::new();
        ENGINE.call_once(|| unsafe {
            tvg::tvg_engine_init(0);
        });
        // SAFETY: the handles are made here and freed by `drop`; `buffer` holds side * side pixels
        // and lives as long as the canvas, and `json` is copied by the loader.
        unsafe {
            let canvas =
                tvg::tvg_swcanvas_create(tvg::Tvg_Engine_Option::TVG_ENGINE_OPTION_DEFAULT);
            let animation = tvg::tvg_animation_new();
            let mut lottie = Lottie {
                animation,
                canvas,
                buffer: vec![0; (side * side) as usize],
                frames: 0.0,
                seconds: 0.0,
            };
            if canvas.is_null() || animation.is_null() {
                return None;
            }
            tvg::tvg_swcanvas_set_target(
                canvas,
                lottie.buffer.as_mut_ptr(),
                side,
                side,
                side,
                tvg::Tvg_Colorspace::TVG_COLORSPACE_ARGB8888,
            );
            let picture = tvg::tvg_animation_get_picture(animation);
            let loaded = tvg::tvg_picture_load_data(
                picture,
                json.as_ptr().cast(),
                u32::try_from(json.len()).ok()?,
                c"lottie".as_ptr(),
                std::ptr::null(),
                true,
            );
            if loaded != tvg::Tvg_Result::TVG_RESULT_SUCCESS {
                return None;
            }
            let margin = side as f32 * MARGIN;
            let size = side as f32 + 2.0 * margin;
            tvg::tvg_picture_set_size(picture, size, size);
            tvg::tvg_paint_translate(picture, -margin, -margin);
            tvg::tvg_canvas_add(canvas, picture);
            tvg::tvg_animation_get_total_frame(animation, &mut lottie.frames);
            tvg::tvg_animation_get_duration(animation, &mut lottie.seconds);
            (lottie.frames > 0.0 && lottie.seconds > 0.0).then_some(lottie)
        }
    }

    /// Premultiplied BGRA pixels of the looping animation, `seconds` after its start.
    pub fn frame(&mut self, seconds: f32) -> Vec<u8> {
        // SAFETY: the handles are alive and the canvas target is `buffer`.
        unsafe {
            let at = (seconds / self.seconds).fract() * self.frames;
            tvg::tvg_animation_set_frame(self.animation, at);
            tvg::tvg_canvas_update(self.canvas);
            tvg::tvg_canvas_draw(self.canvas, true);
            tvg::tvg_canvas_sync(self.canvas);
        }
        self.buffer.iter().flat_map(|p| p.to_le_bytes()).collect()
    }
}

impl Drop for Lottie {
    fn drop(&mut self) {
        // SAFETY: each handle is freed once, the canvas first as it refers to the picture.
        unsafe {
            if !self.canvas.is_null() {
                tvg::tvg_canvas_destroy(self.canvas);
            }
            if !self.animation.is_null() {
                tvg::tvg_animation_del(self.animation);
            }
        }
    }
}
