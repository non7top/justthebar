//! The weather pictures that move while the pointer is on their widget.
use std::cell::RefCell;
use std::sync::Arc;
use std::time::Instant;

use jtb_core::icon::Icon;
use jtb_core::widgeticon::Sky;
use jtb_lottie::Lottie;

const SIDE: u32 = 64;

struct Picture {
    key: (Sky, bool),
    /// None when the animation cannot be loaded, so that it is not tried again on every tick.
    lottie: Option<Lottie>,
    frame: Option<Arc<Icon>>,
}

struct Playing {
    started: Instant,
    pictures: Vec<Picture>,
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

/// Draws the next frame of each of `skies`.
pub fn tick(skies: &[(Sky, bool)]) {
    PLAYING.with_borrow_mut(|playing| {
        let playing = playing.get_or_insert_with(|| Playing {
            started: Instant::now(),
            pictures: Vec::new(),
        });
        playing.pictures.retain(|p| skies.contains(&p.key));
        for &key in skies {
            if playing.pictures.iter().any(|p| p.key == key) {
                continue;
            }
            let (sky, night) = key;
            let lottie = Lottie::new(source(sky, night), SIDE);
            if lottie.is_none() {
                crate::log(&format!("weather: the {sky:?} animation cannot be loaded"));
            }
            playing.pictures.push(Picture {
                key,
                lottie,
                frame: None,
            });
        }
        let seconds = playing.started.elapsed().as_secs_f32();
        for picture in &mut playing.pictures {
            picture.frame = picture.lottie.as_mut().map(|lottie| {
                Arc::new(Icon {
                    id: crate::next_icon_id(),
                    width: SIDE,
                    height: SIDE,
                    bgra: lottie.frame(seconds),
                })
            });
        }
    });
}

/// The current frame, if this sky is one of those playing.
pub fn frame(sky: Sky, night: bool) -> Option<Arc<Icon>> {
    PLAYING.with_borrow(|playing| {
        let pictures = &playing.as_ref()?.pictures;
        pictures
            .iter()
            .find(|p| p.key == (sky, night))?
            .frame
            .clone()
    })
}

pub fn stop() {
    PLAYING.take();
}
