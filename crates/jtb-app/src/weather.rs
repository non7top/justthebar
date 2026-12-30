//! Fetches the weather on a thread of its own, while a widget asks for it. Neither the address
//! nor the coordinates are logged.
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant, SystemTime};

use jtb_core::weather::{self, Request, Tracker, View, Wanted};
use jtb_win::{http, system};

const CHECK: Duration = Duration::from_secs(1);
/// No widget asked for this long: stop fetching.
const UNWANTED: Duration = Duration::from_secs(5);

struct Shared {
    asked: Option<(Instant, Wanted)>,
    view: Option<View>,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared {
    asked: None,
    view: None,
});
static THREAD: Once = Once::new();

fn shared<T>(with: impl FnOnce(&mut Shared) -> T) -> T {
    with(&mut SHARED.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Seconds since 1970.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// What is known so far; asking keeps the fetching going with these settings.
pub fn current(wanted: Wanted) -> View {
    THREAD.call_once(|| {
        std::thread::spawn(poll);
    });
    shared(|s| {
        s.asked = Some((Instant::now(), wanted));
        s.view.clone().unwrap_or_default()
    })
}

/// What is known so far, without asking for more.
pub fn last() -> View {
    shared(|s| s.view.clone().unwrap_or_default())
}

fn poll() {
    let mut tracker = Tracker::default();
    loop {
        std::thread::sleep(CHECK);
        let asked = shared(|s| {
            s.asked
                .as_ref()
                .filter(|(at, _)| at.elapsed() < UNWANTED)
                .map(|(_, wanted)| wanted.clone())
        });
        let Some(wanted) = asked else {
            continue;
        };
        // With a typed place the address is nobody's business, so it is not looked up.
        let exit = if wanted.place.is_empty() {
            crate::exitip::current()
        } else {
            None
        };
        let exit = exit.as_ref().map(|e| e.ip.as_str());
        let request = tracker.next(&wanted, exit, &system::route_key().to_string(), now());
        publish(&tracker);
        match request {
            Some(Request::Locate) => {
                let place = http::get(weather::LOCATE_HOST, weather::LOCATE_PATH)
                    .and_then(|text| weather::parse_location(&text));
                tracker.located(place.map(Some), now());
            }
            Some(Request::Geocode(name)) => {
                let answer = http::get(weather::GEOCODE_HOST, &weather::geocode_path(&name))
                    .and_then(|text| weather::parse_geocoding(&text));
                tracker.located(answer, now());
            }
            Some(Request::Forecast(place, units)) => {
                let path = weather::forecast_path(&place, units);
                let reading = http::get(weather::FORECAST_HOST, &path)
                    .and_then(|text| weather::parse_forecast(&text));
                tracker.forecast(reading, now());
            }
            None => continue,
        }
        publish(&tracker);
    }
}

fn publish(tracker: &Tracker) {
    shared(|s| s.view = Some(tracker.view().clone()));
}
