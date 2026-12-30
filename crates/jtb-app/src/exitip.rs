//! Looks the exit address up on a thread of its own, while a widget asks for it: at start, when
//! the way out changes and every few minutes.
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};

use jtb_core::exitip::{self, Exit};
use jtb_win::{http, system};

const CHECK: Duration = Duration::from_secs(1);
const REFRESH: Duration = Duration::from_secs(900);
const RETRY: Duration = Duration::from_secs(30);
/// No widget asked for this long: stop looking it up.
const UNWANTED: Duration = Duration::from_secs(5);

struct Shared {
    wanted: Option<Instant>,
    exit: Option<Exit>,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared {
    wanted: None,
    exit: None,
});
static THREAD: Once = Once::new();

fn shared<T>(with: impl FnOnce(&mut Shared) -> T) -> T {
    with(&mut SHARED.lock().unwrap_or_else(|e| e.into_inner()))
}

/// The last answer; none before the first and after a failed lookup.
pub fn current() -> Option<Exit> {
    THREAD.call_once(|| {
        std::thread::spawn(poll);
    });
    shared(|s| {
        s.wanted = Some(Instant::now());
        s.exit.clone()
    })
}

fn poll() {
    let mut last: Option<(Instant, String, bool)> = None;
    loop {
        std::thread::sleep(CHECK);
        if !shared(|s| s.wanted.is_some_and(|at| at.elapsed() < UNWANTED)) {
            last = None;
            continue;
        }
        let throne = crate::throne::status();
        let key = format!("{} {throne:?}", system::route_key());
        let due = last.as_ref().is_none_or(|(at, seen, ok)| {
            *seen != key || at.elapsed() >= if *ok { REFRESH } else { RETRY }
        });
        if !due {
            continue;
        }
        let exit = http::get(exitip::TRACE_HOST, exitip::TRACE_PATH)
            .and_then(|text| exitip::parse_trace(&text));
        last = Some((Instant::now(), key, exit.is_some()));
        shared(|s| s.exit = exit);
    }
}
