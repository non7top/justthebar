//! The weather picture that moves while the pointer is on it.
use std::cell::RefCell;
use std::sync::Arc;
use std::time::Instant;

use jtb_core::icon::Icon;
use jtb_core::widgeticon::Sky;
use jtb_lottie::Lottie;

const SIDE: u32 = 64;

struct Playing {
    key: (Sky, bool),
    /// None when the animation cannot be loaded, so that it is not tried again on every tick.
    lottie: Option<Lottie>,
    started: Instant,
    frame: Option<Arc<Icon>>,
}

thread_local! {
    static PLAYING: RefCell<Option<Playing>> = const { RefCell::new(None) };
}

fn source(sky: Sky, night: bool) -> &'static [u8] {
    macro_rules! animation {
        ($name:literal) => {
            include_bytes!(concat!("../../../assets/weather/lottie/", $name, ".json")).as_slice()
        };
    }
    match (sky, night) {
        (Sky::Clear, false) => animation!("clear-day"),
        (Sky::Clear, true) => animation!("clear-night"),
        (Sky::PartlyCloudy, false) => animation!("partly-day"),
        (Sky::PartlyCloudy, true) => animation!("partly-night"),
        (Sky::Cloudy, _) => animation!("cloudy"),
        (Sky::Fog, _) => animation!("fog"),
        (Sky::Rain, _) => animation!("rain"),
        (Sky::Snow, _) => animation!("snow"),
        (Sky::Thunder, _) => animation!("thunder"),
    }
}

/// Draws the next frame for this sky, starting over when the sky is another.
pub fn tick(sky: Sky, night: bool) {
    PLAYING.with_borrow_mut(|playing| {
        let key = (sky, night);
        if playing.as_ref().is_some_and(|p| p.key != key) {
            *playing = None;
        }
        let playing = playing.get_or_insert_with(|| {
            let lottie = Lottie::new(source(sky, night), SIDE);
            if lottie.is_none() {
                crate::log(&format!("weather: the {sky:?} animation cannot be loaded"));
            }
            Playing {
                key,
                lottie,
                started: Instant::now(),
                frame: None,
            }
        });
        let seconds = playing.started.elapsed().as_secs_f32();
        playing.frame = playing.lottie.as_mut().map(|lottie| {
            Arc::new(Icon {
                id: crate::next_icon_id(),
                width: SIDE,
                height: SIDE,
                bgra: lottie.frame(seconds),
            })
        });
    });
}

/// The current frame, if this sky is the one playing.
pub fn frame(sky: Sky, night: bool) -> Option<Arc<Icon>> {
    PLAYING.with_borrow(|playing| {
        let playing = playing.as_ref().filter(|p| p.key == (sky, night))?;
        playing.frame.clone()
    })
}

pub fn stop() {
    PLAYING.take();
}
